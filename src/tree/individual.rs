//! Captured individuals: one plant the user liked, saved with every value
//! that makes it, so it can be reopened, edited, renamed and placed back into
//! a forest.
//!
//! The desktop saves one versioned JSON file per individual in
//! `grove_individuals/<slug>.individual.json`, beside a PNG thumbnail made by
//! the real generator and software renderer. The browser keeps the same data
//! in tab memory and downloads the JSON on request.

use crate::graph::GraphDoc;
use crate::lod::LOD_COUNT;
use crate::model::{Materials, TreeParams, Wind};
use crate::species::{SeedMode, Variation};
use crate::tree::growth::GrowthStage;
use crate::tree::season::Season;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Version written into every `.individual.json` file.
pub const INDIVIDUAL_VERSION: u32 = 1;
/// Folder the desktop app saves captured individuals in.
pub const INDIVIDUAL_DIR: &str = "grove_individuals";

fn default_version() -> u32 {
    INDIVIDUAL_VERSION
}

fn default_lifespan() -> f32 {
    crate::tree::growth::default_lifespan()
}

fn default_growth_rate() -> f32 {
    crate::tree::growth::default_growth_rate()
}

fn default_growth() -> f32 {
    1.0
}

/// One captured plant. `params` are the generator values after the
/// individual variation has been applied and before the growth stage; `stage`
/// and `stage_blend` are the resolved stage of the captured tree. Opening the
/// individual therefore rebuilds the exact same plant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IndividualFile {
    #[serde(default = "default_version")]
    pub version: u32,
    /// Display name in the Individuals library.
    pub name: String,
    /// Species library id when the plant came from one (for example `oak`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species_id: Option<String>,
    /// Species display name.
    #[serde(default)]
    pub species_name: String,
    /// Seed used by the variation draw, or the tree key for a forest tree.
    #[serde(default)]
    pub variation_seed: u64,
    /// The planted age in years when that age was used to grow it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<f32>,
    /// The lifespan in years: the age at which the plant reaches Old.
    #[serde(default = "default_lifespan")]
    pub lifespan: f32,
    /// How fast the plant moves through its life: 1 is the standard curve.
    #[serde(default = "default_growth_rate")]
    pub growth_rate: f32,
    /// Resolved growth stage of the captured plant.
    #[serde(default)]
    pub stage: GrowthStage,
    /// Resolved blend from `stage` to the next one.
    #[serde(default)]
    pub stage_blend: f32,
    /// The growth (0 sapling, 1 full) the plant was built at.
    #[serde(default = "default_growth")]
    pub growth: f32,
    /// Every generator value of the individual, including sculpt dabs and
    /// the environment it grew with.
    #[serde(default)]
    pub params: TreeParams,
    /// Bark and leaf materials, with the seasonal look and leaf tint applied.
    #[serde(default)]
    pub materials: Materials,
    /// File name of the PNG thumbnail beside the JSON, when one was saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
}

impl Default for IndividualFile {
    fn default() -> Self {
        Self {
            version: INDIVIDUAL_VERSION,
            name: String::new(),
            species_id: None,
            species_name: String::new(),
            variation_seed: 0,
            age: None,
            lifespan: default_lifespan(),
            growth_rate: default_growth_rate(),
            stage: GrowthStage::Mature,
            stage_blend: 0.0,
            growth: 1.0,
            params: TreeParams::default(),
            materials: Materials::default(),
            thumbnail: None,
        }
    }
}

