//! Review URL parsing and guards.
//!
//! A review URL opens the app in a known state for screenshots and smoke
//! tests, for example `?ecosystem-preset=Tropical+jungle&theme=dark`. Every
//! value is untrusted text typed into the address bar, so this module parses
//! it strictly:
//!
//! - numbers that are out of range are clamped to the control's real range,
//! - numbers that are not numbers fall back to the current value and leave a
//!   note,
//! - colours need three finite numbers, switches need a known on/off word,
//! - an unknown or missing ecosystem preset, species, forest species, built-in
//!   preset or file parameter falls back to the default scene and leaves a
//!   note that the browser shows in the status bar.
//!
//! The same code compiles for desktop tests and the wasm browser build.

use crate::app::AppState;
use crate::model::{Materials, TreeParams, Wind};
use crate::tree::ecosystem_preset::{self, EcosystemPreset, NamedPreset};
use crate::tree::forest::{ForestSpecies, SceneMode};
use crate::tree::scene::SceneFile;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

/// Most trees a review URL builds. A wasm browser tab runs out of memory on a
/// full desktop stand, so review URLs keep a small stand that still shows the
/// same generator and materials.
pub const REVIEW_MAX_TREES: u32 = 10;

/// One decoded query parameter map. Keys are ASCII lower case; the first
/// value wins when a key appears twice.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewQuery {
    values: BTreeMap<String, String>,
}

impl ReviewQuery {
    /// Parse a location search string such as `?theme=dark&time-of-day=18`.
    pub fn parse(search: &str) -> Self {
        let mut values = BTreeMap::new();
        let body = search.trim_start_matches('?');
        for pair in body.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (raw_key, raw_value) = pair.split_once('=').unwrap_or((pair, ""));
            let key = decode_component(raw_key).trim().to_ascii_lowercase();
            if key.is_empty() {
                continue;
            }
            let value = decode_component(raw_value);
            values.entry(key).or_insert(value);
        }
        Self { values }
    }

    /// True when the query names `key`, even with an empty value.
    pub fn has(&self, key: &str) -> bool {
        self.values.contains_key(&key.to_ascii_lowercase())
    }

    /// The decoded text of `key`, or None when it is absent.
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values
            .get(&key.to_ascii_lowercase())
            .map(String::as_str)
    }

    /// Every key and value, sorted by key.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &str)> {
        self.values
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
    }
}

