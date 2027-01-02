//! Forest mode: one generated tree, scattered across a ground area as many.
//!
//! The instances come from the scatter seed alone, so the same seed gives the
//! same forest on every run. Each instance gets a scale, a Y rotation and a
//! seed offset, and the generator builds that instance from the same parameters
//! as the single tree. A change to the tree therefore changes the whole forest.
//!
//! Every tree is posed in the wind from the same time value. One tree costs one
//! pass over its own vertices, so a forest frame is linear in the tree count and
//! never grows with its square.

use crate::billboard::Billboard;
use crate::generator;
use crate::lod::{LOD_COUNT, billboard_screen_size};
use crate::mesh::{Bounds, MeshData, TreeMesh};
use crate::model::{Materials, TreeParams, Wind};
use crate::species::{SeedMode, Variation};
use crate::time::Instant;
use crate::tree::terrain::{self, GroundKind, Heightfield};
use crate::wind::PoseCache;
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

/// Fewest trees a forest can hold.
pub const MIN_COUNT: u32 = 2;
/// Most trees a forest can hold.
pub const MAX_COUNT: u32 = 5000;
/// The level a tree reaches when the billboard takes over.
pub const BILLBOARD_LEVEL: usize = 4;

/// Relative margin either side of every LOD and billboard switch threshold
/// before a tree changes level. 0.12 is 12 percent of the threshold.
pub const LOD_HYSTERESIS: f32 = 0.12;

/// Widest LOD crossfade band, as a fraction of the switch distance: the
/// hysteresis width, so the blend toward the finer level and the blend toward
/// the coarser level of one threshold never overlap.
pub const LOD_FADE_MAX: f32 = LOD_HYSTERESIS;

/// The default crossfade band: the full hysteresis width.
pub fn default_lod_fade() -> f32 {
    LOD_FADE_MAX
}

/// Bytes one instance takes in a GPU instance buffer: three transform rows,
/// a tint and seed word, and the ground place for the travelling gust.
pub const INSTANCE_BYTES: usize = 28 * 4;

/// The two ways one scene can grow its trees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SceneMode {
    /// One tree, as every scene before Forest mode.
    #[default]
    SingleTree,
    /// One tree scattered across a ground area.
    Forest,
}

impl SceneMode {
    pub const ALL: [SceneMode; 2] = [SceneMode::SingleTree, SceneMode::Forest];

    pub fn label(self) -> &'static str {
        match self {
            SceneMode::SingleTree => "Single tree",
            SceneMode::Forest => "Forest",
        }
    }

    pub fn is_forest(self) -> bool {
        self == SceneMode::Forest
    }
}

/// How the scatter decides how many trees to place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScatterMode {
    /// Use the tree count directly.
    #[default]
    Count,
    /// Derive the count from trees per 100 square meters and the area.
    Density,
}

impl ScatterMode {
    pub const ALL: [ScatterMode; 2] = [ScatterMode::Count, ScatterMode::Density];

    pub fn label(self) -> &'static str {
        match self {
            ScatterMode::Count => "Count",
            ScatterMode::Density => "Density",
        }
    }
}

/// One species in a mixed forest, with its share and its own settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ForestSpecies {
    /// Path to a species file. Empty uses the current tree.
    pub species: String,
    /// Relative share of the trees. Shares are normalized across the list.
    pub share: f32,
    /// Smallest instance scale for this species.
    pub scale_min: f32,
    /// Largest instance scale for this species.
    pub scale_max: f32,
    /// Highest LOD level this species may use, 0 to 3.
    pub lod: u32,
    /// True lets far trees of this species drop to the billboard.
    pub billboards: bool,
    /// Colour multiplier for bark and leaves of this species.
    pub tint: [f32; 3],
    /// Optional display name. Empty reads the name from the file.
    pub name: String,
    /// An embedded species definition. When present it is used instead of
    /// the file path, so a preset opens the same way on any machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<crate::species::SpeciesFile>,
    /// Per-species season override. None uses the forest season.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season: Option<crate::tree::season::Season>,
    /// Per-species blend amount. None uses the forest amount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub season_amount: Option<f32>,
    /// Per-species growth stage override. None uses the forest stage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<crate::tree::growth::GrowthStage>,
    /// Per-species growth stage blend override. None uses the forest blend.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage_blend: Option<f32>,
    /// Preferred ground elevation range `[min, max]` in metres. The neutral
    /// default, -1000 to 1000, fits any terrain.
    #[serde(default)]
    pub elevation_range: [f32; 2],
    /// Preferred ground slope range `[min, max]` in degrees. Neutral is 0 to 90.
    #[serde(default)]
    pub slope_range: [f32; 2],
    /// Preferred ground moisture range `[min, max]` from 0 to 1. Neutral is
    /// the full range.
    #[serde(default)]
    pub moisture_range: [f32; 2],
    /// Preferred site light range `[min, max]` from 0 to 1. Neutral is the
    /// full range.
    #[serde(default)]
    pub light_range: [f32; 2],
    /// Optional canopy layer assignment. None derives the layer from height.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<crate::tree::ecosystem_preset::EcosystemLayer>,
    /// Shade tolerance for competition over time, 0 (shade-intolerant) to 1
    /// (tolerant). 0 uses the forest competition tolerance.
    #[serde(default = "default_competition_tolerance")]
    pub competition_tolerance: f32,
}

fn default_competition_tolerance() -> f32 {
    0.5
}

impl Default for ForestSpecies {
    fn default() -> Self {
        Self {
            species: String::new(),
            share: 1.0,
            scale_min: 0.8,
            scale_max: 1.25,
            lod: LOD_COUNT - 1,
            billboards: true,
            tint: [1.0, 1.0, 1.0],
            name: String::new(),
            definition: None,
            season: None,
            season_amount: None,
            stage: None,
            stage_blend: None,
            elevation_range: crate::tree::ecosystem::NEUTRAL_ELEVATION,
            slope_range: crate::tree::ecosystem::NEUTRAL_SLOPE,
            moisture_range: crate::tree::ecosystem::NEUTRAL_MOISTURE,
            light_range: crate::tree::ecosystem::NEUTRAL_LIGHT,
            layer: None,
            competition_tolerance: default_competition_tolerance(),
        }
    }
}

impl ForestSpecies {
    /// A species entry for one file with a default share and settings.
    pub fn from_file(path: &str, share: f32) -> Self {
        let name = std::path::Path::new(path)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or(path)
            .trim_end_matches(".species")
            .to_owned();
        let _ = name;
        Self {
            species: path.to_owned(),
            share,
            name: String::new(),
            ..Self::default()
        }
    }

    /// A species entry that embeds its full definition.
    pub fn from_definition(definition: crate::species::SpeciesFile, share: f32) -> Self {
        let name = definition.name.clone();
        // The species traits carry the environmental tolerances that decide
        // where this species can be placed in an ecosystem. Older files with
        // no trait block fall back to the descriptor tolerance block.
        let tolerances = definition
            .traits
            .as_ref()
            .map(|traits| traits.tolerances.clone())
            .unwrap_or_else(|| definition.tolerances.clone());
        Self {
            species: String::new(),
            share,
            name,
            elevation_range: tolerances.elevation,
            slope_range: tolerances.slope,
            moisture_range: tolerances.moisture,
            light_range: tolerances.light,
            definition: Some(definition),
            ..Self::default()
        }
    }

    /// Keep every value inside the ranges the controls allow.
    pub fn clamped(&self) -> Self {
        let finite = |value: f32, fallback: f32| {
            if value.is_finite() { value } else { fallback }
        };
        let scale_min = self
            .scale_min
            .clamp(*ForestParams::SCALE.start(), *ForestParams::SCALE.end());
        let scale_max = self
            .scale_max
            .clamp(*ForestParams::SCALE.start(), *ForestParams::SCALE.end())
            .max(scale_min);
        Self {
            species: self.species.trim().to_owned(),
            share: if self.share.is_finite() {
                self.share.clamp(0.0, 1000.0)
            } else {
                0.0
            },
            scale_min,
            scale_max,
            lod: self.lod.min(LOD_COUNT - 1),
            billboards: self.billboards,
            tint: [
                self.tint[0].clamp(0.0, 2.0),
                self.tint[1].clamp(0.0, 2.0),
                self.tint[2].clamp(0.0, 2.0),
            ],
            name: self.name.trim().to_owned(),
            definition: self.definition.clone(),
            season: self.season,
            season_amount: self.season_amount.map(|amount| {
                if amount.is_finite() {
                    amount.clamp(0.0, 1.0)
                } else {
                    1.0
                }
            }),
            stage: self.stage,
            stage_blend: self.stage_blend.map(|amount| {
                if amount.is_finite() {
                    amount.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            }),
            elevation_range: {
                let low = finite(self.elevation_range[0], -1000.0).clamp(-1000.0, 1000.0);
                let high = finite(self.elevation_range[1], 1000.0).clamp(-1000.0, 1000.0);
                [low.min(high), low.max(high)]
            },
            slope_range: {
                let low = finite(self.slope_range[0], 0.0).clamp(0.0, 90.0);
                let high = finite(self.slope_range[1], 90.0).clamp(0.0, 90.0);
                [low.min(high), low.max(high)]
            },
            moisture_range: {
                let low = finite(self.moisture_range[0], 0.0).clamp(0.0, 1.0);
                let high = finite(self.moisture_range[1], 1.0).clamp(0.0, 1.0);
                [low.min(high), low.max(high)]
            },
            light_range: {
                let low = finite(self.light_range[0], 0.0).clamp(0.0, 1.0);
                let high = finite(self.light_range[1], 1.0).clamp(0.0, 1.0);
                [low.min(high), low.max(high)]
            },
            layer: self.layer,
            competition_tolerance: finite(self.competition_tolerance, 0.5).clamp(0.0, 1.0),
        }
    }

    /// A short label for the panel and the export.
    pub fn label(&self, fallback: &str) -> String {
        if !self.name.trim().is_empty() {
            return self.name.trim().to_owned();
        }
        if self.species.trim().is_empty() {
            if let Some(definition) = &self.definition {
                return definition.name.clone();
            }
            return fallback.to_owned();
        }
        let stem = std::path::Path::new(self.species.trim())
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or(self.species.trim());
        stem.trim_end_matches(".species").to_owned()
    }
}

/// One saved per-tree forest edit. `tree` is the stable tree key (the
/// instance index the scatter or paint gave the tree), so an edit keeps its
/// target even after other trees are deleted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TreeAction {
    pub tree: u32,
    #[serde(flatten)]
    pub kind: TreeActionKind,
}

/// The selective edit applied to one forest tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum TreeActionKind {
    /// Regrow the tree with a new seed step.
    Regrow { seed_offset: u64 },
    /// Swap the tree to another species. `species` indexes `ForestParams::species`
    /// or, when it is at or past that list, the embedded definitions carried
    /// by the swap actions in order.
    Swap {
        species: usize,
        #[serde(default)]
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        definition: Option<crate::species::SpeciesFile>,
    },
    /// Remove the tree from the forest.
    Delete,
    /// Override the tree age in years, or clear the override with `None`.
    Age {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        age: Option<f32>,
    },
}

/// Everything Forest mode scatters, saved in the scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ForestParams {
    /// Trees to place, 2 to 5000.
    pub count: u32,
    /// Width of the ground area, in meters.
    pub width: f32,
    /// Depth of the ground area, in meters.
    pub depth: f32,
    /// The scatter seed. It places, turns, scales and offsets every tree.
    pub seed: u64,
    /// How far a tree may move from its cell centre, 0 to 1 of half a cell.
    pub jitter: f32,
    /// Smallest scale of an instance.
    pub scale_min: f32,
    /// Largest scale of an instance.
    pub scale_max: f32,
    /// How far an instance may turn about Y, in degrees.
    pub rotation_degrees: f32,
    /// The seed step between two neighbouring trees, 1 to 10000.
    pub seed_offset: u32,
    /// Flat rectangle ground or heightfield ground.
    pub ground: GroundKind,
    /// Height of the hills, in meters.
    pub hill_height: f32,
    /// Distance between two hill crests, in meters.
    pub hill_scale: f32,
    /// Count directly or derive the count from density.
    pub placement: ScatterMode,
    /// Trees per 100 square meters when placement is Density.
    pub density: f32,
    /// Smallest ground slope a tree may stand on, in degrees.
    pub slope_min: f32,
    /// Largest ground slope a tree may stand on, in degrees.
    pub slope_max: f32,
    /// Smallest distance between two tree bases, in meters. 0 turns it off.
    pub spacing: f32,
    /// Species in a mixed forest. Empty uses the current tree alone.
    pub species: Vec<ForestSpecies>,
    /// How strongly trees pull into clusters, 0 to 1. 0 keeps the even grid.
    pub cluster_strength: f32,
    /// Size of one cluster patch, in meters.
    pub cluster_size: f32,
    /// Largest tilt away from vertical, in degrees. 0 keeps trees upright.
    pub tilt_degrees: f32,
    /// Crossfade band either side of each LOD switch, as a fraction of the
    /// switch distance, 0 to [`LOD_FADE_MAX`]. 0 keeps the old hard switch.
    pub lod_fade: f32,
    /// The forest season. Every species follows it unless its entry overrides
    /// the season.
    #[serde(default)]
    pub season: crate::tree::season::Season,
    /// Blend amount between the previous season (0) and `season` (1).
    #[serde(default = "crate::tree::season::default_amount")]
    pub season_amount: f32,
    /// The forest growth stage. Every tree uses it unless its species entry
    /// overrides the stage.
    #[serde(default)]
    pub stage: crate::tree::growth::GrowthStage,
    /// Blend from `stage` (0) to the next older stage (1).
    #[serde(default = "crate::tree::growth::default_blend")]
    pub stage_blend: f32,
    /// Stage spread from 0 to 1. Trees get different ages from the forest
    /// seed; 0 keeps every tree at the base stage and blend.
    #[serde(default)]
    pub stage_spread: f32,
    /// Age spread in years: `[min, max]`. When set, each tree gets an age from
    /// the forest seed inside this range, so a stand mixes saplings next to
    /// old trees. None keeps every tree at the base age or stage spread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_spread: Option<[f32; 2]>,
    /// The forest age in years. When set, every tree's age drives its stage
    /// and blend along the age curve; when missing the stage and blend are
    /// used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<f32>,
    /// The forest lifespan in years: the age at which a tree reaches Old.
    #[serde(default = "crate::tree::growth::default_lifespan")]
    pub lifespan: f32,
    /// How fast the forest trees move through their lives: 1 is the
    /// standard curve.
    #[serde(default = "crate::tree::growth::default_growth_rate")]
    pub growth_rate: f32,
    /// The live paint brush: radius, density, scale, rotation and species.
    #[serde(default)]
    pub paint: crate::tree::paint::PaintBrush,
    /// Saved paint strokes, replayed in order on load.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paint_strokes: Vec<crate::tree::paint::PaintStroke>,
    /// The ground layer under the forest: grasses, flowers, moss, ferns and
    /// bushes grown from one seed and species settings.
    #[serde(
        default,
        skip_serializing_if = "crate::tree::ground::GroundParams::is_default"
    )]
    pub ground_layer: crate::tree::ground::GroundParams,
    /// Environment-aware growth terrain shared by every tree: heightmap or
    /// procedural terrain, surface type and light. Off by default.
    #[serde(default)]
    pub environment: crate::tree::environment::Environment,
    /// Ecosystem distribution: elevation band, slope limit, moisture map,
    /// distribution mask, exclusions and competition. Off by default.
    #[serde(default)]
    pub ecosystem: crate::tree::ecosystem::Ecosystem,
    /// Competition over time: same-layer neighbours shade each other as the
    /// stand grows, smaller trees slow down and can die out. Off by default.
    #[serde(
        default,
        skip_serializing_if = "crate::tree::competition::Competition::is_default"
    )]
    pub competition: crate::tree::competition::Competition,
    /// Soil and water fields under the forest: depth, quality and water table
    /// from a seeded field or image maps. Off by default.
    #[serde(
        default,
        skip_serializing_if = "crate::tree::soil::SoilWater::is_default"
    )]
    pub soil: crate::tree::soil::SoilWater,
    /// Stable keys of the trees selected in the viewport. Saved with the
    /// forest so a scene, preset or forest file reopens the selection.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub selected_trees: Vec<u32>,
    /// Saved selective edits (regrow, swap, delete, age), in the order the
    /// user made them. Replayed by `instances` so the viewport, exports and
    /// `forest.json` always show the same trees.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tree_actions: Vec<TreeAction>,
    /// Streaming large forests: only visible tiles hold meshes, edits touch
    /// the tiles under the brush and the export walks tile by tile. Off by
    /// default.
    #[serde(
        default,
        skip_serializing_if = "crate::tree::streaming::Streaming::is_default"
    )]
    pub streaming: crate::tree::streaming::Streaming,
    /// Painted ground cover strokes: the same brush as the tree brush, with
    /// its own ground species, saved and replayed like tree strokes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ground_paint_strokes: Vec<crate::tree::paint::GroundPaintStroke>,
    /// What the paint brush edits: trees or ground cover.
    #[serde(default)]
    pub paint_target: crate::tree::paint::PaintTarget,
    /// Ground species the brush places when the paint target is ground.
    #[serde(default)]
    pub ground_paint_species: crate::tree::ground::GroundPlant,
    /// The ecosystem timeline settings and scrub year. Off by default.
    #[serde(
        default,
        skip_serializing_if = "crate::tree::timeline::EcosystemTimeline::is_default"
    )]
    pub timeline: crate::tree::timeline::EcosystemTimeline,
}

/// True when `budget` allows a tree action on a forest of `total` trees. Kept
/// as a small helper so the UI and tests share one rule: a selection is
/// never allowed to run past the tree count.
pub fn action_budget(total: usize, selected: usize) -> usize {
    selected.min(total)
}

impl Default for ForestParams {
    fn default() -> Self {
        Self {
            count: 50,
            width: 60.0,
            depth: 60.0,
            seed: 2026,
            jitter: 0.6,
            scale_min: 0.8,
            scale_max: 1.25,
            rotation_degrees: 360.0,
            seed_offset: 97,
            ground: GroundKind::Flat,
            hill_height: 6.0,
            hill_scale: 45.0,
            placement: ScatterMode::Count,
            density: 1.4,
            slope_min: 0.0,
            slope_max: 90.0,
            spacing: 1.0,
            species: Vec::new(),
            cluster_strength: 0.0,
            cluster_size: 14.0,
            tilt_degrees: 0.0,
            lod_fade: default_lod_fade(),
            season: crate::tree::season::Season::Summer,
            season_amount: crate::tree::season::default_amount(),
            stage: crate::tree::growth::GrowthStage::Mature,
            stage_blend: 0.0,
            stage_spread: 0.0,
            age_spread: None,
            age: None,
            lifespan: crate::tree::growth::default_lifespan(),
            growth_rate: crate::tree::growth::default_growth_rate(),
            paint: crate::tree::paint::PaintBrush::default(),
            paint_strokes: Vec::new(),
            ground_layer: crate::tree::ground::GroundParams::default(),
            environment: crate::tree::environment::Environment::default(),
            ecosystem: crate::tree::ecosystem::Ecosystem::default(),
            competition: crate::tree::competition::Competition::default(),
            soil: crate::tree::soil::SoilWater::default(),
            selected_trees: Vec::new(),
            tree_actions: Vec::new(),
            streaming: crate::tree::streaming::Streaming::default(),
            ground_paint_strokes: Vec::new(),
            paint_target: crate::tree::paint::PaintTarget::default(),
            ground_paint_species: crate::tree::ground::GroundPlant::default(),
            timeline: crate::tree::timeline::EcosystemTimeline::default(),
        }
    }
}