impl IndividualFile {
    /// Build a captured individual from values that were used to grow a
    /// plant. `params` are the varied generator values before the stage.
    #[allow(clippy::too_many_arguments)]
    pub fn capture(
        name: impl Into<String>,
        species_id: Option<String>,
        species_name: impl Into<String>,
        variation_seed: u64,
        age: Option<f32>,
        lifespan: f32,
        growth_rate: f32,
        stage: GrowthStage,
        stage_blend: f32,
        growth: f32,
        params: TreeParams,
        materials: Materials,
    ) -> Self {
        Self {
            version: INDIVIDUAL_VERSION,
            name: name.into(),
            species_id,
            species_name: species_name.into(),
            variation_seed,
            age,
            lifespan: crate::tree::growth::clamp_lifespan(lifespan),
            growth_rate: crate::tree::growth::clamp_growth_rate(growth_rate),
            stage,
            stage_blend: stage_blend.clamp(0.0, 1.0),
            growth: if growth.is_finite() {
                growth.clamp(0.0, 1.0)
            } else {
                1.0
            },
            params,
            materials,
            thumbnail: None,
        }
    }

    /// Open the individual as a new plant. The stored parameters already
    /// carry the variation, and the stored stage is kept, so the plant opens
    /// looking the same. Editing the age, stage, blend or any other value
    /// afterward works from the same base generator values.
    pub fn to_scene(&self) -> crate::tree::scene::SceneFile {
        let mut params = self.params.clone();
        params.place = [0.0, 0.0];
        let mut scene = crate::tree::scene::SceneFile::new(
            params,
            self.materials.clone(),
            Wind::default(),
            LOD_COUNT,
            self.growth,
        );
        scene.graph = None::<GraphDoc>;
        // The variation is already inside the stored parameters. Keep the
        // seed as data and switch the live variation off.
        scene.variation = Variation::none();
        scene.seed_mode = SeedMode::Fixed;
        scene.variation_index = self.variation_seed;
        scene.season = Season::Summer;
        scene.season_amount = 1.0;
        scene.age = None;
        scene.stage = self.stage;
        scene.stage_blend = self.stage_blend;
        scene.lifespan = self.lifespan;
        scene.growth_rate = self.growth_rate;
        scene.species_id = self.species_id.clone();
        scene.species_name = self.species_name.clone();
        scene
    }

    /// Apply an edit to the parameters and keep the capture coherent.
    pub fn set_name(&mut self, name: &str) {
        let clean = name.trim();
        if !clean.is_empty() {
            self.name = clean.to_owned();
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self)
            .map_err(|error| format!("Cannot write individual: {error}"))
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let individual: Self = serde_json::from_str(text)
            .map_err(|error| format!("Cannot read individual: {error}"))?;
        if individual.version > INDIVIDUAL_VERSION {
            return Err(format!(
                "Individual version {} is newer than this build reads ({}).",
                individual.version, INDIVIDUAL_VERSION
            ));
        }
        Ok(individual)
    }
}

/// File name of an individual inside its folder.
pub fn path_in(dir: &Path, name: &str) -> PathBuf {
    let slug = crate::tree::variation_preset::slug(name);
    dir.join(format!("{}.individual.json", slug))
}

/// Save one individual and, when given, its PNG thumbnail. Returns the JSON
/// path.
pub fn save_individual(
    dir: &Path,
    individual: &IndividualFile,
    thumbnail: Option<&image::RgbImage>,
) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|error| format!("Cannot make {}: {error}", dir.display()))?;
    let mut out = individual.clone();
    let path = path_in(dir, &out.name);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("individual")
        .trim_end_matches(".individual")
        .to_owned();
    if let Some(image) = thumbnail {
        let png = format!("{stem}.png");
        image
            .save(dir.join(&png))
            .map_err(|error| format!("Cannot write thumbnail {png}: {error}"))?;
        out.thumbnail = Some(png);
    }
    fs::write(&path, out.to_json()?)
        .map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
    Ok(path)
}

pub fn load_individual(path: &Path) -> Result<IndividualFile, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
    IndividualFile::from_json(&text)
}

/// A whole Individuals library as one portable file: every captured individual
/// in a versioned JSON bundle for export and import.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IndividualLibrary {
    /// Bundle format marker.
    #[serde(default = "default_library_format")]
    pub format: String,
    #[serde(default = "default_library_version")]
    pub version: u32,
    #[serde(default)]
    pub individuals: Vec<IndividualFile>,
}