/// Percent-decode one URL component and turn `+` into a space. Invalid
/// escapes stay as literal text, so odd input can never panic or vanish.
pub fn decode_component(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            b'%' if index + 2 < bytes.len() => {
                let high = hex_digit(bytes[index + 1]);
                let low = hex_digit(bytes[index + 2]);
                if let (Some(high), Some(low)) = (high, low) {
                    out.push(high * 16 + low);
                    index += 3;
                } else {
                    out.push(b'%');
                    index += 1;
                }
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// A guarded reader over one review query. Every read takes a range or a
/// closed set of words; bad input leaves a readable note and returns None so
/// the caller keeps its safe default.
pub struct ReviewReader {
    query: ReviewQuery,
    notices: Vec<String>,
}

impl ReviewReader {
    pub fn new(search: &str) -> Self {
        Self {
            query: ReviewQuery::parse(search),
            notices: Vec::new(),
        }
    }

    pub fn query(&self) -> &ReviewQuery {
        &self.query
    }

    pub fn has(&self, key: &str) -> bool {
        self.query.has(key)
    }

    pub fn raw(&self, key: &str) -> Option<&str> {
        self.query.get(key)
    }

    /// The trimmed decoded value. A present but empty value returns None and
    /// leaves a note naming the key.
    pub fn text(&mut self, key: &str) -> Option<String> {
        let raw = self.query.get(key)?;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            self.notices.push(format!("Missing value for \"{key}\"."));
            return None;
        }
        Some(trimmed.to_owned())
    }

    pub fn notice(&mut self, message: impl Into<String>) {
        let message = message.into();
        if !self.notices.iter().any(|old| old == &message) {
            self.notices.push(message);
        }
    }

    /// A number clamped to `range`. A missing key returns None with no note;
    /// text that is not a finite number returns None and leaves a note.
    pub fn number(&mut self, key: &str, range: RangeInclusive<f32>) -> Option<f32> {
        let raw = self.query.get(key)?;
        let trimmed = raw.trim();
        match trimmed.parse::<f32>() {
            Ok(value) if value.is_finite() => Some(value.clamp(*range.start(), *range.end())),
            _ => {
                self.notices
                    .push(format!("Ignored \"{key}\": \"{raw}\" is not a number."));
                None
            }
        }
    }

    /// Three numbers separated by commas or spaces, each clamped to 0..2.
    /// A malformed colour leaves a note and returns None.
    pub fn colour(&mut self, key: &str) -> Option<[f32; 3]> {
        let raw = self.query.get(key)?;
        let parts: Vec<f32> = raw
            .trim()
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|part| !part.is_empty())
            .map(|part| part.parse::<f32>().ok().filter(|value| value.is_finite()))
            .collect::<Option<Vec<f32>>>()
            .unwrap_or_default();
        if parts.len() == 3 {
            Some([
                parts[0].clamp(0.0, 2.0),
                parts[1].clamp(0.0, 2.0),
                parts[2].clamp(0.0, 2.0),
            ])
        } else {
            self.notices.push(format!(
                "Ignored \"{key}\": \"{raw}\" is not a colour (three numbers)."
            ));
            None
        }
    }

    /// An on/off switch. Known words are 1/on/true/yes and 0/off/false/no.
    /// Any other word leaves a note and returns None.
    pub fn switch(&mut self, key: &str) -> Option<bool> {
        let raw = self.query.get(key)?;
        match raw.trim().to_ascii_lowercase().as_str() {
            "1" | "on" | "true" | "yes" => Some(true),
            "0" | "off" | "false" | "no" | "closed" => Some(false),
            _ => {
                self.notices
                    .push(format!("Ignored \"{key}\": \"{raw}\" is not on or off."));
                None
            }
        }
    }

    pub fn take_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }

    pub fn notices(&self) -> &[String] {
        &self.notices
    }
}

/// The scene a review query asks for, after validation. No state is touched
/// until every selector in the query is known to be valid.
#[derive(Clone, Debug, PartialEq)]
pub enum SceneChoice {
    /// No scene selector in the query: keep the default scene.
    Default,
    /// A built-in plant preset by id.
    Preset(String),
    /// A library species by id.
    Species(String),
    /// An ecosystem preset by name with optional area and density.
    Ecosystem {
        name: String,
        width: Option<f32>,
        depth: Option<f32>,
        density: Option<f32>,
    },
    /// A mixed stand built from library species ids in equal shares.
    ForestSpecies(Vec<String>),
}

/// Result of reading the scene selectors from a query.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneSelection {
    pub choice: SceneChoice,
    /// True when a selector was invalid or missing a file, so the app must
    /// stay on the default scene.
    pub fallback: bool,
    pub notices: Vec<String>,
}

fn library_forest_species(ids: &[&str]) -> Vec<ForestSpecies> {
    let share = if ids.is_empty() {
        0.0
    } else {
        1.0 / ids.len() as f32
    };
    let mut list = Vec::new();
    for id in ids {
        if let Some(entry) = crate::tree::library::find(id) {
            let mut item = ForestSpecies::from_definition(entry.species(), share);
            item.name = entry.name.to_owned();
            item.scale_min = 0.85;
            item.scale_max = 1.15;
            list.push(item.clamped());
        }
    }
    list
}

fn find_ecosystem_preset<'a>(wanted: &str, extra: &'a [NamedPreset]) -> Option<EcosystemPreset> {
    let wanted = wanted.trim();
    if wanted.is_empty() {
        return None;
    }
    if let Some(found) = extra
        .iter()
        .find(|item| item.preset.name.eq_ignore_ascii_case(wanted))
    {
        return Some(found.preset.clone());
    }
    if let Some(found) = ecosystem_preset::builtin_presets()
        .into_iter()
        .find(|preset| preset.name.eq_ignore_ascii_case(wanted))
    {
        return Some(found);
    }
    let key = wanted.to_ascii_lowercase();
    let slug = ecosystem_preset::file_name(wanted);
    let slug = slug.trim_end_matches(ecosystem_preset::PRESET_SUFFIX);
    extra
        .iter()
        .map(|item| &item.preset)
        .chain(ecosystem_preset::builtin_presets().iter())
        .find(|preset| {
            preset.name.eq_ignore_ascii_case(&key)
                || ecosystem_preset::file_name(&preset.name)
                    .trim_end_matches(ecosystem_preset::PRESET_SUFFIX)
                    .eq_ignore_ascii_case(slug)
        })
        .cloned()
}

