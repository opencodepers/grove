//! Plain JSON scene files with a version field.

use crate::graph::GraphDoc;
use crate::lod::LOD_COUNT;
use crate::model::{Materials, SCENE_VERSION, TreeParams, Wind};
use crate::species::{SeedMode, Variation};
use crate::tree::forest::{ForestParams, ForestVariation, SceneMode};
use crate::tree::season::{
    Season, SeasonLook, default_amount, default_blend_seconds, seasonal_leaf_density_for,
    seasonal_materials_for, seasonal_params, seasonal_snow,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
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
    /// GPU season blend amount for previews, 0 (the previous season) to 1
    /// (the settled season). Exports ignore it and write the settled season.
    #[serde(default = "default_amount")]
    pub season_blend: f32,
    /// Seconds a season change takes to animate in the viewport.
    #[serde(default = "default_blend_seconds")]
    pub season_blend_seconds: f32,
    /// The growth stage. Older scenes load as Mature, the unchanged output.
    #[serde(default)]
    pub stage: crate::tree::growth::GrowthStage,
    /// Blend from `stage` (0) to the next older stage (1).
    #[serde(default = "crate::tree::growth::default_blend")]
    pub stage_blend: f32,
    /// Forest stage spread, 0 for forest trees of one age and 1 for the full
    /// age range from the forest seed.
    #[serde(default)]
    pub stage_spread: f32,
    /// Age in years. When set, the age drives the stage and blend along the
    /// age curve; when missing the stored stage and blend are used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<f32>,
    /// The plant lifespan in years: the age at which it reaches Old.
    #[serde(default = "crate::tree::growth::default_lifespan")]
    pub lifespan: f32,
    /// How fast the plant moves through its life: 1 is the standard curve.
    #[serde(default = "crate::tree::growth::default_growth_rate")]
    pub growth_rate: f32,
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
    /// Ground props under the single tree: grass tufts around the base, plus
    /// rocks and stones. Older scenes load the default ground.
    #[serde(default)]
    pub ground_props: crate::tree::props::GroundProps,
    /// Name of the variation preset the scene was saved with, when one was
    /// applied. The variation values themselves live in `variation`, so a
    /// scene opens the same even without the preset file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variation_preset: Option<String>,
    /// Species library id the plant came from, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species_id: Option<String>,
    /// Species display name the plant came from, when known.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub species_name: String,
    /// Lighting and look: sun, sky, ambient fill, grade, shadow and fog. Old
    /// scenes load the default look.
    #[serde(default, skip_serializing_if = "crate::tree::look::Look::is_default")]
    pub look: crate::tree::look::Look,
    /// The morphology-neutral plant graph for the saved plant. Older scenes
    /// migrate it from their parameters on load; it is kept apart from render
    /// meshes and round-trips through this file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plant_graph: Option<crate::tree::plant_graph::PlantGraph>,
}

