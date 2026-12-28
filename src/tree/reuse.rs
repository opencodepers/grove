//! Reusable presets: one versioned JSON format for a plant, a forest or a
//! whole project. Every preset embeds the species it needs, so a preset opens
//! the same way on another machine.
//!
//! Kinds:
//! - `plant`: one plant species, its materials and leaf settings.
//! - `forest`: a species list with shares, density, spacing and clusters.
//! - `project`: a full scene, plant or forest, plus the camera.
//!
//! Old species files and old `.preset.json` plant files still load. They are
//! converted to a plant preset on read.

use crate::camera::OrbitCamera;
use crate::lod::LOD_COUNT;
use crate::model::{Materials, Wind};
use crate::presets::{self, PresetFile};
use crate::scene::SceneFile;
use crate::species::{SpeciesFile, Variation};
use crate::tree::forest::{ForestParams, ForestSpecies, SceneMode};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Version written into every new preset file.
pub const SETUP_VERSION: u32 = 1;
/// Folder the desktop app uses for saved presets.
pub const PRESET_DIR: &str = "grove_presets";

/// The three kinds of reusable preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetKind {
    /// One plant species.
    Plant,
    /// A species list and the forest settings.
    Forest,
    /// A full scene, plant or forest, plus the camera.
    Project,
}

impl PresetKind {
    pub fn label(self) -> &'static str {
        match self {
            PresetKind::Plant => "Plant",
            PresetKind::Forest => "Forest",
            PresetKind::Project => "Project",
        }
    }
}

/// The camera saved in a project preset.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PresetCamera {
    pub target: [f32; 3],
    pub distance: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub fov_degrees: f32,
}

impl Default for PresetCamera {
    fn default() -> Self {
        Self::from_camera(&OrbitCamera::default())
    }
}

impl PresetCamera {
    pub fn from_camera(camera: &OrbitCamera) -> Self {
        Self {
            target: camera.target.to_array(),
            distance: camera.distance,
            yaw: camera.yaw,
            pitch: camera.pitch,
            fov_degrees: camera.fov_degrees,
        }
    }

    pub fn to_camera(self) -> OrbitCamera {
        OrbitCamera {
            target: Vec3::from_array(self.target),
            distance: self.distance.clamp(0.4, 200.0),
            yaw: self.yaw,
            pitch: self.pitch.clamp(-1.45, 1.45),
            fov_degrees: self.fov_degrees.clamp(10.0, 100.0),
        }
    }
}

/// One reusable preset. A single format carries every kind; fields that do
/// not apply to a kind stay empty.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SetupPreset {
    /// Format version. Missing or older versions are accepted and upgraded.
    pub version: u32,
    /// What the preset holds: plant, forest or project.
    pub kind: PresetKind,
    /// Display name shown in the library.
    pub name: String,
    /// Optional one-line description.
    pub description: String,
    /// Plant kind: one species. Forest kind: the species list with shares.
    /// Each entry embeds its full species definition.
    pub species: Vec<ForestSpecies>,
    /// Forest kind: density, spacing, clusters and the other forest values.
    pub forest: Option<ForestParams>,
    /// Project kind: the complete scene.
    pub scene: Option<SceneFile>,
    /// Project kind: the saved camera.
    pub camera: Option<PresetCamera>,
}

impl Default for SetupPreset {
    fn default() -> Self {
        Self {
            version: SETUP_VERSION,
            kind: PresetKind::Plant,
            name: "Untitled preset".to_owned(),
            description: String::new(),
            species: Vec::new(),
            forest: None,
            scene: None,
            camera: None,
        }
    }
}

impl SetupPreset {
    /// A plant preset from one species file. The species data is embedded.
    pub fn from_species(name: impl Into<String>, species: SpeciesFile) -> Self {
        let name = tidy_name(name.into());
        let mut entry = ForestSpecies::from_definition(species, 1.0);
        entry.name = name.clone();
        Self {
            version: SETUP_VERSION,
            kind: PresetKind::Plant,
            name,
            description: "One plant species with its own materials and leaf settings.".to_owned(),
            species: vec![entry],
            forest: None,
            scene: None,
            camera: None,
        }
    }

