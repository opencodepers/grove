//! Eight built-in plant shapes, plus preset files for the user's own plants.

use crate::model::{Materials, PlantForm, TreeParams};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Version written into every `.preset.json` file.
pub const PRESET_VERSION: u32 = 1;

#[derive(Clone, Debug)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub params: TreeParams,
    pub bark_color: [f32; 3],
    pub leaf_color: [f32; 3],
}

impl Preset {
    /// Copy the shape and colors into the live settings. Texture paths are
    /// left alone, so a texture the user loaded stays in place.
    pub fn apply(&self, params: &mut TreeParams, materials: &mut Materials) {
        *params = self.params.clamped();
        materials.bark_color = self.bark_color;
        materials.leaf_color = self.leaf_color;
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

fn preset(
    id: &'static str,
    name: &'static str,
    summary: &'static str,
    params: TreeParams,
    bark_color: [f32; 3],
    leaf_color: [f32; 3],
) -> Preset {
    Preset {
        id,
        name,
        summary,
        params: params.clamped(),
        bark_color,
        leaf_color,
    }
}

fn oak() -> Preset {
    preset(
        "oak",
        "Oak",
        "Short thick trunk and a wide, heavy round crown.",
        TreeParams {
            seed: 11_204,
            trunk_height: 6.8,
            base_radius: 0.46,
            taper: 0.12,
            curve: 0.12,
            lean_degrees: 1.5,
            stems: 1,
            branch_count: 11,
            branch_start: 0.25,
            split_angle: 58.0,
            spread: 0.55,
            children_per_split: 2,
            length_ratio: 0.72,
            levels: 4,
            crown_taper: 0.35,
            branch_droop: 0.25,
            gnarl: 0.35,
            leaf_density: 1.0,
            leaf_size: 0.2,
            leaf_aspect: 0.9,
            radial_segments: 9,
            segments_per_branch: 6,
            level_overrides: Vec::new(),
            leaf_mesh: true,
            ..TreeParams::default()
        },
        [0.30, 0.22, 0.16],
        [0.28, 0.49, 0.20],
    )
}

fn pine() -> Preset {
    preset(
        "pine",
        "Pine",
        "Tall narrow spire with short horizontal branches near the top.",
        TreeParams {
            seed: 33_001,
            trunk_height: 14.0,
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
        [0.30, 0.52, 0.20],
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
    )
}

/// A tree shape saved by the user. It holds the parameters and the two colors;
/// texture paths are not saved, so a preset never points at a missing image.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PresetFile {
    pub version: u32,
    pub name: String,
    pub params: TreeParams,
    pub bark_color: [f32; 3],
    pub leaf_color: [f32; 3],
}

impl PresetFile {
    pub fn from_tree(name: impl Into<String>, params: TreeParams, materials: &Materials) -> Self {
        Self {
            version: PRESET_VERSION,
            name: name.into(),
            params: params.clamped(),
            bark_color: materials.bark_color,
            leaf_color: materials.leaf_color,
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("Cannot write JSON: {e}"))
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
        Ok(Self {
            params: preset.params.clamped(),
            ..preset
        })
    }

    /// Apply the shape and colors. Texture paths stay as they are.
    pub fn apply(&self, params: &mut TreeParams, materials: &mut Materials) {
        *params = self.params.clamped();
        materials.bark_color = self.bark_color;
        materials.leaf_color = self.leaf_color;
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