impl ForestParams {
    /// The range the count slider allows.
    pub const COUNT: std::ops::RangeInclusive<u32> = MIN_COUNT..=MAX_COUNT;
    /// The range an area side allows, in meters.
    pub const AREA: std::ops::RangeInclusive<f32> = 2.0..=200.0;
    /// The range a jitter allows.
    pub const JITTER: std::ops::RangeInclusive<f32> = 0.0..=1.0;
    /// The range an instance scale allows.
    pub const SCALE: std::ops::RangeInclusive<f32> = 0.4..=2.0;
    /// The range a Y rotation allows, in degrees.
    pub const ROTATION: std::ops::RangeInclusive<f32> = 0.0..=360.0;
    /// The range of the seed step.
    pub const SEED_STEP: std::ops::RangeInclusive<u32> = 1..=10_000;
    /// The range of the hill height, in meters.
    pub const HILL_HEIGHT: std::ops::RangeInclusive<f32> = 0.0..=30.0;
    /// The range of the hill wavelength, in meters.
    pub const HILL_SCALE: std::ops::RangeInclusive<f32> = 5.0..=250.0;
    /// The range of the density, in trees per 100 square meters.
    pub const DENSITY: std::ops::RangeInclusive<f32> = 0.1..=100.0;
    /// The range of a ground slope limit, in degrees.
    pub const SLOPE: std::ops::RangeInclusive<f32> = 0.0..=90.0;
    /// The range of the minimum spacing, in meters.
    pub const SPACING: std::ops::RangeInclusive<f32> = 0.0..=20.0;
    /// The range of the cluster strength.
    pub const CLUSTER_STRENGTH: std::ops::RangeInclusive<f32> = 0.0..=1.0;
    /// The range of the cluster size, in meters.
    pub const CLUSTER_SIZE: std::ops::RangeInclusive<f32> = 4.0..=80.0;
    /// The range of the tilt, in degrees.
    pub const TILT: std::ops::RangeInclusive<f32> = 0.0..=25.0;

    /// Keep every value inside the ranges the controls allow.
    pub fn clamped(&self) -> Self {
        let scale_min = self
            .scale_min
            .clamp(*Self::SCALE.start(), *Self::SCALE.end());
        let scale_max = self
            .scale_max
            .clamp(*Self::SCALE.start(), *Self::SCALE.end())
            .max(scale_min);
        let slope_min = self
            .slope_min
            .clamp(*Self::SLOPE.start(), *Self::SLOPE.end());
        let slope_max = self
            .slope_max
            .clamp(*Self::SLOPE.start(), *Self::SLOPE.end())
            .max(slope_min);
        let streaming = self.streaming.clamped();
        let (max_count, max_area) = if streaming.on {
            (
                crate::tree::streaming::MAX_STREAM_COUNT,
                crate::tree::streaming::MAX_STREAM_AREA,
            )
        } else {
            (MAX_COUNT, *Self::AREA.end())
        };
        Self {
            count: self.count.clamp(MIN_COUNT, max_count),
            width: self.width.clamp(*Self::AREA.start(), max_area),
            depth: self.depth.clamp(*Self::AREA.start(), max_area),
            seed: self.seed,
            jitter: self
                .jitter
                .clamp(*Self::JITTER.start(), *Self::JITTER.end()),
            scale_min,
            scale_max,
            rotation_degrees: self
                .rotation_degrees
                .clamp(*Self::ROTATION.start(), *Self::ROTATION.end()),
            seed_offset: self
                .seed_offset
                .clamp(*Self::SEED_STEP.start(), *Self::SEED_STEP.end()),
            ground: self.ground,
            hill_height: self
                .hill_height
                .clamp(*Self::HILL_HEIGHT.start(), *Self::HILL_HEIGHT.end()),
            hill_scale: self
                .hill_scale
                .clamp(*Self::HILL_SCALE.start(), *Self::HILL_SCALE.end()),
            placement: self.placement,
            density: self
                .density
                .clamp(*Self::DENSITY.start(), *Self::DENSITY.end()),
            slope_min,
            slope_max,
            spacing: self
                .spacing
                .clamp(*Self::SPACING.start(), *Self::SPACING.end()),
            species: self.species.iter().map(ForestSpecies::clamped).collect(),
            cluster_strength: if self.cluster_strength.is_finite() {
                self.cluster_strength.clamp(
                    *Self::CLUSTER_STRENGTH.start(),
                    *Self::CLUSTER_STRENGTH.end(),
                )
            } else {
                0.0
            },
            cluster_size: if self.cluster_size.is_finite() {
                self.cluster_size
                    .clamp(*Self::CLUSTER_SIZE.start(), *Self::CLUSTER_SIZE.end())
            } else {
                14.0
            },
            tilt_degrees: if self.tilt_degrees.is_finite() {
                self.tilt_degrees
                    .clamp(*Self::TILT.start(), *Self::TILT.end())
            } else {
                0.0
            },
            lod_fade: if self.lod_fade.is_finite() {
                self.lod_fade.clamp(0.0, LOD_FADE_MAX)
            } else {
                default_lod_fade()
            },
            season: self.season,
            season_amount: if self.season_amount.is_finite() {
                self.season_amount.clamp(0.0, 1.0)
            } else {
                1.0
            },
            stage: self.stage,
            stage_blend: if self.stage_blend.is_finite() {
                self.stage_blend.clamp(0.0, 1.0)
            } else {
                0.0
            },
            stage_spread: if self.stage_spread.is_finite() {
                self.stage_spread.clamp(0.0, 1.0)
            } else {
                0.0
            },
            lifespan: crate::tree::growth::clamp_lifespan(self.lifespan),
            growth_rate: crate::tree::growth::clamp_growth_rate(self.growth_rate),
            age: self.age.map(|age| {
                crate::tree::growth::clamp_age(
                    age,
                    crate::tree::growth::clamp_lifespan(self.lifespan),
                )
            }),
            age_spread: self.age_spread.map(|range| {
                let lifespan = crate::tree::growth::clamp_lifespan(self.lifespan);
                let low = crate::tree::growth::clamp_age(range[0], lifespan);
                let high = crate::tree::growth::clamp_age(range[1], lifespan);
                [low.min(high), low.max(high)]
            }),
            paint: {
                let mut paint = self.paint.clamped();
                paint.species = paint.species.min(self.species.len().saturating_sub(1));
                paint
            },
            paint_strokes: self
                .paint_strokes
                .iter()
                .map(crate::tree::paint::PaintStroke::clamped)
                .collect(),
            ground_layer: self.ground_layer.clamped(),
            environment: self.environment.clamped(),
            ecosystem: self.ecosystem.clamped(),
            competition: self.competition.clamped(),
            soil: self.soil.clamped(),
            selected_trees: self.selected_trees.clone(),
            tree_actions: self.tree_actions.clone(),
            streaming,
            ground_paint_strokes: self
                .ground_paint_strokes
                .iter()
                .map(crate::tree::paint::GroundPaintStroke::clamped)
                .collect(),
            paint_target: self.paint_target,
            ground_paint_species: self.ground_paint_species,
            timeline: self.timeline.clamped(),
        }
    }

    /// True when both forests scatter, stage and season the same way. The
    /// brush settings, saved strokes and ground layer are ignored: changing
    /// the brush, adding a stroke or editing the ground never resamples the
    /// whole forest. A fresh scene, a preset or a file always forces a full
    /// rebuild that replays the strokes and grows the ground again.
    pub fn same_layout(&self, other: &Self) -> bool {
        let mut left = self.clamped();
        let mut right = other.clamped();
        left.paint = crate::tree::paint::PaintBrush::default();
        right.paint = crate::tree::paint::PaintBrush::default();
        left.paint_strokes.clear();
        right.paint_strokes.clear();
        left.ground_paint_strokes.clear();
        right.ground_paint_strokes.clear();
        left.paint_target = crate::tree::paint::PaintTarget::default();
        right.paint_target = crate::tree::paint::PaintTarget::default();
        left.ground_paint_species = crate::tree::ground::GroundPlant::default();
        right.ground_paint_species = crate::tree::ground::GroundPlant::default();
        left.timeline = crate::tree::timeline::EcosystemTimeline::default();
        right.timeline = crate::tree::timeline::EcosystemTimeline::default();
        left.ground_layer = crate::tree::ground::GroundParams::default();
        right.ground_layer = crate::tree::ground::GroundParams::default();
        // Environmental, ecosystem, growth, selection and selective-edit
        // changes are applied by `ForestScene::refresh` tree by tree. They do
        // not resample the scatter, so they never force a full rebuild.
        left.environment = crate::tree::environment::Environment::default();
        right.environment = crate::tree::environment::Environment::default();
        left.ecosystem = crate::tree::ecosystem::Ecosystem::default();
        right.ecosystem = crate::tree::ecosystem::Ecosystem::default();
        left.competition = crate::tree::competition::Competition::default();
        right.competition = crate::tree::competition::Competition::default();
        left.soil = crate::tree::soil::SoilWater::default();
        right.soil = crate::tree::soil::SoilWater::default();
        left.selected_trees.clear();
        right.selected_trees.clear();
        left.tree_actions.clear();
        right.tree_actions.clear();
        left.season = crate::tree::season::Season::default();
        right.season = crate::tree::season::Season::default();
        left.season_amount = crate::tree::season::default_amount();
        right.season_amount = crate::tree::season::default_amount();
        let stage = crate::tree::growth::GrowthStage::default();
        left.stage = stage;
        right.stage = stage;
        left.stage_blend = 0.0;
        right.stage_blend = 0.0;
        left.stage_spread = 0.0;
        right.stage_spread = 0.0;
        left.age = None;
        right.age = None;
        left.age_spread = None;
        right.age_spread = None;
        left.lifespan = crate::tree::growth::default_lifespan();
        right.lifespan = crate::tree::growth::default_lifespan();
        left.growth_rate = crate::tree::growth::default_growth_rate();
        right.growth_rate = crate::tree::growth::default_growth_rate();
        left == right
    }

    /// The number of trees after Count or Density is applied.
    pub fn resolved_count(&self) -> u32 {
        let value = self.clamped();
        match value.placement {
            ScatterMode::Count => value.count,
            ScatterMode::Density => {
                let trees = value.density * value.width * value.depth / 100.0;
                let max = if value.streaming.on {
                    crate::tree::streaming::MAX_STREAM_COUNT
                } else {
                    MAX_COUNT
                };
                trees.round().clamp(MIN_COUNT as f32, max as f32) as u32
            }
        }
    }

    /// The ground heightfield these values describe.
    pub fn heightfield(&self) -> Heightfield {
        let value = self.clamped();
        Heightfield::new(
            value.ground,
            value.hill_height,
            value.hill_scale,
            value.seed,
        )
    }

    /// Ground height at `x`, `z`, in meters.
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        self.heightfield().height(x, z)
    }

    /// Ground slope at `x`, `z`, in degrees.
    pub fn slope_at(&self, x: f32, z: f32) -> f32 {
        self.heightfield().slope_degrees(x, z)
    }

    /// The heightfield wire grid for the viewport. Empty on flat ground.
    pub fn terrain_wire_lines(&self) -> Vec<[f32; 3]> {
        let value = self.clamped();
        if !value.ground.is_heightfield() {
            return Vec::new();
        }
        let field = value.heightfield();
        let columns = (value.width / 2.4).round().clamp(8.0, 64.0) as usize;
        let rows = (value.depth / 2.4).round().clamp(8.0, 64.0) as usize;
        terrain::wire_lines(&field, value.width * 0.5, value.depth * 0.5, columns, rows)
    }
}

/// One placed tree on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeInstance {
    /// Place in the list, from 0.
    pub index: u32,
    /// Ground position, `[x, z]` in meters.
    pub position: [f32; 2],
    /// Ground height at this position, in meters.
    pub ground_height: f32,
    /// Turn about Y, in degrees.
    pub rotation_degrees: f32,
    /// Uniform scale of this tree.
    pub scale: f32,
    /// The seed step this tree adds. No two trees share one.
    pub seed_offset: u64,
    /// Species entry this tree belongs to, from 0.
    pub species: u32,
    /// Colour multiplier of the species, applied to every vertex.
    pub tint: [f32; 3],
    /// Tilt away from vertical about X and Z, in degrees.
    pub tilt_degrees: [f32; 2],
    /// Shade this tree got from its neighbours in the last competition year,
    /// 0 (full sun) to 1 (deep shade). 0 when competition is off.
    pub shade: f32,
    /// 1 while the tree stands, 0 when competition thinned it out.
    pub survival: f32,
    /// Competition growth factor at the end of the run, 0.1 to 1.
    pub competition_speed: f32,
    /// Height factor from the soil field, 0.3 to 1. 1 when soil is off.
    pub soil_height: f32,
    /// Leaf density factor from the soil field, 0.25 to 1. 1 when soil is off.
    pub soil_leaf: f32,
    /// Age in years from the ecosystem timeline. None keeps the forest's own
    /// age, spread and stage rules.
    pub age: Option<f32>,
}

impl TreeInstance {
    /// The seed this tree is built from. `base` is the seed of the single tree
    /// and `scatter` the forest seed, so both shape the forest.
    pub fn tree_seed(&self, base: u64, scatter: u64) -> u64 {
        seed_for(base, scatter, self.seed_offset)
    }

    /// The world position of the tree's base.
    pub fn origin(&self) -> Vec3 {
        Vec3::new(self.position[0], self.ground_height, self.position[1])
    }
}

/// The seed one instance is built from. A different offset always gives a
/// different seed, so no two trees share a trunk.
pub fn seed_for(base: u64, scatter: u64, offset: u64) -> u64 {
    base ^ mix64(scatter.wrapping_add(mix64(offset)))
}

/// Distinct shape and colour variants each species and LOD gets in the
/// instanced viewport when variation is on.
pub const FOREST_SHAPE_VARIANTS: usize = 4;

/// How a forest turns species variation into per-tree differences.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ForestVariation {
    /// The species variation ranges and whole-plant seed.
    pub variation: Variation,
    /// Fixed keeps the base seed for every tree. Random gives each tree its
    /// own seed derived from the forest seed and the tree key.
    pub seed_mode: SeedMode,
    /// Added to every tree key, so an individual offset can select another
    /// forest while the scatter seed stays the same.
    pub individual_offset: u64,
}

impl ForestVariation {
    /// The settings for one tree of the forest.
    pub fn params_for(
        &self,
        params: &TreeParams,
        scatter: u64,
        instance: &TreeInstance,
    ) -> TreeParams {
        let key = instance.tree_seed(self.individual_offset, scatter);
        self.variation.apply_individual(params, self.seed_mode, key)
    }
}

/// A small deterministic random stream. No clock, no global state.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(mix64(seed) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix64(self.0)
    }

    /// A value in 0..1.
    fn unit(&mut self) -> f32 {
        ((self.next() >> 40) as f32) / ((1u64 << 24) as f32)
    }

    /// A value in -1..1.
    fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

/// The splitmix64 finalizer: a fast, well mixed 64 bit hash.
fn mix64(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

/// Pick one species index for every tree, in a deterministic shuffled order
/// that follows the shares. Shares are normalized and rounded to exact counts
/// with the largest remainder, so a two-species 60/40 split gives those shares
/// closely even for a small forest.
fn species_assignment(forest: &ForestParams, count: u32) -> Vec<u32> {
    let count = count as usize;
    if forest.species.is_empty() {
        return vec![0; count];
    }
    let entries: Vec<(usize, f32)> = forest
        .species
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.share > 0.0)
        .map(|(index, entry)| (index, entry.share))
        .collect();
    if entries.is_empty() {
        return vec![0; count];
    }
    if entries.len() == 1 {
        return vec![entries[0].0 as u32; count];
    }
    let total: f32 = entries.iter().map(|(_, share)| *share).sum();
    let raw: Vec<f32> = entries
        .iter()
        .map(|(_, share)| share / total * count as f32)
        .collect();
    let mut counts: Vec<usize> = raw.iter().map(|value| value.floor() as usize).collect();
    let assigned: usize = counts.iter().sum();
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by(|&a, &b| {
        let fa = raw[a] - raw[a].floor();
        let fb = raw[b] - raw[b].floor();
        fb.partial_cmp(&fa).unwrap_or(std::cmp::Ordering::Equal)
    });
    for slot in 0..count.saturating_sub(assigned) {
        counts[order[slot % order.len()]] += 1;
    }
    let mut list: Vec<u32> = Vec::with_capacity(count);
    for (slot, &number) in counts.iter().enumerate() {
        for _ in 0..number {
            list.push(entries[slot].0 as u32);
        }
    }
    // Shuffle with a stream separate from the per-tree scatter draws, so the
    // old single-species layout keeps its exact random values.
    let mut rng = Rng::new(forest.seed ^ 0x0051_ED5E_ED0F_5EEDu64);
    for index in (1..list.len()).rev() {
        let swap = (rng.next() % (index as u64 + 1)) as usize;
        list.swap(index, swap);
    }
    list
}

/// The scale range of one species entry. An empty species list keeps the
/// forest-wide scale range, as before.
fn species_scale_range(forest: &ForestParams, species: u32) -> (f32, f32) {
    match forest.species.get(species as usize) {
        Some(entry) => (entry.scale_min, entry.scale_max),
        None => (forest.scale_min, forest.scale_max),
    }
}

/// The species tint of one entry. The implicit single species is white.
pub(crate) fn species_tint(forest: &ForestParams, species: u32) -> [f32; 3] {
    forest
        .species
        .get(species as usize)
        .map(|entry| entry.tint)
        .unwrap_or([1.0, 1.0, 1.0])
}

/// Deterministic cluster centres on a coarse grid. A tree is pulled toward
/// its nearest cluster centre by the cluster strength, which leaves clearings
/// between the patches. Strength 0 never builds this field.
struct ClusterField {
    centres: Vec<[f32; 2]>,
    columns: usize,
    rows: usize,
    size: f32,
    strength: f32,
    half_width: f32,
    half_depth: f32,
}

impl ClusterField {
    fn new(forest: &ForestParams) -> Option<Self> {
        let strength = forest.cluster_strength;
        if strength <= 0.0 {
            return None;
        }
        let size = forest.cluster_size.max(1.0);
        let columns = ((forest.width / size).ceil() as usize).max(1);
        let rows = ((forest.depth / size).ceil() as usize).max(1);
        let cell_width = forest.width / columns as f32;
        let cell_depth = forest.depth / rows as f32;
        let mut rng = Rng::new(forest.seed ^ 0xC1A5_7E12_9B4D_0F31u64);
        let mut centres = Vec::with_capacity(columns * rows);
        for row in 0..rows {
            for column in 0..columns {
                let x = -forest.width * 0.5
                    + (column as f32 + 0.5) * cell_width
                    + rng.signed() * size * 0.22;
                let z = -forest.depth * 0.5
                    + (row as f32 + 0.5) * cell_depth
                    + rng.signed() * size * 0.22;
                centres.push([
                    x.clamp(-forest.width * 0.5, forest.width * 0.5),
                    z.clamp(-forest.depth * 0.5, forest.depth * 0.5),
                ]);
            }
        }
        Some(Self {
            centres,
            columns,
            rows,
            size,
            strength,
            half_width: forest.width * 0.5,
            half_depth: forest.depth * 0.5,
        })
    }

    /// Blend a grid position toward its nearest cluster centre.
    fn pull(&self, x: f32, z: f32) -> (f32, f32) {
        let cell_width = (self.half_width * 2.0) / self.columns as f32;
        let cell_depth = (self.half_depth * 2.0) / self.rows as f32;
        let column = ((x + self.half_width) / cell_width)
            .floor()
            .clamp(0.0, self.columns as f32 - 1.0) as i32;
        let row = ((z + self.half_depth) / cell_depth)
            .floor()
            .clamp(0.0, self.rows as f32 - 1.0) as i32;
        let mut best = [x, z];
        let mut best_distance = f32::INFINITY;
        for dz in -1..=1 {
            for dx in -1..=1 {
                let c = (column + dx).clamp(0, self.columns as i32 - 1) as usize;
                let r = (row + dz).clamp(0, self.rows as i32 - 1) as usize;
                let centre = self.centres[r * self.columns + c];
                let distance = (centre[0] - x).powi(2) + (centre[1] - z).powi(2);
                if distance < best_distance {
                    best_distance = distance;
                    best = centre;
                }
            }
        }
        // Leave a small spread inside each patch so trees do not stand on one
        // point, while still clearing the ground between patches.
        let pull = (self.strength * 0.82).clamp(0.0, 0.95);
        let nx = x + (best[0] - x) * pull;
        let nz = z + (best[1] - z) * pull;
        (
            nx.clamp(-self.half_width, self.half_width),
            nz.clamp(-self.half_depth, self.half_depth),
        )
    }
}