/// Validate the scene selectors in a query without changing any state.
pub fn check_scene(query: &ReviewQuery, extra_presets: &[NamedPreset]) -> SceneSelection {
    let mut notices = Vec::new();
    // File paths cannot be read by the browser. Any file parameter falls back
    // to the default scene with a plain message.
    for key in [
        "scene-file",
        "scene",
        "forest-file",
        "preset-file",
        "species-file",
        "file",
    ] {
        if let Some(value) = query.get(key) {
            let value = value.trim();
            let shown = if value.is_empty() { "(empty)" } else { value };
            notices.push(format!(
                "The browser cannot open local file \"{shown}\" ({key}). Showing the default scene."
            ));
            return SceneSelection {
                choice: SceneChoice::Default,
                fallback: true,
                notices,
            };
        }
    }

    let mut choice = SceneChoice::Default;

    if query.has("preset") {
        let raw = query.get("preset").unwrap_or("");
        let id = raw.trim();
        if id.is_empty() {
            notices.push("Missing preset name. Showing the default scene.".to_owned());
            return SceneSelection {
                choice: SceneChoice::Default,
                fallback: true,
                notices,
            };
        }
        if crate::presets::find_builtin(id).is_some() {
            choice = SceneChoice::Preset(id.to_owned());
        } else {
            notices.push(format!(
                "Unknown preset \"{id}\". Showing the default scene."
            ));
            return SceneSelection {
                choice: SceneChoice::Default,
                fallback: true,
                notices,
            };
        }
    }

    let species_keys = ["species-library", "species"];
    for key in species_keys {
        if !query.has(key) {
            continue;
        }
        let raw = query.get(key).unwrap_or("");
        let id = raw.trim();
        if id.is_empty() {
            notices.push("Missing species name. Showing the default scene.".to_owned());
            return SceneSelection {
                choice: SceneChoice::Default,
                fallback: true,
                notices,
            };
        }
        if crate::tree::library::find(id).is_some() {
            choice = SceneChoice::Species(id.to_owned());
        } else if id.to_ascii_lowercase().ends_with(".json") {
            notices.push(format!(
                "The browser cannot open local species file \"{id}\". Showing the default scene."
            ));
            return SceneSelection {
                choice: SceneChoice::Default,
                fallback: true,
                notices,
            };
        } else {
            notices.push(format!(
                "Unknown species \"{id}\". Showing the default scene."
            ));
            return SceneSelection {
                choice: SceneChoice::Default,
                fallback: true,
                notices,
            };
        }
    }

    if query.has("ecosystem-preset") {
        let raw = query.get("ecosystem-preset").unwrap_or("");
        let name = raw.trim();
        if name.is_empty() {
            notices.push("Missing ecosystem preset name. Showing the default scene.".to_owned());
            return SceneSelection {
                choice: SceneChoice::Default,
                fallback: true,
                notices,
            };
        }
        if find_ecosystem_preset(name, extra_presets).is_some() {
            let number = |key: &str, low: f32, high: f32| -> Option<f32> {
                query
                    .get(key)
                    .and_then(|value| value.trim().parse::<f32>().ok())
                    .filter(|value| value.is_finite())
                    .map(|value| value.clamp(low, high))
            };
            choice = SceneChoice::Ecosystem {
                name: name.to_owned(),
                width: number("ecosystem-width", 10.0, 400.0),
                depth: number("ecosystem-depth", 10.0, 400.0),
                density: number("ecosystem-density", 0.02, 6.0),
            };
            return SceneSelection {
                choice,
                fallback: false,
                notices,
            };
        }
        notices.push(format!(
            "Unknown ecosystem preset \"{name}\". Showing the default scene."
        ));
        return SceneSelection {
            choice: SceneChoice::Default,
            fallback: true,
            notices,
        };
    }

    if query.has("forest-species") {
        let raw = query.get("forest-species").unwrap_or("");
        let ids: Vec<&str> = raw
            .split(',')
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .collect();
        if ids.is_empty() {
            notices.push("Missing forest species list. Showing the default scene.".to_owned());
            return SceneSelection {
                choice: SceneChoice::Default,
                fallback: true,
                notices,
            };
        }
        if let Some(unknown) = ids
            .iter()
            .find(|id| crate::tree::library::find(id).is_none())
        {
            notices.push(format!(
                "Unknown forest species \"{unknown}\". Showing the default scene."
            ));
            return SceneSelection {
                choice: SceneChoice::Default,
                fallback: true,
                notices,
            };
        }
        choice = SceneChoice::ForestSpecies(ids.iter().map(|id| (*id).to_owned()).collect());
    }

    SceneSelection {
        choice,
        fallback: false,
        notices,
    }
}

