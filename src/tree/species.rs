//! Reusable plant species: one JSON file with the form, generator settings,
//! materials, leaf settings and seed behaviour.
//!
//! A species file is plain text, so it diffs well and a person can read it.
//! Unknown fields are ignored and missing fields take sensible defaults, so a
//! file written by an older build still loads.

use crate::model::{Materials, PlantForm, TreeParams};
use crate::presets::PresetFile;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Version written into every `.species.json` file.
pub const SPECIES_VERSION: u32 = 1;

/// Folder the app saves species in.
pub const SPECIES_DIR: &str = "grove_species";

/// Folder with the example species shipped in the repository.
pub const EXAMPLES_DIR: &str = "examples/species";

/// How a species picks its seed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeedMode {
    /// Always grow from the stored seed. This is the default, so the same
    /// species always gives the same plant.
    #[default]
    Fixed,
    /// Mix the stored seed with the scatter seed of a forest or population.
    /// A single plant still uses the stored seed.
    Varied,
}

impl SeedMode {
    pub const ALL: [SeedMode; 2] = [SeedMode::Fixed, SeedMode::Varied];

    pub fn label(self) -> &'static str {
        match self {
            SeedMode::Fixed => "Fixed seed",
            SeedMode::Varied => "Vary by scatter seed",
        }
    }
}

/// The seed the species grows from, and how a population uses it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeedBehaviour {
    /// Fixed uses the value as it is. Varied mixes it with a scatter seed.
    pub mode: SeedMode,
    /// The seed value, or the base seed in Varied mode.
    pub value: u64,
}

impl Default for SeedBehaviour {
    fn default() -> Self {
        Self {
            mode: SeedMode::Fixed,
            value: TreeParams::default().seed,
        }
    }
}

fn default_version() -> u32 {
    SPECIES_VERSION
}

/// One plant species. Everything a tree, grass tuft, fern, bush or palm needs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpeciesFile {
    /// Format version. Older or newer files are checked on load.
    #[serde(default = "default_version")]
    pub version: u32,
    /// The display name shown in the species list.
    pub name: String,
    /// The plant form this species builds.
    pub form: PlantForm,
    /// The seed and how a forest mixes it.
    pub seed: SeedBehaviour,
    /// The generator settings for the form, including the leaf geometry.
    pub generator: TreeParams,
    /// Bark and leaf colours, textures and maps.
    pub materials: Materials,
}

impl Default for SpeciesFile {
    fn default() -> Self {
        Self {
            version: SPECIES_VERSION,
            name: "Untitled species".to_owned(),
            form: PlantForm::Tree,
            seed: SeedBehaviour::default(),
            generator: TreeParams::default(),
            materials: Materials::default(),
        }
    }
}

impl SpeciesFile {
    /// Build a species from a live plant. The form and the seed are copied into
    /// the generator too, so a hand edit of the file keeps them in step.
    pub fn from_plant(name: impl Into<String>, params: &TreeParams, materials: &Materials) -> Self {
        let name = name.into();
        let name = name.trim();
        let name = if name.is_empty() {
            "Untitled species".to_owned()
        } else {
            name.to_owned()
        };
        let mut generator = params.clamped();
        generator.form = params.form;
        generator.seed = params.seed;
        Self {
            version: SPECIES_VERSION,
            name,
            form: params.form,
            seed: SeedBehaviour {
                mode: SeedMode::Fixed,
                value: params.seed,
            },
            generator,
            materials: materials.clone(),
        }
    }

    /// The generator settings with the species form and seed applied.
    pub fn params(&self) -> TreeParams {
        self.params_with_scatter(None)
    }

    /// The same, with the seed mixed with `scatter` when the species uses
    /// Varied mode. A single plant passes `None` and keeps the stored seed.
    pub fn params_with_scatter(&self, scatter: Option<u64>) -> TreeParams {
        let mut params = self.generator.clamped();
        params.form = self.form;
        params.seed = match (self.seed.mode, scatter) {
            (SeedMode::Varied, Some(scatter)) => {
                crate::tree::forest::seed_for(self.seed.value, scatter, 0)
            }
            _ => self.seed.value,
        };
        params.clamped()
    }

    /// Copy the species into the live plant settings.
    pub fn apply(&self, params: &mut TreeParams, materials: &mut Materials) {
        *params = self.params();
        *materials = self.materials.clone();
    }

    /// Pretty JSON with a closing newline, so the file diffs cleanly.
    pub fn to_json(&self) -> Result<String, String> {
        let mut json =
            serde_json::to_string_pretty(self).map_err(|e| format!("Cannot write JSON: {e}"))?;
        json.push('\n');
        Ok(json)
    }