    /// A forest preset. `current` is the plant on screen; an entry with no
    /// file path uses a copy of it. Entries with a file path load that file
    /// once and embed it, so the preset needs no files later.
    pub fn from_forest(
        name: impl Into<String>,
        forest: &ForestParams,
        current: &SpeciesFile,
    ) -> Self {
        let name = tidy_name(name.into());
        let forest = forest.clamped();
        let mut species: Vec<ForestSpecies> = forest
            .species
            .iter()
            .map(|entry| {
                let mut entry = entry.clamped();
                let definition = embedded_species(entry.definition.as_ref(), &entry, current);
                if let Some(definition) = &definition {
                    if entry.name.trim().is_empty() {
                        entry.name = definition.name.clone();
                    }
                    entry.definition = definition.clone().into();
                }
                entry
            })
            .collect();
        if species.is_empty() {
            let mut entry = ForestSpecies::from_definition(current.clone(), 1.0);
            entry.name = current.name.clone();
            species.push(entry);
        }
        let mut settings = forest;
        settings.species.clear();
        Self {
            version: SETUP_VERSION,
            kind: PresetKind::Forest,
            name: name.clone(),
            description: "A mixed forest with shares, density, spacing and clusters.".to_owned(),
            species,
            forest: Some(settings),
            scene: None,
            camera: None,
        }
    }

    /// A project preset from a full scene and the current camera. Forest
    /// species are embedded, so the project opens without its old files.
    pub fn from_project(name: impl Into<String>, scene: &SceneFile, camera: &OrbitCamera) -> Self {
        let name = tidy_name(name.into());
        let mut scene = scene.clone();
        scene.version = crate::model::SCENE_VERSION;
        let current = SpeciesFile::from_plant_with_variation(
            scene.params.form.label(),
            &scene.params,
            &scene.materials,
            scene.seed_mode,
            scene.variation,
        )
        .with_season(scene.season, scene.season_amount)
        .with_stage(scene.stage, scene.stage_blend)
        .with_lifespan(scene.lifespan)
        .with_growth_rate(scene.growth_rate)
        .with_age_state(scene.age);
        if !scene.forest.species.is_empty() {
            scene.forest.species = scene
                .forest
                .species
                .iter()
                .map(|entry| {
                    let mut entry = entry.clamped();
                    if entry.definition.is_none() {
                        let definition = embedded_species(None, &entry, &current);
                        if let Some(definition) = &definition {
                            if entry.name.trim().is_empty() {
                                entry.name = definition.name.clone();
                            }
                            entry.definition = Some(definition.clone());
                        }
                    }
                    entry
                })
                .collect();
        } else if scene.mode == SceneMode::Forest {
            let mut entry = ForestSpecies::from_definition(current, 1.0);
            entry.name = scene
                .forest
                .species
                .first()
                .map(|entry| entry.label("Current tree"))
                .unwrap_or_else(|| "Current tree".to_owned());
            scene.forest.species = vec![entry];
        }
        scene.forest = scene.forest.clamped();
        Self {
            version: SETUP_VERSION,
            kind: PresetKind::Project,
            name: name.clone(),
            description: "A complete scene with materials, leaf settings, seeds and camera."
                .to_owned(),
            species: Vec::new(),
            forest: None,
            scene: Some(scene),
            camera: Some(PresetCamera::from_camera(camera)),
        }
    }