/// Place trees on a jittered grid across the area, with density, ground
/// height, slope limits and a minimum spacing rule.
///
/// Only the scatter seed and the index of a tree set its scale, its turn and its
/// seed offset, so a smaller count keeps the trees that both counts share. The
/// grid itself follows the resolved count and the area, because the trees spread
/// over the whole ground. A tree that breaks a slope limit or the spacing rule
/// tries another spot before it is left out.
///
/// A species list mixes the trees by share before the per-tree variation is
/// applied. Cluster strength 0 keeps the exact even grid; a positive strength
/// pulls each tree toward a patch centre and leaves clearings between patches.
/// The scatter instances without any paint strokes. This is the base forest
/// the brush tiles start from.
pub(crate) fn scatter_instances(forest: &ForestParams) -> Vec<TreeInstance> {
    let forest = forest.clamped();
    let count = forest.resolved_count();
    let aspect = forest.width / forest.depth.max(0.001);
    let columns = ((count as f32 * aspect).sqrt().round() as u32).clamp(1, count.max(1));
    let rows = count.div_ceil(columns);
    let cell_width = forest.width / columns as f32;
    let cell_depth = forest.depth / rows as f32;
    let step = forest.seed_offset as u64;
    let field = forest.heightfield();
    let spacing = forest.spacing.max(0.0);
    let spacing_sq = spacing * spacing;
    let grid_size = spacing.max(0.001);
    let mut occupied: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    let mut placed: Vec<TreeInstance> = Vec::with_capacity(count as usize);
    let assignment = species_assignment(&forest, count);
    let cluster = ClusterField::new(&forest);
    // Ecosystems: when the ecosystem or any species preference is active, a
    // candidate place must pass the elevation band, the slope limit, the
    // exclusions, the general moisture band and the distribution mask, and a
    // mixed forest sorts species onto the ground by their own preferences.
    let eco = crate::tree::ecosystem::EcosystemField::from_forest(&forest);
    let eco_active = eco.is_active();
    let eco_settings = eco.settings.clone();

    for index in 0..count {
        let species = assignment.get(index as usize).copied().unwrap_or(0);
        let mut base = Rng::new(forest.seed ^ mix64(index as u64 + 1));
        let offset_x = base.signed();
        let offset_z = base.signed();
        let scale_t = base.unit();
        let turn = base.unit();
        let (min_scale, max_scale) = species_scale_range(&forest, species);
        let scale = min_scale + (max_scale - min_scale) * scale_t;
        let rotation_degrees = turn * forest.rotation_degrees;
        let tilt_degrees = if forest.tilt_degrees > 0.0 {
            [
                base.signed() * forest.tilt_degrees,
                base.signed() * forest.tilt_degrees,
            ]
        } else {
            [0.0, 0.0]
        };
        let seed_offset = index as u64 * step;
        let column = index % columns;
        let row = index / columns;
        let grid_x = (-forest.width * 0.5
            + (column as f32 + 0.5) * cell_width
            + offset_x * cell_width * 0.5 * forest.jitter)
            .clamp(-forest.width * 0.5, forest.width * 0.5);
        let grid_z = (-forest.depth * 0.5
            + (row as f32 + 0.5) * cell_depth
            + offset_z * cell_depth * 0.5 * forest.jitter)
            .clamp(-forest.depth * 0.5, forest.depth * 0.5);
        let anchor = cluster.as_ref().map(|field| field.pull(grid_x, grid_z));

        let mut accepted = None;
        for attempt in 0..64u64 {
            let mut rng = Rng::new(
                forest.seed
                    ^ mix64(index as u64 + 1)
                    ^ mix64(attempt.wrapping_mul(0x9E37_79B9_7F4A_7C15) + 17),
            );
            let (mut x, mut z) = if let Some((ax, az)) = anchor {
                if attempt == 0 {
                    (ax, az)
                } else {
                    let reach = cluster
                        .as_ref()
                        .map(|field| field.size * 0.55)
                        .unwrap_or(1.0);
                    (ax + rng.signed() * reach, az + rng.signed() * reach)
                }
            } else if attempt == 0 {
                (grid_x, grid_z)
            } else {
                (
                    -forest.width * 0.5 + rng.unit() * forest.width,
                    -forest.depth * 0.5 + rng.unit() * forest.depth,
                )
            };
            x = x.clamp(-forest.width * 0.5, forest.width * 0.5);
            z = z.clamp(-forest.depth * 0.5, forest.depth * 0.5);
            let mut species = species;
            if eco_active {
                if !eco.ground_allows(x, z) {
                    continue;
                }
                if eco_settings.on {
                    let moisture = eco.moisture(x, z);
                    if moisture < eco_settings.moisture_min - 1e-3
                        || moisture > eco_settings.moisture_max + 1e-3
                    {
                        continue;
                    }
                    let mask = eco.mask_value(x, z);
                    if mask < 0.999 && rng.unit() >= mask {
                        continue;
                    }
                }
                if !forest.species.is_empty() {
                    // Pick by share among the species that fit at this place.
                    let mut total = 0.0f32;
                    let mut fits: Vec<(usize, f32)> = Vec::new();
                    for (entry_index, entry) in forest.species.iter().enumerate() {
                        if entry.share <= 0.0 {
                            continue;
                        }
                        if eco.fits_with_light(
                            entry.elevation_range,
                            entry.slope_range,
                            entry.moisture_range,
                            entry.light_range,
                            x,
                            z,
                        ) {
                            total += entry.share;
                            fits.push((entry_index, total));
                        }
                    }
                    if fits.is_empty() {
                        continue;
                    }
                    let roll = rng.unit() * total;
                    species = fits
                        .iter()
                        .find(|(_, upper)| roll <= *upper)
                        .map(|(entry_index, _)| *entry_index as u32)
                        .unwrap_or(fits[0].0 as u32);
                }
            }
            let slope = field.slope_degrees(x, z);
            if slope < forest.slope_min - 1e-3 || slope > forest.slope_max + 1e-3 {
                continue;
            }
            if spacing > 0.0 {
                let cx = (x / grid_size).floor() as i32;
                let cz = (z / grid_size).floor() as i32;
                let mut clear = true;
                'cells: for dx in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(bucket) = occupied.get(&(cx + dx, cz + dz)) {
                            for &other in bucket {
                                let point = placed[other].position;
                                let ddx = x - point[0];
                                let ddz = z - point[1];
                                if ddx * ddx + ddz * ddz < spacing_sq - 1e-6 {
                                    clear = false;
                                    break 'cells;
                                }
                            }
                        }
                    }
                }
                if !clear {
                    continue;
                }
            }
            accepted = Some(TreeInstance {
                index: placed.len() as u32,
                position: [x, z],
                ground_height: field.height(x, z),
                rotation_degrees,
                scale,
                seed_offset,
                species,
                tint: species_tint(&forest, species),
                tilt_degrees,
                shade: 0.0,
                survival: 1.0,
                competition_speed: 1.0,
                soil_height: 1.0,
                soil_leaf: 1.0,
                age: None,
            });
            break;
        }
        if let Some(tree) = accepted {
            if spacing > 0.0 {
                let cx = (tree.position[0] / grid_size).floor() as i32;
                let cz = (tree.position[1] / grid_size).floor() as i32;
                occupied.entry((cx, cz)).or_default().push(placed.len());
            }
            placed.push(tree);
        }
    }
    // Competition: trees closer than the spacing floor thin out. The earlier
    // tree in scatter order stays; the later one is removed.
    if eco_active && eco_settings.spacing > 0.0 {
        let (kept, _removed) = crate::tree::ecosystem::thin_competition(
            &placed,
            |tree| tree.position,
            eco_settings.spacing,
        );
        placed = kept;
        for (place, tree) in placed.iter_mut().enumerate() {
            tree.index = place as u32;
        }
    }
    placed
}

/// Every tree of the forest, with the saved paint strokes applied. A forest
/// without strokes returns the scatter unchanged, in its original order.
/// The stand from the scatter, the paint strokes and the selective edits,
/// before the ecosystem timeline, competition and soil fields. This is the
/// year-0 stand the ecosystem timeline starts from.
pub fn base_instances(forest: &ForestParams) -> Vec<TreeInstance> {
    let forest = forest.clamped();
    let base = scatter_instances(&forest);
    let mut out = if forest.paint_strokes.is_empty() {
        base
    } else {
        crate::tree::paint::apply_strokes(&forest, base)
    };
    // Selective edits replay after the scatter and paint strokes. Tree keys
    // stay stable, so a delete does not renumber its neighbours.
    for action in &forest.tree_actions {
        match &action.kind {
            TreeActionKind::Delete => out.retain(|tree| tree.index != action.tree),
            TreeActionKind::Regrow { seed_offset } => {
                if let Some(tree) = out.iter_mut().find(|tree| tree.index == action.tree) {
                    tree.seed_offset = *seed_offset;
                }
            }
            TreeActionKind::Swap { species, .. } => {
                if let Some(tree) = out.iter_mut().find(|tree| tree.index == action.tree) {
                    tree.species = *species as u32;
                    tree.tint = species_tint(&forest, tree.species);
                }
            }
            TreeActionKind::Age { .. } => {}
        }
    }
    out
}

pub fn instances(forest: &ForestParams) -> Vec<TreeInstance> {
    let forest = forest.clamped();
    let mut out = base_instances(&forest);
    if forest.timeline.on {
        let year = forest.timeline.whole_year();
        out = crate::tree::timeline::at_year(&forest, &out, year).trees;
    }
    apply_competition(&forest, &mut out);
    // Soil and water shape every tree that still stands. Dead trees keep
    // neutral factors; the export skips them anyway.
    if forest.soil.on {
        let field = crate::tree::soil::SoilField::from_forest(&forest);
        for tree in &mut out {
            let response = field.response(tree.position[0], tree.position[1]);
            tree.soil_height = response.height;
            tree.soil_leaf = response.leaf;
        }
    }
    out
}

/// The stand as competition sees it: target age, lifespan, tolerance, layer
/// and potential height of every tree, derived from the forest settings and
/// species entries without building any geometry.
fn competition_stand(
    forest: &ForestParams,
    list: &[TreeInstance],
) -> Vec<crate::tree::competition::StandTree> {
    list.iter()
        .map(|tree| {
            let entry = forest.species.get(tree.species as usize);
            let lifespan = crate::tree::growth::clamp_lifespan(forest.lifespan);
            let growth_rate = crate::tree::growth::clamp_growth_rate(forest.growth_rate);
            let stage = entry.and_then(|entry| entry.stage).unwrap_or(forest.stage);
            let blend = entry
                .and_then(|entry| entry.stage_blend)
                .unwrap_or(forest.stage_blend)
                .clamp(0.0, 1.0);
            let age = if let Some(age) = tree_age_override(forest, tree.index).flatten() {
                crate::tree::growth::clamp_age(age, lifespan)
            } else if let Some(range) = forest.age_spread {
                crate::tree::growth::spread_age(range, lifespan, forest.seed, tree.index)
            } else if let Some(age) = forest.age {
                crate::tree::growth::clamp_age(age, lifespan)
            } else {
                crate::tree::growth::stage_to_age(stage, blend, lifespan, growth_rate)
            };
            let tolerance = entry
                .map(|entry| entry.competition_tolerance)
                .filter(|value| *value > 0.0)
                .unwrap_or(forest.competition.tolerance);
            let layer = entry
                .and_then(|entry| entry.layer)
                .map(|layer| match layer {
                    crate::tree::ecosystem_preset::EcosystemLayer::Canopy => {
                        crate::tree::ecosystem::CanopyLayer::Canopy
                    }
                    crate::tree::ecosystem_preset::EcosystemLayer::Understory
                    | crate::tree::ecosystem_preset::EcosystemLayer::Shrub => {
                        crate::tree::ecosystem::CanopyLayer::Understory
                    }
                    crate::tree::ecosystem_preset::EcosystemLayer::Ground => {
                        crate::tree::ecosystem::CanopyLayer::Ground
                    }
                });
            let max_height = entry
                .and_then(|entry| entry.definition.as_ref())
                .map(|file| {
                    let params = file.params();
                    params.trunk_height * (1.0 + params.spread.max(0.0))
                })
                .unwrap_or(16.0);
            crate::tree::competition::StandTree {
                index: tree.index,
                position: tree.position,
                age,
                lifespan,
                growth_rate,
                tolerance,
                max_height,
                scale: tree.scale,
                layer,
            }
        })
        .collect()
}

/// Run competition over time and write the result into every instance.
fn apply_competition(forest: &ForestParams, list: &mut [TreeInstance]) {
    if !forest.competition.on || list.len() < 2 {
        return;
    }
    let stand = competition_stand(forest, list);
    let records = crate::tree::competition::simulate(&forest.competition, forest.seed, &stand);
    for (tree, record) in list.iter_mut().zip(records) {
        tree.shade = record.shade;
        tree.survival = record.survival;
        tree.competition_speed = record.growth_speed;
    }
}

/// The age override of one tree from its last `Age` action: `Some(Some(age))`
/// when an age is set, `Some(None)` when a saved override was cleared, and
/// `None` when the tree has no age action.
pub fn tree_age_override(forest: &ForestParams, key: u32) -> Option<Option<f32>> {
    let mut found: Option<Option<f32>> = None;
    for action in &forest.tree_actions {
        if action.tree == key {
            if let TreeActionKind::Age { age } = &action.kind {
                found = Some(*age);
            }
        }
    }
    found
}

/// The timeline age of one tree, when the ecosystem timeline is on and the
/// simulated stand holds it. The stand at the scrub year is cached by its
/// inputs, so building every tree reads the same frame without running the
/// simulation again.
fn timeline_age(forest: &ForestParams, index: u32) -> Option<f32> {
    if !forest.timeline.on {
        return None;
    }
    crate::tree::timeline::age_at_year(forest, index)
}

/// A fresh seed step for regrowing `key`, different from every step the
/// forest already uses. Deterministic for the same action list so a redo
/// builds the same tree.
pub fn next_regrow_seed(forest: &ForestParams, key: u32) -> u64 {
    let used = |candidate: u64| {
        forest
            .tree_actions
            .iter()
            .any(|action| matches!(&action.kind, TreeActionKind::Regrow { seed_offset } if *seed_offset == candidate))
    };
    let mut round = 0u64;
    loop {
        let mixed = mix64(
            forest.seed
                ^ (key as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ round.wrapping_mul(0xD1B5_4A32_D192_ED03),
        );
        let candidate = 1 + mixed % 1_000_000_000;
        if !used(candidate) {
            return candidate;
        }
        round += 1;
    }
}

/// The camera a forest picks its levels from. The eye is in meters, the field
/// of view in degrees and the billboard size a screen height fraction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForestCamera {
    pub eye: Vec3,
    pub fov_degrees: f32,
    /// Screen height fraction where each LOD takes over.
    pub lod_switch: [f32; 3],
    /// Screen height fraction where the billboard takes over.
    pub billboard_size: f32,
}

impl ForestCamera {
    /// The camera of the app or a render, from the tree settings.
    pub fn new(eye: Vec3, fov_degrees: f32, params: &TreeParams, lod_count: u32) -> Self {
        Self {
            eye,
            fov_degrees,
            lod_switch: params.lod_switch,
            billboard_size: billboard_screen_size(lod_count),
        }
    }

    /// How much of the frame a tree of `height` fills at `distance`.
    pub fn screen_fraction(&self, distance: f32, height: f32) -> f32 {
        let half = (self.fov_degrees.clamp(10.0, 100.0) * 0.5).to_radians();
        let span = 2.0 * distance.max(0.05) * half.tan();
        (height / span.max(1e-4)).clamp(0.0, 1.0)
    }

    /// The level a tree at `distance` with `height` uses. `BILLBOARD_LEVEL` is
    /// the crossed-card billboard.
    pub fn level_for(&self, distance: f32, height: f32) -> usize {
        let fraction = self.screen_fraction(distance, height);
        if fraction < self.billboard_size {
            return BILLBOARD_LEVEL;
        }
        let mut level = 0;
        for (index, threshold) in self.lod_switch.iter().enumerate() {
            if fraction < *threshold {
                level = index + 1;
            }
        }
        level.min(LOD_COUNT as usize - 1)
    }

    /// The level a tree keeps when it is already at `current`, using
    /// [`LOD_HYSTERESIS`] on both sides of every switch threshold. A camera
    /// that wobbles across a threshold therefore does not flip the level, so
    /// the trees do not flicker at the switch distance.
    pub fn level_for_stable(&self, current: usize, distance: f32, height: f32) -> usize {
        let fraction = self.screen_fraction(distance, height);
        let margin = LOD_HYSTERESIS;
        let mut level = current.min(BILLBOARD_LEVEL);
        if level >= BILLBOARD_LEVEL {
            // Stay on the billboard until the tree is clearly larger.
            if fraction <= self.billboard_size * (1.0 + margin) {
                return BILLBOARD_LEVEL;
            }
            level = LOD_COUNT as usize - 1;
        } else if fraction < self.billboard_size * (1.0 - margin) {
            return BILLBOARD_LEVEL;
        }
        // Walk toward finer levels (nearer) while clearly above the upper side
        // of the switch threshold.
        while level > 0 && fraction > self.lod_switch[level - 1] * (1.0 + margin) {
            level -= 1;
        }
        // Walk toward coarser levels (farther) while clearly below the lower
        // side of the next threshold.
        while level < LOD_COUNT as usize - 1 && fraction < self.lod_switch[level] * (1.0 - margin) {
            level += 1;
        }
        level
    }

    /// The distance from the eye to the middle of one tree.
    pub fn distance_to(&self, instance: &TreeInstance, height: f32) -> f32 {
        let centre = instance.origin() + Vec3::new(0.0, height * instance.scale * 0.5, 0.0);
        (centre - self.eye).length()
    }
}

/// How many trees of each level a forest holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LodCounts {
    /// Trees at LOD0, LOD1, LOD2 and LOD3.
    pub levels: [usize; LOD_COUNT as usize],
    /// Trees that dropped to a billboard.
    pub billboards: usize,
}

impl LodCounts {
    pub fn level(&self, level: usize) -> usize {
        if level >= LOD_COUNT as usize {
            self.billboards
        } else {
            self.levels[level]
        }
    }

    pub fn total(&self) -> usize {
        self.levels.iter().sum::<usize>() + self.billboards
    }
}

/// One built tree of the forest, in its own local space.
#[derive(Clone, Debug, PartialEq)]
pub struct ForestTree {
    pub instance: TreeInstance,
    /// The level this tree is built at, `BILLBOARD_LEVEL` for a billboard.
    pub level: usize,
    /// The tree at its level, around the origin and with Y from the ground.
    pub mesh: TreeMesh,
    /// Species name for the export, empty for the single implicit species.
    pub species_name: String,
    /// Bark and leaf materials of this tree's species, with the season applied.
    pub materials: Materials,
    /// The season this tree was built in.
    pub season: crate::tree::season::Season,
    /// The blend amount of the tree's season.
    pub season_amount: f32,
    /// The growth stage this tree was built at, after stage spread.
    pub stage: crate::tree::growth::GrowthStage,
    /// The blend from `stage` to the next stage for this tree.
    pub stage_blend: f32,
    /// The forest stage spread this tree was built with, for forest.json.
    pub stage_spread: f32,
    /// The tree's age in years when the forest or species sets one.
    pub age: Option<f32>,
    /// Growth speed from the forest site (slope, sun, shade, moisture and
    /// crowding): 1 on a flat, open site with no environment on, down to about
    /// 0.1 on the poorest site. Scales the tree's age along the age curve.
    pub growth_speed: f32,
    /// Hand-placed branch and leaf-cluster overrides of this tree's species.
    /// Written to `forest.json` when not empty.
    pub overrides: crate::tree::overrides::BranchOverrides,
    /// Shade this tree got from competition over time, 0 (sun) to 1 (shade).
    pub shade: f32,
}

impl ForestTree {
    pub fn is_billboard(&self) -> bool {
        self.level >= BILLBOARD_LEVEL
    }
}

/// The generator settings and materials of one species in a built forest.
#[derive(Clone, PartialEq)]
struct SpeciesSetup {
    params: TreeParams,
    /// Variation ranges and seed mode, when variation is applied.
    variation: Option<(Variation, SeedMode)>,
    name: String,
    /// Highest LOD level this species may use.
    lod: u32,
    /// True lets far trees drop to the billboard.
    billboards: bool,
    /// Bark and leaf colours, textures and maps of this species, with the
    /// season applied.
    materials: Materials,
    /// The season this species was resolved in.
    season: crate::tree::season::Season,
    /// The blended amount of the season.
    season_amount: f32,
    /// The growth stage this species resolved to, before stage spread.
    stage: crate::tree::growth::GrowthStage,
    /// The blend amount of the species stage.
    stage_blend: f32,
    /// The base age in years for every tree of this species, when set.
    age: Option<f32>,
    /// The species lifespan in years.
    lifespan: f32,
    /// The species growth rate.
    growth_rate: f32,
}

impl SpeciesSetup {
    /// The stage and blend this species builds with before any spread: from
    /// its age when it has one, else its stage and blend.
    fn effective_stage(&self) -> (crate::tree::growth::GrowthStage, f32) {
        match self.age {
            Some(age) => crate::tree::growth::age_to_stage(age, self.lifespan, self.growth_rate),
            None => (self.stage, self.stage_blend),
        }
    }
}

