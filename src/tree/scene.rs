//! Plain JSON scene files with a version field.

use crate::graph::GraphDoc;
use crate::lod::LOD_COUNT;
use crate::model::{Materials, SCENE_VERSION, TreeParams, Wind};
use crate::species::{SeedMode, Variation};
use crate::tree::forest::{ForestParams, ForestVariation, SceneMode};
use crate::tree::season::{
    Season, SeasonLook, default_amount, seasonal_leaf_density, seasonal_materials, seasonal_params,
    seasonal_snow,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneFile {
    pub version: u32,
    pub params: TreeParams,
    pub materials: Materials,
    #[serde(default)]
    pub wind: Wind,
    #[serde(default = "default_lod_count")]
    pub lod_count: u32,
    /// 0 is a sapling, 1 is the full tree. Older scenes load as 1.
    #[serde(default = "default_growth")]
    pub growth: f32,
    /// The node graph: tiles, links, places and per-node settings. A scene
    /// without one gets the graph that matches its parameters.
    #[serde(default)]
    pub graph: Option<GraphDoc>,
    /// The season. Older scenes load as Summer.
    #[serde(default)]
    pub season: Season,
    /// Blend amount between the previous season (0) and `season` (1).
    #[serde(default = "default_amount")]
    pub season_amount: f32,
    /// The ambient occlusion switch. Older scenes load with it off.
    #[serde(default)]
    pub ao: bool,
    /// The studio pages: material sets, leaf meshes, masks, displacements and
    /// rules. An older scene loads with the defaults.
    #[serde(default)]
    pub studio: crate::tree::studio::Studio,
    /// Single tree or Forest. A version 1 scene loads as Single tree.
    #[serde(default)]
    pub mode: SceneMode,
    /// The Forest mode values. They are saved with every scene, so switching
    /// back to Forest gives the same forest again.
    #[serde(default)]
    pub forest: ForestParams,
    /// The species variation ranges saved with the scene. Older scenes have
    /// none, so they load as zero ranges with a fixed seed.
    #[serde(default)]
    pub variation: Variation,
    /// Fixed keeps one seed for the plant; Random gives each individual its
    /// own seed derived from the base seed, the variation seed and the index.
    #[serde(default)]
    pub seed_mode: SeedMode,
    /// The individual plant index the scene shows. In Forest mode it is the
    /// forest individual offset.
    #[serde(default)]
    pub variation_index: u64,
}

fn default_lod_count() -> u32 {
    LOD_COUNT
}

fn default_growth() -> f32 {
    1.0
}

impl SceneFile {
    pub fn new(
        params: TreeParams,
        materials: Materials,
        wind: Wind,
        lod_count: u32,
        growth: f32,
    ) -> Self {
        Self {
            version: SCENE_VERSION,
            params,
            materials,
            wind: wind.clamped(),
            lod_count: lod_count.clamp(1, LOD_COUNT),
            growth: growth.clamp(0.0, 1.0),
            graph: None,
            season: Season::default(),
            season_amount: default_amount(),
            ao: false,
            studio: crate::tree::studio::Studio::default(),
            mode: SceneMode::SingleTree,
            forest: ForestParams::default(),
            variation: Variation::none(),
            seed_mode: SeedMode::Fixed,
            variation_index: 0,
        }
    }

    /// The generator settings for the individual this scene shows.
    pub fn individual_params(&self) -> TreeParams {
        self.variation
            .apply_individual(&self.params, self.seed_mode, self.variation_index)
    }

    /// The season look at the scene's blend amount.
    pub fn season_look(&self) -> SeasonLook {
        self.season.look_at(self.season_amount)
    }

    /// True when the season leaves the base colours and density unchanged.
    pub fn season_is_neutral(&self) -> bool {
        self.season == Season::Summer && self.season_amount >= 1.0
    }

    /// The generator settings for the individual this scene shows, with the
    /// season's leaf density applied.
    pub fn seasonal_params(&self) -> TreeParams {
        let params = self.individual_params();
        let mut seasonal = params.clone();
        seasonal.leaf_density =
            seasonal_leaf_density(params.leaf_density, self.season, self.season_amount);
        seasonal
    }

    /// The materials with the season's leaf colour, bark colour and snow.
    pub fn seasonal_materials(&self) -> Materials {
        seasonal_materials(&self.materials, self.season, self.season_amount)
    }

    /// A copy of the scene with the season applied to its materials and leaf
    /// density. Exporters write this copy, so the glTF, OBJ, LODs, billboards
    /// and atlases all show the same plant as the app.
    pub fn season_applied(&self) -> SceneFile {
        let mut scene = self.clone();
        scene.params.leaf_density =
            seasonal_leaf_density(self.params.leaf_density, self.season, self.season_amount);
        scene.materials = self.seasonal_materials();
        scene
    }

    /// The snow or frost amount at the scene's blend amount.
    pub fn seasonal_snow(&self) -> f32 {
        seasonal_snow(self.season, self.season_amount)
    }

    /// The generator settings for one forest species with the season applied.
    pub fn seasonal_forest_params(&self) -> TreeParams {
        seasonal_params(&self.params, self.season, self.season_amount)
    }

    /// The forest variation: the same ranges and seed mode, with the scene's
    /// individual index as the forest offset.
    pub fn forest_variation(&self) -> ForestVariation {
        ForestVariation {
            variation: self.variation,
            seed_mode: self.seed_mode,
            individual_offset: self.variation_index,
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("Cannot write JSON: {e}"))
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let scene: Self =
            serde_json::from_str(text).map_err(|e| format!("Cannot read scene JSON: {e}"))?;
        // Version 1 scenes are single-tree scenes: the mode and the forest
        // values keep their defaults, so they load exactly as they did.
        if scene.version == 0 || scene.version > SCENE_VERSION {
            return Err(format!(
                "Scene version {} is not supported (this build reads version {}).",
                scene.version, SCENE_VERSION
            ));
        }
        Ok(Self {
            version: SCENE_VERSION,
            params: scene.params.clamped(),
            materials: scene.materials,
            wind: scene.wind.clamped(),
            lod_count: scene.lod_count.clamp(1, LOD_COUNT),
            growth: scene.growth.clamp(0.0, 1.0),
            graph: scene.graph,
            season: scene.season,
            season_amount: if scene.season_amount.is_finite() {
                scene.season_amount.clamp(0.0, 1.0)
            } else {
                1.0
            },
            ao: scene.ao,
            studio: scene.studio,
            mode: scene.mode,
            forest: scene.forest.clamped(),
            variation: scene.variation.clamped(),
            seed_mode: scene.seed_mode,
            variation_index: scene.variation_index,
        })
    }
}

pub fn load_scene(path: &Path) -> Result<SceneFile, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    SceneFile::from_json(&text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn save_scene(path: &Path, scene: &SceneFile) -> Result<(), String> {
    let json = scene.to_json()?;
    fs::write(path, json).map_err(|e| format!("Cannot write {}: {e}", path.display()))
}