    /// The kind as shown in the list, with a short summary of what is inside.
    pub fn summary(&self) -> String {
        match self.kind {
            PresetKind::Plant => {
                let species = self
                    .species
                    .first()
                    .and_then(|entry| entry.definition.as_ref())
                    .map(|file| file.name.clone())
                    .or_else(|| self.species.first().map(|entry| entry.label("Plant")))
                    .unwrap_or_else(|| "Plant".to_owned());
                format!("Plant · {species}")
            }
            PresetKind::Forest => {
                let species = if self.species.is_empty() {
                    0
                } else {
                    self.species.len()
                };
                let count = self
                    .forest
                    .as_ref()
                    .map(|forest| forest.resolved_count())
                    .unwrap_or(0);
                format!("Forest · {species} species · {count} trees")
            }
            PresetKind::Project => {
                let mode = self
                    .scene
                    .as_ref()
                    .map(|scene| scene.mode.label())
                    .unwrap_or("Scene");
                let species = self
                    .scene
                    .as_ref()
                    .map(|scene| scene.forest.species.len())
                    .unwrap_or(0);
                if species > 1 {
                    format!("Project · {mode} · {species} species")
                } else {
                    format!("Project · {mode}")
                }
            }
        }
    }

    /// Build the live scene this preset describes.
    pub fn to_scene(&self) -> Result<SceneFile, String> {
        match self.kind {
            PresetKind::Plant => {
                let entry = self
                    .species
                    .first()
                    .ok_or("This plant preset has no species.")?;
                let file = entry
                    .definition
                    .as_ref()
                    .ok_or("This plant preset has no embedded species.")?;
                let mut scene = SceneFile::new(
                    file.params(),
                    file.materials.clone(),
                    Wind::default(),
                    LOD_COUNT,
                    1.0,
                );
                scene.season = file.season;
                scene.season_amount = file.season_amount;
                scene.stage = file.stage;
                scene.stage_blend = file.stage_blend;
                scene.age = file.age;
                scene.lifespan = file.lifespan;
                scene.growth_rate = file.growth_rate;
                scene.variation = file.variation;
                scene.seed_mode = file.seed.mode;
                Ok(scene)
            }
            PresetKind::Forest => {
                let first = self
                    .species
                    .iter()
                    .find_map(|entry| entry.definition.as_ref())
                    .ok_or("This forest preset has no embedded species.")?;
                let mut scene = SceneFile::new(
                    first.params(),
                    first.materials.clone(),
                    Wind::default(),
                    LOD_COUNT,
                    1.0,
                );
                scene.variation = first.variation;
                scene.seed_mode = first.seed.mode;
                scene.mode = SceneMode::Forest;
                let mut forest = self.forest.clone().unwrap_or_default();
                forest.species = self.species.clone();
                let forest = forest.clamped();
                scene.season = forest.season;
                scene.season_amount = forest.season_amount;
                scene.stage = forest.stage;
                scene.stage_blend = forest.stage_blend;
                scene.stage_spread = forest.stage_spread;
                scene.age = forest.age;
                scene.lifespan = forest.lifespan;
                scene.growth_rate = forest.growth_rate;
                scene.forest = forest;
                Ok(scene)
            }
            PresetKind::Project => {
                let mut scene = self
                    .scene
                    .clone()
                    .ok_or("This project preset has no scene.")?;
                scene.version = crate::model::SCENE_VERSION;
                scene = SceneFile::from_json(
                    &serde_json::to_string(&scene)
                        .map_err(|e| format!("Cannot write scene JSON: {e}"))?,
                )?;
                Ok(scene)
            }
        }
    }

    /// The saved camera, when this is a project preset.
    pub fn camera(&self) -> Option<OrbitCamera> {
        self.camera.map(PresetCamera::to_camera)
    }

    /// Pretty JSON with a closing newline.
    pub fn to_json(&self) -> Result<String, String> {
        let mut json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Cannot write preset JSON: {e}"))?;
        json.push('\n');
        Ok(json)
    }

