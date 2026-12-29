//! Named variation presets: a saved set of variation ranges, amount, seed and
//! mutation that can be applied to any plant or scene.
//!
//! A variation preset is plain JSON. It saves beside the other presets on the
//! desktop (`grove_variations/<slug>.variation.json`) and, in the browser, it
//! lives in the tab and downloads as a file. Scenes store the preset name
//! beside their own copy of the variation, so a scene always reopens with the
//! same values even when the preset file is not present.

use crate::species::Variation;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Version written into every `.variation.json` file.
pub const VARIATION_VERSION: u32 = 1;
/// Folder the app saves variation presets in.
pub const VARIATION_DIR: &str = "grove_variations";
/// Folder with the example variation presets shipped in the repository.
pub const EXAMPLE_DIR: &str = "examples/variations";

fn default_version() -> u32 {
    VARIATION_VERSION
}

/// One named variation preset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VariationPreset {
    #[serde(default = "default_version")]
    pub version: u32,
    /// Display name shown in the preset list.
    pub name: String,
    /// One line that describes where the preset fits.
    pub summary: String,
    /// The ranges, amount, seed and mutation it applies.
    pub variation: Variation,
}

impl Default for VariationPreset {
    fn default() -> Self {
        Self {
            version: VARIATION_VERSION,
            name: "Untitled variation".to_owned(),
            summary: String::new(),
            variation: Variation::small(),
        }
    }
}

impl VariationPreset {
    pub fn new(name: impl Into<String>, variation: Variation) -> Self {
        let name = name.into().trim().to_owned();
        Self {
            version: VARIATION_VERSION,
            name: if name.is_empty() {
                "Untitled variation".to_owned()
            } else {
                name
            },
            summary: String::new(),
            variation: variation.clamped(),
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|error| format!("Cannot write JSON: {error}"))
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let preset: Self = serde_json::from_str(text)
            .map_err(|error| format!("Cannot read variation JSON: {error}"))?;
        if preset.version > VARIATION_VERSION {
            return Err(format!(
                "Variation preset version {} is not supported (this build reads version {}).",
                preset.version, VARIATION_VERSION
            ));
        }
        Ok(Self {
            version: VARIATION_VERSION,
            name: if preset.name.trim().is_empty() {
                "Untitled variation".to_owned()
            } else {
                preset.name.trim().to_owned()
            },
            summary: preset.summary,
            variation: preset.variation.clamped(),
        })
    }
}

/// A file-safe name for a preset.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let out = out.trim_matches('_').to_owned();
    if out.is_empty() {
        "variation".to_owned()
    } else {
        out
    }
}

/// Path a named preset saves to inside `dir`.
pub fn path_in(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{}.variation.json", slug(name)))
}

pub fn save_preset(path: &Path, preset: &VariationPreset) -> Result<(), String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    }
    fs::write(path, preset.to_json()?)
        .map_err(|error| format!("Cannot write {}: {error}", path.display()))
}

pub fn load_preset(path: &Path) -> Result<VariationPreset, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
    VariationPreset::from_json(&text).map_err(|error| format!("{}: {error}", path.display()))
}

/// A saved preset on disk and where it lives.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedVariation {
    pub path: PathBuf,
    pub preset: VariationPreset,
}

/// The variation presets shipped in `examples/variations/`, embedded at build
/// time so the browser build lists the same shipped presets as the desktop.
pub fn shipped_presets() -> Vec<VariationPreset> {
    let sources = [
        include_str!("../../examples/variations/autumn_colours.variation.json"),
        include_str!("../../examples/variations/dense_crowns.variation.json"),
        include_str!("../../examples/variations/woodland_mix.variation.json"),
    ];
    let mut out: Vec<VariationPreset> = sources
        .iter()
        .filter_map(|text| VariationPreset::from_json(text).ok())
        .collect();
    out.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    out
}

/// Embedded shipped presets with a path under `examples/variations/`, ready
/// for the variation list on every platform.
pub fn shipped_preset_entries() -> Vec<SavedVariation> {
    shipped_presets()
        .into_iter()
        .map(|preset| {
            let file = path_in(Path::new(EXAMPLE_DIR), &preset.name);
            SavedVariation { path: file, preset }
        })
        .collect()
}

/// Every `.variation.json` file in `dir`, sorted by name.
pub fn saved_presets(dir: &Path) -> Vec<SavedVariation> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<SavedVariation> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".variation.json"))
        })
        .filter_map(|path| {
            load_preset(&path).ok().map(|preset| SavedVariation {
                path: path.clone(),
                preset,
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

/// Remove a saved preset file. Missing files count as removed.
pub fn delete_preset(path: &Path) -> Result<(), String> {
    if path.exists() {
        fs::remove_file(path)
            .map_err(|error| format!("Cannot remove {}: {error}", path.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preset_round_trips_and_clamps_its_ranges() {
        let mut variation = Variation::small();
        variation.seed = 12;
        variation.trunk_height = 2.0;
        variation.crown_spread = 0.2;
        variation.leaf_color = 0.15;
        variation.mutation = -1.0;
        variation.amount = 3.0;
        let preset = VariationPreset::new("  Woodland mix  ", variation);
        assert_eq!(preset.name, "Woodland mix");
        assert_eq!(preset.variation.trunk_height, 0.5);
        assert_eq!(preset.variation.mutation, 0.0);
        assert_eq!(preset.variation.amount, 2.0);
        let text = preset.to_json().unwrap();
        let loaded = VariationPreset::from_json(&text).unwrap();
        assert_eq!(loaded, preset);
    }

    #[test]
    fn slugs_are_file_safe() {
        assert_eq!(slug("Woodland mix!"), "woodland_mix");
        assert_eq!(slug("  "), "variation");
    }
}