/// What applying the scene selectors did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneApplied {
    pub fallback: bool,
    pub notices: Vec<String>,
    /// True when a valid ecosystem preset was loaded and the forest is shown.
    pub ecosystem_loaded: bool,
}

/// Apply the scene selectors of a review query to the live app state. Invalid
/// selectors leave the default scene untouched and return a note that names
/// the fallback; the caller shows the note in the status bar.
pub fn apply_scene_selection(query: &ReviewQuery, state: &mut AppState) -> SceneApplied {
    let selection = check_scene(query, &state.ecosystem_presets);
    if selection.fallback && selection.notices.is_empty() {
        return SceneApplied {
            fallback: true,
            notices: Vec::new(),
            ecosystem_loaded: false,
        };
    }
    if selection.fallback {
        state
            .status
            .error(format!("Review URL: {}", selection.notices.join(" ")));
        return SceneApplied {
            fallback: true,
            notices: selection.notices,
            ecosystem_loaded: false,
        };
    }
    let mut notices = selection.notices;
    let mut ecosystem_loaded = false;
    match selection.choice {
        SceneChoice::Default => {}
        SceneChoice::Preset(id) => {
            if let Some(preset) = crate::presets::find_builtin(&id) {
                let mut params = TreeParams::default();
                let mut materials = Materials::default();
                preset.apply(&mut params, &mut materials);
                let lod_count = state.lod_count.clamp(1, crate::tree::lod::LOD_COUNT);
                let scene = SceneFile::new(params, materials, Wind::default(), lod_count, 1.0);
                match scene
                    .to_json()
                    .and_then(|text| state.open_scene_text(preset.name, &text))
                {
                    Ok(()) => {
                        state.selected_preset = Some(preset.id.to_owned());
                        state.status.ok(format!("Loaded preset “{}”.", preset.name));
                    }
                    Err(error) => notices.push(format!(
                        "Could not load preset \"{id}\" ({error}). Showing the default scene."
                    )),
                }
            }
        }
        SceneChoice::Species(id) => {
            if !state.apply_library_species(&id) {
                notices.push(format!(
                    "Unknown species \"{id}\". Showing the default scene."
                ));
            }
        }
        SceneChoice::Ecosystem {
            name,
            width,
            depth,
            density,
        } => {
            match find_ecosystem_preset(&name, &state.ecosystem_presets) {
                Some(mut preset) => {
                    if let Some(width) = width {
                        preset.width = width;
                    }
                    if let Some(depth) = depth {
                        preset.depth = depth;
                    }
                    if let Some(density) = density {
                        preset.density = density;
                    }
                    let preset = preset.clamped();
                    match preset.build(None) {
                        Ok(mut forest) => {
                            if forest.species.is_empty() {
                                notices.push(format!(
                                    "Ecosystem preset \"{name}\" has no species. Showing the default scene."
                                ));
                            } else {
                                if forest.count > REVIEW_MAX_TREES {
                                    // Presets scatter by density, so switch to the
                                    // explicit count once it is capped.
                                    forest.placement = crate::tree::forest::ScatterMode::Count;
                                    forest.count = REVIEW_MAX_TREES;
                                    notices.push(format!(
                                        "Review build caps the forest at {REVIEW_MAX_TREES} trees."
                                    ));
                                }
                                forest = forest.clamped();
                                // Install the forest before switching modes: the
                                // mode switch rebuilds what is in `forest`, so a
                                // small preset must never build the old default
                                // stand first (the browser runs out of memory).
                                state.season = forest.season;
                                state.season_amount = forest.season_amount;
                                state.stage = forest.stage;
                                state.stage_blend = forest.stage_blend;
                                state.stage_spread = forest.stage_spread;
                                state.age = forest.age;
                                state.lifespan = forest.lifespan;
                                state.growth_rate = forest.growth_rate;
                                state.params.environment = forest.environment.clone();
                                state.params.seed = forest.seed;
                                let species_count = forest.species.len();
                                state.set_forest_params(forest);
                                if !state.scene_mode().is_forest() {
                                    state.set_scene_mode(SceneMode::Forest);
                                }
                                state.ecosystem_preset_name = preset.name.clone();
                                if let Some(index) = state
                                    .ecosystem_presets
                                    .iter()
                                    .position(|item| item.preset.name == preset.name)
                                {
                                    state.ecosystem_selected = index;
                                }
                                let trees = state.forest_scene().map_or(0, |scene| scene.len());
                                state.ecosystem_status = format!(
                                    "Loaded ecosystem “{}”: {} trees, {} species.",
                                    preset.name, trees, species_count
                                );
                                state.status.ok(state.ecosystem_status.clone());
                                ecosystem_loaded = true;
                            }
                        }
                        Err(error) => notices.push(format!(
                            "Ecosystem preset \"{name}\" could not load ({error}). Showing the default scene."
                        )),
                    }
                }
                None => notices.push(format!(
                    "Unknown ecosystem preset \"{name}\". Showing the default scene."
                )),
            }
        }
        SceneChoice::ForestSpecies(ids) => {
            let borrowed: Vec<&str> = ids.iter().map(String::as_str).collect();
            let list = library_forest_species(&borrowed);
            if list.is_empty() {
                notices.push("Missing forest species list. Showing the default scene.".to_owned());
            } else {
                state.forest.species = list;
            }
        }
    }
    SceneApplied {
        fallback: false,
        notices,
        ecosystem_loaded,
    }
}