    /// Read a preset from JSON. Version 0 and 1 load; newer versions fail with
    /// a clear line. Missing fields take their defaults.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let preset: Self =
            serde_json::from_str(text).map_err(|e| format!("Cannot read preset JSON: {e}"))?;
        if preset.version > SETUP_VERSION {
            return Err(format!(
                "Preset version {} is not supported (this build reads version {}).",
                preset.version, SETUP_VERSION
            ));
        }
        Ok(preset.clamped())
    }

    /// Clamp every value and make sure the kind has the fields it needs.
    pub fn clamped(mut self) -> Self {
        self.version = SETUP_VERSION;
        self.name = tidy_name(self.name);
        self.species = self.species.iter().map(|entry| entry.clamped()).collect();
        self.forest = self.forest.map(|forest| {
            let mut forest = forest.clamped();
            forest.species.clear();
            forest
        });
        if let Some(scene) = &mut self.scene {
            scene.version = crate::model::SCENE_VERSION;
            scene.params = scene.params.clamped();
            scene.wind = scene.wind.clamped();
            scene.lod_count = scene.lod_count.clamp(1, LOD_COUNT);
            scene.growth = scene.growth.clamp(0.0, 1.0);
            scene.season_amount = if scene.season_amount.is_finite() {
                scene.season_amount.clamp(0.0, 1.0)
            } else {
                1.0
            };
            scene.stage_blend = if scene.stage_blend.is_finite() {
                scene.stage_blend.clamp(0.0, 1.0)
            } else {
                0.0
            };
            scene.stage_spread = if scene.stage_spread.is_finite() {
                scene.stage_spread.clamp(0.0, 1.0)
            } else {
                0.0
            };
            scene.lifespan = crate::tree::growth::clamp_lifespan(scene.lifespan);
            scene.growth_rate = crate::tree::growth::clamp_growth_rate(scene.growth_rate);
            scene.age = scene
                .age
                .map(|age| crate::tree::growth::clamp_age(age, scene.lifespan));
            scene.forest = scene.forest.clamped();
            scene.variation = scene.variation.clamped();
        }
        if let Some(camera) = &mut self.camera {
            camera.distance = camera.distance.clamp(0.4, 200.0);
            camera.pitch = camera.pitch.clamp(-1.45, 1.45);
            camera.fov_degrees = camera.fov_degrees.clamp(10.0, 100.0);
        }
        match self.kind {
            PresetKind::Plant => {
                self.species.truncate(1);
                self.forest = None;
                self.scene = None;
                self.camera = None;
            }
            PresetKind::Forest => {
                self.scene = None;
                self.camera = None;
                if self.forest.is_none() {
                    self.forest = Some(ForestParams::default());
                }
                if self.species.is_empty()
                    && let Some(forest) = &mut self.forest
                {
                    self.species = forest.species.clone();
                    forest.species.clear();
                }
            }
            PresetKind::Project => {
                self.species.clear();
                self.forest = None;
            }
        }
        self
    }
}

fn tidy_name(name: String) -> String {
    let name = name.trim();
    if name.is_empty() {
        "Untitled preset".to_owned()
    } else {
        name.to_owned()
    }
}

/// Find the full species definition for one forest entry: its own embedded
/// copy first, then its file path, then the plant on screen.
fn embedded_species(
    definition: Option<&SpeciesFile>,
    entry: &ForestSpecies,
    current: &SpeciesFile,
) -> Option<SpeciesFile> {
    if let Some(definition) = definition {
        return Some(definition.clone());
    }
    let path = entry.species.trim();
    if path.is_empty() {
        let mut file = current.clone();
        if !entry.name.trim().is_empty() {
            file.name = entry.name.trim().to_owned();
        }
        return Some(file);
    }
    match crate::species::load_any_species_file(Path::new(path)) {
        Ok(file) => Some(file),
        Err(_) => None,
    }
}

/// A saved preset on disk, or one saved in this browser tab.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedSetup {
    /// File path on desktop. A display name in the browser.
    pub path: PathBuf,
    pub preset: SetupPreset,
}

