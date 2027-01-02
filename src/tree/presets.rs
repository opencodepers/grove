//! Eight built-in plant shapes, plus preset files for the user's own plants.

use crate::model::{Materials, PlantForm, TreeParams};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Version written into every `.preset.json` file.
pub const PRESET_VERSION: u32 = 1;

/// Surface material values a built-in preset brings for a natural look. A
/// preset without one leaves the live surface settings alone, so a preset the
/// user saved keeps whatever the materials already had.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PresetSurface {
    /// How much light passes through the leaves, 0 to 1.
    pub leaf_translucency: f32,
    /// Soft scatter on the shaded side of a leaf, 0 to 1.
    pub subsurface: f32,
    /// Bark ridge relief, 0 to 1.
    pub bark_bump: f32,
    /// Per-plant colour shift, 0 to 1.
    pub material_variation: f32,
}

#[derive(Clone, Debug)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub params: TreeParams,
    pub bark_color: [f32; 3],
    pub leaf_color: [f32; 3],
    /// Lifespan in years: the age at which the plant reaches Old.
    pub lifespan: f32,
    /// Growth rate: 1 is the standard age curve.
    pub growth_rate: f32,
    /// Surface material values for the preset's natural look, when it has
    /// some.
    pub surface: Option<PresetSurface>,
}

impl Preset {
    /// Copy the shape and colors into the live settings. Texture paths are
    /// left alone, so a texture the user loaded stays in place.
    pub fn apply(&self, params: &mut TreeParams, materials: &mut Materials) {
        *params = self.params.clamped();
        materials.bark_color = self.bark_color;
        materials.leaf_color = self.leaf_color;
        if let Some(surface) = self.surface {
            materials.leaf_translucency = surface.leaf_translucency.clamp(0.0, 1.0);
            materials.subsurface = surface.subsurface.clamp(0.0, 1.0);
            materials.bark_bump = surface.bark_bump.clamp(0.0, 1.0);
            materials.material_variation = surface.material_variation.clamp(0.0, 1.0);
            materials.material_seed = params.seed.max(1);
        }
    }
}

/// All eight built-in presets, in the order the panel shows them.
pub fn builtin_presets() -> Vec<Preset> {
    vec![
        oak(),
        pine(),
        birch(),
        palm(),
        bush(),
        grass(),
        fern(),
        dead_tree(),
    ]
}

pub fn find_builtin(id: &str) -> Option<Preset> {
    builtin_presets().into_iter().find(|p| p.id == id)
}

#[allow(clippy::too_many_arguments)]
fn preset(
    id: &'static str,
    name: &'static str,
    summary: &'static str,
    params: TreeParams,
    bark_color: [f32; 3],
    leaf_color: [f32; 3],
    lifespan: f32,
    growth_rate: f32,
) -> Preset {
    Preset {
        id,
        name,
        summary,
        params: params.clamped(),
        bark_color,
        leaf_color,
        lifespan,
        growth_rate,
        surface: None,
    }
}