/// Browser-safe smoke report for the review URL guards. The wasm export
/// `grove_review_url_smoke_test()` returns this JSON string.
pub fn smoke_report() -> String {
    let presets: Vec<NamedPreset> = Vec::new();
    let bad_eco = QueryOutcome::check("?ecosystem-preset=No+Such+Preset", &presets);
    let missing_eco = QueryOutcome::check("?ecosystem-preset", &presets);
    let empty_eco = QueryOutcome::check("?ecosystem-preset=", &presets);
    let good_eco = QueryOutcome::check(
        "?ecosystem-preset=Tropical+jungle&ecosystem-width=24&ecosystem-depth=24&ecosystem-density=0.4",
        &presets,
    );
    let bad_species = QueryOutcome::check("?species-library=no_such_species", &presets);
    let good_species = QueryOutcome::check("?species-library=monstera", &presets);
    let bad_forest_species =
        QueryOutcome::check("?mode=forest&forest-species=oak,no_such_species", &presets);
    let bad_preset = QueryOutcome::check("?preset=no_such_preset", &presets);
    let good_preset = QueryOutcome::check("?preset=oak", &presets);
    let bad_file = QueryOutcome::check("?forest-file=C:/secret/forest.json", &presets);

    let mut reader = ReviewReader::new(
        "?exposure=99&forest-count=-5&sun-elevation=999&fog-density=abc&sun-colour=1,2&grid=maybe&theme=dark",
    );
    let exposure = reader.number("exposure", -3.0..=3.0);
    let count = reader.number("forest-count", 1.0..=10.0);
    let elevation = reader.number("sun-elevation", -10.0..=90.0);
    let bad_number = reader.number("fog-density", 0.0..=0.15);
    let bad_colour = reader.colour("sun-colour");
    let bad_switch = reader.switch("grid");
    let good_switch = reader.switch("theme");
    let notices = reader.take_notices();
    let decode_ok = decode_component("Tropical+jungle%20%2B%20rain") == "Tropical jungle + rain"
        && decode_component("%ZZbad") == "%ZZbad";
    let ok = bad_eco.fallback
        && bad_eco
            .notices
            .iter()
            .any(|line| line.contains("Showing the default scene"))
        && missing_eco.fallback
        && empty_eco.fallback
        && !good_eco.fallback
        && good_eco.choice
            == SceneChoice::Ecosystem {
                name: "Tropical jungle".to_owned(),
                width: Some(24.0),
                depth: Some(24.0),
                density: Some(0.4),
            }
        && bad_species.fallback
        && !good_species.fallback
        && bad_forest_species.fallback
        && bad_preset.fallback
        && !good_preset.fallback
        && bad_file.fallback
        && exposure == Some(3.0)
        && count == Some(1.0)
        && elevation == Some(90.0)
        && bad_number.is_none()
        && bad_colour.is_none()
        && bad_switch.is_none()
        && good_switch.is_none()
        && notices.len() == 4
        && decode_ok;
    serde_json::json!({
        "ok": ok,
        "bad_ecosystem": bad_eco,
        "missing_ecosystem": missing_eco,
        "empty_ecosystem": empty_eco,
        "good_ecosystem": good_eco,
        "bad_species": bad_species,
        "good_species": good_species,
        "bad_forest_species": bad_forest_species,
        "bad_preset": bad_preset,
        "good_preset": good_preset,
        "bad_file": bad_file,
        "clamped": {
            "exposure": exposure,
            "forest_count": count,
            "sun_elevation": elevation,
        },
        "bad_number_ignored": bad_number.is_none(),
        "bad_colour_ignored": bad_colour.is_none(),
        "bad_switch_ignored": bad_switch.is_none(),
        "notices": notices,
        "decode_ok": decode_ok,
    })
    .to_string()
}