/// Load a preset file. A new preset, an old species file and an old
/// `.preset.json` plant file all load. The kind comes from the JSON.
pub fn load_setup_file(path: &Path) -> Result<SetupPreset, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    load_setup_text(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Read any supported preset text: a new preset, an old species file or an
/// old plant preset.
pub fn load_setup_text(text: &str) -> Result<SetupPreset, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("Cannot read preset JSON: {e}"))?;
    let object = value
        .as_object()
        .ok_or("A preset file must hold one JSON object.")?;
    if object.contains_key("kind") {
        return SetupPreset::from_json(text);
    }
    // An old plant preset has `params`, `bark_color` and `leaf_color`.
    // Check it before a species file, because a species struct with defaults
    // would also accept that JSON and drop the old colours.
    if object.contains_key("params") && !object.contains_key("generator") {
        if let Ok(old) = PresetFile::from_json(text) {
            let mut materials = Materials::default();
            materials.bark_color = old.bark_color;
            materials.leaf_color = old.leaf_color;
            let species = SpeciesFile::from_plant(old.name.clone(), &old.params, &materials);
            return Ok(SetupPreset::from_species(old.name, species));
        }
    }
    // An old species file has the species sections and no kind field.
    if let Ok(species) = SpeciesFile::from_json(text) {
        let name = species.name.clone();
        return Ok(SetupPreset::from_species(name, species));
    }
    Err("This JSON is not a Grove preset or species file.".to_owned())
}

/// Build a preset of one kind from a scene. A plant preset uses the scene's
/// current plant; a forest preset embeds its species list; a project preset
/// keeps the whole scene and the given camera.
pub fn preset_from_scene(
    kind: PresetKind,
    name: &str,
    scene: &SceneFile,
    camera: &OrbitCamera,
) -> SetupPreset {
    let current = SpeciesFile::from_plant_with_variation(
        scene.params.form.label(),
        &scene.params,
        &scene.materials,
        scene.seed_mode,
        scene.variation,
    )
    .with_season(scene.season, scene.season_amount)
    .with_stage(scene.stage, scene.stage_blend)
    .with_lifespan(scene.lifespan)
    .with_growth_rate(scene.growth_rate)
    .with_age_state(scene.age);
    match kind {
        PresetKind::Plant => {
            let mut file = current;
            file.name = tidy_name(name.to_owned());
            SetupPreset::from_species(name, file)
        }
        PresetKind::Forest => SetupPreset::from_forest(name, &scene.forest, &current),
        PresetKind::Project => SetupPreset::from_project(name, scene, camera),
    }
}

/// Write a preset to one exact path, creating its folder when needed.
pub fn write_setup_file(path: &Path, preset: &SetupPreset) -> Result<(), String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
    }
    let json = preset.to_json()?;
    fs::write(path, json).map_err(|e| format!("Cannot write {}: {e}", path.display()))
}

/// Write a preset as `<slug>.preset.json` in `dir`. An existing file with the
/// same name is replaced, so Save works like Save on a named preset.
pub fn save_setup_file(dir: &Path, preset: &SetupPreset) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let path = dir.join(format!("{}.preset.json", slug(&preset.name)));
    let json = preset.to_json()?;
    fs::write(&path, json).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    Ok(path)
}

/// Rename a saved preset and its file. Returns the new path.
pub fn rename_setup_file(
    path: &Path,
    preset: &SetupPreset,
    new_name: &str,
) -> Result<PathBuf, String> {
    let mut renamed = preset.clone();
    renamed.name = tidy_name(new_name.to_owned());
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let target = dir.join(format!("{}.preset.json", slug(&renamed.name)));
    let json = renamed.to_json()?;
    fs::write(&target, json).map_err(|e| format!("Cannot write {}: {e}", target.display()))?;
    if target != path {
        fs::remove_file(path).map_err(|e| format!("Cannot remove {}: {e}", path.display()))?;
    }
    Ok(target)
}

/// Delete a saved preset file.
pub fn delete_setup_file(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("Cannot remove {}: {error}", path.display())),
    }
}