fn oak() -> Preset {
    // The English oak: a short, thick trunk that breaks into heavy limbs, five
    // branch levels down to fine twigs, and a wide round crown of small,
    // dense leaves right out to the edge.
    let mut preset = preset(
        "oak",
        "English Oak",
        "Short thick trunk and a wide, heavy round crown of dense leaves.",
        TreeParams {
            seed: 11_212,
            trunk_height: 8.6,
            base_radius: 0.84,
            taper: 0.16,
            curve: 0.1,
            lean_degrees: 1.2,
            stems: 1,
            branch_count: 16,
            branch_start: 0.42,
            split_angle: 52.0,
            spread: 0.34,
            children_per_split: 3,
            length_ratio: 0.82,
            levels: 5,
            crown_taper: 0.18,
            branch_droop: 0.05,
            gnarl: 0.28,
            leaf_density: 1.0,
            leaf_size: 0.18,
            leaf_aspect: 0.78,
            leaf_shape_kind: crate::model::LeafShapeKind::Oak,
            leaf_fold_degrees: 16.0,
            leaf_stem: 0.0,
            leaf_roll_degrees: 40.0,
            leaf_pitch_degrees: 24.0,
            leaf_scale_variation: 0.3,
            leaf_tint_amount: 0.28,
            leaf_placement: crate::model::LeafPlacement::Mesh,
            leaf_count_per_meter: 21.0,
            leaf_offset: 0.03,
            leaf_spread: 0.5,
            radial_segments: 8,
            segments_per_branch: 4,
            level_overrides: vec![
                None,
                Some(crate::model::LevelParams {
                    count: 3,
                    angle: 52.0,
                    length: 0.82,
                    taper: 0.24,
                }),
                Some(crate::model::LevelParams {
                    count: 3,
                    angle: 50.0,
                    length: 0.78,
                    taper: 0.22,
                }),
                Some(crate::model::LevelParams {
                    count: 3,
                    angle: 46.0,
                    length: 0.7,
                    taper: 0.2,
                }),
                Some(crate::model::LevelParams {
                    count: 2,
                    angle: 42.0,
                    length: 0.62,
                    taper: 0.18,
                }),
            ],
            leaf_mesh: true,
            ..TreeParams::default()
        },
        [0.33, 0.27, 0.21],
        [0.17, 0.31, 0.07],
        400.0,
        1.0,
    );
    preset.surface = Some(PresetSurface {
        leaf_translucency: 0.45,
        subsurface: 0.55,
        bark_bump: 0.45,
        material_variation: 0.25,
    });
    preset
}

fn pine() -> Preset {
    preset(
        "pine",
        "Pine",
        "Tall narrow spire with short horizontal branches near the top.",
        TreeParams {
            seed: 33_001,
            trunk_height: 18.5,
            base_radius: 0.30,
            taper: 0.06,
            curve: 0.04,
            lean_degrees: 0.5,
            stems: 1,
            branch_count: 24,
            branch_start: 0.3,
            split_angle: 80.0,
            spread: 0.12,
            children_per_split: 0,
            length_ratio: 0.5,
            levels: 1,
            crown_taper: 0.72,
            branch_droop: 0.2,
            gnarl: 0.1,
            leaf_density: 1.0,
            leaf_size: 0.55,
            leaf_aspect: 0.07,
            radial_segments: 7,
            segments_per_branch: 5,
            level_overrides: Vec::new(),
            leaf_mesh: true,
            ..TreeParams::default()
        },
        [0.27, 0.19, 0.14],
        [0.16, 0.33, 0.18],
        300.0,
        0.9,
    )
}

fn birch() -> Preset {
    preset(
        "birch",
        "Birch",
        "Two slim pale trunks and a light, airy crown.",
        TreeParams {
            seed: 5_544,
            trunk_height: 10.5,
            base_radius: 0.19,
            taper: 0.28,
            curve: 0.22,
            lean_degrees: 4.0,
            stems: 2,
            branch_count: 9,
            branch_start: 0.32,
            split_angle: 38.0,
            spread: 0.45,
            children_per_split: 2,
            length_ratio: 0.62,
            levels: 4,
            crown_taper: 0.42,
            branch_droop: 0.25,
            gnarl: 0.22,
            leaf_density: 0.85,
            leaf_size: 0.16,
            leaf_aspect: 0.75,
            radial_segments: 8,
            segments_per_branch: 6,
            level_overrides: Vec::new(),
            leaf_mesh: true,
            ..TreeParams::default()
        },
        [0.76, 0.74, 0.68],
        [0.42, 0.62, 0.24],
        110.0,
        1.4,
    )
}

fn palm() -> Preset {
    preset(
        "palm",
        "Palm",
        "One tall trunk with a bare stem and a crown of large fronds.",
        TreeParams {
            form: PlantForm::Palm,
            seed: 7_711,
            trunk_height: 6.6,
            base_radius: 0.22,
            taper: 0.72,
            curve: 0.28,
            lean_degrees: 5.0,
            stems: 1,
            spread: 0.35,
            branch_droop: 0.8,
            gnarl: 0.25,
            leaf_density: 0.8,
            leaf_size: 0.62,
            leaf_aspect: 0.16,
            radial_segments: 10,
            segments_per_branch: 11,
            ..TreeParams::default()
        },
        [0.55, 0.47, 0.36],
        [0.26, 0.52, 0.18],
        70.0,
        1.2,
    )
}