/// Serializable snapshot of one pure scene check for the smoke report.
#[derive(Clone, Debug)]
struct QueryOutcome {
    choice: SceneChoice,
    fallback: bool,
    notices: Vec<String>,
}

impl QueryOutcome {
    fn check(search: &str, presets: &[NamedPreset]) -> Self {
        let selection = check_scene(&ReviewQuery::parse(search), presets);
        Self {
            choice: selection.choice,
            fallback: selection.fallback,
            notices: selection.notices,
        }
    }
}

impl serde::Serialize for QueryOutcome {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("QueryOutcome", 3)?;
        state.serialize_field("choice", &format!("{:?}", self.choice))?;
        state.serialize_field("fallback", &self.fallback)?;
        state.serialize_field("notices", &self.notices)?;
        state.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_parsing_decodes_and_keeps_first_value() {
        let query = ReviewQuery::parse("?Theme=dark&ecosystem-preset=Tropical+jungle&theme=light");
        assert_eq!(query.get("theme"), Some("dark"));
        assert_eq!(query.get("ecosystem-preset"), Some("Tropical jungle"));
        assert!(query.has("ecosystem-preset"));
        assert!(!query.has("missing"));
        assert_eq!(decode_component("a%20b+c"), "a b c");
        assert_eq!(decode_component("%ZZ%2"), "%ZZ%2");
        assert_eq!(decode_component("%E2%9C%93"), "✓");
    }

    #[test]
    fn numbers_clamp_and_bad_text_is_ignored_with_a_note() {
        let mut reader = ReviewReader::new("?a=99&b=-4&c=0.5&d=abc&e=NaN&f=inf");
        assert_eq!(reader.number("a", 0.0..=10.0), Some(10.0));
        assert_eq!(reader.number("b", 1.0..=8.0), Some(1.0));
        assert_eq!(reader.number("c", 0.0..=1.0), Some(0.5));
        assert_eq!(reader.number("missing", 0.0..=1.0), None);
        assert!(reader.notices().is_empty());
        assert_eq!(reader.number("d", 0.0..=1.0), None);
        assert_eq!(reader.number("e", 0.0..=1.0), None);
        assert_eq!(reader.number("f", 0.0..=1.0), None);
        assert_eq!(reader.take_notices().len(), 3);
    }