    /// Read a species from JSON text. Unknown fields are ignored and missing
    /// fields take their defaults.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let species: Self =
            serde_json::from_str(text).map_err(|e| format!("Cannot read species JSON: {e}"))?;
        if species.version > SPECIES_VERSION {
            return Err(format!(
                "Species version {} is not supported (this build reads version {}).",
                species.version, SPECIES_VERSION
            ));
        }
        let mut name = species.name.trim().to_owned();
        if name.is_empty() {
            name = "Untitled species".to_owned();
        }
        let mut generator = species.generator.clamped();
        generator.form = species.form;
        generator.seed = species.seed.value;
        Ok(Self {
            version: SPECIES_VERSION,
            name,
            form: species.form,
            seed: species.seed,
            generator,
            materials: species.materials,
        })
    }
}

/// A saved species found on disk.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedSpecies {
    pub path: PathBuf,
    pub name: String,
    pub form: PlantForm,
    pub seed: SeedBehaviour,
    pub summary: String,
}

/// Write a species file, creating its folder when needed.
pub fn save_species_file(path: &Path, species: &SpeciesFile) -> Result<(), String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
    }
    let json = species.to_json()?;
    fs::write(path, json).map_err(|e| format!("Cannot write {}: {e}", path.display()))
}

/// Load a species file.
pub fn load_species_file(path: &Path) -> Result<SpeciesFile, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    SpeciesFile::from_json(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Load a species file, or an older `.preset.json` file so saved presets keep
/// working. Both use version 1 and a JSON object at the root.
pub fn load_any_species_file(path: &Path) -> Result<SpeciesFile, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    if let Ok(species) = SpeciesFile::from_json(&text) {
        return Ok(species);
    }
    // An old preset has `params`, `bark_color` and `leaf_color` instead of the
    // species sections. Read it and carry its shape and colours across.
    if let Ok(preset) = PresetFile::from_json(&text) {
        let mut materials = Materials::default();
        materials.bark_color = preset.bark_color;
        materials.leaf_color = preset.leaf_color;
        return Ok(SpeciesFile::from_plant(
            preset.name,
            &preset.params,
            &materials,
        ));
    }
    SpeciesFile::from_json(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Read every species file in one folder. Files that do not parse are skipped.
pub fn saved_species_in(dir: &Path) -> Vec<SavedSpecies> {
    let mut list = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return list;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_json = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
        if !is_json {
            continue;
        }
        if let Ok(species) = load_any_species_file(&path) {
            let summary = format!(
                "{} · {} · seed {}",
                species.form.label(),
                seed_text(species.seed),
                species.seed.value
            );
            list.push(SavedSpecies {
                path,
                name: species.name,
                form: species.form,
                seed: species.seed,
                summary,
            });
        }
    }
    list
}

/// The saved species the app shows: the user folder and the shipped examples.
/// With `extra`, one folder is read instead. Smaller names come first.
pub fn saved_species(extra: Option<&Path>) -> Vec<SavedSpecies> {
    let dirs: Vec<PathBuf> = match extra {
        Some(dir) => vec![dir.to_path_buf()],
        None => vec![PathBuf::from(SPECIES_DIR), PathBuf::from(EXAMPLES_DIR)],
    };
    let mut list = Vec::new();
    for dir in dirs {
        for entry in saved_species_in(&dir) {
            if list
                .iter()
                .any(|seen: &SavedSpecies| seen.path == entry.path)
            {
                continue;
            }
            list.push(entry);
        }
    }
    list.sort_by_cached_key(|entry| (entry.name.to_lowercase(), entry.path.clone()));
    list
}

/// The text `grove species list` prints: the eight built-in presets, then the
/// saved species. `extra` reads one folder instead of the default folders.
pub fn list_text(extra: Option<&Path>) -> String {
    let mut lines = Vec::new();
    lines.push("Built-in:".to_owned());
    for preset in crate::presets::builtin_presets() {
        lines.push(format!(
            "  {:<7} {:<10} {}",
            preset.id, preset.name, preset.summary
        ));
    }
    let saved = saved_species(extra);
    lines.push(format!("Saved: {}", saved.len()));
    for entry in saved {
        lines.push(format!(
            "  {:<10} {:<12} {}  ({})",
            entry.name,
            entry.form.label(),
            entry.summary,
            entry.path.display()
        ));
    }
    lines.join("\n")
}

fn seed_text(seed: SeedBehaviour) -> String {
    match seed.mode {
        SeedMode::Fixed => "fixed".to_owned(),
        SeedMode::Varied => "varied".to_owned(),
    }
}