fn bush() -> Preset {
    preset(
        "bush",
        "Bush",
        "A low clump of stems with foliage almost to the ground.",
        TreeParams {
            form: PlantForm::Bush,
            seed: 9_020,
            trunk_height: 1.5,
            base_radius: 0.05,
            taper: 0.15,
            curve: 0.2,
            lean_degrees: 2.0,
            stems: 5,
            spread: 0.8,
            branch_droop: 0.3,
            gnarl: 0.4,
            leaf_density: 0.9,
            leaf_size: 0.1,
            leaf_aspect: 0.7,
            radial_segments: 6,
            segments_per_branch: 5,
            ..TreeParams::default()
        },
        [0.30, 0.24, 0.18],
        [0.18, 0.40, 0.15],
        40.0,
        1.3,
    )
}

fn grass() -> Preset {
    preset(
        "grass",
        "Grass tuft",
        "Many thin curved blades from one point, light enough to scatter by the hundred.",
        TreeParams {
            form: PlantForm::Grass,
            seed: 4_242,
            trunk_height: 1.0,
            base_radius: 0.04,
            taper: 0.9,
            curve: 0.15,
            lean_degrees: 2.0,
            stems: 1,
            spread: 0.6,
            branch_droop: 0.55,
            gnarl: 0.3,
            leaf_density: 0.75,
            leaf_size: 0.55,
            leaf_aspect: 0.16,
            radial_segments: 5,
            segments_per_branch: 6,
            ..TreeParams::default()
        },
        [0.20, 0.27, 0.13],
        [0.36, 0.58, 0.20],
        3.0,
        1.5,
    )
}

fn fern() -> Preset {
    preset(
        "fern",
        "Fern",
        "Arching fronds with small leaflets rising from one root point.",
        TreeParams {
            form: PlantForm::Fern,
            seed: 5_151,
            trunk_height: 1.0,
            base_radius: 0.04,
            taper: 0.6,
            curve: 0.2,
            lean_degrees: 2.0,
            stems: 1,
            spread: 0.4,
            branch_droop: 0.55,
            gnarl: 0.3,
            leaf_density: 0.82,
            leaf_size: 0.15,
            leaf_aspect: 0.24,
            radial_segments: 5,
            segments_per_branch: 8,
            ..TreeParams::default()
        },
        [0.23, 0.31, 0.15],
        [0.24, 0.52, 0.20],
        8.0,
        1.4,
    )
}

fn dead_tree() -> Preset {
    preset(
        "dead",
        "Dead tree",
        "Bare, crooked trunk and limbs with no leaves at all.",
        TreeParams {
            seed: 6_666,
            trunk_height: 8.2,
            base_radius: 0.46,
            taper: 0.28,
            curve: 0.5,
            lean_degrees: 4.0,
            stems: 1,
            branch_count: 15,
            branch_start: 0.2,
            split_angle: 52.0,
            spread: 0.9,
            children_per_split: 2,
            length_ratio: 0.7,
            levels: 4,
            crown_taper: 0.1,
            branch_droop: 0.3,
            gnarl: 1.0,
            leaf_density: 0.0,
            leaf_size: 0.15,
            leaf_aspect: 1.0,
            radial_segments: 8,
            segments_per_branch: 7,
            level_overrides: Vec::new(),
            leaf_mesh: true,
            ..TreeParams::default()
        },
        [0.36, 0.32, 0.27],
        [0.30, 0.45, 0.20],
        250.0,
        0.8,
    )
}

/// A tree shape saved by the user. It holds the parameters and the two colors;
/// texture paths are not saved, so a preset never points at a missing image.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PresetFile {
    pub version: u32,
    pub name: String,
    pub params: TreeParams,
    pub bark_color: [f32; 3],
    pub leaf_color: [f32; 3],
    /// Lifespan in years: the age at which the plant reaches Old.
    #[serde(default = "crate::tree::growth::default_lifespan")]
    pub lifespan: f32,
    /// Growth rate: 1 is the standard age curve.
    #[serde(default = "crate::tree::growth::default_growth_rate")]
    pub growth_rate: f32,
    /// Age in years. When missing the stage and blend are used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<f32>,
    /// Node shader graphs saved with the preset. Old files load with no
    /// shader graphs.
    #[serde(
        default,
        skip_serializing_if = "crate::tree::shader::ShaderSet::is_empty"
    )]
    pub shaders: crate::tree::shader::ShaderSet,
    /// Plant graph for the preset. Older presets migrate it from `params`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plant_graph: Option<crate::tree::plant_graph::PlantGraph>,
}