    #[test]
    fn colours_switches_and_text_are_guarded() {
        let mut reader = ReviewReader::new(
            "?col=1.5,0.2,7&bad=1,2&bad2=x,y,z&on=yes&off=OFF&maybe=sure&empty=&text=%20hi%20",
        );
        assert_eq!(reader.colour("col"), Some([1.5, 0.2, 2.0]));
        assert_eq!(reader.colour("bad"), None);
        assert_eq!(reader.colour("bad2"), None);
        assert_eq!(reader.switch("on"), Some(true));
        assert_eq!(reader.switch("off"), Some(false));
        assert_eq!(reader.switch("maybe"), None);
        assert_eq!(reader.text("empty"), None);
        assert_eq!(reader.text("text"), Some("hi".to_owned()));
        let notices = reader.take_notices();
        assert_eq!(notices.len(), 4, "{notices:?}");
    }

    #[test]
    fn scene_checks_fall_back_for_unknown_and_missing_values() {
        let presets = Vec::new();
        for (query, needle) in [
            (
                "?ecosystem-preset=No+Such+Preset",
                "Unknown ecosystem preset",
            ),
            ("?ecosystem-preset", "Missing ecosystem preset"),
            ("?ecosystem-preset=", "Missing ecosystem preset"),
            ("?species-library=nope", "Unknown species"),
            ("?species=", "Missing species"),
            ("?forest-species=oak,nope", "Unknown forest species"),
            ("?forest-species=", "Missing forest species"),
            ("?preset=nope", "Unknown preset"),
            ("?preset=", "Missing preset"),
            ("?forest-file=a.json", "cannot open local file"),
            ("?scene-file=a.json", "cannot open local file"),
            ("?preset-file=a.json", "cannot open local file"),
            ("?species-file=oak.species.json", "cannot open local file"),
        ] {
            let result = check_scene(&ReviewQuery::parse(query), &presets);
            assert!(result.fallback, "{query} should fall back");
            assert_eq!(result.choice, SceneChoice::Default, "{query}");
            assert!(
                result
                    .notices
                    .iter()
                    .any(|line| line.contains(needle) && line.contains("default scene")),
                "{query}: {:?}",
                result.notices
            );
        }
    }

    #[test]
    fn scene_checks_accept_valid_presets_species_and_forest_lists() {
        let presets = Vec::new();
        let eco = check_scene(
            &ReviewQuery::parse(
                "?ecosystem-preset=Tropical+jungle&ecosystem-width=9999&ecosystem-density=nope",
            ),
            &presets,
        );
        assert!(!eco.fallback);
        assert_eq!(
            eco.choice,
            SceneChoice::Ecosystem {
                name: "Tropical jungle".to_owned(),
                width: Some(400.0),
                depth: None,
                density: None,
            }
        );
        let slug = check_scene(
            &ReviewQuery::parse("?ecosystem-preset=oak_woodland"),
            &presets,
        );
        assert!(!slug.fallback);
        assert!(matches!(slug.choice, SceneChoice::Ecosystem { .. }));
        let species = check_scene(&ReviewQuery::parse("?species-library=monstera"), &presets);
        assert_eq!(species.choice, SceneChoice::Species("monstera".to_owned()));
        let forest = check_scene(
            &ReviewQuery::parse("?mode=forest&forest-species=oak,fern"),
            &presets,
        );
        assert_eq!(
            forest.choice,
            SceneChoice::ForestSpecies(vec!["oak".to_owned(), "fern".to_owned()])
        );
        let preset = check_scene(&ReviewQuery::parse("?preset=oak"), &presets);
        assert_eq!(preset.choice, SceneChoice::Preset("oak".to_owned()));
    }

    #[test]
    fn smoke_report_passes() {
        let report: serde_json::Value = serde_json::from_str(&smoke_report()).expect("json");
        assert_eq!(report["ok"], true, "{report}");
    }
}
