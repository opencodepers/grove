//! Multi-species ecosystem presets.
//!
//! One [`EcosystemPreset`] describes a complete stand: the species mix with a
//! share and canopy layer for each species, the scatter area and clustering,
//! exclusions, and the site fit through light, slope, moisture and elevation
//! ranges. [`EcosystemPreset::build`] turns it into a [`ForestParams`] that
//! scatters trees, so the editor, the CLI, the MCP server and exports all use
//! the same result for the same seed.
//!
//! Built-in presets ship in the binary. Saved presets are JSON files in
//! `grove_ecosystems/` (or any folder or file path) and round-trip through
//! [`save_preset`] and [`load_preset`].

use crate::species::SpeciesFile;
use crate::tree::ecosystem::{Ecosystem, Exclusion};
use crate::tree::environment::{Environment, TerrainSource};
use crate::tree::forest::{ForestParams, ForestSpecies, ScatterMode};
use crate::tree::terrain::GroundKind;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Folder where saved ecosystem presets live.
pub const ECOSYSTEM_DIR: &str = "grove_ecosystems";
/// File suffix of a saved ecosystem preset.
pub const PRESET_SUFFIX: &str = ".ecosystem.json";

/// Canopy layer of one species in a preset mix. The scatter layer is stored on
/// the species entry so a scene keeps the author's intent even when a young
/// tree is shorter than a full canopy tree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EcosystemLayer {
    #[default]
    Canopy,
    Understory,
    Shrub,
    Ground,
}

impl EcosystemLayer {
    pub const ALL: [EcosystemLayer; 4] = [
        EcosystemLayer::Canopy,
        EcosystemLayer::Understory,
        EcosystemLayer::Shrub,
        EcosystemLayer::Ground,
    ];

    pub fn label(self) -> &'static str {
        match self {
            EcosystemLayer::Canopy => "Canopy",
            EcosystemLayer::Understory => "Understory",
            EcosystemLayer::Shrub => "Shrub",
            EcosystemLayer::Ground => "Ground",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            EcosystemLayer::Canopy => "canopy",
            EcosystemLayer::Understory => "understory",
            EcosystemLayer::Shrub => "shrub",
            EcosystemLayer::Ground => "ground",
        }
    }

    /// Map a height-derived canopy layer onto a mix layer.
    pub fn from_canopy(layer: crate::tree::ecosystem::CanopyLayer) -> Self {
        match layer {
            crate::tree::ecosystem::CanopyLayer::Emergent
            | crate::tree::ecosystem::CanopyLayer::Canopy => EcosystemLayer::Canopy,
            crate::tree::ecosystem::CanopyLayer::Understory => EcosystemLayer::Understory,
            crate::tree::ecosystem::CanopyLayer::Ground => EcosystemLayer::Ground,
        }
    }

    /// Parse a layer name from the CLI, MCP or UI. Accepts short names.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "canopy" | "tree" => Some(EcosystemLayer::Canopy),
            "understory" | "under" => Some(EcosystemLayer::Understory),
            "shrub" | "bush" => Some(EcosystemLayer::Shrub),
            "ground" | "cover" => Some(EcosystemLayer::Ground),
            _ => None,
        }
    }
}

/// One species in a preset mix: which library species (or embedded custom
/// definition), its share, its layer and the site ranges it fits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EcosystemMix {
    /// Library id such as `oak` or `meadow_grass`, or a species file path.
    pub species: String,
    /// Display name. Empty reads the species definition name.
    pub name: String,
    /// Canopy, understory, shrub or ground.
    pub layer: EcosystemLayer,
    /// Relative share of the trees. Shares are normalised across the mix.
    pub share: f32,
    pub scale_min: f32,
    pub scale_max: f32,
    /// Site fit: elevation range in metres.
    pub elevation_range: [f32; 2],
    /// Site fit: slope range in degrees.
    pub slope_range: [f32; 2],
    /// Site fit: ground moisture range, 0 to 1.
    pub moisture_range: [f32; 2],
    /// Site fit: light range, 0 (shade) to 1 (full sun).
    pub light_range: [f32; 2],
    /// Highest LOD level for this species.
    pub lod: u32,
    /// True lets far trees of this species drop to a billboard.
    pub billboards: bool,
    /// Embedded definition for a custom species. Library species leave this
    /// empty so the file stays small.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<SpeciesFile>,
}

impl Default for EcosystemMix {
    fn default() -> Self {
        Self {
            species: String::new(),
            name: String::new(),
            layer: EcosystemLayer::Canopy,
            share: 1.0,
            scale_min: 0.8,
            scale_max: 1.25,
            elevation_range: crate::tree::ecosystem::NEUTRAL_ELEVATION,
            slope_range: crate::tree::ecosystem::NEUTRAL_SLOPE,
            moisture_range: crate::tree::ecosystem::NEUTRAL_MOISTURE,
            light_range: crate::tree::ecosystem::NEUTRAL_LIGHT,
            lod: 3,
            billboards: true,
            definition: None,
        }
    }
}