impl SpeciesSetup {
    fn from_file(
        file: &crate::species::SpeciesFile,
        entry: &ForestSpecies,
        use_variation: bool,
    ) -> Self {
        let name = if entry.name.trim().is_empty() {
            file.name.clone()
        } else {
            entry.name.trim().to_owned()
        };
        Self {
            params: file.params(),
            variation: use_variation.then_some((file.variation, file.seed.mode)),
            name,
            lod: entry.lod,
            billboards: entry.billboards,
            materials: file.materials.clone(),
            season: crate::tree::season::Season::Summer,
            season_amount: crate::tree::season::default_amount(),
            stage: crate::tree::growth::GrowthStage::Mature,
            stage_blend: 0.0,
            age: file.age,
            lifespan: file.lifespan,
            growth_rate: file.growth_rate,
        }
    }
}

/// Resolve the species list of a forest. An empty list keeps the single
/// current tree and its old behaviour. An entry with an embedded definition
/// uses that copy first, so a preset needs no files. A file entry loads its
/// own generator, variation, seed mode, materials, LOD cap and billboard
/// switch.
fn resolve_species(
    base: &TreeParams,
    materials: &Materials,
    forest: &ForestParams,
    global: Option<&ForestVariation>,
    apply_global_to_base: bool,
) -> Vec<SpeciesSetup> {
    let fallback = SpeciesSetup {
        params: base.clone(),
        variation: global
            .filter(|_| apply_global_to_base)
            .map(|value| (value.variation, value.seed_mode)),
        name: String::new(),
        lod: LOD_COUNT - 1,
        billboards: true,
        materials: materials.clone(),
        season: crate::tree::season::Season::Summer,
        season_amount: crate::tree::season::default_amount(),
        stage: crate::tree::growth::GrowthStage::Mature,
        stage_blend: 0.0,
        age: forest.age,
        lifespan: forest.lifespan,
        growth_rate: forest.growth_rate,
    };
    let apply_stage = |setup: &mut SpeciesSetup, entry: Option<&ForestSpecies>| {
        setup.stage = entry.and_then(|entry| entry.stage).unwrap_or(forest.stage);
        setup.stage_blend = entry
            .and_then(|entry| entry.stage_blend)
            .unwrap_or(forest.stage_blend)
            .clamp(0.0, 1.0);
        // The forest age applies to every tree; an explicit per-species stage
        // override takes its place for that species. A fallback entry that
        // is not a species file takes the forest lifespan and growth rate.
        if entry.is_some_and(|entry| entry.stage.is_some() || entry.stage_blend.is_some()) {
            setup.age = None;
        } else if forest.age.is_some() {
            setup.age = forest.age;
        }
        if entry.is_some_and(|entry| entry.definition.is_none() && entry.species.trim().is_empty())
        {
            setup.lifespan = forest.lifespan;
            setup.growth_rate = forest.growth_rate;
        }
    };
    // The forest environment is the terrain every tree reacts to when it is
    // on; a species keeps its own environment when the forest one is off.
    let apply_environment = |setup: &mut SpeciesSetup| {
        if forest.environment.on {
            setup.params.environment = forest.environment.clone();
        }
    };
    let apply_season = |setup: &mut SpeciesSetup, entry: Option<&ForestSpecies>| {
        let season = entry
            .and_then(|entry| entry.season)
            .unwrap_or(forest.season);
        let amount = entry
            .and_then(|entry| entry.season_amount)
            .unwrap_or(forest.season_amount);
        setup.season = season;
        setup.season_amount = amount;
        setup.params.leaf_density =
            crate::tree::season::seasonal_leaf_density(setup.params.leaf_density, season, amount);
        setup.params.snow_weight = setup.params.snow.weight(season, amount);
        setup.materials = crate::tree::season::seasonal_materials(&setup.materials, season, amount);
        setup.materials.snow_weight = setup.params.snow_weight;
    };
    let mut setups: Vec<SpeciesSetup> = if forest.species.is_empty() {
        let mut fallback = fallback.clone();
        apply_season(&mut fallback, None);
        apply_stage(&mut fallback, None);
        apply_environment(&mut fallback);
        vec![fallback]
    } else {
        forest
            .species
            .iter()
            .map(|entry| {
                let mut setup = if let Some(file) = &entry.definition {
                    SpeciesSetup::from_file(file, entry, true)
                } else {
                    let path = entry.species.trim();
                    if path.is_empty() {
                        SpeciesSetup {
                            name: entry.name.trim().to_owned(),
                            lod: entry.lod,
                            billboards: entry.billboards,
                            ..fallback.clone()
                        }
                    } else {
                        match crate::species::load_any_species_file(std::path::Path::new(path)) {
                            Ok(file) => SpeciesSetup::from_file(&file, entry, true),
                            Err(_) => SpeciesSetup {
                                name: entry.label("Current tree"),
                                lod: entry.lod,
                                billboards: entry.billboards,
                                ..fallback.clone()
                            },
                        }
                    }
                };
                apply_season(&mut setup, Some(entry));
                apply_stage(&mut setup, Some(entry));
                apply_environment(&mut setup);
                setup
            })
            .collect()
    };
    // A swap action can carry its own embedded species definition (for
    // example swapping one tree of a single-species forest to another library
    // species without touching the scatter). Each such action in order gets
    // the setup index `forest.species.len().max(1) + ordinal`: an empty
    // species list still has the fallback setup at index 0.
    for action in &forest.tree_actions {
        let TreeActionKind::Swap {
            name,
            definition: Some(file),
            ..
        } = &action.kind
        else {
            continue;
        };
        let entry = ForestSpecies {
            name: name.clone(),
            ..ForestSpecies::default()
        };
        let mut setup = SpeciesSetup::from_file(file, &entry, true);
        apply_season(&mut setup, None);
        apply_stage(&mut setup, None);
        apply_environment(&mut setup);
        setups.push(setup);
    }
    setups
}

/// One representative still tree and its materials for every species of a
/// forest. The app bakes one billboard image per species from these, so far
/// trees of different species do not share one atlas.
pub fn species_billboard_sources(
    params: &TreeParams,
    materials: &Materials,
    forest: &ForestParams,
    growth: f32,
) -> Vec<(String, TreeMesh, Materials)> {
    let forest = forest.clamped();
    let setups = resolve_species(params, materials, &forest, None, false);
    setups
        .iter()
        .map(|setup| {
            let (stage, blend) = setup.effective_stage();
            let staged = crate::tree::growth::stage_params(&setup.params, stage, blend);
            let mut mesh =
                generator::generate_level_with_materials(&staged, 0, growth, &setup.materials);
            crate::tree::bake::apply_to_tree(&mut mesh, &setup.materials.bakes);
            (setup.name.clone(), mesh, setup.materials.clone())
        })
        .collect()
}

/// The species name and materials of every entry of a forest, without
/// building a tree. The atlas baker uses it to check for textures.
pub fn species_materials(
    params: &TreeParams,
    materials: &Materials,
    forest: &ForestParams,
) -> Vec<(String, Materials)> {
    let forest = forest.clamped();
    resolve_species(params, materials, &forest, None, false)
        .into_iter()
        .map(|setup| (setup.name, setup.materials))
        .collect()
}

/// The growth speed of every forest tree from its site. The terrain slope and
/// the sun exposure of its place come from the environment (the forest's, or
/// a species' own); larger nearby trees shade it, neighbours within reach
/// crowd it, and the ecosystem ground moisture feeds it. Every speed is 1
/// when no environment and no ecosystem is on, so old forests stay the same.
fn forest_site_speeds(
    forest: &ForestParams,
    species: &[SpeciesSetup],
    instances: &[TreeInstance],
) -> HashMap<u32, f32> {
    let neutral: HashMap<u32, f32> = instances
        .iter()
        .map(|instance| (instance.index, 1.0))
        .collect();
    let fields: Vec<
        Option<(
            crate::tree::environment::TerrainField,
            crate::tree::environment::Environment,
        )>,
    > = species
        .iter()
        .map(|setup| {
            let env = setup.params.environment.clamped();
            env.on.then(|| {
                (
                    crate::tree::environment::TerrainField::from_environment(
                        &env,
                        setup.params.seed,
                    ),
                    env,
                )
            })
        })
        .collect();
    let any_site = fields.iter().any(Option::is_some);
    let env_on = forest.environment.on;
    let eco_on = forest.ecosystem.on;
    let comp_on = forest.competition.on;
    let soil_on = forest.soil.on;
    if !env_on && !eco_on && !any_site {
        if !comp_on && !soil_on {
            return neutral;
        }
        let field = crate::tree::soil::SoilField::from_forest(forest);
        let soil_speed = |instance: &TreeInstance| {
            if soil_on {
                field
                    .response(instance.position[0], instance.position[1])
                    .speed
            } else {
                1.0
            }
        };
        return instances
            .iter()
            .map(|instance| {
                let comp = if comp_on && instance.competition_speed.is_finite() {
                    instance.competition_speed.clamp(0.05, 1.5)
                } else {
                    1.0
                };
                (
                    instance.index,
                    (comp * soil_speed(instance)).clamp(0.04, 1.5),
                )
            })
            .collect();
    }
    let eco = crate::tree::ecosystem::EcosystemField::from_forest(forest);
    let soil_field = crate::tree::soil::SoilField::from_forest(forest);
    let site_env = forest.environment.clamped();
    // Neighbours within this radius shade and crowd the tree.
    let radius = (forest.spacing * 3.0).clamp(5.0, 12.0);
    let radius_sq = radius * radius;
    let mut speeds = HashMap::with_capacity(instances.len());
    for instance in instances {
        let [x, z] = instance.position;
        let setup_index = (instance.species as usize).min(fields.len().saturating_sub(1));
        let (slope, slope_limit, sun, soil, temperature) =
            match fields.get(setup_index).and_then(Option::as_ref) {
                Some((terrain, env)) => {
                    let slope = terrain.slope_degrees(x, z);
                    let sun = if env.light_on && env.light_strength > 0.0 {
                        let exposure = terrain.sun_exposure(x, z, env.sun_direction());
                        1.0 - env.light_strength * (1.0 - exposure)
                    } else {
                        1.0
                    };
                    (
                        slope,
                        env.slope_limit,
                        sun,
                        terrain.surface(x, z),
                        env.temperature,
                    )
                }
                None => (
                    0.0,
                    38.0,
                    1.0,
                    crate::tree::environment::SurfaceKind::Soil,
                    15.0,
                ),
            };
        let mut shade = 0.0f32;
        let mut crowding = 0.0f32;
        for other in instances {
            if other.index == instance.index {
                continue;
            }
            let dx = other.position[0] - x;
            let dz = other.position[1] - z;
            let d2 = dx * dx + dz * dz;
            if d2 >= radius_sq || d2 < 1e-6 {
                continue;
            }
            let falloff = 1.0 - d2.sqrt() / radius;
            crowding += falloff;
            if other.scale > instance.scale * 1.02 {
                let ratio = (other.scale / instance.scale.max(0.01) - 1.0).clamp(0.0, 1.0);
                shade += falloff * ratio.max(0.25);
            }
        }
        let site = crate::tree::growth::SiteClimate {
            slope_degrees: slope,
            slope_limit,
            sun,
            shade: shade.clamp(0.0, 1.0),
            moisture: if eco_on { eco.moisture(x, z) } else { 0.6 },
            crowding: (crowding / 5.0).clamp(0.0, 1.0),
            temperature,
            soil,
            light: site_env.light,
            site_moisture: site_env.moisture,
            nutrients: site_env.nutrients,
        };
        let site_speed = crate::tree::growth::site_growth_speed(&site);
        let comp_speed = if comp_on && instance.competition_speed.is_finite() {
            instance.competition_speed.clamp(0.05, 1.5)
        } else {
            1.0
        };
        let soil_speed = if soil_on {
            soil_field.response(x, z).speed
        } else {
            1.0
        };
        speeds.insert(
            instance.index,
            (site_speed * comp_speed * soil_speed).clamp(0.04, 1.5),
        );
    }
    speeds
}

/// The site speed of one tree, or 1 when it has none.
fn site_speed(speeds: &HashMap<u32, f32>, index: u32) -> f32 {
    speeds.get(&index).copied().unwrap_or(1.0)
}

/// The stage, blend and optional age for one forest tree: its age along the
/// age curve (scaled by the site growth speed) when the forest or species
/// sets one, else the old stage spread from the forest seed.
fn resolved_stage(
    setup: &SpeciesSetup,
    forest: &ForestParams,
    index: u32,
    speed: f32,
) -> ((crate::tree::growth::GrowthStage, f32), Option<f32>) {
    // An ecosystem timeline age overrides every other age rule.
    if let Some(age) = timeline_age(forest, index) {
        let age = crate::tree::growth::clamp_age(age, setup.lifespan);
        let (stage, blend) = crate::tree::growth::adaptive_age_to_stage(
            age,
            setup.lifespan,
            setup.growth_rate,
            speed,
        );
        return ((stage, blend), Some(age));
    }
    // A per-tree age action overrides the forest age and spread.
    if let Some(age) = tree_age_override(forest, index).flatten() {
        let age = crate::tree::growth::clamp_age(age, setup.lifespan);
        let (stage, blend) = crate::tree::growth::adaptive_age_to_stage(
            age,
            setup.lifespan,
            setup.growth_rate,
            speed,
        );
        return ((stage, blend), Some(age));
    }
    if let Some(range) = forest.age_spread {
        let age = crate::tree::growth::spread_age(range, setup.lifespan, forest.seed, index);
        let (stage, blend) = crate::tree::growth::adaptive_age_to_stage(
            age,
            setup.lifespan,
            setup.growth_rate,
            speed,
        );
        return ((stage, blend), Some(age));
    }
    if let Some(age) = setup.age {
        let age = crate::tree::growth::clamp_age(age, setup.lifespan);
        let (stage, blend) = crate::tree::growth::adaptive_age_to_stage(
            age,
            setup.lifespan,
            setup.growth_rate,
            speed,
        );
        return ((stage, blend), Some(age));
    }
    let (stage, blend) = crate::tree::growth::spread_stage(
        setup.stage,
        setup.stage_blend,
        forest.stage_spread,
        forest.seed,
        index,
    );
    ((stage, blend), None)
}

/// The bark and leaf materials of one tree, with the per-plant leaf colour
/// shift from its variation applied. The shift uses the same tree key as the
/// geometry, so a seed and an individual offset reproduce the same colours.
fn tree_materials(
    setup: &SpeciesSetup,
    forest_seed: u64,
    instance: &TreeInstance,
    global: Option<&ForestVariation>,
) -> Materials {
    let mut materials = setup.materials.clone();
    let colour_on = global.is_some_and(|value| !value.variation.is_zero());
    if let Some((variation, _)) = setup.variation
        && colour_on
        && !variation.is_zero()
    {
        let offset = global.map(|value| value.individual_offset).unwrap_or(0);
        let key = instance.tree_seed(offset, forest_seed);
        materials.leaf_color = variation.apply_leaf_colour(materials.leaf_color, key);
    }
    materials
}

/// Build one tree of one species from its species setup at one growth stage.
#[allow(clippy::too_many_arguments)]
fn build_species_tree(
    setup: &SpeciesSetup,
    forest_seed: u64,
    instance: &TreeInstance,
    level: usize,
    growth: f32,
    global: Option<&ForestVariation>,
    stage: crate::tree::growth::GrowthStage,
    stage_blend: f32,
) -> TreeMesh {
    let base = if let Some((variation, seed_mode)) = setup.variation {
        let settings = ForestVariation {
            variation,
            seed_mode,
            individual_offset: global.map(|value| value.individual_offset).unwrap_or(0),
        };
        settings.params_for(&setup.params, forest_seed, instance)
    } else {
        let mut seed_params = setup.params.clone();
        seed_params.seed = instance.tree_seed(setup.params.seed, forest_seed);
        seed_params
    };
    let mut staged = crate::tree::growth::stage_params(&base, stage, stage_blend);
    // The tree grows at its own place on the ground, for terrain-following
    // roots, slope slowdown and the light test. Obstacles are stored in world
    // space so a moved obstacle only touches the trees around it; the mesh is
    // built around the tree origin, so shift the obstacles into local space.
    staged.place = instance.position;
    for obstacle in &mut staged.roots.obstacles {
        obstacle.center[0] -= instance.position[0];
        obstacle.center[1] -= instance.position[1];
    }
    let resolved = setup.materials.material_for_lod(level);
    if let Some(cards) = resolved.leaf_cards {
        staged.leaf_cards = cards.clamp(1, 4);
    }
    // Forest stands instantiate many trees at every LOD; the extra vein strips
    // are kept for the single tree, exports and billboards, where one plant is
    // in focus, so a 50-tree stand stays inside the wasm and test memory budget.
    staged.leaf_vein_relief = 0.0;
    let mut mesh =
        generator::generate_level_with_materials(&staged, level, growth, &setup.materials);
    apply_soil_shape(
        &mut mesh,
        instance.soil_height,
        instance.soil_leaf,
        instance.tree_seed(setup.params.seed, forest_seed),
    );
    // Carry per-LOD colour overrides in the vertex tint: shared forest
    // exports merge all trees into one material, so the ratio between the
    // level colour and the base colour lives in COLOR_0.
    let (bark_ratio, leaf_ratio) = setup.materials.lod_colour_ratio(level);
    if bark_ratio != [1.0; 3] {
        for index in 0..mesh.bark.positions.len() {
            let base = mesh.bark.colors.get(index).copied().unwrap_or([1.0; 3]);
            let colour = [
                (base[0] * bark_ratio[0]).min(1.0),
                (base[1] * bark_ratio[1]).min(1.0),
                (base[2] * bark_ratio[2]).min(1.0),
            ];
            set_colour(&mut mesh.bark.colors, index, colour);
        }
        let bark_count = mesh.bark.positions.len();
        for index in 0..mesh.roots.positions.len() {
            let base = mesh.roots.colors.get(index).copied().unwrap_or([1.0; 3]);
            let colour = [
                (base[0] * bark_ratio[0]).min(1.0),
                (base[1] * bark_ratio[1]).min(1.0),
                (base[2] * bark_ratio[2]).min(1.0),
            ];
            set_colour(&mut mesh.roots.colors, bark_count + index, colour);
        }
    }
    if leaf_ratio != [1.0; 3] {
        for index in 0..mesh.leaves.positions.len() {
            let base = mesh.leaves.colors.get(index).copied().unwrap_or([1.0; 3]);
            let colour = [
                (base[0] * leaf_ratio[0]).min(1.0),
                (base[1] * leaf_ratio[1]).min(1.0),
                (base[2] * leaf_ratio[2]).min(1.0),
            ];
            set_colour(&mut mesh.leaves.colors, index, colour);
        }
    }
    let settings = crate::tree::bake::BakeSettings {
        ao: setup.materials.bakes.ao,
        normal_map: setup.materials.bakes.normal_map,
        resolution: setup.materials.bakes.resolution,
        strength: setup.materials.bakes.strength,
    };
    if settings.ao {
        crate::tree::bake::apply_to_tree(&mut mesh, &settings);
    }
    mesh
}

/// Write one vertex colour, growing the colour list with white entries when
/// the generator left it short.
fn set_colour(colours: &mut Vec<[f32; 3]>, index: usize, colour: [f32; 3]) {
    if colours.len() <= index {
        colours.resize(index + 1, [1.0; 3]);
    }
    colours[index] = colour;
}