impl PartialEq for PresetFile {
    fn eq(&self, other: &Self) -> bool {
        // The plant graph is a generated cache; compare it explicitly.
        self.version == other.version
            && self.name == other.name
            && self.params == other.params
            && self.bark_color == other.bark_color
            && self.leaf_color == other.leaf_color
            && self.lifespan == other.lifespan
            && self.growth_rate == other.growth_rate
            && self.age == other.age
            && self.shaders == other.shaders
    }
}

impl PresetFile {
    pub fn from_tree(name: impl Into<String>, params: TreeParams, materials: &Materials) -> Self {
        Self {
            version: PRESET_VERSION,
            name: name.into(),
            params: params.clamped(),
            bark_color: materials.bark_color,
            leaf_color: materials.leaf_color,
            lifespan: crate::tree::growth::default_lifespan(),
            growth_rate: crate::tree::growth::default_growth_rate(),
            age: None,
            shaders: materials.shaders.clone(),
            plant_graph: None,
        }
    }

    /// Set the lifespan, growth rate and age saved with the preset.
    pub fn with_age_details(mut self, lifespan: f32, growth_rate: f32, age: Option<f32>) -> Self {
        self.lifespan = crate::tree::growth::clamp_lifespan(lifespan);
        self.growth_rate = crate::tree::growth::clamp_growth_rate(growth_rate);
        self.age = age.map(|age| crate::tree::growth::clamp_age(age, self.lifespan));
        self
    }

    pub fn to_json(&self) -> Result<String, String> {
        let mut synced = self.clone();
        synced.ensure_plant_graph()?;
        serde_json::to_string_pretty(&synced).map_err(|e| format!("Cannot write JSON: {e}"))
    }

    /// Build or validate the preset's plant graph. Old presets migrate one
    /// from their generator settings.
    pub fn ensure_plant_graph(&mut self) -> Result<(), String> {
        if let Some(graph) = self.plant_graph.take() {
            self.plant_graph = Some(graph.migrate()?);
            return Ok(());
        }
        let params = self.params.clamped();
        let growth = crate::tree::plant_graph::growth_state_for(&params, 1.0);
        let graph = crate::tree::plant_graph::build_plant_graph_with_growth(&params, growth);
        graph.validate()?;
        self.plant_graph = Some(graph);
        Ok(())
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let preset: Self =
            serde_json::from_str(text).map_err(|e| format!("Cannot read preset JSON: {e}"))?;
        if preset.version != PRESET_VERSION {
            return Err(format!(
                "Preset version {} is not supported (this build reads version {}).",
                preset.version, PRESET_VERSION
            ));
        }
        let lifespan = crate::tree::growth::clamp_lifespan(preset.lifespan);
        let mut out = Self {
            params: preset.params.clamped(),
            lifespan,
            growth_rate: crate::tree::growth::clamp_growth_rate(preset.growth_rate),
            age: preset
                .age
                .map(|age| crate::tree::growth::clamp_age(age, lifespan)),
            ..preset
        };
        out.ensure_plant_graph()?;
        Ok(out)
    }

    /// Apply the shape and colors. Texture paths stay as they are.
    pub fn apply(&self, params: &mut TreeParams, materials: &mut Materials) {
        *params = self.params.clamped();
        materials.bark_color = self.bark_color;
        materials.leaf_color = self.leaf_color;
        materials.shaders = self.shaders.clone();
    }
}

pub fn save_preset_file(path: &Path, preset: &PresetFile) -> Result<(), String> {
    let json = preset.to_json()?;
    fs::write(path, json).map_err(|e| format!("Cannot write {}: {e}", path.display()))
}

pub fn load_preset_file(path: &Path) -> Result<PresetFile, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    PresetFile::from_json(&text).map_err(|e| format!("{}: {e}", path.display()))
}