impl EcosystemMix {
    fn clamped(&self) -> Self {
        let finite = |value: f32, fallback: f32| {
            if value.is_finite() { value } else { fallback }
        };
        let range = |pair: [f32; 2], low: f32, high: f32| {
            let a = finite(pair[0], low).clamp(low, high);
            let b = finite(pair[1], high).clamp(low, high);
            [a.min(b), a.max(b)]
        };
        let scale_min = finite(self.scale_min, 0.8)
            .clamp(*ForestParams::SCALE.start(), *ForestParams::SCALE.end());
        let scale_max = finite(self.scale_max, 1.25)
            .clamp(*ForestParams::SCALE.start(), *ForestParams::SCALE.end())
            .max(scale_min);
        Self {
            species: self.species.trim().to_owned(),
            name: self.name.trim().to_owned(),
            layer: self.layer,
            share: finite(self.share, 0.0).clamp(0.0, 1000.0),
            scale_min,
            scale_max,
            elevation_range: range(self.elevation_range, -1000.0, 1000.0),
            slope_range: range(self.slope_range, 0.0, 90.0),
            moisture_range: range(self.moisture_range, 0.0, 1.0),
            light_range: range(self.light_range, 0.0, 1.0),
            lod: self.lod.min(3),
            billboards: self.billboards,
            definition: self.definition.clone(),
        }
    }

    /// Resolve the species definition: an embedded custom definition first,
    /// then a built-in library id, then a species file path.
    pub fn resolve(&self) -> Result<SpeciesFile, String> {
        if let Some(definition) = &self.definition {
            return Ok(definition.clone());
        }
        let id = self.species.trim();
        if let Some(species) = crate::tree::library::build_species(id) {
            return Ok(species);
        }
        let path = Path::new(id);
        if !id.is_empty() && path.is_file() {
            let text = std::fs::read_to_string(path)
                .map_err(|error| format!("Cannot read species file {id}: {error}"))?;
            return SpeciesFile::from_json(&text);
        }
        Err(format!(
            "Unknown species '{id}'. Use a library id such as oak, birch or meadow_grass, or a species file."
        ))
    }

    /// A short label for lists and the panel.
    pub fn label(&self) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        if let Some(definition) = &self.definition {
            return definition.name.clone();
        }
        if let Some(found) = crate::tree::library::find(&self.species) {
            return found.name.to_owned();
        }
        self.species.clone()
    }
}

/// A complete multi-species ecosystem preset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EcosystemPreset {
    /// Format version. Current version is 1.
    pub version: u32,
    pub name: String,
    pub description: String,
    /// Scatter seed. The same seed and preset always build the same forest.
    pub seed: u64,
    /// Area width in metres.
    pub width: f32,
    /// Area depth in metres.
    pub depth: f32,
    /// Trees per 100 square metres.
    pub density: f32,
    /// Hill height of the procedural ground, in metres.
    pub hill_height: f32,
    /// Hill wavelength, in metres.
    pub hill_scale: f32,
    /// Steepest ground slope a tree may stand on, in degrees.
    pub slope_max: f32,
    /// Minimum base distance between trees, in metres.
    pub spacing: f32,
    /// Cluster pull, 0 to 1.
    pub cluster_strength: f32,
    /// Cluster patch size, in metres.
    pub cluster_size: f32,
    /// Tilt away from vertical, in degrees.
    pub tilt_degrees: f32,
    /// Site conditions and light for growth and site fit.
    pub environment: Environment,
    /// Ecosystem settings: exclusions, competition spacing, elevation,
    /// moisture and light bands, maps.
    pub ecosystem: Ecosystem,
    /// The species mix, in scatter order.
    pub mix: Vec<EcosystemMix>,
}

impl Default for EcosystemPreset {
    fn default() -> Self {
        Self {
            version: 1,
            name: "Custom ecosystem".to_owned(),
            description: String::new(),
            seed: 2026,
            width: 80.0,
            depth: 80.0,
            density: 0.9,
            hill_height: 5.0,
            hill_scale: 42.0,
            slope_max: 42.0,
            spacing: 1.2,
            cluster_strength: 0.45,
            cluster_size: 12.0,
            tilt_degrees: 4.0,
            environment: Environment {
                on: true,
                terrain: TerrainSource::Flat,
                temperature: 14.0,
                light: 0.6,
                moisture: 0.55,
                nutrients: 0.55,
                ..Environment::default()
            },
            ecosystem: Ecosystem {
                on: true,
                ..Ecosystem::default()
            },
            mix: Vec::new(),
        }
    }
}