impl PartialEq for SceneFile {
    fn eq(&self, other: &Self) -> bool {
        // The plant graph is generated cache data kept apart from the scene
        // settings; compare it explicitly when needed.
        self.version == other.version
            && self.params == other.params
            && self.materials == other.materials
            && self.wind == other.wind
            && self.lod_count == other.lod_count
            && self.growth == other.growth
            && self.graph == other.graph
            && self.season == other.season
            && self.season_amount == other.season_amount
            && self.season_blend == other.season_blend
            && self.season_blend_seconds == other.season_blend_seconds
            && self.stage == other.stage
            && self.stage_blend == other.stage_blend
            && self.stage_spread == other.stage_spread
            && self.age == other.age
            && self.lifespan == other.lifespan
            && self.growth_rate == other.growth_rate
            && self.ao == other.ao
            && self.studio == other.studio
            && self.mode == other.mode
            && self.forest == other.forest
            && self.variation == other.variation
            && self.seed_mode == other.seed_mode
            && self.variation_index == other.variation_index
            && self.ground_props == other.ground_props
            && self.variation_preset == other.variation_preset
            && self.species_id == other.species_id
            && self.species_name == other.species_name
            && self.look == other.look
    }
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
            season_blend: default_amount(),
            season_blend_seconds: default_blend_seconds(),
            stage: crate::tree::growth::GrowthStage::Mature,
            stage_blend: 0.0,
            stage_spread: 0.0,
            age: None,
            lifespan: crate::tree::growth::default_lifespan(),
            growth_rate: crate::tree::growth::default_growth_rate(),
            ao: false,
            studio: crate::tree::studio::Studio::default(),
            mode: SceneMode::SingleTree,
            forest: ForestParams::default(),
            variation: Variation::none(),
            seed_mode: SeedMode::Fixed,
            variation_index: 0,
            ground_props: crate::tree::props::GroundProps::default(),
            variation_preset: None,
            species_id: None,
            species_name: String::new(),
            look: crate::tree::look::Look::default(),
            plant_graph: None,
        }
    }

    /// The generator settings for the individual this scene shows.
    pub fn individual_params(&self) -> TreeParams {
        self.variation
            .apply_individual(&self.params, self.seed_mode, self.variation_index)
    }

    /// The scene at the preview season blend: `season_amount` is scaled by
    /// `season_blend`, which is the CPU reference of the GPU blend (previous
    /// season to the settled one). Exports read `seasonal_materials` and
    /// `seasonal_params` directly, so they always write the settled season.
    pub fn preview_scene(&self) -> SceneFile {
        if !self.season_blend.is_finite() || self.season_blend >= 1.0 - 1e-4 {
            return self.clone();
        }
        let mut scene = self.clone();
        let t = self.season_blend.clamp(0.0, 1.0);
        scene.season_amount = (self.season_amount * t).clamp(0.0, 1.0);
        scene.forest.season_amount = (self.forest.season_amount * t).clamp(0.0, 1.0);
        scene.season_blend = 1.0;
        scene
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
        // Evergreen plants keep their dark needles through winter.
        seasonal.leaf_density = seasonal_leaf_density_for(
            params.leaf_density,
            self.season,
            self.season_amount,
            params.evergreen,
        );
        seasonal.snow_weight = params.snow.weight(self.season, self.season_amount);
        seasonal
    }

    /// The snow load weight the scene uses: the season's snow amount times
    /// the snow load slider, 0 in summer and 0 when the load is off.
    pub fn snow_weight(&self) -> f32 {
        self.params.snow.weight(self.season, self.season_amount)
    }

    /// The stage and blend this scene actually builds with: from the saved
    /// age when there is one, else the stored stage and blend.
    pub fn effective_stage(&self) -> (crate::tree::growth::GrowthStage, f32) {
        match self.age {
            Some(age) => {
                // The environment scales how fast this tree grows for its age:
                // a steep, dark slope gives a younger look at the same age.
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

    /// The scene age in years: the saved age, or the age of its stage and
    /// blend for its lifespan and growth rate.
    pub fn age_years(&self) -> f32 {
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

    /// The growth look at the scene's stage and blend amount, from its age
    /// when it has one.
    pub fn stage_look(&self) -> crate::tree::growth::GrowthLook {
        let (stage, blend) = self.effective_stage();
        stage.look_at(blend)
    }

    /// The generator settings with the growth stage applied, before season.
    pub fn stage_params(&self) -> TreeParams {
        let (stage, blend) = self.effective_stage();
        crate::tree::growth::stage_params(&self.individual_params(), stage, blend)
    }

    /// The generator settings for the individual this scene shows, with both
    /// the season's leaf density and the selected growth stage applied.
    pub fn effective_params(&self) -> TreeParams {
        let (stage, blend) = self.effective_stage();
        crate::tree::growth::stage_params(&self.seasonal_params(), stage, blend)
    }

    /// The materials with the per-plant leaf colour variation and then the
    /// season's leaf colour, bark colour and snow. The same colour shift is
    /// used by the viewport, the headless render and the exports, so every
    /// path shows the same individual.
    pub fn seasonal_materials(&self) -> Materials {
        let mut base = self.materials.clone();
        if self.variation.varies_colour() {
            base.leaf_color = self
                .variation
                .apply_leaf_colour(base.leaf_color, self.variation_index);
        }
        let mut tinted = seasonal_materials_for(
            &base,
            self.params.evergreen,
            self.season,
            self.season_amount,
        );
        tinted.snow_weight = self.snow_weight();
        tinted
    }

    /// A copy of the scene with the season applied to its materials and leaf
    /// density. Exporters write this copy, so the glTF, OBJ, LODs, billboards
    /// and atlases all show the same plant as the app.
    pub fn season_applied(&self) -> SceneFile {
        let mut scene = self.clone();
        scene.params.leaf_density = seasonal_leaf_density_for(
            self.params.leaf_density,
            self.season,
            self.season_amount,
            self.params.evergreen,
        );
        scene.params.snow_weight = self.snow_weight();
        scene.materials = self.seasonal_materials();
        scene
    }

    /// A copy of the scene with the season and the growth stage built into
    /// the single tree's parameters. Exporters write this copy, so the glTF,
    /// OBJ, LODs, billboards and atlases all show the same plant as the app.
    /// The stage fields are reset to Mature so nothing applies the stage twice.
    pub fn stage_applied(&self) -> SceneFile {
        let mut scene = self.season_applied();
        let (stage, blend) = self.effective_stage();
        let staged = crate::tree::growth::stage_params(&scene.params, stage, blend);
        scene.params = staged;
        scene.stage = crate::tree::growth::GrowthStage::Mature;
        scene.stage_blend = 0.0;
        scene.age = None;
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
        let mut synced = self.clone();
        synced.ensure_plant_graph()?;
        serde_json::to_string_pretty(&synced).map_err(|e| format!("Cannot write JSON: {e}"))
    }

    /// Build or validate the plant graph of this scene. Scenes saved before
    /// the graph existed get one generated from their parameters, so old
    /// files migrate without losing shape, materials or scene settings.
    pub fn ensure_plant_graph(&mut self) -> Result<(), String> {
        if let Some(graph) = self.plant_graph.take() {
            let migrated = graph.migrate()?;
            self.plant_graph = Some(migrated);
            return Ok(());
        }
        let params = self.stage_applied().params;
        let (stage, blend) = self.effective_stage();
        let growth_stage = match stage {
            crate::tree::growth::GrowthStage::Seedling
            | crate::tree::growth::GrowthStage::Sapling => {
                crate::tree::plant_graph::GrowthStage::Seedling
            }
            crate::tree::growth::GrowthStage::Young => crate::tree::plant_graph::GrowthStage::Young,
            crate::tree::growth::GrowthStage::Old => crate::tree::plant_graph::GrowthStage::Ancient,
            crate::tree::growth::GrowthStage::Mature => {
                crate::tree::plant_graph::GrowthStage::Mature
            }
        };
        let growth_state = crate::tree::plant_graph::GrowthState {
            growth: (self.growth.clamp(0.0, 1.0) + blend * 0.05).clamp(0.0, 1.0),
            stage: growth_stage,
            age: self.age.unwrap_or_else(|| {
                self.lifespan.max(1.0) * (0.15 + 0.7 * self.growth.clamp(0.0, 1.0))
            }),
            vigour: self.growth.clamp(0.0, 1.0).sqrt(),
            season: format!("{:?}", self.season).to_lowercase(),
        };
        let graph = crate::tree::plant_graph::build_plant_graph_with_growth(&params, growth_state);
        graph.validate()?;
        self.plant_graph = Some(graph);
        Ok(())
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("Cannot read scene JSON: {e}"))?;
        // A `forest.json` written beside a forest model has a `trees` list and
        // a `forest` block, but no scene `params`. Load it as a Forest scene so
        // opening the file replays its paint strokes and shows the same wood.
        if value.get("trees").is_some()
            && value.get("params").is_none()
            && let Some(forest_value) = value.get("forest")
        {
            let forest: ForestParams = serde_json::from_value(forest_value.clone())
                .map_err(|e| format!("Cannot read scene JSON: {e}"))?;
            let forest = forest.clamped();
            let mut scene = Self::new(
                TreeParams::default(),
                Materials::default(),
                Wind::default(),
                LOD_COUNT,
                1.0,
            );
            scene.mode = SceneMode::Forest;
            scene.season = forest.season;
            scene.season_amount = forest.season_amount;
            scene.stage = forest.stage;
            scene.stage_blend = forest.stage_blend;
            scene.stage_spread = forest.stage_spread;
            scene.age = forest.age;
            scene.lifespan = forest.lifespan;
            scene.growth_rate = forest.growth_rate;
            scene.forest = forest;
            scene.ensure_plant_graph()?;
            return Ok(scene);
        }
        let scene: Self =
            serde_json::from_value(value).map_err(|e| format!("Cannot read scene JSON: {e}"))?;
        // Version 1 scenes are single-tree scenes: the mode and the forest
        // values keep their defaults, so they load exactly as they did.
        if scene.version == 0 || scene.version > SCENE_VERSION {
            return Err(format!(
                "Scene version {} is not supported (this build reads version {}).",
                scene.version, SCENE_VERSION
            ));
        }
        let mut out = Self {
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
            season_blend: if scene.season_blend.is_finite() {
                scene.season_blend.clamp(0.0, 1.0)
            } else {
                1.0
            },
            season_blend_seconds: if scene.season_blend_seconds.is_finite() {
                scene.season_blend_seconds.clamp(0.0, 10.0)
            } else {
                default_blend_seconds()
            },
            stage: scene.stage,
            stage_blend: if scene.stage_blend.is_finite() {
                scene.stage_blend.clamp(0.0, 1.0)
            } else {
                0.0
            },
            stage_spread: if scene.stage_spread.is_finite() {
                scene.stage_spread.clamp(0.0, 1.0)
            } else {
                0.0
            },
            lifespan: crate::tree::growth::clamp_lifespan(scene.lifespan),
            growth_rate: crate::tree::growth::clamp_growth_rate(scene.growth_rate),
            age: scene.age.map(|age| {
                crate::tree::growth::clamp_age(
                    age,
                    crate::tree::growth::clamp_lifespan(scene.lifespan),
                )
            }),
            ao: scene.ao,
            studio: scene.studio,
            ground_props: scene.ground_props.clamped(),
            look: scene.look.clamped(),
            mode: scene.mode,
            forest: scene.forest.clamped(),
            variation: scene.variation.clamped(),
            seed_mode: scene.seed_mode,
            variation_index: scene.variation_index,
            variation_preset: scene.variation_preset,
            species_id: scene.species_id,
            species_name: scene.species_name,
            plant_graph: scene.plant_graph,
        };
        out.ensure_plant_graph()?;
        Ok(out)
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