/// Shape one built tree from its soil factors: scale the above-ground height
/// (and a little of the spread) and thin whole leaf clusters below the leaf
/// density factor. Roots stay on the ground. A tree with neutral factors is
/// left untouched.
fn apply_soil_shape(mesh: &mut TreeMesh, height: f32, leaf: f32, seed: u64) {
    let height = if height.is_finite() {
        height.clamp(0.2, 1.2)
    } else {
        1.0
    };
    let leaf = if leaf.is_finite() {
        leaf.clamp(0.05, 1.0)
    } else {
        1.0
    };
    if (height - 1.0).abs() < 1e-4 && (leaf - 1.0).abs() < 1e-4 {
        return;
    }
    if (height - 1.0).abs() >= 1e-4 {
        let width = 0.65 + 0.35 * height;
        for part in [&mut mesh.bark, &mut mesh.leaves] {
            for point in &mut part.positions {
                point[0] *= width;
                point[1] *= height;
                point[2] *= width;
            }
            for normal in &mut part.normals {
                normal[0] /= width;
                normal[1] /= height;
                normal[2] /= width;
                let length =
                    (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
                if length > 1e-6 {
                    normal[0] /= length;
                    normal[1] /= length;
                    normal[2] /= length;
                }
            }
            for pivot in &mut part.pivots {
                pivot[0] *= width;
                pivot[1] *= height;
                pivot[2] *= width;
            }
        }
        mesh.bounds =
            crate::tree::mesh::Bounds::from_meshes(&[&mesh.bark, &mesh.roots, &mesh.leaves]);
    }
    if leaf < 0.999 && mesh.leaves.indices.len() >= 3 {
        let tubes_empty = mesh.leaf_tube.is_empty();
        let mut kept = Vec::with_capacity(mesh.leaves.indices.len());
        for (triangle, tri) in mesh.leaves.indices.chunks_exact(3).enumerate() {
            let key = if tubes_empty {
                triangle as u64
            } else {
                mesh.leaf_tube
                    .get(tri[0] as usize)
                    .copied()
                    .unwrap_or(triangle as u32) as u64
            };
            let mut hash = key
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add(seed.wrapping_mul(0xBF58_476D_1CE4_E5B9));
            hash ^= hash >> 30;
            hash = hash.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            hash ^= hash >> 27;
            let roll = (hash >> 40) as f32 / 16_777_216.0;
            if roll <= leaf {
                kept.extend_from_slice(tri);
            }
        }
        // Never thin a tree out of all its leaves.
        if kept.len() >= 3 {
            mesh.leaves.indices = kept;
        }
    }
}

/// Choose the level and mesh of one tree from the camera and its species
/// LOD and billboard settings. A species with billboards off keeps its
/// coarsest allowed mesh when a billboard would otherwise take over.
#[allow(clippy::too_many_arguments)]
fn choose_tree(
    setup: &SpeciesSetup,
    forest_seed: u64,
    instance: &TreeInstance,
    raw_level: usize,
    growth: f32,
    billboard: Option<&Billboard>,
    eye: Vec3,
    global: Option<&ForestVariation>,
    stage: crate::tree::growth::GrowthStage,
    stage_blend: f32,
) -> (usize, TreeMesh) {
    if raw_level >= BILLBOARD_LEVEL && setup.billboards {
        if let Some(billboard) = billboard {
            let view = billboard.view_index_for_azimuth(camera_local_azimuth(instance, eye));
            return (BILLBOARD_LEVEL, billboard.view_mesh(view));
        }
        let mesh_level = (setup.lod as usize).min(LOD_COUNT as usize - 1);
        return (
            BILLBOARD_LEVEL,
            build_species_tree(
                setup,
                forest_seed,
                instance,
                mesh_level,
                growth,
                global,
                stage,
                stage_blend,
            ),
        );
    }
    let level = raw_level
        .min(setup.lod as usize)
        .min(LOD_COUNT as usize - 1);
    (
        level,
        build_species_tree(
            setup,
            forest_seed,
            instance,
            level,
            growth,
            global,
            stage,
            stage_blend,
        ),
    )
}

/// One old tree slot while `refresh` decides whether it can be kept.
struct OldTreeSlot {
    tree: ForestTree,
    cache: [Option<TreeMesh>; LOD_COUNT as usize],
}

/// The part of a species setup that changes the shape of every tree it
/// builds. The environment and the root obstacles are compared per tree, so
/// moving one obstacle or editing one site value does not mark every tree
/// as changed.
/// Shape only: the generated mesh inputs of a species, ignoring the render
/// settings (materials, season, LOD cap, billboard switch).
fn species_mesh_shape_eq(a: &SpeciesSetup, b: &SpeciesSetup) -> bool {
    a.name == b.name
        && a.variation.map(|(value, _)| value) == b.variation.map(|(value, _)| value)
        && params_shape_eq(&a.params, &b.params)
}

fn setup_shape_eq(a: &SpeciesSetup, b: &SpeciesSetup) -> bool {
    // Materials and season only change the stored look of a tree, never its
    // generated mesh, so a material or season edit reuses every built mesh.
    // Stage, blend, age, lifespan and growth rate are compared through the
    // resolved stage and blend of each tree, so a value that does not change
    // the resolved result never forces a rebuild.
    // LOD cap and billboard switch are handled per tree by the level check,
    // so trees that keep their level reuse their stored mesh.
    a.name == b.name
        && a.variation.map(|(value, _)| value) == b.variation.map(|(value, _)| value)
        && params_shape_eq(&a.params, &b.params)
}

fn params_shape_eq(a: &TreeParams, b: &TreeParams) -> bool {
    let mut left = a.clone();
    let mut right = b.clone();
    let neutral = crate::tree::environment::Environment::default();
    left.environment = neutral.clone();
    right.environment = neutral;
    left.roots.obstacles.clear();
    right.roots.obstacles.clear();
    left.place = [0.0, 0.0];
    right.place = [0.0, 0.0];
    left == right
}

/// The environment values one tree actually reacts to at its place: ground
/// height, slope, surface, sun, the slope limit, snow shortening and the
/// nearby root obstacles when bending is on. Two trees with the same effect
/// build the same mesh, so a far-away change never rebuilds them.
#[derive(Debug, PartialEq)]
struct EnvEffect {
    active: bool,
    height_mm: i64,
    slope_centi_deg: i64,
    surface: crate::tree::environment::SurfaceKind,
    light_milli: i64,
    /// The growth multiplier the tree feels at its place: slope, slope limit,
    /// surface and snow shortening folded into one value.
    scale_milli: i64,
    obstacles: Vec<[u64; 4]>,
}

fn env_effect(params: &TreeParams, place: [f32; 2], reach: f32) -> EnvEffect {
    let env = params.environment.clamped();
    // Root obstacles bend the roots even when the environment switch is off,
    // so nearby obstacles always take part in the signature.
    let mut obstacles: Vec<[u64; 4]> = Vec::new();
    for obstacle in &params.roots.clamped().obstacles {
        let dx = place[0] - obstacle.center[0];
        let dz = place[1] - obstacle.center[1];
        let limit = obstacle.radius + reach + 0.5;
        if dx * dx + dz * dz <= limit * limit {
            obstacles.push([
                obstacle.center[0].to_bits() as u64 | ((obstacle.center[1].to_bits() as u64) << 32),
                obstacle.radius.to_bits() as u64,
                obstacle.height.to_bits() as u64,
                u64::from(obstacle.height >= -0.001),
            ]);
        }
    }
    obstacles.sort();
    if !env.on {
        return EnvEffect {
            active: false,
            height_mm: 0,
            slope_centi_deg: 0,
            surface: crate::tree::environment::SurfaceKind::Soil,
            light_milli: 0,
            scale_milli: 1000,
            obstacles,
        };
    }
    let field = crate::tree::environment::TerrainField::from_environment(&env, params.seed);
    let light = if env.light_on && env.light_strength > 0.0 {
        env.light_strength * field.sun_exposure(place[0], place[1], env.sun_direction())
    } else {
        0.0
    };
    let slope = field.slope_degrees(place[0], place[1]);
    let limit = env.slope_limit.max(1.0);
    let slope_factor = if slope <= 0.0 {
        1.0
    } else if slope > limit {
        0.05
    } else {
        1.0 - 0.8 * (slope / limit)
    };
    let surface = field.surface(place[0], place[1]);
    let snow_factor = if surface == crate::tree::environment::SurfaceKind::Snow {
        1.0 - 0.45 * env.snow_shorten
    } else {
        1.0
    };
    let growth_scale = (slope_factor * snow_factor).clamp(0.05, 1.0);
    EnvEffect {
        active: true,
        height_mm: (field.height(place[0], place[1]) * 1000.0).round() as i64,
        slope_centi_deg: (slope * 100.0).round() as i64,
        surface,
        light_milli: (light * 1000.0).round() as i64,
        scale_milli: (growth_scale * 1000.0).round() as i64,
        obstacles,
    }
}

/// A whole forest: the instances, their meshes and their level counts.
pub struct ForestScene {
    pub forest: ForestParams,
    pub trees: Vec<ForestTree>,
    pub counts: LodCounts,
    /// Triangles of every tree at the level it is built at.
    pub triangles: usize,
    /// Milliseconds the build took.
    pub build_ms: f64,
    growth: f32,
    /// The meshes already built for a tree, by level. A camera move builds
    /// only the levels that tree now needs, so a zoom is cheap.
    cache: Vec<[Option<TreeMesh>; LOD_COUNT as usize]>,
    /// One baked billboard per species, when one was baked for it.
    billboards: Vec<Option<Billboard>>,
    /// The posed copy of each tree. Wind writes these; the meshes stay still.
    posed: Vec<TreeMesh>,
    caches: Vec<PoseCache>,
    /// The species variation used to build the trees, when one was given.
    variation: Option<ForestVariation>,
    /// The resolved species of the forest, in the same order as the entries.
    species: Vec<SpeciesSetup>,
    /// The camera of the last build or relevel: its field of view, switch
    /// sizes and billboard size pick the LOD crossfade bands.
    camera: ForestCamera,
}

/// The billboard for one species index, when one was baked.
fn billboard_for(billboards: &[Option<Billboard>], index: usize) -> Option<&Billboard> {
    billboards.get(index).and_then(Option::as_ref).or_else(|| {
        if billboards.len() == 1 {
            billboards.first().and_then(Option::as_ref)
        } else {
            None
        }
    })
}

impl ForestScene {
    /// Build every tree at the level its distance asks for.
    ///
    /// `billboard` is the baked billboard of the single tree. It is used by
    /// every tree that dropped to a billboard when the forest has one species.
    pub fn build(
        params: &TreeParams,
        forest: &ForestParams,
        growth: f32,
        camera: &ForestCamera,
        billboard: Option<&Billboard>,
    ) -> Self {
        Self::build_full(
            params,
            &Materials::default(),
            forest,
            None,
            false,
            growth,
            camera,
            &[billboard.cloned()],
        )
    }

    /// Build every tree from the species variation ranges and seed mode.
    /// The old per-tree seed jitter is replaced by the variation draw, so a
    /// forest from one species looks natural and stays reproducible from the
    /// forest seed.
    pub fn build_with_variation(
        params: &TreeParams,
        forest: &ForestParams,
        variation: &ForestVariation,
        growth: f32,
        camera: &ForestCamera,
        billboard: Option<&Billboard>,
    ) -> Self {
        Self::build_full(
            params,
            &Materials::default(),
            forest,
            Some(variation),
            true,
            growth,
            camera,
            &[billboard.cloned()],
        )
    }

    /// Build every tree from variation, with the base materials and one
    /// billboard per species. The app uses this so each species draws with its
    /// own bark, leaves and billboard image.
    #[allow(clippy::too_many_arguments)]
    pub fn build_with_variation_and_materials(
        params: &TreeParams,
        materials: &Materials,
        forest: &ForestParams,
        variation: &ForestVariation,
        growth: f32,
        camera: &ForestCamera,
        billboards: &[Option<Billboard>],
    ) -> Self {
        Self::build_full(
            params,
            materials,
            forest,
            Some(variation),
            true,
            growth,
            camera,
            billboards,
        )
    }

    /// Build only the trees of the visible stream tiles. Every other tile
    /// holds no mesh.
    #[allow(clippy::too_many_arguments)]
    pub fn build_streaming_with_variation_and_materials(
        params: &TreeParams,
        materials: &Materials,
        forest: &ForestParams,
        variation: &ForestVariation,
        growth: f32,
        camera: &ForestCamera,
        billboards: &[Option<Billboard>],
        visible: &BTreeSet<(i32, i32)>,
    ) -> Self {
        let started = Instant::now();
        let forest = forest.clamped();
        let mut instances = instances(&forest);
        let size = forest.streaming.tile_size;
        instances.retain(|tree| {
            tree.survival > 0.5
                && visible.contains(&crate::tree::streaming::tile_key(tree.position, size))
        });
        let species = resolve_species(params, materials, &forest, Some(variation), true);
        Self::build_full_resolved(
            params,
            &forest,
            instances,
            species,
            Some(variation),
            growth,
            camera,
            billboards,
            started,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build_full(
        params: &TreeParams,
        materials: &Materials,
        forest: &ForestParams,
        variation: Option<&ForestVariation>,
        apply_global_to_base: bool,
        growth: f32,
        camera: &ForestCamera,
        billboards: &[Option<Billboard>],
    ) -> Self {
        let started = Instant::now();
        let forest = forest.clamped();
        let mut instances = instances(&forest);
        instances.retain(|tree| tree.survival > 0.5);
        let species = resolve_species(params, materials, &forest, variation, apply_global_to_base);
        Self::build_full_resolved(
            params, &forest, instances, species, variation, growth, camera, billboards, started,
        )
    }

    /// The body of a full build, with the instance list and species setups
    /// already resolved. The refresh path reuses the ones it computed for its
    /// wholesale check, so a wholesale change costs no more than a full build.
    #[allow(clippy::too_many_arguments)]
    fn build_full_resolved(
        params: &TreeParams,
        forest: &ForestParams,
        instances: Vec<TreeInstance>,
        species: Vec<SpeciesSetup>,
        variation: Option<&ForestVariation>,
        growth: f32,
        camera: &ForestCamera,
        billboards: &[Option<Billboard>],
        started: Instant,
    ) -> Self {
        let height = lod_reference_height(params, growth);
        let speeds = forest_site_speeds(forest, &species, &instances);
        let mut trees = Vec::with_capacity(instances.len());
        for instance in instances {
            let raw_level = camera.level_for(
                camera.distance_to(&instance, height),
                height * instance.scale,
            );
            let index = (instance.species as usize).min(species.len() - 1);
            let setup = &species[index];
            let billboard = billboard_for(billboards, index);
            let speed = site_speed(&speeds, instance.index);
            let ((stage, stage_blend), age) = resolved_stage(setup, forest, instance.index, speed);
            let (level, mesh) = choose_tree(
                setup,
                forest.seed,
                &instance,
                raw_level,
                growth,
                billboard,
                camera.eye,
                variation,
                stage,
                stage_blend,
            );
            trees.push(ForestTree {
                instance,
                level,
                mesh,
                species_name: setup.name.clone(),
                materials: tree_materials(setup, forest.seed, &instance, variation),
                season: setup.season,
                season_amount: setup.season_amount,
                stage,
                stage_blend,
                stage_spread: forest.stage_spread,
                age,
                growth_speed: speed,
                overrides: setup.params.overrides.clone(),
                shade: instance.shade,
            });
        }
        let mut scene = Self::from_trees(
            forest.clone(),
            growth,
            trees,
            billboards.to_vec(),
            started.elapsed().as_secs_f64() * 1000.0,
            variation.copied(),
            species,
        );
        scene.camera = *camera;
        scene
    }

    /// Build every tree at LOD0 from species variation, with no billboard.
    pub fn build_export_with_variation(
        params: &TreeParams,
        forest: &ForestParams,
        variation: &ForestVariation,
        growth: f32,
        level: usize,
    ) -> Self {
        Self::build_export_at_with_variation(params, forest, variation, growth, level)
    }

    /// Build every tree at one LOD from species variation, with no billboard.
    pub fn build_export_at_with_variation(
        params: &TreeParams,
        forest: &ForestParams,
        variation: &ForestVariation,
        growth: f32,
        level: usize,
    ) -> Self {
        Self::build_export_full(
            params,
            &Materials::default(),
            forest,
            variation,
            growth,
            level,
        )
    }

    /// Build every tree at one LOD from variation, with the base materials
    /// used only by an entry that names no species.
    pub fn build_export_at_with_variation_and_materials(
        params: &TreeParams,
        materials: &Materials,
        forest: &ForestParams,
        variation: &ForestVariation,
        growth: f32,
        level: usize,
    ) -> Self {
        Self::build_export_full(params, materials, forest, variation, growth, level)
    }

    fn build_export_full(
        params: &TreeParams,
        materials: &Materials,
        forest: &ForestParams,
        variation: &ForestVariation,
        growth: f32,
        level: usize,
    ) -> Self {
        let started = Instant::now();
        let level = level.min(LOD_COUNT as usize - 1);
        let forest = forest.clamped();
        let species = resolve_species(params, materials, &forest, Some(variation), true);
        let mut instance_list = instances(&forest);
        instance_list.retain(|tree| tree.survival > 0.5);
        let speeds = forest_site_speeds(&forest, &species, &instance_list);
        let trees = instance_list
            .into_iter()
            .map(|instance| {
                let setup = species
                    .get(instance.species as usize)
                    .unwrap_or(&species[0]);
                let tree_level = level.min(setup.lod as usize);
                let speed = site_speed(&speeds, instance.index);
                let ((stage, stage_blend), age) =
                    resolved_stage(setup, &forest, instance.index, speed);
                ForestTree {
                    instance,
                    level: tree_level,
                    mesh: build_species_tree(
                        setup,
                        forest.seed,
                        &instance,
                        tree_level,
                        growth,
                        Some(variation),
                        stage,
                        stage_blend,
                    ),
                    species_name: setup.name.clone(),
                    materials: tree_materials(setup, forest.seed, &instance, Some(variation)),
                    season: setup.season,
                    season_amount: setup.season_amount,
                    stage,
                    stage_blend,
                    stage_spread: forest.stage_spread,
                    age,
                    growth_speed: speed,
                    overrides: setup.params.overrides.clone(),
                    shade: instance.shade,
                }
            })
            .collect();
        Self::from_trees(
            forest,
            growth,
            trees,
            Vec::new(),
            started.elapsed().as_secs_f64() * 1000.0,
            Some(*variation),
            species,
        )
    }

    /// Build one subset of trees (one stream tile) at one LOD for export.
    /// The caller keeps only this tile's trees alive, so a streaming export
    /// never holds the whole forest in memory.
    #[allow(clippy::too_many_arguments)]
    pub fn build_export_instances(
        params: &TreeParams,
        materials: &Materials,
        forest: &ForestParams,
        variation: &ForestVariation,
        growth: f32,
        level: usize,
        instance_list: Vec<TreeInstance>,
    ) -> Self {
        let started = Instant::now();
        let level = level.min(LOD_COUNT as usize - 1);
        let forest = forest.clamped();
        let species = resolve_species(params, materials, &forest, Some(variation), true);
        let speeds = forest_site_speeds(&forest, &species, &instance_list);
        let trees = instance_list
            .into_iter()
            .map(|instance| {
                let setup = species
                    .get(instance.species as usize)
                    .unwrap_or(&species[0]);
                let tree_level = level.min(setup.lod as usize);
                let speed = site_speed(&speeds, instance.index);
                let ((stage, stage_blend), age) =
                    resolved_stage(setup, &forest, instance.index, speed);
                ForestTree {
                    instance,
                    level: tree_level,
                    mesh: build_species_tree(
                        setup,
                        forest.seed,
                        &instance,
                        tree_level,
                        growth,
                        Some(variation),
                        stage,
                        stage_blend,
                    ),
                    species_name: setup.name.clone(),
                    materials: tree_materials(setup, forest.seed, &instance, Some(variation)),
                    season: setup.season,
                    season_amount: setup.season_amount,
                    stage,
                    stage_blend,
                    stage_spread: forest.stage_spread,
                    age,
                    growth_speed: speed,
                    overrides: setup.params.overrides.clone(),
                    shade: instance.shade,
                }
            })
            .collect();
        Self::from_trees(
            forest,
            growth,
            trees,
            Vec::new(),
            started.elapsed().as_secs_f64() * 1000.0,
            Some(*variation),
            species,
        )
    }

    /// Build every tree at LOD0, with no billboard. This is what an export
    /// writes, so the file does not depend on the camera.
    pub fn build_export(params: &TreeParams, forest: &ForestParams, growth: f32) -> Self {
        Self::build_export_at(params, forest, growth, 0)
    }

    /// Build every tree at the level an export asks for, with no billboard.
    /// Every tree carries the same level, so the file is one LOD set.
    pub fn build_export_at(
        params: &TreeParams,
        forest: &ForestParams,
        growth: f32,
        level: usize,
    ) -> Self {
        let started = Instant::now();
        let level = level.min(LOD_COUNT as usize - 1);
        let forest = forest.clamped();
        let species = resolve_species(params, &Materials::default(), &forest, None, false);
        let mut instance_list = instances(&forest);
        instance_list.retain(|tree| tree.survival > 0.5);
        let speeds = forest_site_speeds(&forest, &species, &instance_list);
        let trees = instance_list
            .into_iter()
            .map(|instance| {
                let setup = species
                    .get(instance.species as usize)
                    .unwrap_or(&species[0]);
                let tree_level = level.min(setup.lod as usize);
                let speed = site_speed(&speeds, instance.index);
                let ((stage, stage_blend), age) =
                    resolved_stage(setup, &forest, instance.index, speed);
                ForestTree {
                    instance,
                    level: tree_level,
                    mesh: build_species_tree(
                        setup,
                        forest.seed,
                        &instance,
                        tree_level,
                        growth,
                        None,
                        stage,
                        stage_blend,
                    ),
                    species_name: setup.name.clone(),
                    materials: setup.materials.clone(),
                    season: setup.season,
                    season_amount: setup.season_amount,
                    stage,
                    stage_blend,
                    stage_spread: forest.stage_spread,
                    age,
                    growth_speed: speed,
                    overrides: setup.params.overrides.clone(),
                    shade: instance.shade,
                }
            })
            .collect();
        Self::from_trees(
            forest,
            growth,
            trees,
            Vec::new(),
            started.elapsed().as_secs_f64() * 1000.0,
            None,
            species,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn from_trees(
        forest: ForestParams,
        growth: f32,
        trees: Vec<ForestTree>,
        billboards: Vec<Option<Billboard>>,
        build_ms: f64,
        variation: Option<ForestVariation>,
        species: Vec<SpeciesSetup>,
    ) -> Self {
        let mut cache: Vec<[Option<TreeMesh>; LOD_COUNT as usize]> = trees
            .iter()
            .map(|_| std::array::from_fn(|_| None))
            .collect();
        for (slot, tree) in cache.iter_mut().zip(&trees) {
            if !tree.is_billboard() {
                slot[tree.level.min(LOD_COUNT as usize - 1)] = Some(tree.mesh.clone());
            }
        }
        let posed = trees.iter().map(|tree| tree.mesh.clone()).collect();
        let caches = trees.iter().map(|_| PoseCache::default()).collect();
        let mut scene = Self {
            forest,
            trees,
            counts: LodCounts::default(),
            triangles: 0,
            build_ms,
            growth,
            cache,
            billboards,
            posed,
            caches,
            variation,
            species,
            camera: ForestCamera::new(
                Vec3::new(0.0, 5.0, 30.0),
                45.0,
                &TreeParams::default(),
                LOD_COUNT,
            ),
        };
        scene.count_levels();
        scene
    }

    /// Give every tree the level its distance asks for now. Only a tree whose
    /// level changed is built again, and a level it used before comes from the
    /// cache, so a camera move does not rebuild the forest.
    ///
    /// Returns true when any tree changed level.
    pub fn relevel(&mut self, camera: &ForestCamera) -> bool {
        self.camera = *camera;
        let height = self.tallest().max(0.5);
        let mut changed = false;
        for index in 0..self.trees.len() {
            let instance = self.trees[index].instance;
            let distance = camera.distance_to(&instance, height);
            let raw_level = camera.level_for_stable(self.trees[index].level, distance, height);
            let setup = self
                .species
                .get(instance.species as usize)
                .unwrap_or(&self.species[0])
                .clone();
            let uses_billboard = raw_level >= BILLBOARD_LEVEL && setup.billboards;
            let level = if uses_billboard {
                BILLBOARD_LEVEL
            } else {
                raw_level
                    .min(setup.lod as usize)
                    .min(LOD_COUNT as usize - 1)
            };
            let billboard = billboard_for(&self.billboards, instance.species as usize);
            let same_level = level == self.trees[index].level;
            if same_level && !uses_billboard {
                continue;
            }
            let mesh = if uses_billboard {
                if let Some(billboard) = billboard {
                    let view = billboard
                        .view_index_for_azimuth(camera_local_azimuth(&instance, camera.eye));
                    billboard.view_mesh(view)
                } else {
                    let mesh_level = (setup.lod as usize).min(LOD_COUNT as usize - 1);
                    build_species_tree(
                        &setup,
                        self.forest.seed,
                        &instance,
                        mesh_level,
                        self.growth,
                        self.variation.as_ref(),
                        self.trees[index].stage,
                        self.trees[index].stage_blend,
                    )
                }
            } else {
                let slot = &mut self.cache[index];
                match &slot[level] {
                    Some(mesh) => mesh.clone(),
                    None => {
                        let mesh = build_species_tree(
                            &setup,
                            self.forest.seed,
                            &instance,
                            level,
                            self.growth,
                            self.variation.as_ref(),
                            self.trees[index].stage,
                            self.trees[index].stage_blend,
                        );
                        slot[level] = Some(mesh.clone());
                        mesh
                    }
                }
            };
            if same_level && self.trees[index].mesh.leaves.uvs == mesh.leaves.uvs {
                self.trees[index].level = level;
                continue;
            }
            self.trees[index].level = level;
            self.trees[index].mesh = mesh;
            changed = true;
        }
        if changed {
            self.posed = self.trees.iter().map(|tree| tree.mesh.clone()).collect();
            self.caches = self.trees.iter().map(|_| PoseCache::default()).collect();
            self.count_levels();
        }
        changed
    }

    /// Update the forest in place after a selective edit, an environment or
    /// ecosystem change, or a growth change. Only trees whose instance,
    /// site, stage, materials or nearby environment really changed are built
    /// again; every other tree keeps its mesh, posed copy and pose cache
    /// byte for byte. Returns how many trees were rebuilt and how many 8 m
    /// tiles they touch.
    #[allow(clippy::too_many_arguments)]
    pub fn refresh(
        &mut self,
        params: &TreeParams,
        materials: &Materials,
        forest: &ForestParams,
        variation: Option<&ForestVariation>,
        growth: f32,
        camera: &ForestCamera,
    ) -> TileRebuild {
        self.refresh_visible(params, materials, forest, variation, growth, camera, None)
    }

    /// Refresh the forest tree by tree, optionally only the trees inside the
    /// given stream tiles (streaming mode). Trees outside the visible tiles
    /// are not built.
    #[allow(clippy::too_many_arguments)]
    pub fn refresh_visible(
        &mut self,
        params: &TreeParams,
        materials: &Materials,
        forest: &ForestParams,
        variation: Option<&ForestVariation>,
        growth: f32,
        camera: &ForestCamera,
        visible: Option<&BTreeSet<(i32, i32)>>,
    ) -> TileRebuild {
        let started = Instant::now();
        let forest = forest.clamped();
        let mut instance_list = instances(&forest);
        instance_list.retain(|tree| tree.survival > 0.5);
        if let Some(visible) = visible {
            let size = forest.streaming.tile_size;
            instance_list.retain(|tree| {
                visible.contains(&crate::tree::streaming::tile_key(tree.position, size))
            });
        }
        let growth_same = (self.growth - growth).abs() < 1e-6;
        let variation_same = self.variation == variation.copied();
        // Cheap up-front checks for a wholesale change: a new growth
        // multiplier, a variation change, a moved layout or a species shape
        // change. These skip reuse planning and run the same full pass as a
        // fresh build, so the incremental path is never slower.
        let old_by_key: HashMap<(u32, u64), &ForestTree> = self
            .trees
            .iter()
            .map(|tree| ((tree.instance.index, tree.instance.seed_offset), tree))
            .collect();
        let geometry_matches = instance_list
            .iter()
            .filter(|instance| {
                old_by_key
                    .get(&(instance.index, instance.seed_offset))
                    .is_some_and(|old| {
                        let old = &old.instance;
                        old.position == instance.position
                            && old.rotation_degrees == instance.rotation_degrees
                            && old.scale == instance.scale
                            && old.species == instance.species
                            && old.tint == instance.tint
                            && old.tilt_degrees == instance.tilt_degrees
                            && (old.ground_height - instance.ground_height).abs() < 1e-4
                    })
            })
            .count();
        let layout_wholesale =
            !instance_list.is_empty() && geometry_matches * 100 < instance_list.len() * 35;
        let species = resolve_species(params, materials, &forest, variation, true);
        let all_shapes_differ = !species.is_empty()
            && self.species.len() == species.len()
            && self
                .species
                .iter()
                .zip(species.iter())
                .all(|(old, new)| !species_mesh_shape_eq(old, new));
        if !growth_same || !variation_same || layout_wholesale || all_shapes_differ {
            let billboards = self.billboards.clone();
            let tiles = instance_list
                .iter()
                .map(|instance| crate::tree::paint::tile_key(instance.position))
                .collect::<BTreeSet<_>>()
                .len();
            let trees_rebuilt = instance_list.len();
            let fresh = ForestScene::build_full_resolved(
                params,
                &forest,
                instance_list,
                species,
                variation,
                growth,
                camera,
                &billboards,
                started,
            );
            *self = fresh;
            let ms = started.elapsed().as_secs_f64() * 1000.0;
            self.build_ms = ms;
            return TileRebuild {
                tiles,
                trees_rebuilt,
                ms,
                full_pass: true,
            };
        }
        let speeds = forest_site_speeds(&forest, &species, &instance_list);
        let old_species = std::mem::take(&mut self.species);
        let old_trees = std::mem::take(&mut self.trees);
        let old_cache = std::mem::take(&mut self.cache);
        let mut old_posed: Vec<Option<TreeMesh>> = std::mem::take(&mut self.posed)
            .into_iter()
            .map(Some)
            .collect();
        let mut old_caches: Vec<Option<PoseCache>> = std::mem::take(&mut self.caches)
            .into_iter()
            .map(Some)
            .collect();
        let mut old_slots: Vec<Option<OldTreeSlot>> = old_trees
            .into_iter()
            .zip(old_cache)
            .map(|(tree, cache)| Some(OldTreeSlot { tree, cache }))
            .collect();
        let mut key_map: HashMap<(u32, u64), usize> = HashMap::with_capacity(old_slots.len());
        for (slot, entry) in old_slots.iter().enumerate() {
            if let Some(entry) = entry {
                key_map.insert(
                    (entry.tree.instance.index, entry.tree.instance.seed_offset),
                    slot,
                );
            }
        }
        let species_count = species.len().max(1);
        struct Decision {
            instance: TreeInstance,
            setup_index: usize,
            stage: crate::tree::growth::GrowthStage,
            stage_blend: f32,
            age: Option<f32>,
            materials: Materials,
            speed: f32,
            reuse: Option<usize>,
        }
        let mut wholesale = false;
        // The reference height the rebuild path uses for LOD decisions. Compute
        // it once so the reuse check asks for exactly the same level.
        let reference_height = lod_reference_height(params, growth);
        let mut decisions: Vec<Decision> = Vec::with_capacity(instance_list.len());
        for instance in &instance_list {
            let setup_index = (instance.species as usize).min(species_count - 1);
            let setup = &species[setup_index];
            let speed = site_speed(&speeds, instance.index);
            let ((stage, stage_blend), age) = resolved_stage(setup, &forest, instance.index, speed);
            let tree_materials_now = tree_materials(setup, forest.seed, instance, variation);
            let key = (instance.index, instance.seed_offset);
            let slot_index = key_map
                .get(&key)
                .copied()
                .filter(|&index| old_slots[index].is_some());
            let mut reuse_slot = None;
            if !wholesale && let Some(index) = slot_index {
                let entry = old_slots[index].as_ref().expect("checked above");
                let old = &entry.tree;
                let soil_same = (old.instance.soil_height - instance.soil_height).abs() < 1e-4
                    && (old.instance.soil_leaf - instance.soil_leaf).abs() < 1e-4;
                let old_species_index =
                    (old.instance.species as usize).min(old_species.len().saturating_sub(1));
                let geometry_same = old.instance.position == instance.position
                    && old.instance.rotation_degrees == instance.rotation_degrees
                    && old.instance.scale == instance.scale
                    && old.instance.species == instance.species
                    && old.instance.tint == instance.tint
                    && old.instance.tilt_degrees == instance.tilt_degrees
                    && (old.instance.ground_height - instance.ground_height).abs() < 1e-4;
                if geometry_same
                    && growth_same
                    && variation_same
                    && let Some(old_setup) = old_species.get(old_species_index)
                    && setup_shape_eq(old_setup, setup)
                {
                    // LOD and billboard changes: keep the generator output only
                    // when the level this camera asks for is the level the tree
                    // already shows.
                    let height = reference_height;
                    let distance = camera.distance_to(instance, height);
                    let raw = camera.level_for(distance, height * instance.scale);
                    let uses_billboard = raw >= BILLBOARD_LEVEL && setup.billboards;
                    let desired = if uses_billboard {
                        BILLBOARD_LEVEL
                    } else {
                        raw.min(setup.lod as usize).min(LOD_COUNT as usize - 1)
                    };
                    let level_same = old.level == desired;
                    let mut reach = height * old.instance.scale + 2.0;
                    let roots = setup.params.roots.clamped();
                    if roots.on {
                        reach = reach.max(roots.spread * 2.5 + 4.0);
                    }
                    let old_effect = env_effect(&old_setup.params, old.instance.position, reach);
                    let new_effect = env_effect(&setup.params, instance.position, reach);
                    let ages_same = match (old.age, age) {
                        (Some(a), Some(b)) => (a - b).abs() < 1e-4,
                        (None, None) => true,
                        _ => false,
                    };
                    let stage_same = old.stage == stage
                        && (old.stage_blend - stage_blend).abs() < 1e-5
                        && ages_same;
                    if level_same && old_effect == new_effect && stage_same && soil_same {
                        reuse_slot = Some(index);
                    }
                }
            }
            decisions.push(Decision {
                instance: *instance,
                setup_index,
                stage,
                stage_blend,
                age,
                materials: tree_materials_now,
                speed,
                reuse: reuse_slot,
            });
        }
        // A wholesale change is cheaper as one full pass than as hundreds of
        // single-tree rebuilds plus the reuse bookkeeping. Say so in the report
        // so the status bar can tell the user.
        let total = decisions.len();
        let would_rebuild = decisions
            .iter()
            .filter(|decision| decision.reuse.is_none())
            .count();
        // From four fifths up, per-tree rebuild bookkeeping costs more than a
        // clean full pass; below that, reuse still saves real work.
        wholesale = wholesale || (total > 0 && would_rebuild * 100 >= total * 80);
        if wholesale {
            for decision in &mut decisions {
                decision.reuse = None;
            }
        }
        let mut trees = Vec::with_capacity(total);
        let mut posed = Vec::with_capacity(total);
        let mut caches = Vec::with_capacity(total);
        let mut cache = Vec::with_capacity(total);
        let mut tiles: BTreeSet<(i32, i32)> = BTreeSet::new();
        let mut rebuilt = 0usize;
        let mut local_height: Option<f32> = None;
        for decision in decisions {
            let instance = decision.instance;
            let setup_index = decision.setup_index;
            let setup = &species[setup_index];
            let billboard = billboard_for(&self.billboards, setup_index);
            let stage = decision.stage;
            let stage_blend = decision.stage_blend;
            let age = decision.age;
            let speed = decision.speed;
            let tree_materials_now = decision.materials;
            if let Some(index) = decision.reuse {
                let entry = old_slots[index].take().expect("checked above");
                let mut tree = entry.tree;
                tree.instance = instance;
                tree.species_name = setup.name.clone();
                tree.materials = tree_materials_now;
                tree.season = setup.season;
                tree.season_amount = setup.season_amount;
                tree.stage = stage;
                tree.stage_blend = stage_blend;
                tree.stage_spread = forest.stage_spread;
                tree.age = age;
                tree.growth_speed = speed;
                tree.shade = instance.shade;
                posed.push(old_posed[index].take().unwrap_or_else(|| tree.mesh.clone()));
                caches.push(old_caches[index].take().unwrap_or_default());
                cache.push(entry.cache);
                trees.push(tree);
                continue;
            }
            let key = (instance.index, instance.seed_offset);
            if let Some(index) = key_map
                .get(&key)
                .copied()
                .filter(|&index| old_slots.get(index).is_some_and(Option::is_some))
            {
                old_slots[index] = None;
                old_posed[index] = None;
                old_caches[index] = None;
            }
            let height = *local_height.get_or_insert(reference_height);
            let raw_level = camera.level_for(
                camera.distance_to(&instance, height),
                height * instance.scale,
            );
            let (level, mesh) = choose_tree(
                setup,
                forest.seed,
                &instance,
                raw_level,
                growth,
                billboard,
                camera.eye,
                variation,
                stage,
                stage_blend,
            );
            let mut slot: [Option<TreeMesh>; LOD_COUNT as usize] = std::array::from_fn(|_| None);
            if level != BILLBOARD_LEVEL {
                slot[level.min(LOD_COUNT as usize - 1)] = Some(mesh.clone());
            }
            posed.push(mesh.clone());
            caches.push(PoseCache::default());
            cache.push(slot);
            tiles.insert(crate::tree::paint::tile_key(instance.position));
            trees.push(ForestTree {
                instance,
                level,
                mesh,
                species_name: setup.name.clone(),
                materials: tree_materials_now,
                season: setup.season,
                season_amount: setup.season_amount,
                stage,
                stage_blend,
                stage_spread: forest.stage_spread,
                age,
                growth_speed: speed,
                overrides: setup.params.overrides.clone(),
                shade: instance.shade,
            });
            rebuilt += 1;
        }
        self.trees = trees;
        self.cache = cache;
        self.posed = posed;
        self.caches = caches;
        self.species = species;
        self.forest = forest;
        self.growth = growth;
        self.variation = variation.copied();
        self.count_levels();
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        self.build_ms = ms;
        TileRebuild {
            tiles: tiles.len(),
            trees_rebuilt: rebuilt,
            ms,
            full_pass: wholesale,
        }
    }

    /// Replace the baked billboards after a billboard setting change, then
    /// let `refresh` swap only the far trees that show them.
    pub fn set_billboards(&mut self, billboards: Vec<Option<Billboard>>) {
        self.billboards = billboards;
    }

    /// Capture one built tree as a saved individual, with the varied
    /// generator values, resolved stage and materials the forest used.
    pub fn capture_tree(
        &self,
        index: usize,
        name: impl Into<String>,
    ) -> Option<crate::tree::individual::IndividualFile> {
        let tree = self.trees.get(index)?;
        let instance = tree.instance;
        let setup_index = (instance.species as usize).min(self.species.len().saturating_sub(1));
        let setup = self.species.get(setup_index)?;
        let offset = self
            .variation
            .map(|value| value.individual_offset)
            .unwrap_or(0);
        let mut base = if let Some((variation, seed_mode)) = setup.variation {
            let settings = ForestVariation {
                variation,
                seed_mode,
                individual_offset: offset,
            };
            settings.params_for(&setup.params, self.forest.seed, &instance)
        } else {
            let mut params = setup.params.clone();
            params.seed = instance.tree_seed(setup.params.seed, self.forest.seed);
            params
        };
        // The capture opens at the world origin, so keep its obstacles at the
        // same place relative to the tree.
        for obstacle in &mut base.roots.obstacles {
            obstacle.center[0] -= instance.position[0];
            obstacle.center[1] -= instance.position[1];
        }
        let variation_seed = if let Some((variation, _)) = setup.variation {
            variation
                .seed
                .wrapping_add(instance.tree_seed(offset, self.forest.seed))
        } else {
            instance.tree_seed(offset, self.forest.seed)
        };
        Some(crate::tree::individual::IndividualFile::capture(
            name,
            crate::tree::individual::species_id_for_name(&tree.species_name),
            tree.species_name.clone(),
            variation_seed,
            tree.age,
            setup.lifespan,
            setup.growth_rate,
            tree.stage,
            tree.stage_blend,
            self.growth,
            base,
            tree.materials.clone(),
        ))
    }

    /// Replace the instance list after a paint stroke. Trees that are still
    /// there keep their built mesh, their posed copy and their pose cache;
    /// only new trees are built and posed from the generator. Returns how
    /// many trees were built.
    #[allow(clippy::too_many_arguments)]
    pub fn update_instances(
        &mut self,
        params: &TreeParams,
        materials: &Materials,
        forest: &ForestParams,
        variation: Option<&ForestVariation>,
        growth: f32,
        camera: &ForestCamera,
        instances: Vec<TreeInstance>,
    ) -> usize {
        let forest = forest.clamped();
        let species = resolve_species(params, materials, &forest, variation, true);
        let speeds = forest_site_speeds(&forest, &species, &instances);
        let mut old: HashMap<(u32, u64), ForestTree> = std::mem::take(&mut self.trees)
            .into_iter()
            .map(|tree| ((tree.instance.index, tree.instance.seed_offset), tree))
            .collect();
        // Move the posed copy and the pose cache of every kept tree across
        // untouched, instead of cloning the whole forest on every stroke.
        let mut old_posed: Vec<Option<TreeMesh>> = std::mem::take(&mut self.posed)
            .into_iter()
            .map(Some)
            .collect();
        let mut old_caches: Vec<Option<PoseCache>> = std::mem::take(&mut self.caches)
            .into_iter()
            .map(Some)
            .collect();
        let mut trees = Vec::with_capacity(instances.len());
        let mut posed = Vec::with_capacity(instances.len());
        let mut caches = Vec::with_capacity(instances.len());
        let mut cache: Vec<[Option<TreeMesh>; LOD_COUNT as usize]> =
            Vec::with_capacity(instances.len());
        let mut built = 0usize;
        let mut height: Option<f32> = None;
        for instance in instances {
            let key = (instance.index, instance.seed_offset);
            if let Some(mut tree) = old.remove(&key) {
                let old_slot = tree.instance.index as usize;
                tree.instance = instance;
                tree.stage_spread = forest.stage_spread;
                tree.growth_speed = site_speed(&speeds, instance.index);
                let pose = old_posed
                    .get_mut(old_slot)
                    .and_then(Option::take)
                    .unwrap_or_else(|| tree.mesh.clone());
                let cache_entry = old_caches
                    .get_mut(old_slot)
                    .and_then(Option::take)
                    .unwrap_or_default();
                posed.push(pose);
                caches.push(cache_entry);
                cache.push(std::array::from_fn(|_| None));
                trees.push(tree);
                continue;
            }
            let index = (instance.species as usize).min(species.len().saturating_sub(1));
            let setup = &species[index];
            let billboard = billboard_for(&self.billboards, index);
            let local_height = *height.get_or_insert_with(|| lod_reference_height(params, growth));
            let raw_level = camera.level_for(
                camera.distance_to(&instance, local_height),
                local_height * instance.scale,
            );
            let speed = site_speed(&speeds, instance.index);
            let ((stage, stage_blend), age) = resolved_stage(setup, &forest, instance.index, speed);
            let (level, mesh) = choose_tree(
                setup,
                forest.seed,
                &instance,
                raw_level,
                growth,
                billboard,
                camera.eye,
                variation,
                stage,
                stage_blend,
            );
            // Only a new tree fills its cache slot; kept trees build a level
            // again from the generator if the camera later changes their LOD.
            let mut slot: [Option<TreeMesh>; LOD_COUNT as usize] = std::array::from_fn(|_| None);
            if level != BILLBOARD_LEVEL {
                slot[level.min(LOD_COUNT as usize - 1)] = Some(mesh.clone());
            }
            cache.push(slot);
            posed.push(mesh.clone());
            caches.push(PoseCache::default());
            trees.push(ForestTree {
                instance,
                level,
                mesh,
                species_name: setup.name.clone(),
                materials: setup.materials.clone(),
                season: setup.season,
                season_amount: setup.season_amount,
                stage,
                stage_blend,
                stage_spread: forest.stage_spread,
                age,
                growth_speed: speed,
                overrides: setup.params.overrides.clone(),
                shade: instance.shade,
            });
            built += 1;
        }
        self.trees = trees;
        self.forest = forest;
        self.growth = growth;
        self.variation = variation.copied();
        self.species = species;
        self.cache = cache;
        self.posed = posed;
        self.caches = caches;
        self.count_levels();
        built
    }

    /// The canopy layer of every tree, in tree order, from the height of its
    /// built mesh times its instance scale. The Ground cover window draws
    /// these layers and `tests/ecosystems.rs` holds them to the tree height.
    pub fn layers(&self) -> Vec<crate::tree::ecosystem::CanopyLayer> {
        self.trees
            .iter()
            .map(|tree| {
                let entry = self.forest.species.get(tree.instance.species as usize);
                match entry.and_then(|entry| entry.layer) {
                    Some(crate::tree::ecosystem_preset::EcosystemLayer::Canopy) => {
                        crate::tree::ecosystem::CanopyLayer::Canopy
                    }
                    Some(crate::tree::ecosystem_preset::EcosystemLayer::Understory)
                    | Some(crate::tree::ecosystem_preset::EcosystemLayer::Shrub) => {
                        crate::tree::ecosystem::CanopyLayer::Understory
                    }
                    Some(crate::tree::ecosystem_preset::EcosystemLayer::Ground) => {
                        crate::tree::ecosystem::CanopyLayer::Ground
                    }
                    None => crate::tree::ecosystem::CanopyLayer::for_height(tree_height(tree)),
                }
            })
            .collect()
    }

    /// How many trees stand in each canopy layer: Emergent, Canopy,
    /// Understory and Ground, in that order. A species entry with an
    /// ecosystem layer keeps that layer.
    pub fn layer_counts(&self) -> [usize; 4] {
        let mut counts = [0usize; 4];
        for layer in self.layers() {
            match layer {
                crate::tree::ecosystem::CanopyLayer::Emergent => counts[0] += 1,
                crate::tree::ecosystem::CanopyLayer::Canopy => counts[1] += 1,
                crate::tree::ecosystem::CanopyLayer::Understory => counts[2] += 1,
                crate::tree::ecosystem::CanopyLayer::Ground => counts[3] += 1,
            }
        }
        counts
    }

    /// Species counts by ecosystem mix layer: canopy, understory, shrub and
    /// ground, from the scatter layer stored on each species entry.
    pub fn ecosystem_layer_counts(&self) -> [usize; 4] {
        use crate::tree::ecosystem_preset::EcosystemLayer;
        let mut counts = [0usize; 4];
        for tree in &self.trees {
            let layer = self
                .forest
                .species
                .get(tree.instance.species as usize)
                .and_then(|entry| entry.layer)
                .unwrap_or_else(|| {
                    EcosystemLayer::from_canopy(crate::tree::ecosystem::CanopyLayer::for_height(
                        tree_height(tree),
                    ))
                });
            counts[match layer {
                EcosystemLayer::Canopy => 0,
                EcosystemLayer::Understory => 1,
                EcosystemLayer::Shrub => 2,
                EcosystemLayer::Ground => 3,
            }] += 1;
        }
        counts
    }

    fn count_levels(&mut self) {
        let mut counts = LodCounts::default();
        let mut triangles = 0;
        for tree in &self.trees {
            triangles += tree.mesh.triangle_count();
            if tree.is_billboard() {
                counts.billboards += 1;
            } else {
                counts.levels[tree.level.min(LOD_COUNT as usize - 1)] += 1;
            }
        }
        self.counts = counts;
        self.triangles = triangles;
    }

    /// The number of trees.
    pub fn len(&self) -> usize {
        self.trees.len()
    }

    pub fn is_empty(&self) -> bool {
        self.trees.is_empty()
    }

    /// Pose every tree in the wind at one time. Each tree costs one pass over
    /// its own vertices, so a frame is linear in the tree count. Every tree
    /// stands at its own place on the ground, so a travelling gust reaches the
    /// trees one after another along the wind direction.
    pub fn pose(&mut self, wind: &Wind, time: f32) {
        for (index, tree) in self.trees.iter().enumerate() {
            let Some(out) = self.posed.get_mut(index) else {
                continue;
            };
            let Some(cache) = self.caches.get_mut(index) else {
                continue;
            };
            let place =
                crate::wind::WindPlace::at(tree.instance.position, tree.instance.seed_offset);
            tree.mesh.wind_into_place(out, cache, wind, time, place);
        }
    }

    /// Return every tree to its still mesh, with no wind pose.
    pub fn reset_pose(&mut self) {
        let still = Wind {
            strength: 0.0,
            ..Wind::default()
        };
        for (index, tree) in self.trees.iter().enumerate() {
            let Some(out) = self.posed.get_mut(index) else {
                continue;
            };
            let Some(cache) = self.caches.get_mut(index) else {
                continue;
            };
            tree.mesh.wind_into(out, cache, &still, 0.0);
        }
    }

    /// Copy every posed tree into `out`, in world space. The buffers of `out`
    /// are reused, so a frame after the first makes no allocation.
    pub fn compose_posed(&self, out: &mut TreeMesh) {
        compose(&self.trees, &self.posed, out);
    }

    /// The posed mesh of one tree, in its own local space. A render needs it
    /// to keep the billboard cards apart from the bark and the leaves.
    pub fn posed_tree(&self, index: usize) -> Option<&TreeMesh> {
        self.posed.get(index)
    }

    /// Copy only the billboard cards into `out`, in world space. The cards
    /// sample the baked image, so they are a mesh of their own.
    pub fn compose_cards(&self, out: &mut TreeMesh) {
        out.bark = MeshData::default();
        out.roots = MeshData::default();
        out.leaves.positions.clear();
        out.leaves.normals.clear();
        out.leaves.uvs.clear();
        out.leaves.colors.clear();
        out.leaves.indices.clear();
        out.leaves.sway.clear();
        out.leaves.phase.clear();
        out.leaves.ao.clear();
        out.leaves.pivots.clear();
        out.leaves.trunk.clear();
        out.leaves.sway_response.clear();
        out.leaves.flutter_response.clear();
        for (tree, mesh) in self.trees.iter().zip(&self.posed) {
            if !tree.is_billboard() {
                continue;
            }
            append(&mut out.leaves, &mesh.leaves, &tree.instance);
        }
        out.bounds = Bounds::from_meshes(&[&out.leaves]);
    }

    /// The materials of every resolved species, in entry order.
    pub fn species_materials(&self) -> Vec<Materials> {
        self.species
            .iter()
            .map(|setup| setup.materials.clone())
            .collect()
    }

    /// The billboard textures of every resolved species, when one was baked.
    pub fn species_billboard_textures(&self) -> Vec<Option<image::RgbaImage>> {
        (0..self.species.len())
            .map(|index| {
                billboard_for(&self.billboards, index).map(|billboard| billboard.texture.clone())
            })
            .collect()
    }

    /// Split the posed forest into one draw group per species. Each group
    /// carries its own bark and leaf meshes, its billboard cards, its
    /// materials and its billboard image, so a mixed forest draws every
    /// species with its own look.
    pub fn compose_groups(&self) -> Vec<SpeciesDraw> {
        let textures = self.species_billboard_textures();
        let mut groups: Vec<SpeciesDraw> = (0..self.species.len())
            .map(|index| SpeciesDraw {
                species: index,
                name: self
                    .species
                    .get(index)
                    .map(|setup| setup.name.clone())
                    .unwrap_or_default(),
                materials: self
                    .species
                    .get(index)
                    .map(|setup| setup.materials.clone())
                    .unwrap_or_default(),
                mesh: TreeMesh::default(),
                cards: TreeMesh::default(),
                card_texture: textures.get(index).cloned().flatten(),
            })
            .collect();
        for (tree, mesh) in self.trees.iter().zip(&self.posed) {
            let index = (tree.instance.species as usize).min(groups.len().saturating_sub(1));
            let Some(group) = groups.get_mut(index) else {
                continue;
            };
            if tree.is_billboard() {
                append(&mut group.cards.leaves, &mesh.leaves, &tree.instance);
            } else {
                append(&mut group.mesh.bark, &mesh.bark, &tree.instance);
                append(&mut group.mesh.roots, &mesh.roots, &tree.instance);
                append(&mut group.mesh.leaves, &mesh.leaves, &tree.instance);
            }
        }
        for group in &mut groups {
            group.mesh.bounds =
                Bounds::from_meshes(&[&group.mesh.bark, &group.mesh.roots, &group.mesh.leaves]);
            group.cards.bounds = Bounds::from_meshes(&[&group.cards.leaves]);
        }
        // The ground layer comes last, one draw group per kind, each with its
        // own material colour and per-vertex colour variation. Its geometry is
        // already in world space, so it is drawn as a still mesh.
        for kind in crate::tree::ground::layer(&self.forest).kinds {
            let mut materials = Materials {
                bark_color: kind.color,
                leaf_color: kind.color,
                ..Default::default()
            };
            materials.bark_texture.clear();
            materials.leaf_texture.clear();
            materials.two_sided = true;
            let mut mesh = TreeMesh::default();
            mesh.bounds = Bounds::from_meshes(&[&kind.mesh]);
            mesh.leaves = kind.mesh;
            groups.push(SpeciesDraw {
                species: usize::MAX,
                name: format!("ground_{}", kind.kind.id()),
                materials,
                mesh,
                cards: TreeMesh::default(),
                card_texture: None,
            });
        }
        groups
    }

    /// One plan entry per instanced draw group for the camera at `eye`: the
    /// group key, its name and the trees with each one's signed LOD crossfade
    /// weight. No shared mesh is built, so a camera move inside a fade band
    /// refreshes the instance buffers without rebuilding any tree.
    pub fn group_plan(&self, eye: Vec3) -> Vec<GroupPlan> {
        let camera = ForestCamera { eye, ..self.camera };
        let height = self.tallest().max(0.5);
        let fade = self.forest.lod_fade;
        // With variation on, each species and LOD is split into a few shape
        // variants. Every variant has its own canonical mesh and leaf colour,
        // so the instanced forest shows plants of different sizes, angles and
        // colours instead of one shape repeated. A forest with no variation
        // keeps one group per species and LOD.
        let variants = if self
            .variation
            .is_some_and(|variation| !variation.variation.is_zero())
        {
            FOREST_SHAPE_VARIANTS
        } else {
            1
        };
        let mut groups: std::collections::BTreeMap<(usize, usize, usize, usize), GroupPlan> =
            std::collections::BTreeMap::new();
        for tree in &self.trees {
            if self.species.is_empty() {
                continue;
            }
            let species_index = (tree.instance.species as usize).min(self.species.len() - 1);
            let setup = &self.species[species_index];
            let billboard = billboard_for(&self.billboards, species_index);
            let is_billboard = tree.is_billboard() && billboard.is_some();
            let view = if is_billboard {
                billboard
                    .map(|b| b.view_index_for_azimuth(camera_local_azimuth(&tree.instance, eye)))
                    .unwrap_or(0)
            } else {
                0
            };
            let cap = (setup.lod as usize).min(LOD_COUNT as usize - 1);
            let level = if is_billboard {
                BILLBOARD_LEVEL
            } else if tree.is_billboard() {
                cap
            } else {
                tree.level.min(LOD_COUNT as usize - 1)
            };
            let variant = if is_billboard {
                0
            } else {
                tree.instance.index as usize % variants
            };
            let fraction =
                camera.screen_fraction(camera.distance_to(&tree.instance, height), height);
            let billboard_available = setup.billboards && billboard.is_some();
            let (targets, target_count) = lod_fade_targets(
                if is_billboard { BILLBOARD_LEVEL } else { level },
                fraction,
                camera.lod_switch,
                camera.billboard_size,
                cap,
                billboard_available,
                fade,
            );
            for &(target_level, signed_fade) in &targets[..target_count] {
                let target_billboard = target_level == BILLBOARD_LEVEL && billboard_available;
                let target_view = if target_billboard { view } else { 0 };
                let target_variant = if target_billboard { 0 } else { variant };
                let key = (species_index, target_level, target_view, target_variant);
                let group = groups.entry(key).or_insert_with(|| {
                    let name = if target_billboard {
                        format!("{}_billboard_{}", setup.name, target_view)
                    } else if variants > 1 {
                        format!(
                            "{}_lod{}_variant{}",
                            setup.name, target_level, target_variant
                        )
                    } else {
                        format!("{}_lod{}", setup.name, target_level)
                    };
                    GroupPlan {
                        species: species_index,
                        level: target_level,
                        view: target_view,
                        variant: target_variant,
                        name,
                        instances: Vec::new(),
                        fades: Vec::new(),
                    }
                });
                group.instances.push(tree.instance);
                group.fades.push(signed_fade);
            }
        }
        // Ground cover draws in the viewport too: the base layer and every
        // painted ground stroke, one still group per kind, each with its own
        // colour and world-space mesh. The identity instance places the
        // already world-space geometry at the origin with no wind phase and no
        // LOD fade.
        let identity = TreeInstance {
            index: 0,
            position: [0.0, 0.0],
            ground_height: 0.0,
            rotation_degrees: 0.0,
            scale: 1.0,
            seed_offset: 0,
            species: 0,
            tint: [1.0, 1.0, 1.0],
            tilt_degrees: [0.0, 0.0],
            shade: 0.0,
            survival: 1.0,
            competition_speed: 1.0,
            soil_height: 1.0,
            soil_leaf: 1.0,
            age: None,
        };
        for (kind_index, kind) in crate::tree::ground::layer(&self.forest)
            .kinds
            .into_iter()
            .enumerate()
        {
            groups.insert(
                (usize::MAX, kind_index, 0, 0),
                GroupPlan {
                    species: usize::MAX,
                    level: kind_index,
                    view: 0,
                    variant: 0,
                    name: format!("ground_{}", kind.kind.id()),
                    instances: vec![identity],
                    fades: vec![1.0],
                },
            );
        }
        groups.into_values().collect()
    }

    /// One instanced draw group per species and LOD (and billboard view).
    /// Every tree of a group shares the same mesh: the species' LOD mesh for a
    /// non-billboard group or the billboard card for its view. The per-tree
    /// differences live in the group's instance list: transform, tint, the
    /// wind place (ground origin and seed phase) and the LOD crossfade weight,
    /// so the whole group draws in one instanced call per material part. A
    /// tree inside a fade band sits in two groups, its own level and the
    /// neighbouring level, with complementary weights.
    pub fn instance_groups(&self, eye: Vec3) -> Vec<InstanceGroup> {
        let plan = self.group_plan(eye);
        let textures = self.species_billboard_textures();
        let mut ground = crate::tree::ground::layer(&self.forest).kinds.into_iter();
        let mut out = Vec::with_capacity(plan.len());
        for planned in plan {
            if planned.species == usize::MAX {
                let Some(kind) = ground.next() else {
                    continue;
                };
                let mut materials = Materials {
                    bark_color: kind.color,
                    leaf_color: kind.color,
                    ..Default::default()
                };
                materials.bark_texture.clear();
                materials.leaf_texture.clear();
                materials.two_sided = true;
                out.push(InstanceGroup {
                    species: usize::MAX,
                    level: planned.level,
                    view: 0,
                    name: planned.name,
                    materials,
                    card_texture: None,
                    bark: MeshData::default(),
                    leaves: kind.mesh,
                    cards: MeshData::default(),
                    instances: planned.instances,
                    fades: planned.fades,
                });
                continue;
            }
            let species_index = planned.species.min(self.species.len() - 1);
            let setup = &self.species[species_index];
            let billboard = billboard_for(&self.billboards, species_index);
            let is_billboard = planned.level == BILLBOARD_LEVEL && billboard.is_some();
            let level = planned.level.min(LOD_COUNT as usize - 1);
            let variant = planned.variant;
            // The canonical mesh of this species, LOD and shape variant, built
            // from a neutral instance, so every tree in the group shares one
            // mesh while trees in other variants differ.
            let canonical = TreeInstance {
                index: variant as u32,
                position: [0.0, 0.0],
                ground_height: 0.0,
                rotation_degrees: 0.0,
                scale: 1.0,
                seed_offset: variant as u64,
                species: species_index as u32,
                tint: [1.0, 1.0, 1.0],
                tilt_degrees: [0.0, 0.0],
                shade: 0.0,
                survival: 1.0,
                competition_speed: 1.0,
                soil_height: 1.0,
                soil_leaf: 1.0,
                age: None,
            };
            let (bark, leaves, cards) = if is_billboard {
                let cards = billboard
                    .map(|b| b.view_mesh(planned.view).leaves)
                    .unwrap_or_default();
                (MeshData::default(), MeshData::default(), cards)
            } else {
                let mesh = build_species_tree(
                    setup,
                    self.forest.seed,
                    &canonical,
                    level,
                    self.growth,
                    self.variation.as_ref(),
                    setup.stage,
                    setup.stage_blend,
                );
                (
                    merge_meshes(&mesh.bark, &mesh.roots),
                    mesh.leaves,
                    MeshData::default(),
                )
            };
            let materials = if is_billboard {
                setup.materials.clone()
            } else {
                tree_materials(setup, self.forest.seed, &canonical, self.variation.as_ref())
            };
            out.push(InstanceGroup {
                species: species_index,
                level: planned.level,
                view: planned.view,
                name: planned.name,
                materials,
                card_texture: if is_billboard {
                    textures.get(species_index).cloned().flatten()
                } else {
                    None
                },
                bark,
                leaves,
                cards,
                instances: planned.instances,
                fades: planned.fades,
            });
        }
        out
    }

    /// The cost of the forest as it is drawn: one draw call per material part
    /// of every species+LOD group, against one draw call per tree (three for a
    /// tree with roots and leaves) when every tree is drawn on its own.
    pub fn perf_report(&self, eye: Vec3) -> ForestPerfReport {
        let groups = self.instance_groups(eye);
        let draw_calls = groups.iter().map(InstanceGroup::draw_calls).sum();
        let draw_calls_one_per_tree = self
            .trees
            .iter()
            .map(|tree| {
                let species_index =
                    (tree.instance.species as usize).min(self.species.len().saturating_sub(1));
                let card =
                    tree.is_billboard() && billboard_for(&self.billboards, species_index).is_some();
                if card {
                    1
                } else {
                    2 + usize::from(!tree.mesh.roots.is_empty())
                }
            })
            .sum();
        ForestPerfReport {
            trees: self.trees.len(),
            species: self.species.len(),
            groups: groups.len(),
            draw_calls,
            draw_calls_one_per_tree,
            instance_bytes: groups
                .iter()
                .map(|group| group.instances.len() * INSTANCE_BYTES)
                .sum(),
            counts: self.counts,
        }
    }

    /// Rebuild only the trees in `tiles` (8 m paint tiles) and, when `species`
    /// is given, only the trees of that species among them. Every other tree
    /// keeps its built mesh. Returns how many tiles were touched and how many
    /// trees were rebuilt.
    #[allow(clippy::too_many_arguments)]
    pub fn rebuild_tiles(
        &mut self,
        params: &TreeParams,
        materials: &Materials,
        forest: &ForestParams,
        variation: Option<&ForestVariation>,
        growth: f32,
        camera: &ForestCamera,
        tiles: &BTreeSet<(i32, i32)>,
        species: Option<usize>,
    ) -> TileRebuild {
        let started = Instant::now();
        let forest = forest.clamped();
        let species_list = resolve_species(params, materials, &forest, variation, true);
        let all_instances: Vec<TreeInstance> =
            self.trees.iter().map(|tree| tree.instance).collect();
        let speeds = forest_site_speeds(&forest, &species_list, &all_instances);
        let height = self.tallest().max(0.5);
        let mut trees_rebuilt = 0usize;
        let mut touched: BTreeSet<(i32, i32)> = BTreeSet::new();
        for index in 0..self.trees.len() {
            let instance = self.trees[index].instance;
            let tile = crate::tree::paint::tile_key(instance.position);
            if !tiles.contains(&tile) {
                continue;
            }
            if species.is_some_and(|only| instance.species as usize != only) {
                continue;
            }
            if species_list.is_empty() {
                break;
            }
            let species_index = (instance.species as usize).min(species_list.len() - 1);
            let setup = &species_list[species_index];
            let billboard = billboard_for(&self.billboards, species_index);
            let distance = camera.distance_to(&instance, height);
            let raw_level = camera.level_for_stable(self.trees[index].level, distance, height);
            let speed = site_speed(&speeds, instance.index);
            let ((stage, stage_blend), age) = resolved_stage(setup, &forest, instance.index, speed);
            let (level, mesh) = choose_tree(
                setup,
                forest.seed,
                &instance,
                raw_level,
                growth,
                billboard,
                camera.eye,
                variation,
                stage,
                stage_blend,
            );
            let tree = &mut self.trees[index];
            tree.level = level;
            tree.species_name = setup.name.clone();
            tree.materials = setup.materials.clone();
            tree.stage = stage;
            tree.stage_blend = stage_blend;
            tree.stage_spread = forest.stage_spread;
            tree.age = age;
            tree.growth_speed = speed;
            tree.mesh = mesh.clone();
            self.posed[index] = mesh.clone();
            self.caches[index] = PoseCache::default();
            self.cache[index] = std::array::from_fn(|_| None);
            if !tree.is_billboard() {
                self.cache[index][level.min(LOD_COUNT as usize - 1)] = Some(mesh);
            }
            trees_rebuilt += 1;
            touched.insert(tile);
        }
        if trees_rebuilt > 0 {
            self.forest = forest;
            self.growth = growth;
            self.variation = variation.copied();
            self.species = species_list;
            self.count_levels();
        }
        TileRebuild {
            tiles: touched.len(),
            trees_rebuilt,
            ms: started.elapsed().as_secs_f64() * 1000.0,
            full_pass: trees_rebuilt > 0 && trees_rebuilt >= self.trees.len(),
        }
    }

    /// The forest with no wind at all.
    pub fn compose_still(&self, out: &mut TreeMesh) {
        let still: Vec<TreeMesh> = self.trees.iter().map(|tree| tree.mesh.clone()).collect();
        compose(&self.trees, &still, out);
    }

    /// The world bounds of the still forest.
    pub fn bounds(&self) -> Bounds {
        let mut bounds = Bounds::default();
        for tree in &self.trees {
            if tree.mesh.bounds.is_valid() {
                let size = tree.mesh.bounds.size() * tree.instance.scale;
                let origin = tree.instance.origin();
                bounds.add(origin);
                bounds.add(origin + Vec3::new(size.x, size.y, size.z));
                bounds.add(origin - Vec3::new(size.x, 0.0, size.z));
            }
        }
        if bounds.is_valid() {
            bounds
        } else {
            Bounds {
                min: Vec3::ZERO,
                max: Vec3::ZERO,
            }
        }
    }

    /// The height of one built tree in metres: its mesh height times its
    /// instance scale.
    pub fn tree_height_at(&self, index: usize) -> f32 {
        self.trees.get(index).map_or(0.0, tree_height)
    }

    /// The height of the tallest tree, in meters.
    pub fn tallest(&self) -> f32 {
        self.trees.iter().map(tree_height).fold(0.0f32, f32::max)
    }
}

/// Reference height for forest LOD decisions: the plant built at its own
/// stage settings. Stage and age scaling change the mesh, not the distance at
/// which LODs switch, so a stage change leaves trees of other stages on their
/// current level instead of rebuilding every tree near a threshold.
fn lod_reference_height(params: &TreeParams, growth: f32) -> f32 {
    generator::generate_level(params, 0, growth)
        .bounds
        .size()
        .y
        .max(0.5)
}

/// Height of one built tree in metres: its mesh height times its scale.
fn tree_height(tree: &ForestTree) -> f32 {
    tree.mesh.bounds.size().y * tree.instance.scale
}

/// The camera azimuth in the billboard's local frame, from local +Z toward
/// +X. The instance turns its local +Z by `rotation_degrees`.
fn camera_local_azimuth(instance: &TreeInstance, eye: Vec3) -> f32 {
    let origin = instance.origin();
    let dx = eye.x - origin.x;
    let dz = eye.z - origin.z;
    if dx * dx + dz * dz < 1e-8 {
        return 0.0;
    }
    (dx.atan2(dz).to_degrees() - instance.rotation_degrees).rem_euclid(360.0)
}

/// One instanced draw group's members at the current camera, before the
/// shared mesh is built: the group key, its name and the trees with their
/// signed LOD crossfade weights.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupPlan {
    pub species: usize,
    pub level: usize,
    pub view: usize,
    pub variant: usize,
    pub name: String,
    /// One entry per tree: transform, tint and wind place.
    pub instances: Vec<TreeInstance>,
    /// Parallel to `instances`: a positive weight is an outgoing tree (it
    /// keeps the pixels where the dissolve noise is below the weight); a
    /// negative weight is the incoming partner (it keeps the pixels where the
    /// noise is above `1 - |weight|`). A tree outside any fade band has 1.0.
    pub fades: Vec<f32>,
}

/// The draw targets of one forest tree at this camera, as `(level, signed
/// fade)` pairs: 1 entry outside a fade band (fade 1), or 2 entries inside one
/// with the two visibility weights adding to 1. The first entry is always the
/// tree's own level (positive fade), the second the neighbouring level
/// (negative fade), so the two dissolve masks cover every pixel between them.
///
/// `current` is the tree's hysteresis level: 0 to 3, or `BILLBOARD_LEVEL`.
/// `cap` is the coarsest mesh level the species allows and `billboard` says
/// whether a billboard group can draw for it. The fade band sits just inside
/// the hysteresis edge where [`ForestCamera::level_for_stable`] flips the
/// level, as wide as `lod_fade` of the switch distance, so the blend finishes
/// exactly when the level flips and nothing pops. With `lod_fade` at 0 the
/// tree draws at its level with fade 1 everywhere (the old hard switch).
pub fn lod_fade_targets(
    current: usize,
    fraction: f32,
    lod_switch: [f32; 3],
    billboard_size: f32,
    cap: usize,
    billboard: bool,
    lod_fade: f32,
) -> ([(usize, f32); 2], usize) {
    let cap = cap.min(LOD_COUNT as usize - 1);
    let fade = if lod_fade.is_finite() {
        lod_fade.clamp(0.0, LOD_FADE_MAX)
    } else {
        0.0
    };
    let is_billboard = current == BILLBOARD_LEVEL && billboard;
    let level = current.min(cap);
    let whole = if is_billboard {
        [(BILLBOARD_LEVEL, 1.0), (BILLBOARD_LEVEL, 0.0)]
    } else {
        [(level, 1.0), (level, 0.0)]
    };
    if fade <= 0.0 || !fraction.is_finite() {
        return (whole, 1);
    }
    let margin = LOD_HYSTERESIS;
    // Fine side: toward the switch edge where the next finer level takes
    // over. The billboard fades into the coarsest mesh, a mesh level into the
    // next finer mesh.
    let fine = if is_billboard {
        Some((cap, billboard_size))
    } else if level > 0 {
        Some((level - 1, lod_switch[level - 1]))
    } else {
        None
    };
    if let Some((next, threshold)) = fine {
        let width = threshold * fade;
        let edge = threshold * (1.0 + margin);
        let share = ((fraction - (edge - width)) / width).clamp(0.0, 1.0);
        if share >= 1.0 {
            return ([(next, 1.0), (next, 0.0)], 1);
        }
        if share > 0.0 {
            let own = if is_billboard { BILLBOARD_LEVEL } else { level };
            return ([(own, 1.0 - share), (next, -share)], 2);
        }
    }
    // Coarse side: toward the switch edge where the next coarser level takes
    // over. The coarsest mesh fades into the billboard when one is available.
    let coarse_billboard = billboard && (is_billboard || level == cap);
    let coarse = if !is_billboard && level < cap {
        Some((level + 1, lod_switch[level]))
    } else if !is_billboard && level == cap && coarse_billboard {
        Some((BILLBOARD_LEVEL, billboard_size))
    } else {
        None
    };
    if let Some((next, threshold)) = coarse {
        let width = threshold * fade;
        let edge = threshold * (1.0 - margin);
        let share = ((edge + width - fraction) / width).clamp(0.0, 1.0);
        if share >= 1.0 {
            return ([(next, 1.0), (next, 0.0)], 1);
        }
        if share > 0.0 {
            return ([(level, 1.0 - share), (next, -share)], 2);
        }
    }
    (whole, 1)
}

/// The single-tree LOD preview's draw targets at a projected screen fraction:
/// the same dissolve band as the forest, centred on each switch size because
/// the preview keeps no hysteresis state. `level` is the hard-switch level,
/// `levels` the number of built LODs (1 to 4). Returns 1 or 2 `(level, signed
/// fade)` entries like [`lod_fade_targets`]; `lod_fade` 0 keeps the hard
/// switch.
pub fn single_lod_fade_targets(
    level: usize,
    fraction: f32,
    lod_switch: [f32; 3],
    levels: usize,
    lod_fade: f32,
) -> ([(usize, f32); 2], usize) {
    let count = levels.clamp(1, LOD_COUNT as usize);
    let level = level.min(count - 1);
    let whole = [(level, 1.0), (level, 0.0)];
    let fade = if lod_fade.is_finite() {
        lod_fade.clamp(0.0, LOD_FADE_MAX)
    } else {
        0.0
    };
    if fade <= 0.0 || count <= 1 || !fraction.is_finite() {
        return (whole, 1);
    }
    // The current level is the coarser of the two: blend to the finer level
    // (level - 1) as the fraction rises toward the switch size.
    if level > 0 {
        let threshold = lod_switch[level - 1];
        let width = threshold * fade;
        if width > 0.0 && fraction < threshold && fraction > threshold - width {
            let share = ((fraction - (threshold - width)) / (2.0 * width)).clamp(0.0, 1.0);
            if share > 0.0 {
                return ([(level, 1.0 - share), (level - 1, -share)], 2);
            }
        }
    }
    // The current level is the finer of the two: blend to the coarser level
    // (level + 1) as the fraction falls toward the switch size.
    if level + 1 < count {
        let threshold = lod_switch[level];
        let width = threshold * fade;
        if width > 0.0 && fraction >= threshold && fraction < threshold + width {
            let share = ((fraction - (threshold - width)) / (2.0 * width)).clamp(0.0, 1.0);
            if share < 1.0 {
                return ([(level, share), (level + 1, -(1.0 - share))], 2);
            }
        }
    }
    (whole, 1)
}

/// One instanced draw group: a species at one LOD, or one billboard view.
/// All trees of the group draw one shared mesh with their own instance data.
pub struct InstanceGroup {
    pub species: usize,
    /// LOD level 0 to 3, or `BILLBOARD_LEVEL` for crossed cards.
    pub level: usize,
    /// Billboard view index; 0 for a mesh LOD.
    pub view: usize,
    pub name: String,
    pub materials: Materials,
    pub card_texture: Option<image::RgbaImage>,
    /// Rest-pose bark with the roots merged in, so roots cost no extra call.
    pub bark: MeshData,
    pub leaves: MeshData,
    /// Billboard cards, when this is a billboard group.
    pub cards: MeshData,
    /// One entry per tree: transform, tint and wind place.
    pub instances: Vec<TreeInstance>,
    /// Parallel to `instances`: signed LOD crossfade weight of each tree, 1.0
    /// for a tree drawn whole. See [`GroupPlan::fades`].
    pub fades: Vec<f32>,
}

impl InstanceGroup {
    /// Draw calls this group costs: one for bark (with roots), one for
    /// leaves, one for billboard cards.
    pub fn draw_calls(&self) -> usize {
        usize::from(!self.bark.is_empty())
            + usize::from(!self.leaves.is_empty())
            + usize::from(!self.cards.is_empty())
    }

    pub fn instance_bytes(&self) -> usize {
        self.instances.len() * INSTANCE_BYTES
    }
}

/// What an instanced forest costs to draw, against one draw call per tree.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ForestPerfReport {
    pub trees: usize,
    pub species: usize,
    pub groups: usize,
    pub draw_calls: usize,
    pub draw_calls_one_per_tree: usize,
    pub instance_bytes: usize,
    pub counts: LodCounts,
}

impl ForestPerfReport {
    /// How many times fewer draw calls instancing costs.
    pub fn saved_factor(&self) -> f32 {
        if self.draw_calls == 0 {
            0.0
        } else {
            self.draw_calls_one_per_tree as f32 / self.draw_calls as f32
        }
    }
}

/// The outcome of one incremental rebuild: how many tiles were touched and how
/// many trees were built again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TileRebuild {
    pub tiles: usize,
    pub trees_rebuilt: usize,
    pub ms: f64,
    /// True when the change was wholesale and this pass rebuilt every tree.
    pub full_pass: bool,
}

/// Concatenate two meshes of the same tree, keeping every wind channel so the
/// merged bark still bends in the wind.
pub fn merge_meshes(a: &MeshData, b: &MeshData) -> MeshData {
    let mut out = a.clone();
    if b.is_empty() {
        return out;
    }
    let base = out.positions.len() as u32;
    out.positions.extend_from_slice(&b.positions);
    out.normals.extend_from_slice(&b.normals);
    out.uvs.extend_from_slice(&b.uvs);
    for index in 0..b.positions.len() {
        out.colors
            .push(b.colors.get(index).copied().unwrap_or([1.0; 3]));
        out.sway.push(b.sway.get(index).copied().unwrap_or(0.0));
        out.phase.push(b.phase.get(index).copied().unwrap_or(0.0));
        out.pivots
            .push(b.pivots.get(index).copied().unwrap_or([0.0; 3]));
        out.trunk.push(b.trunk.get(index).copied().unwrap_or(0.0));
        out.sway_response
            .push(b.sway_response.get(index).copied().unwrap_or(1.0));
        out.flutter_response
            .push(b.flutter_response.get(index).copied().unwrap_or(1.0));
        out.ao.push(b.ao.get(index).copied().unwrap_or(1.0));
    }
    out.indices
        .extend(b.indices.iter().map(|index| index + base));
    out
}

/// One species of a posed forest, ready to draw with its own materials.
pub struct SpeciesDraw {
    pub species: usize,
    pub name: String,
    pub materials: Materials,
    pub mesh: TreeMesh,
    pub cards: TreeMesh,
    pub card_texture: Option<image::RgbaImage>,
}

/// The instance turns a tree about Y, scales it and stands it on its ground
/// point. Normals are turned only, because the scale is the same on every axis.
pub fn compose(trees: &[ForestTree], meshes: &[TreeMesh], out: &mut TreeMesh) {
    out.bark.positions.clear();
    out.bark.normals.clear();
    out.bark.uvs.clear();
    out.bark.colors.clear();
    out.bark.indices.clear();
    out.bark.sway.clear();
    out.bark.phase.clear();
    out.bark.ao.clear();
    out.bark.pivots.clear();
    out.bark.trunk.clear();
    out.bark.sway_response.clear();
    out.bark.flutter_response.clear();
    out.roots.positions.clear();
    out.roots.normals.clear();
    out.roots.uvs.clear();
    out.roots.colors.clear();
    out.roots.indices.clear();
    out.roots.sway.clear();
    out.roots.phase.clear();
    out.roots.ao.clear();
    out.roots.pivots.clear();
    out.roots.trunk.clear();
    out.roots.sway_response.clear();
    out.roots.flutter_response.clear();
    out.leaves.positions.clear();
    out.leaves.normals.clear();
    out.leaves.uvs.clear();
    out.leaves.colors.clear();
    out.leaves.indices.clear();
    out.leaves.sway.clear();
    out.leaves.phase.clear();
    out.leaves.ao.clear();
    out.leaves.pivots.clear();
    out.leaves.trunk.clear();
    out.leaves.sway_response.clear();
    out.leaves.flutter_response.clear();

    for (tree, mesh) in trees.iter().zip(meshes) {
        append(&mut out.bark, &mesh.bark, &tree.instance);
        append(&mut out.roots, &mesh.roots, &tree.instance);
        append(&mut out.leaves, &mesh.leaves, &tree.instance);
    }
    out.bounds = Bounds::from_meshes(&[&out.bark, &out.roots, &out.leaves]);
}

fn append(target: &mut MeshData, source: &MeshData, instance: &TreeInstance) {
    if source.is_empty() {
        return;
    }
    let base = target.positions.len() as u32;
    let (sin, cos) = instance.rotation_degrees.to_radians().sin_cos();
    let scale = instance.scale;
    let origin = instance.origin();
    let tilted = instance.tilt_degrees[0].abs() > 1e-6 || instance.tilt_degrees[1].abs() > 1e-6;
    let rotation = tilted.then(|| {
        Quat::from_rotation_y(instance.rotation_degrees.to_radians())
            * Quat::from_rotation_x(instance.tilt_degrees[0].to_radians())
            * Quat::from_rotation_z(instance.tilt_degrees[1].to_radians())
    });
    let turn = |v: Vec3| match rotation {
        Some(rotation) => rotation * v,
        None => Vec3::new(v.x * cos + v.z * sin, v.y, -v.x * sin + v.z * cos),
    };
    target.positions.reserve(source.positions.len());
    for position in &source.positions {
        let point = turn(Vec3::from_array(*position)) * scale + origin;
        target.positions.push(point.to_array());
    }
    for normal in &source.normals {
        target
            .normals
            .push(turn(Vec3::from_array(*normal)).to_array());
    }
    target.colors.reserve(source.positions.len());
    for index in 0..source.positions.len() {
        target.ao.push(source.ao.get(index).copied().unwrap_or(1.0));
    }
    for index in 0..source.positions.len() {
        let color = source.colors.get(index).copied().unwrap_or([1.0; 3]);
        target.colors.push([
            color[0] * instance.tint[0],
            color[1] * instance.tint[1],
            color[2] * instance.tint[2],
        ]);
    }
    target.uvs.extend_from_slice(&source.uvs);
    target.sway.extend_from_slice(&source.sway);
    target.phase.extend_from_slice(&source.phase);
    for pivot in &source.pivots {
        let point = turn(Vec3::from_array(*pivot)) * scale + origin;
        target.pivots.push(point.to_array());
    }
    target.trunk.extend_from_slice(&source.trunk);
    for index in 0..source.positions.len() {
        target
            .sway_response
            .push(source.sway_response.get(index).copied().unwrap_or(1.0));
        target
            .flutter_response
            .push(source.flutter_response.get(index).copied().unwrap_or(1.0));
    }
    target.indices.reserve(source.indices.len());
    for index in &source.indices {
        target.indices.push(index + base);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_forest_keeps_every_instance_inside_its_ranges() {
        let forest = ForestParams {
            count: 40,
            seed: 12,
            ..ForestParams::default()
        };
        let list = instances(&forest);
        assert_eq!(list.len(), 40);
        for tree in &list {
            assert!(tree.scale >= forest.scale_min && tree.scale <= forest.scale_max);
            assert!(tree.rotation_degrees >= 0.0 && tree.rotation_degrees <= 360.0);
            assert!(tree.position[0].abs() <= forest.width * 0.5);
            assert!(tree.position[1].abs() <= forest.depth * 0.5);
        }
    }
}