impl EcosystemPreset {
    /// Keep every value inside the ranges the controls allow.
    pub fn clamped(&self) -> Self {
        let finite = |value: f32, fallback: f32| {
            if value.is_finite() { value } else { fallback }
        };
        let mut ecosystem = self.ecosystem.clamped();
        ecosystem.on = true;
        let mut environment = self.environment.clamped();
        environment.on = true;
        Self {
            version: 1,
            name: if self.name.trim().is_empty() {
                "Custom ecosystem".to_owned()
            } else {
                self.name.trim().to_owned()
            },
            description: self.description.trim().to_owned(),
            seed: self.seed,
            width: finite(self.width, 80.0).clamp(10.0, 400.0),
            depth: finite(self.depth, 80.0).clamp(10.0, 400.0),
            density: finite(self.density, 0.9).clamp(0.02, 6.0),
            hill_height: finite(self.hill_height, 5.0).clamp(0.0, 40.0),
            hill_scale: finite(self.hill_scale, 42.0).clamp(6.0, 300.0),
            slope_max: finite(self.slope_max, 42.0).clamp(0.0, 90.0),
            spacing: finite(self.spacing, 1.2).clamp(0.0, 20.0),
            cluster_strength: finite(self.cluster_strength, 0.45).clamp(0.0, 1.0),
            cluster_size: finite(self.cluster_size, 12.0).clamp(1.0, 120.0),
            tilt_degrees: finite(self.tilt_degrees, 4.0).clamp(0.0, 30.0),
            environment,
            ecosystem,
            mix: self
                .mix
                .iter()
                .take(24)
                .map(EcosystemMix::clamped)
                .collect(),
        }
    }

    /// Build the complete forest for this preset. `seed` overrides the seed
    /// stored in the preset when it is `Some`. The same preset and seed always
    /// give the same forest.
    pub fn build(&self, seed: Option<u64>) -> Result<ForestParams, String> {
        let preset = self.clamped();
        if preset.mix.is_empty() {
            return Err("An ecosystem preset needs at least one species.".to_owned());
        }
        if !preset.mix.iter().any(|entry| entry.share > 0.0) {
            return Err("An ecosystem preset needs a species with a share above 0.".to_owned());
        }
        let mut species = Vec::with_capacity(preset.mix.len());
        for entry in &preset.mix {
            let definition = entry.resolve()?;
            let mut forest_entry = ForestSpecies::from_definition(definition, entry.share);
            forest_entry.species = entry.species.clone();
            forest_entry.name = if entry.name.is_empty() {
                forest_entry.name.clone()
            } else {
                entry.name.clone()
            };
            forest_entry.scale_min = entry.scale_min;
            forest_entry.scale_max = entry.scale_max;
            forest_entry.lod = entry.lod;
            forest_entry.billboards = entry.billboards;
            forest_entry.elevation_range = entry.elevation_range;
            forest_entry.slope_range = entry.slope_range;
            forest_entry.moisture_range = entry.moisture_range;
            forest_entry.light_range = entry.light_range;
            forest_entry.layer = Some(entry.layer);
            species.push(forest_entry.clamped());
        }
        let area = preset.width * preset.depth / 100.0;
        let count = (area * preset.density).round().clamp(2.0, 5000.0) as u32;
        let forest = ForestParams {
            count,
            width: preset.width,
            depth: preset.depth,
            seed: seed.unwrap_or(preset.seed),
            ground: GroundKind::Heightfield,
            hill_height: preset.hill_height,
            hill_scale: preset.hill_scale,
            placement: ScatterMode::Density,
            density: preset.density,
            slope_min: 0.0,
            slope_max: preset.slope_max,
            spacing: preset.spacing,
            species,
            cluster_strength: preset.cluster_strength,
            cluster_size: preset.cluster_size,
            tilt_degrees: preset.tilt_degrees,
            environment: preset.environment.clone(),
            ecosystem: preset.ecosystem.clone(),
            ..ForestParams::default()
        };
        Ok(forest.clamped())
    }