fn default_library_format() -> String {
    "grove-individuals".to_owned()
}

fn default_library_version() -> u32 {
    1
}

impl Default for IndividualLibrary {
    fn default() -> Self {
        Self {
            format: default_library_format(),
            version: 1,
            individuals: Vec::new(),
        }
    }
}

impl IndividualLibrary {
    pub fn from_individuals(individuals: &[IndividualFile]) -> Self {
        Self {
            format: default_library_format(),
            version: 1,
            individuals: individuals.to_vec(),
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|error| error.to_string())
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let library: Self = serde_json::from_str(text)
            .map_err(|error| format!("Not a Grove individuals library file: {error}"))?;
        if library.version > 1 {
            return Err(format!(
                "Individuals library version {} is newer than this build supports.",
                library.version
            ));
        }
        Ok(library)
    }
}

/// One individual file found on disk.
#[derive(Clone, Debug)]
pub struct SavedIndividual {
    pub path: PathBuf,
    pub individual: IndividualFile,
}

/// Every `.individual.json` file in `dir`, sorted by name.
pub fn saved_individuals(dir: &Path) -> Vec<SavedIndividual> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<SavedIndividual> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".individual.json"))
        })
        .filter_map(|path| {
            load_individual(&path)
                .ok()
                .map(|individual| SavedIndividual { path, individual })
        })
        .collect();
    out.sort_by(|a, b| {
        a.individual
            .name
            .to_ascii_lowercase()
            .cmp(&b.individual.name.to_ascii_lowercase())
    });
    out
}

/// Load the PNG thumbnail beside an individual, when it exists.
pub fn load_thumbnail(path: &Path, individual: &IndividualFile) -> Option<image::RgbImage> {
    let name = individual.thumbnail.as_deref()?;
    let thumb = path.parent()?.join(name);
    image::open(thumb).ok().map(|image| image.to_rgb8())
}

/// Rename an individual on disk. Returns the new JSON path.
pub fn rename_individual(path: &Path, new_name: &str) -> Result<(PathBuf, IndividualFile), String> {
    let mut individual = load_individual(path)?;
    individual.set_name(new_name);
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let new_path = path_in(dir, &individual.name);
    if new_path != path {
        fs::write(&new_path, individual.to_json()?)
            .map_err(|error| format!("Cannot write {}: {error}", new_path.display()))?;
        let _ = fs::remove_file(path);
    }
    Ok((new_path, individual))
}

/// Remove an individual and its thumbnail. Missing files count as removed.
pub fn delete_individual(path: &Path) -> Result<(), String> {
    if let Ok(individual) = load_individual(path) {
        if let Some(name) = &individual.thumbnail {
            if let Some(dir) = path.parent() {
                let _ = fs::remove_file(dir.join(name));
            }
        }
    }
    if path.exists() {
        fs::remove_file(path)
            .map_err(|error| format!("Cannot remove {}: {error}", path.display()))?;
    }
    Ok(())
}

/// Library id for a species display name, when the name belongs to the
/// built-in library.
pub fn species_id_for_name(name: &str) -> Option<String> {
    let wanted = name.trim().to_ascii_lowercase();
    crate::tree::library::all()
        .into_iter()
        .find(|entry| {
            entry.id.to_ascii_lowercase() == wanted || entry.name.to_ascii_lowercase() == wanted
        })
        .map(|entry| entry.id.to_owned())
}

/// Capture one tree of a forest scene, with the same varied generator values,
/// resolved stage and materials the viewport used for it.
pub fn capture_forest_tree(
    name: impl Into<String>,
    scene: &crate::tree::forest::ForestScene,
    index: usize,
) -> Option<IndividualFile> {
    scene.capture_tree(index, name)
}