/// Read every saved preset in one folder. Files that do not parse are
/// skipped, and names come first in alphabetical order.
pub fn saved_setups(dir: &Path) -> Vec<SavedSetup> {
    let mut list = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return list;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|value| value.to_str()) != Some("json") {
            continue;
        }
        if let Ok(preset) = load_setup_file(&path) {
            // The old built-in-only files are plant presets too, so they show.
            list.push(SavedSetup { path, preset });
        }
    }
    list.sort_by_cached_key(|entry| entry.preset.name.to_lowercase());
    list
}

/// A safe file name from a preset name.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('_');
            last_dash = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    if out.is_empty() {
        "preset".to_owned()
    } else {
        out
    }
}

/// The built-in presets the library shows at the top. They are made only from
/// built-in data, so the browser build has them too.
pub fn builtin_setups() -> Vec<SetupPreset> {
    let oak = species_from_builtin("oak", "Meadow oak", [0.36, 0.27, 0.19], [0.27, 0.48, 0.18]);
    let birch = species_from_builtin(
        "birch",
        "Silver birch",
        [0.86, 0.83, 0.74],
        [0.56, 0.64, 0.20],
    );
    let pine = species_from_builtin(
        "pine",
        "Highland pine",
        [0.32, 0.21, 0.14],
        [0.13, 0.35, 0.22],
    );
    let palm = species_from_builtin(
        "palm",
        "Island palm",
        [0.48, 0.37, 0.25],
        [0.30, 0.56, 0.22],
    );

    let plant = SetupPreset::from_species("Meadow oak plant", oak.clone());

    let mut forest = ForestParams {
        placement: crate::tree::forest::ScatterMode::Density,
        density: 2.2,
        width: 44.0,
        depth: 36.0,
        spacing: 3.0,
        count: 36,
        seed: 41,
        cluster_strength: 0.78,
        cluster_size: 11.0,
        tilt_degrees: 4.0,
        ..ForestParams::default()
    };
    forest.species = vec![
        ForestSpecies::from_definition(oak.clone(), 60.0),
        ForestSpecies::from_definition(birch.clone(), 40.0),
    ];
    let forest_preset = SetupPreset::from_forest("Oak and birch grove", &forest, &oak);

    let mut project_scene = SceneFile::new(
        oak.params(),
        oak.materials.clone(),
        Wind::default(),
        LOD_COUNT,
        1.0,
    );
    project_scene.mode = SceneMode::Forest;
    project_scene.variation = oak.variation;
    project_scene.seed_mode = oak.seed.mode;
    let mut project_forest = ForestParams {
        placement: crate::tree::forest::ScatterMode::Density,
        density: 1.0,
        width: 72.0,
        depth: 58.0,
        spacing: 3.2,
        count: 64,
        seed: 17,
        cluster_strength: 0.72,
        cluster_size: 16.0,
        tilt_degrees: 3.0,
        ..ForestParams::default()
    };
    project_forest.species = vec![
        ForestSpecies::from_definition(oak, 50.0),
        ForestSpecies::from_definition(birch, 30.0),
        ForestSpecies::from_definition(palm, 20.0),
    ];
    project_scene.forest = project_forest;
    let mut camera = OrbitCamera::default();
    camera.target = Vec3::new(0.0, 4.0, 0.0);
    camera.distance = 56.0;
    camera.yaw = 0.62;
    camera.pitch = 0.26;
    let project =
        SetupPreset::from_project("Three-species woodland project", &project_scene, &camera);

    let pine_plant = SetupPreset::from_species("Highland pine plant", pine);
    vec![plant, forest_preset, project, pine_plant]
}

fn species_from_builtin(
    id: &str,
    name: &str,
    bark_color: [f32; 3],
    leaf_color: [f32; 3],
) -> SpeciesFile {
    let preset = presets::find_builtin(id)
        .unwrap_or_else(|| presets::find_builtin("oak").expect("oak preset"));
    let mut materials = Materials::default();
    materials.bark_color = bark_color;
    materials.leaf_color = leaf_color;
    let params = preset.params.clone();
    let mut file = SpeciesFile::from_plant(name, &params, &materials);
    file.variation = Variation::small();
    file.variation.seed = params.seed;
    file
}