    /// Capture the current forest settings as an editable preset.
    pub fn from_forest(name: &str, forest: &ForestParams) -> Self {
        let forest = forest.clamped();
        let mut mix = Vec::new();
        for entry in &forest.species {
            let resolved = entry.definition.clone().or_else(|| {
                if entry.species.is_empty() || entry.species.ends_with(".json") {
                    None
                } else {
                    crate::tree::library::build_species(&entry.species)
                }
            });
            let library_id = if !entry.species.is_empty()
                && crate::tree::library::find(&entry.species).is_some()
            {
                entry.species.clone()
            } else if let Some(definition) = &entry.definition {
                crate::tree::library::all()
                    .into_iter()
                    .find(|item| item.name.eq_ignore_ascii_case(&definition.name))
                    .map(|item| item.id.to_owned())
                    .unwrap_or_default()
            } else {
                entry.species.clone()
            };
            let definition = if library_id.is_empty()
                || entry.definition.as_ref().is_some_and(|definition| {
                    crate::tree::library::find(&library_id)
                        .map(|item| item.name != definition.name)
                        .unwrap_or(true)
                }) {
                entry.definition.clone().or_else(|| resolved.clone())
            } else {
                None
            };
            let name = if entry.name.is_empty() {
                resolved
                    .as_ref()
                    .map(|definition| definition.name.clone())
                    .unwrap_or_default()
            } else {
                entry.name.clone()
            };
            mix.push(EcosystemMix {
                species: library_id,
                name,
                layer: entry.layer.unwrap_or_default(),
                share: entry.share,
                scale_min: entry.scale_min,
                scale_max: entry.scale_max,
                elevation_range: entry.elevation_range,
                slope_range: entry.slope_range,
                moisture_range: entry.moisture_range,
                light_range: entry.light_range,
                lod: entry.lod,
                billboards: entry.billboards,
                definition,
            });
        }
        let density = if forest.placement == ScatterMode::Density {
            forest.density
        } else {
            let area = (forest.width * forest.depth / 100.0).max(1.0);
            (forest.count as f32 / area).clamp(0.02, 6.0)
        };
        let mut mind = Self {
            version: 1,
            name: name.trim().to_owned(),
            description: String::new(),
            seed: forest.seed,
            width: forest.width,
            depth: forest.depth,
            density,
            hill_height: forest.hill_height,
            hill_scale: forest.hill_scale,
            slope_max: forest.slope_max,
            spacing: forest.spacing,
            cluster_strength: forest.cluster_strength,
            cluster_size: forest.cluster_size,
            tilt_degrees: forest.tilt_degrees,
            environment: forest.environment.clone(),
            ecosystem: forest.ecosystem.clone(),
            mix,
        };
        mind.ecosystem.on = true;
        mind.environment.on = true;
        mind.clamped()
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|error| error.to_string())
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let preset: Self = serde_json::from_str(text)
            .map_err(|error| format!("Invalid ecosystem preset: {error}"))?;
        if preset.version > 1 {
            return Err(format!(
                "Ecosystem preset version {} is newer than this build supports.",
                preset.version
            ));
        }
        let preset = preset.clamped();
        if preset.mix.is_empty() {
            return Err("Ecosystem preset has no species mix.".to_owned());
        }
        Ok(preset)
    }

    /// A short one-line list of the mix, for `ecosystem list`.
    pub fn mix_summary(&self) -> String {
        self.mix
            .iter()
            .filter(|entry| entry.share > 0.0)
            .map(|entry| {
                format!(
                    "{} {} {:.0}%",
                    entry.label(),
                    entry.layer.id(),
                    entry.share * 100.0 / self.total_share().max(1e-6)
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub fn total_share(&self) -> f32 {
        self.mix.iter().map(|entry| entry.share.max(0.0)).sum()
    }
}

/// File name of a saved preset, from its display name.
pub fn file_name(name: &str) -> String {
    let mut slug = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.ends_with('_') && !slug.is_empty() {
            slug.push('_');
        }
    }
    let slug = slug.trim_matches('_');
    let slug = if slug.is_empty() { "ecosystem" } else { slug };
    format!("{slug}{PRESET_SUFFIX}")
}

/// Path of a preset in `dir`.
pub fn path_in(dir: &Path, name: &str) -> PathBuf {
    dir.join(file_name(name))
}

/// Save a preset as JSON in `dir`, creating the folder. Returns the path.
pub fn save_preset(dir: &Path, preset: &EcosystemPreset) -> Result<PathBuf, String> {
    let preset = preset.clamped();
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("Cannot create {}: {error}", dir.display()))?;
    let path = path_in(dir, &preset.name);
    std::fs::write(&path, preset.to_json()?)
        .map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
    Ok(path)
}

/// Save a preset to an exact file path.
pub fn save_preset_to_path(path: &Path, preset: &EcosystemPreset) -> Result<(), String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    }
    std::fs::write(path, preset.clamped().to_json()?)
        .map_err(|error| format!("Cannot write {}: {error}", path.display()))
}

/// Load a preset from a file path.
pub fn load_preset(path: &Path) -> Result<EcosystemPreset, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
    EcosystemPreset::from_json(&text)
}

/// One preset in a list, with its source.
#[derive(Clone, Debug)]
pub struct NamedPreset {
    pub preset: EcosystemPreset,
    /// True for a shipped built-in preset.
    pub builtin: bool,
    /// File path of a saved preset, None for a built-in.
    pub path: Option<PathBuf>,
}

/// Saved presets in `dir`, sorted by name.
pub fn saved_presets(dir: &Path) -> Vec<NamedPreset> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<NamedPreset> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(PRESET_SUFFIX))
        })
        .filter_map(|path| {
            load_preset(&path).ok().map(|preset| NamedPreset {
                preset,
                builtin: false,
                path: Some(path),
            })
        })
        .collect();
    out.sort_by(|a, b| {
        a.preset
            .name
            .to_ascii_lowercase()
            .cmp(&b.preset.name.to_ascii_lowercase())
    });
    out
}

/// Every preset: built-ins first, then saved presets in `dir`.
pub fn all_presets(dir: &Path) -> Vec<NamedPreset> {
    let mut out: Vec<NamedPreset> = builtin_presets()
        .into_iter()
        .map(|preset| NamedPreset {
            preset,
            builtin: true,
            path: None,
        })
        .collect();
    out.extend(saved_presets(dir));
    out
}

/// Find a preset by display name (case-insensitive), file path or slug, in
/// built-ins and saved presets. `dir` defaults to `grove_ecosystems`.
pub fn find_preset(query: &str, dir: &Path) -> Result<EcosystemPreset, String> {
    let wanted = query.trim();
    if wanted.is_empty() {
        return Err("Name an ecosystem preset. Use `grove ecosystem list`.".to_owned());
    }
    let path = Path::new(wanted);
    if path.is_file() {
        return load_preset(path);
    }
    let key = wanted.to_ascii_lowercase();
    let slug = file_name(wanted);
    let slug = slug.trim_end_matches(PRESET_SUFFIX);
    if let Some(found) = all_presets(dir).into_iter().find(|item| {
        let name = item.preset.name.to_ascii_lowercase();
        let file = item
            .path
            .as_ref()
            .and_then(|path| path.file_name())
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        name == key || name == slug || file.trim_end_matches(PRESET_SUFFIX) == slug
    }) {
        return Ok(found.preset);
    }
    Err(format!(
        "Unknown ecosystem preset '{wanted}'. Use `grove ecosystem list` to see built-in and saved presets."
    ))
}

/// A built-in preset by display name, if one exists.
pub fn builtin(name: &str) -> Option<EcosystemPreset> {
    builtin_presets()
        .into_iter()
        .find(|preset| preset.name.eq_ignore_ascii_case(name.trim()))
}

fn mix(
    species: &str,
    layer: EcosystemLayer,
    share: f32,
    scale: [f32; 2],
    light: [f32; 2],
    slope: [f32; 2],
    moisture: [f32; 2],
) -> EcosystemMix {
    let mut entry = EcosystemMix {
        species: species.to_owned(),
        share,
        layer,
        scale_min: scale[0],
        scale_max: scale[1],
        light_range: light,
        slope_range: slope,
        moisture_range: moisture,
        definition: None,
        ..EcosystemMix::default()
    };
    if let Some(found) = crate::tree::library::find(species) {
        entry.name = found.name.to_owned();
    }
    match layer {
        EcosystemLayer::Canopy => {
            entry.lod = 3;
            entry.billboards = true;
        }
        EcosystemLayer::Understory => {
            entry.lod = 2;
            entry.billboards = true;
        }
        EcosystemLayer::Shrub => {
            entry.lod = 2;
            entry.billboards = false;
        }
        EcosystemLayer::Ground => {
            entry.lod = 1;
            entry.billboards = false;
        }
    }
    entry
}

/// The six built-in ecosystem presets.
pub fn builtin_presets() -> Vec<EcosystemPreset> {
    use EcosystemLayer::{Canopy, Ground, Shrub, Understory};
    let mut base = EcosystemPreset::default();
    base.environment = Environment {
        on: true,
        terrain: TerrainSource::Flat,
        temperature: 14.0,
        light: 0.6,
        moisture: 0.55,
        nutrients: 0.55,
        sun_elevation: 28.0,
        sun_azimuth: 120.0,
        ..Environment::default()
    };

    let mut oak = base.clone();
    oak.name = "Oak woodland".to_owned();
    oak.description =
        "Open mature oak and beech canopy with hawthorn and hazel below, a grass and flower ground layer and a sunny clearing."
        .to_owned();
    oak.seed = 4101;
    oak.width = 90.0;
    oak.depth = 86.0;
    oak.density = 0.75;
    oak.hill_height = 4.5;
    oak.hill_scale = 46.0;
    oak.cluster_strength = 0.55;
    oak.cluster_size = 14.0;
    oak.spacing = 1.6;
    oak.ecosystem.spacing = 2.2;
    oak.ecosystem.exclusions = vec![Exclusion::Circle {
        center: [17.0, -11.0],
        radius: 10.0,
    }];
    oak.mix = vec![
        mix(
            "oak",
            Canopy,
            0.42,
            [0.85, 1.25],
            [0.55, 1.0],
            [0.0, 24.0],
            [0.35, 0.85],
        ),
        mix(
            "beech",
            Canopy,
            0.16,
            [0.8, 1.15],
            [0.35, 0.95],
            [0.0, 22.0],
            [0.45, 0.9],
        ),
        mix(
            "ash",
            Canopy,
            0.10,
            [0.75, 1.1],
            [0.5, 1.0],
            [0.0, 20.0],
            [0.55, 0.95],
        ),
        mix(
            "hawthorn",
            Understory,
            0.10,
            [0.45, 0.7],
            [0.45, 1.0],
            [0.0, 30.0],
            [0.3, 0.8],
        ),
        mix(
            "hazel",
            Shrub,
            0.10,
            [0.4, 0.65],
            [0.3, 0.9],
            [0.0, 28.0],
            [0.35, 0.9],
        ),
        mix(
            "meadow_grass",
            Ground,
            0.06,
            [0.6, 1.0],
            [0.45, 1.0],
            [0.0, 34.0],
            [0.25, 0.85],
        ),
        mix(
            "wild_garlic",
            Ground,
            0.03,
            [0.5, 0.9],
            [0.25, 0.8],
            [0.0, 26.0],
            [0.45, 0.95],
        ),
        mix(
            "foxglove",
            Ground,
            0.03,
            [0.5, 0.85],
            [0.45, 1.0],
            [0.0, 28.0],
            [0.35, 0.85],
        ),
    ];

    let mut hedge = base.clone();
    hedge.name = "Hedgerow".to_owned();
    hedge.description =
        "A long narrow hedgerow: willow and birch standards over hawthorn, hazel and gorse, with grasses and flowers at the foot."
        .to_owned();
    hedge.seed = 4202;
    hedge.width = 74.0;
    hedge.depth = 15.0;
    hedge.density = 2.4;
    hedge.hill_height = 0.8;
    hedge.hill_scale = 32.0;
    hedge.slope_max = 34.0;
    hedge.spacing = 0.7;
    hedge.cluster_strength = 0.25;
    hedge.cluster_size = 8.0;
    hedge.tilt_degrees = 5.0;
    hedge.ecosystem.spacing = 0.9;
    hedge.ecosystem.exclusions = vec![Exclusion::Rect {
        center: [-24.0, 0.0],
        size: [9.0, 10.0],
    }];
    hedge.mix = vec![
        mix(
            "willow",
            Canopy,
            0.20,
            [0.75, 1.1],
            [0.55, 1.0],
            [0.0, 18.0],
            [0.55, 1.0],
        ),
        mix(
            "birch",
            Canopy,
            0.12,
            [0.7, 1.05],
            [0.5, 1.0],
            [0.0, 26.0],
            [0.35, 0.85],
        ),
        mix(
            "hawthorn",
            Understory,
            0.30,
            [0.5, 0.8],
            [0.4, 1.0],
            [0.0, 34.0],
            [0.3, 0.85],
        ),
        mix(
            "hazel",
            Shrub,
            0.18,
            [0.45, 0.7],
            [0.3, 0.9],
            [0.0, 30.0],
            [0.35, 0.9],
        ),
        mix(
            "gorse",
            Shrub,
            0.08,
            [0.4, 0.65],
            [0.6, 1.0],
            [0.0, 36.0],
            [0.15, 0.65],
        ),
        mix(
            "meadow_grass",
            Ground,
            0.06,
            [0.55, 0.9],
            [0.5, 1.0],
            [0.0, 36.0],
            [0.25, 0.85],
        ),
        mix(
            "wild_garlic",
            Ground,
            0.03,
            [0.45, 0.8],
            [0.25, 0.75],
            [0.0, 24.0],
            [0.5, 0.95],
        ),
        mix(
            "foxglove",
            Ground,
            0.03,
            [0.45, 0.8],
            [0.45, 1.0],
            [0.0, 28.0],
            [0.35, 0.85],
        ),
    ];

    let mut birch = base.clone();
    birch.name = "Birch stand".to_owned();
    birch.description =
        "A bright pioneer birch stand on rolling ground, with a few pines, a hazel shrub layer and ferns underneath."
        .to_owned();
    birch.seed = 4303;
    birch.width = 82.0;
    birch.depth = 82.0;
    birch.density = 0.85;
    birch.hill_height = 6.0;
    birch.hill_scale = 50.0;
    birch.slope_max = 40.0;
    birch.spacing = 1.4;
    birch.cluster_strength = 0.4;
    birch.cluster_size = 11.0;
    birch.ecosystem.spacing = 1.8;
    birch.ecosystem.exclusions = vec![Exclusion::Circle {
        center: [-18.0, 16.0],
        radius: 8.0,
    }];
    birch.mix = vec![
        mix(
            "birch",
            Canopy,
            0.58,
            [0.8, 1.2],
            [0.55, 1.0],
            [0.0, 30.0],
            [0.35, 0.85],
        ),
        mix(
            "scots_pine",
            Canopy,
            0.14,
            [0.75, 1.1],
            [0.6, 1.0],
            [3.0, 34.0],
            [0.2, 0.65],
        ),
        mix(
            "hawthorn",
            Understory,
            0.09,
            [0.45, 0.7],
            [0.45, 1.0],
            [0.0, 32.0],
            [0.3, 0.8],
        ),
        mix(
            "hazel",
            Shrub,
            0.09,
            [0.4, 0.65],
            [0.3, 0.9],
            [0.0, 28.0],
            [0.35, 0.9],
        ),
        mix(
            "fern",
            Ground,
            0.06,
            [0.55, 0.9],
            [0.2, 0.75],
            [0.0, 28.0],
            [0.45, 0.95],
        ),
        mix(
            "meadow_grass",
            Ground,
            0.04,
            [0.55, 0.9],
            [0.45, 1.0],
            [0.0, 34.0],
            [0.25, 0.85],
        ),
    ];

    let mut meadow = base.clone();
    meadow.name = "Meadow edge".to_owned();
    meadow.description =
        "An open meadow with scattered birch and hawthorn at its edge, gorse shrubs and a rich grass, garlic and foxglove ground layer."
        .to_owned();
    meadow.seed = 4404;
    meadow.width = 78.0;
    meadow.depth = 54.0;
    meadow.density = 1.5;
    meadow.hill_height = 2.2;
    meadow.hill_scale = 40.0;
    meadow.slope_max = 30.0;
    meadow.spacing = 1.0;
    meadow.cluster_strength = 0.35;
    meadow.cluster_size = 10.0;
    meadow.ecosystem.spacing = 1.1;
    meadow.ecosystem.exclusions = vec![Exclusion::Rect {
        center: [16.0, 4.0],
        size: [22.0, 18.0],
    }];
    meadow.mix = vec![
        mix(
            "birch",
            Canopy,
            0.10,
            [0.7, 1.05],
            [0.6, 1.0],
            [0.0, 26.0],
            [0.35, 0.85],
        ),
        mix(
            "hawthorn",
            Understory,
            0.12,
            [0.45, 0.7],
            [0.55, 1.0],
            [0.0, 32.0],
            [0.3, 0.8],
        ),
        mix(
            "gorse",
            Shrub,
            0.08,
            [0.4, 0.65],
            [0.65, 1.0],
            [0.0, 36.0],
            [0.15, 0.6],
        ),
        mix(
            "meadow_grass",
            Ground,
            0.34,
            [0.65, 1.05],
            [0.6, 1.0],
            [0.0, 34.0],
            [0.25, 0.85],
        ),
        mix(
            "wild_garlic",
            Ground,
            0.16,
            [0.5, 0.9],
            [0.4, 0.95],
            [0.0, 24.0],
            [0.45, 0.95],
        ),
        mix(
            "foxglove",
            Ground,
            0.16,
            [0.55, 0.9],
            [0.55, 1.0],
            [0.0, 28.0],
            [0.35, 0.85],
        ),
        mix(
            "fern",
            Ground,
            0.04,
            [0.45, 0.75],
            [0.15, 0.65],
            [0.0, 24.0],
            [0.5, 0.95],
        ),
    ];

    let mut conifer = base.clone();
    conifer.name = "Conifer slope".to_owned();
    conifer.description =
        "Scots pine on a hill slope with birch in the hollows, gorse shrubs, ferns and grass, sorted by light, slope and moisture."
        .to_owned();
    conifer.seed = 4505;
    conifer.width = 84.0;
    conifer.depth = 84.0;
    conifer.density = 0.8;
    conifer.hill_height = 9.0;
    conifer.hill_scale = 48.0;
    conifer.slope_max = 44.0;
    conifer.spacing = 1.4;
    conifer.cluster_strength = 0.42;
    conifer.cluster_size = 13.0;
    conifer.ecosystem.spacing = 1.9;
    conifer.ecosystem.slope_limit = 38.0;
    conifer.ecosystem.moisture_min = 0.15;
    conifer.ecosystem.moisture_max = 0.9;
    conifer.ecosystem.exclusions = vec![Exclusion::Circle {
        center: [20.0, 18.0],
        radius: 9.0,
    }];
    conifer.environment.temperature = 10.0;
    conifer.mix = vec![
        mix(
            "scots_pine",
            Canopy,
            0.52,
            [0.85, 1.25],
            [0.45, 1.0],
            [4.0, 38.0],
            [0.2, 0.65],
        ),
        mix(
            "birch",
            Understory,
            0.14,
            [0.55, 0.85],
            [0.45, 0.95],
            [0.0, 28.0],
            [0.45, 0.9],
        ),
        mix(
            "gorse",
            Shrub,
            0.10,
            [0.4, 0.65],
            [0.55, 1.0],
            [0.0, 36.0],
            [0.15, 0.65],
        ),
        mix(
            "fern",
            Ground,
            0.12,
            [0.55, 0.9],
            [0.15, 0.75],
            [0.0, 30.0],
            [0.45, 0.95],
        ),
        mix(
            "meadow_grass",
            Ground,
            0.08,
            [0.55, 0.9],
            [0.4, 1.0],
            [0.0, 36.0],
            [0.25, 0.85],
        ),
        mix(
            "foxglove",
            Ground,
            0.04,
            [0.45, 0.8],
            [0.4, 0.95],
            [0.0, 26.0],
            [0.35, 0.85],
        ),
    ];

    // The lush tropical understory from the reference photo: banana and palms
    // overhead, tree ferns and broadleaf plants in the middle, split-leaf
    // monstera, red ti and hibiscus accents, ferns and clover at the foot.
    let mut jungle = base.clone();
    jungle.name = "Tropical jungle".to_owned();
    jungle.description =
        "Layered tropical jungle: banana, areca and coconut canopy over tree ferns, monstera, calathea, red ti and hibiscus, with ferns, clover and grass at the foot."
            .to_owned();
    jungle.seed = 4404;
    jungle.width = 64.0;
    jungle.depth = 64.0;
    jungle.density = 2.2;
    // Flat ground: a forest floor, not a hillside.
    jungle.hill_height = 0.0;
    jungle.hill_scale = 30.0;
    jungle.slope_max = 26.0;
    jungle.cluster_strength = 0.45;
    jungle.cluster_size = 9.0;
    jungle.spacing = 0.9;
    jungle.ecosystem.spacing = 1.1;
    jungle.environment.temperature = 26.0;
    jungle.environment.moisture = 0.85;
    jungle.environment.light = 0.7;
    jungle.ecosystem.exclusions = vec![Exclusion::Circle {
        center: [8.0, -5.0],
        radius: 5.0,
    }];
    jungle.mix = vec![
        mix(
            "banana",
            Canopy,
            0.10,
            [0.8, 1.15],
            [0.1, 1.0],
            [0.0, 90.0],
            [0.0, 1.0],
        ),
        mix(
            "areca_palm",
            Canopy,
            0.07,
            [0.8, 1.2],
            [0.1, 1.0],
            [0.0, 90.0],
            [0.0, 1.0],
        ),
        mix(
            "coconut_palm",
            Canopy,
            0.05,
            [0.75, 1.1],
            [0.1, 1.0],
            [0.0, 90.0],
            [0.0, 1.0],
        ),
        mix(
            "tree_fern",
            Understory,
            0.15,
            [0.7, 1.1],
            [0.1, 1.0],
            [0.0, 90.0],
            [0.0, 1.0],
        ),
        mix(
            "monstera",
            Shrub,
            0.20,
            [0.7, 1.1],
            [0.1, 1.0],
            [0.0, 90.0],
            [0.0, 1.0],
        ),
        mix(
            "calathea",
            Shrub,
            0.13,
            [0.65, 1.05],
            [0.1, 1.0],
            [0.0, 90.0],
            [0.0, 1.0],
        ),
        mix(
            "red_ti",
            Shrub,
            0.11,
            [0.65, 1.05],
            [0.1, 1.0],
            [0.0, 90.0],
            [0.0, 1.0],
        ),
        mix(
            "hibiscus",
            Shrub,
            0.06,
            [0.65, 1.0],
            [0.1, 1.0],
            [0.0, 90.0],
            [0.0, 1.0],
        ),
        mix(
            "fern",
            Ground,
            0.05,
            [0.6, 1.0],
            [0.1, 1.0],
            [0.0, 90.0],
            [0.0, 1.0],
        ),
        mix(
            "clover",
            Ground,
            0.04,
            [0.7, 1.1],
            [0.1, 1.0],
            [0.0, 90.0],
            [0.0, 1.0],
        ),
        mix(
            "meadow_grass",
            Ground,
            0.02,
            [0.6, 0.95],
            [0.1, 1.0],
            [0.0, 90.0],
            [0.0, 1.0],
        ),
    ];

    [oak, hedge, birch, meadow, conifer, jungle]
        .into_iter()
        .map(|preset| preset.clamped())
        .collect()
}
