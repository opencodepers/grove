//! Reusable plant species: one JSON file with the form, generator settings,
//! materials, leaf settings, variation ranges and seed behaviour.
//!
//! A species file is plain text, so it diffs well and a person can read it.
//! Unknown fields are ignored and missing fields take sensible defaults, so a
//! file written by an older build still loads. Only the fields that apply to
//! the plant form are written.

use crate::model::{Materials, PlantForm, TreeParams};
use crate::presets::PresetFile;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Version written into every `.species.json` file.
pub const SPECIES_VERSION: u32 = 2;

/// Folder the app saves species in.
pub const SPECIES_DIR: &str = "grove_species";

/// Folder with the example species shipped in the repository.
pub const EXAMPLES_DIR: &str = "examples/species";

/// Largest range a single variation setting may have. 0.5 is a half-range of
/// 50 percent below or above the base value.
pub const MAX_VARIATION_RANGE: f32 = 0.5;

/// Largest variation amount: 2 doubles every range.
pub const MAX_VARIATION_AMOUNT: f32 = 2.0;

/// Full swing of the lean variation, in degrees.
pub const LEAN_VARIATION_SPAN: f32 = 15.0;

/// Full swing of the twist variation, in degrees.
pub const TWIST_VARIATION_SPAN: f32 = 30.0;

/// How a species picks its seed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeedMode {
    /// Always grow from the stored seed. This is the default, so the same
    /// species always gives the same plant.
    #[default]
    Fixed,
    /// Give each individual plant its own seed, derived from the base seed,
    /// the variation seed and the individual index. The same index always
    /// gives the same plant.
    #[serde(alias = "varied")]
    Random,
}

impl SeedMode {
    pub const ALL: [SeedMode; 2] = [SeedMode::Fixed, SeedMode::Random];

    pub fn label(self) -> &'static str {
        match self {
            SeedMode::Fixed => "Fixed seed",
            SeedMode::Random => "Random per plant",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            SeedMode::Fixed => "fixed",
            SeedMode::Random => "random",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "fixed" | "same" => Some(SeedMode::Fixed),
            "random" | "varied" | "per_plant" | "per-plant" => Some(SeedMode::Random),
            _ => None,
        }
    }
}

/// The seed the species grows from, and how a plant picks it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeedBehaviour {
    /// Fixed uses the value as it is. Random gives each individual its own
    /// seed derived from this value.
    pub mode: SeedMode,
    /// The seed value, or the base seed in Random mode.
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

/// How much one individual may differ from the species base shape.
///
/// Every range is a fraction: 0.1 lets a setting move 10 percent each way.
/// Lean and twist use their own full swing, in degrees. A range of 0 keeps
/// that setting fixed, and a missing range is read as 0.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Variation {
    /// Whole-plant seed for the variation draw. It is mixed with the base
    /// seed, the seed mode and the individual index.
    pub seed: u64,
    /// Overall variation amount, 0 to 2. It scales every range, the leaf
    /// colour shift and the mutation. 0 makes every plant an identical copy,
    /// 1 uses the ranges as written and 2 doubles them.
    #[serde(default = "default_variation_amount")]
    pub amount: f32,
    /// Trunk height range, as a fraction of the base height.
    pub trunk_height: f32,
    /// Trunk radius range, as a fraction of the base radius.
    pub trunk_radius: f32,
    /// Crown spread range, as a fraction of the branch spread.
    #[serde(default)]
    pub crown_spread: f32,
    /// Branch angle range, as a fraction of the split angle.
    pub branch_angle: f32,
    /// Branch count range, as a fraction of the base count.
    pub branch_count: f32,
    /// Foliage size range, as a fraction of the leaf size.
    pub foliage_size: f32,
    /// Leaf colour range, as a fraction of the leaf colour shift.
    #[serde(default)]
    pub leaf_color: f32,
    /// Lean range, as a fraction of 15 degrees.
    pub lean: f32,
    /// Twist range, as a fraction of 30 degrees.
    pub twist: f32,
    /// Mutation amount, 0 to 0.5. Each plant gets extra seeded changes to
    /// gnarl, droop, branch length and sometimes the trunk curve and spread.
    #[serde(default)]
    pub mutation: f32,
}

fn default_variation_amount() -> f32 {
    1.0
}

impl Default for Variation {
    fn default() -> Self {
        Self {
            seed: 0,
            amount: 1.0,
            trunk_height: 0.0,
            trunk_radius: 0.0,
            crown_spread: 0.0,
            branch_angle: 0.0,
            branch_count: 0.0,
            foliage_size: 0.0,
            leaf_color: 0.0,
            lean: 0.0,
            twist: 0.0,
            mutation: 0.0,
        }
    }
}

impl Variation {
    /// No variation at all. A missing variation block reads as this.
    pub fn none() -> Self {
        Self::default()
    }

    /// Small default ranges for a new species, so it stays the same species
    /// while its plants still look like individuals.
    pub fn small() -> Self {
        Self {
            seed: 0,
            amount: 1.0,
            trunk_height: 0.04,
            trunk_radius: 0.04,
            crown_spread: 0.04,
            branch_angle: 0.04,
            branch_count: 0.04,
            foliage_size: 0.04,
            leaf_color: 0.04,
            lean: 0.04,
            twist: 0.04,
            mutation: 0.0,
        }
    }

    /// Clamp every range to its limit. Negative ranges become 0.
    pub fn clamped(self) -> Self {
        let clamp = |value: f32| {
            if value.is_finite() {
                value.clamp(0.0, MAX_VARIATION_RANGE)
            } else {
                0.0
            }
        };
        Self {
            seed: self.seed,
            amount: if self.amount.is_finite() {
                self.amount.clamp(0.0, MAX_VARIATION_AMOUNT)
            } else {
                1.0
            },
            trunk_height: clamp(self.trunk_height),
            trunk_radius: clamp(self.trunk_radius),
            crown_spread: clamp(self.crown_spread),
            branch_angle: clamp(self.branch_angle),
            branch_count: clamp(self.branch_count),
            foliage_size: clamp(self.foliage_size),
            leaf_color: clamp(self.leaf_color),
            lean: clamp(self.lean),
            twist: clamp(self.twist),
            mutation: clamp(self.mutation),
        }
    }

    /// True when every range is zero and the amount is full, so no shape
    /// field changes.
    pub fn is_zero(&self) -> bool {
        let clamped = self.clamped();
        clamped.amount < 1e-6
            || (clamped.trunk_height < 1e-6
                && clamped.trunk_radius < 1e-6
                && clamped.crown_spread < 1e-6
                && clamped.branch_angle < 1e-6
                && clamped.branch_count < 1e-6
                && clamped.foliage_size < 1e-6
                && clamped.leaf_color < 1e-6
                && clamped.lean < 1e-6
                && clamped.twist < 1e-6
                && clamped.mutation < 1e-6)
    }

    /// The generator settings for one individual plant.
    ///
    /// The draw is deterministic: the seed, the variation seed, the seed mode
    /// and `individual` fully decide the result. In Fixed mode the base seed
    /// is kept; in Random mode each individual gets its own seed. Zero ranges
    /// return the base settings unchanged.
    pub fn apply_individual(
        &self,
        base: &TreeParams,
        mode: SeedMode,
        individual: u64,
    ) -> TreeParams {
        let variation = self.clamped();
        let base = base.clamped();
        let mut params = base.clone();
        if mode == SeedMode::Random {
            params.seed = crate::tree::forest::seed_for(base.seed, variation.seed, individual);
        }
        if variation.is_zero() {
            return params.clamped();
        }
        let mut rng = SplitMix64::new(mix64(
            variation
                .seed
                .wrapping_add(individual.wrapping_mul(0x9E37_79B9_7F4A_7C15)),
        ));
        let signed = |rng: &mut SplitMix64| rng.next_f32() * 2.0 - 1.0;

        let amount = variation.amount;
        let r = signed(&mut rng);
        params.trunk_height = base.trunk_height * (1.0 + r * variation.trunk_height * amount);

        let r = signed(&mut rng);
        params.base_radius = base.base_radius * (1.0 + r * variation.trunk_radius * amount);

        let r = signed(&mut rng);
        params.spread = (base.spread * (1.0 + r * variation.crown_spread * amount)).clamp(0.0, 1.0);

        let r = signed(&mut rng);
        let angle_factor = 1.0 + r * variation.branch_angle * amount;
        params.split_angle = base.split_angle * angle_factor;
        for level in params.level_overrides.iter_mut().flatten() {
            level.angle *= angle_factor;
        }

        let r = signed(&mut rng);
        let count_factor = (1.0 + r * variation.branch_count * amount).max(0.0);
        params.branch_count = ((base.branch_count as f32 * count_factor).round() as u32).min(24);
        for level in params.level_overrides.iter_mut().flatten() {
            level.count = ((level.count as f32 * count_factor).round() as u32).min(24);
        }

        let r = signed(&mut rng);
        params.leaf_size = base.leaf_size * (1.0 + r * variation.foliage_size * amount);

        let r = signed(&mut rng);
        params.lean_degrees = base.lean_degrees + r * variation.lean * LEAN_VARIATION_SPAN * amount;

        let r = signed(&mut rng);
        let twist =
            base.forces.twist.strength + r * variation.twist * TWIST_VARIATION_SPAN * amount;
        params.forces.twist.strength = twist;
        if variation.twist > 0.0 && twist.abs() > 1e-4 {
            params.forces.twist.on = true;
        }

        // Mutation: extra seeded changes on every plant, with occasional
        // larger jumps in one trait so a population gets real oddities.
        let mutation = variation.mutation * amount;
        if mutation > 0.0 {
            let r = signed(&mut rng);
            params.gnarl = (base.gnarl + r * mutation * 1.2).clamp(0.0, 1.0);
            let r = signed(&mut rng);
            params.branch_droop = (base.branch_droop + r * mutation * 0.9).clamp(0.0, 1.0);
            let r = signed(&mut rng);
            params.length_ratio = (base.length_ratio * (1.0 + r * mutation * 0.45)).clamp(0.3, 0.9);
            let roll = rng.next_f32();
            let r = signed(&mut rng);
            if roll < mutation * 1.4 {
                params.curve = (base.curve + r * mutation * 2.2).clamp(-1.0, 1.0);
                params.lean_degrees =
                    (params.lean_degrees + r * mutation * 28.0).clamp(-45.0, 45.0);
            }
            let roll = rng.next_f32();
            let r = signed(&mut rng);
            if roll < mutation * 1.1 {
                let delta = if r >= 0.0 { 1.0 } else { -1.0 };
                params.branch_count =
                    ((params.branch_count as f32 + delta * mutation * 8.0).round() as u32).min(24);
                params.split_angle =
                    (params.split_angle + delta * mutation * 22.0).clamp(5.0, 85.0);
            }
        }
        params.clamped()
    }

    /// Apply the ranges to a live plant, keeping its materials as they are.
    pub fn apply_to(&self, params: &mut TreeParams, mode: SeedMode, individual: u64) {
        *params = self.apply_individual(params, mode, individual);
    }

    /// The leaf colour for one individual: the base colour shifted by the
    /// variation's leaf colour range and amount. A zero range returns the
    /// base colour unchanged.
    pub fn apply_leaf_colour(&self, base: [f32; 3], individual: u64) -> [f32; 3] {
        let variation = self.clamped();
        let amount = variation.leaf_color * variation.amount;
        if amount <= 1e-6 {
            return base;
        }
        let mut rng = SplitMix64::new(mix64(
            variation
                .seed
                .wrapping_add(0xC0FF_EE12_3456_789B)
                .wrapping_add(individual.wrapping_mul(0x9E37_79B9_7F4A_7C15)),
        ));
        let signed = |rng: &mut SplitMix64| rng.next_f32() * 2.0 - 1.0;
        let warm = signed(&mut rng) * amount * 0.22;
        let red = signed(&mut rng) * amount * 0.42 + warm;
        let green = signed(&mut rng) * amount * 0.34;
        let blue = signed(&mut rng) * amount * 0.42 - warm * 0.8;
        [
            (base[0] * (1.0 + red)).clamp(0.02, 1.0),
            (base[1] * (1.0 + green)).clamp(0.02, 1.0),
            (base[2] * (1.0 + blue)).clamp(0.02, 1.0),
        ]
    }

    /// True when the leaf colour range can move a base colour.
    pub fn varies_colour(&self) -> bool {
        let clamped = self.clamped();
        clamped.leaf_color > 1e-6 && clamped.amount > 1e-6
    }
}

/// A tiny deterministic generator. Same seed, same numbers on every platform.
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from 0 up to but not including 1.
    fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u32 << 24) as f32)
    }
}

fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn default_version() -> u32 {
    SPECIES_VERSION
}

/// One plant species. Everything a tree, grass tuft, fern, bush or palm needs.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SpeciesFile {
    /// Format version. Older or newer files are checked on load.
    #[serde(default = "default_version")]
    pub version: u32,
    /// The display name shown in the species list.
    pub name: String,
    /// The plant form this species builds.
    pub form: PlantForm,
    /// The seed and how each plant picks it.
    pub seed: SeedBehaviour,
    /// The variation block: one whole-plant seed and the range per setting.
    pub variation: Variation,
    /// The generator settings for the form, including the leaf geometry.
    pub generator: TreeParams,
    /// Bark and leaf colours, textures and maps.
    pub materials: Materials,
    /// The season this species was saved with. Older files load as Summer.
    #[serde(default)]
    pub season: crate::tree::season::Season,
    /// Blend amount between the previous season (0) and `season` (1).
    #[serde(default = "crate::tree::season::default_amount")]
    pub season_amount: f32,
    /// The growth stage this species was saved with. Older files load as Mature.
    #[serde(default)]
    pub stage: crate::tree::growth::GrowthStage,
    /// Blend from `stage` (0) to the next older stage (1).
    #[serde(default = "crate::tree::growth::default_blend")]
    pub stage_blend: f32,
    /// The species lifespan in years: the age at which it reaches Old.
    #[serde(default = "crate::tree::growth::default_lifespan")]
    pub lifespan: f32,
    /// How fast the species moves through its life: 1 is the standard age
    /// curve, more reaches every stage earlier and less later.
    #[serde(default = "crate::tree::growth::default_growth_rate")]
    pub growth_rate: f32,
    /// Age in years. When set, the age drives the stage and blend along the
    /// age curve; when missing the stored stage and blend are used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<f32>,
    /// Stable descriptor id used for files, sharing and the species list.
    #[serde(default)]
    pub id: String,
    /// Which morphology engine and builder creates this species.
    #[serde(default)]
    pub morphology: crate::tree::species_def::MorphologyDescriptor,
    /// Composable organ modules attached to this species.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub organs: Vec<crate::tree::organs::OrganModule>,
    /// Parameter ranges a population may vary through.
    #[serde(default)]
    pub parameter_ranges: crate::tree::species_def::ParameterRanges,
    /// Elevation, slope, moisture, light and temperature tolerances.
    #[serde(default)]
    pub tolerances: crate::tree::species_def::EnvironmentalTolerances,
    /// Growth behaviour through the species life.
    #[serde(default)]
    pub growth: crate::tree::species_def::GrowthBehaviour,
    /// Leaf and flowering timing through the year.
    #[serde(default)]
    pub phenology: crate::tree::species_def::Phenology,
    /// Optional persisted plant graph. It is generated from the generator
    /// settings on demand and kept apart from render meshes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plant_graph: Option<crate::tree::plant_graph::PlantGraph>,
    /// Reusable traits: branching habit, growth form, leaf and root strategy,
    /// reproductive structures, environmental tolerances and seasonal
    /// behaviour. Older files without this block load as None and keep their
    /// stored generator settings unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub traits: Option<crate::tree::traits::SpeciesTraits>,
    /// Advanced override: accept incompatible trait, organ and engine
    /// combinations without the compatibility check.
    #[serde(default, skip_serializing_if = "is_false_bool")]
    pub advanced_override: bool,
}

pub(crate) fn is_false_bool(value: &bool) -> bool {
    !*value
}

impl PartialEq for SpeciesFile {
    fn eq(&self, other: &Self) -> bool {
        // The plant graph is a generated cache; compare it explicitly.
        self.version == other.version
            && self.name == other.name
            && self.form == other.form
            && self.seed == other.seed
            && self.variation == other.variation
            && self.generator == other.generator
            && self.materials == other.materials
            && self.season == other.season
            && self.season_amount == other.season_amount
            && self.stage == other.stage
            && self.stage_blend == other.stage_blend
            && self.lifespan == other.lifespan
            && self.growth_rate == other.growth_rate
            && self.age == other.age
            && self.id == other.id
            && self.morphology == other.morphology
            && self.organs == other.organs
            && self.parameter_ranges == other.parameter_ranges
            && self.tolerances == other.tolerances
            && self.growth == other.growth
            && self.phenology == other.phenology
            && self.traits == other.traits
            && self.advanced_override == other.advanced_override
    }
}

impl Default for SpeciesFile {
    fn default() -> Self {
        Self {
            version: SPECIES_VERSION,
            name: "Untitled species".to_owned(),
            form: PlantForm::Tree,
            seed: SeedBehaviour::default(),
            variation: Variation::none(),
            generator: TreeParams::default(),
            materials: Materials::default(),
            season: crate::tree::season::Season::Summer,
            season_amount: crate::tree::season::default_amount(),
            stage: crate::tree::growth::GrowthStage::Mature,
            stage_blend: 0.0,
            lifespan: crate::tree::growth::default_lifespan(),
            growth_rate: crate::tree::growth::default_growth_rate(),
            age: None,
            id: String::new(),
            morphology: crate::tree::species_def::MorphologyDescriptor::default(),
            organs: Vec::new(),
            parameter_ranges: crate::tree::species_def::ParameterRanges::default(),
            tolerances: crate::tree::species_def::EnvironmentalTolerances::default(),
            growth: crate::tree::species_def::GrowthBehaviour::default(),
            phenology: crate::tree::species_def::Phenology::default(),
            plant_graph: None,
            traits: None,
            advanced_override: false,
        }
    }
}

impl SpeciesFile {
    /// Build a species from a live plant. The form and the seed are copied into
    /// the generator too, so a hand edit of the file keeps them in step. The
    /// species gets small default variation ranges and a fixed seed.
    pub fn from_plant(name: impl Into<String>, params: &TreeParams, materials: &Materials) -> Self {
        let mut variation = Variation::small();
        variation.seed = params.seed;
        let seed = SeedBehaviour {
            mode: SeedMode::Fixed,
            value: params.seed,
        };
        Self::from_plant_with(name, params, materials, seed, variation)
    }

    /// Build a species from a live plant, keeping its seed mode and variation.
    pub fn from_plant_with_variation(
        name: impl Into<String>,
        params: &TreeParams,
        materials: &Materials,
        mode: SeedMode,
        variation: Variation,
    ) -> Self {
        let mut seed = SeedBehaviour {
            mode,
            value: params.seed,
        };
        if seed.value == 0 {
            seed.value = params.seed;
        }
        Self::from_plant_with(name, params, materials, seed, variation)
    }

    fn from_plant_with(
        name: impl Into<String>,
        params: &TreeParams,
        materials: &Materials,
        seed: SeedBehaviour,
        variation: Variation,
    ) -> Self {
        let name = name.into();
        let name = name.trim();
        let name = if name.is_empty() {
            "Untitled species".to_owned()
        } else {
            name.to_owned()
        };
        let mut generator = params.clamped();
        generator.form = params.form;
        generator.seed = seed.value;
        let generator = tidy_generator(generator, params.form);
        let variation = variation.clamped();
        let traits = crate::tree::traits::SpeciesTraits::for_plant(
            params.form,
            params.evergreen,
            &generator.species_builder,
        );
        let species = Self {
            version: SPECIES_VERSION,
            name: name.clone(),
            form: params.form,
            seed,
            variation: variation.clone(),
            generator: generator.clone(),
            materials: materials.clone(),
            season: crate::tree::season::Season::Summer,
            season_amount: crate::tree::season::default_amount(),
            stage: crate::tree::growth::GrowthStage::Mature,
            stage_blend: 0.0,
            lifespan: crate::tree::growth::default_lifespan(),
            growth_rate: crate::tree::growth::default_growth_rate(),
            age: None,
            id: crate::tree::species_def::slugify(&name),
            morphology: crate::tree::species_def::MorphologyDescriptor::for_form(params.form),
            organs: generator.organs.clone(),
            parameter_ranges: crate::tree::species_def::ParameterRanges::from_variation(
                &variation, &generator,
            )
            .for_form(params.form),
            tolerances: crate::tree::species_def::EnvironmentalTolerances::default(),
            growth: crate::tree::species_def::GrowthBehaviour::from_legacy(
                crate::tree::growth::default_lifespan(),
                crate::tree::growth::default_growth_rate(),
            ),
            phenology: crate::tree::species_def::Phenology::for_plant(
                params.evergreen,
                params.form,
            ),
            plant_graph: None,
            traits: Some(traits),
            advanced_override: false,
        };
        species
    }

    /// Set the species growth stage and blend amount, clamped to range. This
    /// clears any saved age, so the stage and blend drive the look again.
    pub fn with_stage(mut self, stage: crate::tree::growth::GrowthStage, amount: f32) -> Self {
        self.stage = stage;
        self.stage_blend = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.age = None;
        self
    }

    /// Set the species lifespan in years, clamped to the accepted range. A
    /// saved age stays inside the new lifespan.
    pub fn with_lifespan(mut self, years: f32) -> Self {
        self.lifespan = crate::tree::growth::clamp_lifespan(years);
        self.growth.lifespan = self.lifespan;
        self.age = self
            .age
            .map(|age| crate::tree::growth::clamp_age(age, self.lifespan));
        self
    }

    /// Set the species growth rate, clamped to the accepted range.
    pub fn with_growth_rate(mut self, rate: f32) -> Self {
        self.growth_rate = crate::tree::growth::clamp_growth_rate(rate);
        self.growth.growth_rate = self.growth_rate;
        self
    }

    /// Set the age in years. The age drives the stage and blend along the age
    /// curve, and the stored stage and blend are kept in step with it.
    pub fn with_age(mut self, years: f32) -> Self {
        let years = crate::tree::growth::clamp_age(years, self.lifespan);
        let (stage, blend) =
            crate::tree::growth::age_to_stage(years, self.lifespan, self.growth_rate);
        self.age = Some(years);
        self.stage = stage;
        self.stage_blend = blend;
        self
    }

    /// Set the saved age state: Some uses the age, None clears it and keeps
    /// the current stage and blend.
    pub fn with_age_state(mut self, age: Option<f32>) -> Self {
        match age {
            Some(years) => self.with_age(years),
            None => {
                self.age = None;
                self
            }
        }
    }

    /// The stage and blend this species actually builds with: from the saved
    /// age when there is one, else the stored stage and blend.
    pub fn effective_stage(&self) -> (crate::tree::growth::GrowthStage, f32) {
        match self.age {
            Some(age) => {
                let params = self.params();
                let speed = crate::tree::growth::single_site_growth_speed(
                    &params.environment,
                    params.seed,
                    params.place,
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

    /// The species age in years: the saved age, or the age of the stored
    /// stage and blend for this lifespan and growth rate.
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

    /// The age band of the species' current stage in years.
    pub fn stage_age_range(&self) -> (f32, f32) {
        let (stage, _) = self.effective_stage();
        crate::tree::growth::stage_age_range(stage, self.lifespan, self.growth_rate)
    }

    /// The growth look at the species' stage and blend amount, from its age
    /// when it has one.
    pub fn stage_look(&self) -> crate::tree::growth::GrowthLook {
        let (stage, blend) = self.effective_stage();
        stage.look_at(blend)
    }

    /// The species generator settings with the growth stage applied.
    pub fn stage_params(&self) -> TreeParams {
        let (stage, blend) = self.effective_stage();
        crate::tree::growth::stage_params(&self.params(), stage, blend)
    }

    /// The species generator settings with the season and growth stage applied.
    pub fn effective_params(&self) -> TreeParams {
        let (stage, blend) = self.effective_stage();
        crate::tree::growth::stage_params(&self.seasonal_params(), stage, blend)
    }

    /// Set the species season and blend amount, clamped to range.
    pub fn with_season(mut self, season: crate::tree::season::Season, amount: f32) -> Self {
        self.season = season;
        self.season_amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self
    }

    /// The season look at the species' blend amount.
    pub fn season_look(&self) -> crate::tree::season::SeasonLook {
        self.season.look_at(self.season_amount)
    }

    /// The species materials with the season applied.
    pub fn seasonal_materials(&self) -> Materials {
        crate::tree::season::seasonal_materials(&self.materials, self.season, self.season_amount)
    }

    /// The species generator settings with the season leaf density applied.
    pub fn seasonal_params(&self) -> TreeParams {
        crate::tree::season::seasonal_params(&self.params(), self.season, self.season_amount)
    }

    /// The generator settings with the species form and seed applied. This is
    /// the base plant, before any variation ranges are applied.
    pub fn params(&self) -> TreeParams {
        let mut params = self.generator.clamped();
        params.form = self.form;
        params.seed = self.seed.value;
        let mut params = params.clamped();
        if let Some(traits) = &self.traits {
            traits.apply_to(&mut params);
        }
        params
    }

    /// The stored traits, or the traits inferred for this plant when an older
    /// species file has no trait block.
    pub fn effective_traits(&self) -> crate::tree::traits::SpeciesTraits {
        self.traits.clone().unwrap_or_else(|| {
            crate::tree::traits::SpeciesTraits::for_plant(
                self.form,
                self.generator.evergreen,
                &self.generator.species_builder,
            )
        })
    }

    /// Replace the reusable traits. Incompatible trait, organ and engine
    /// combinations are rejected unless the advanced override is on.
    pub fn set_traits(&mut self, traits: crate::tree::traits::SpeciesTraits) -> Result<(), String> {
        traits.validate()?;
        crate::tree::traits::validate_compatibility(
            &self.morphology.engine,
            &traits,
            &self.organs,
            self.advanced_override,
        )?;
        self.tolerances = traits.tolerances.clone();
        self.traits = Some(traits);
        Ok(())
    }

    /// Turn the advanced compatibility override on or off.
    pub fn set_advanced_override(&mut self, allow: bool) -> Result<(), String> {
        if !allow {
            let traits = self.effective_traits();
            crate::tree::traits::validate_compatibility(
                &self.morphology.engine,
                &traits,
                &self.organs,
                false,
            )?;
        }
        self.advanced_override = allow;
        Ok(())
    }

    /// The settings for one individual plant, by index. Index 0 with a fixed
    /// seed and zero ranges is the base shape.
    pub fn individual_params(&self, index: u64) -> TreeParams {
        self.variation
            .apply_individual(&self.params(), self.seed.mode, index)
    }

    /// The same, keeping the old scatter seed behaviour: a forest passes a
    /// per-tree scatter seed and gets a mixed seed in Random mode. Kept for
    /// callers written before individual indices existed.
    pub fn params_with_scatter(&self, scatter: Option<u64>) -> TreeParams {
        let index = match (self.seed.mode, scatter) {
            (SeedMode::Random, Some(scatter)) => crate::tree::forest::seed_for(0, scatter, 0),
            _ => 0,
        };
        self.individual_params(index)
    }

    /// Copy the base species into the live plant settings.
    pub fn apply(&self, params: &mut TreeParams, materials: &mut Materials) {
        *params = self.params();
        *materials = self.materials.clone();
    }

    /// Copy one individual of the species into the live plant settings.
    pub fn apply_individual(&self, params: &mut TreeParams, materials: &mut Materials, index: u64) {
        *params = self.individual_params(index);
        *materials = self.materials.clone();
    }

    /// Set the seed mode and keep the base seed in step.
    pub fn set_seed_mode(&mut self, mode: SeedMode, base_seed: u64) {
        self.seed = SeedBehaviour {
            mode,
            value: base_seed,
        };
        self.generator.seed = base_seed;
    }

    /// Pretty JSON with a closing newline, so the file diffs cleanly. Only the
    /// fields that apply to this plant form are kept.
    pub fn to_json(&self) -> Result<String, String> {
        let mut synced = self.clone();
        crate::tree::species_def::sync_species_descriptor(&mut synced);
        synced.ensure_plant_graph()?;
        let mut value =
            serde_json::to_value(&synced).map_err(|e| format!("Cannot write JSON: {e}"))?;
        if let Some(generator) = value
            .get_mut("generator")
            .and_then(serde_json::Value::as_object_mut)
        {
            let allowed = generator_keys(self.form);
            generator.retain(|key, _| allowed.contains(&key.as_str()));
            generator.remove("form");
            generator.remove("seed");
        }
        if let Some(variation) = value
            .get_mut("variation")
            .and_then(serde_json::Value::as_object_mut)
        {
            let allowed = variation_keys(self.form);
            variation.retain(|key, _| allowed.contains(&key.as_str()));
        }
        let mut json =
            serde_json::to_string_pretty(&value).map_err(|e| format!("Cannot write JSON: {e}"))?;
        json.push('\n');
        Ok(json)
    }

    /// Read a species from JSON text. Unknown fields are ignored and missing
    /// fields take their defaults.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let species: Self =
            serde_json::from_str(text).map_err(|e| format!("Cannot read species JSON: {e}"))?;
        let source_version = species.version;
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
        let generator = tidy_generator(generator, species.form);
        let lifespan = crate::tree::growth::clamp_lifespan(species.lifespan);
        let mut out = Self {
            version: SPECIES_VERSION,
            name,
            form: species.form,
            seed: species.seed,
            variation: species.variation.clamped(),
            generator,
            materials: species.materials,
            season: species.season,
            season_amount: if species.season_amount.is_finite() {
                species.season_amount.clamp(0.0, 1.0)
            } else {
                1.0
            },
            stage: species.stage,
            stage_blend: if species.stage_blend.is_finite() {
                species.stage_blend.clamp(0.0, 1.0)
            } else {
                0.0
            },
            lifespan,
            growth_rate: crate::tree::growth::clamp_growth_rate(species.growth_rate),
            age: species
                .age
                .map(|age| crate::tree::growth::clamp_age(age, lifespan)),
            id: species.id,
            morphology: species.morphology,
            organs: species.organs,
            parameter_ranges: species.parameter_ranges,
            tolerances: species.tolerances,
            growth: species.growth,
            phenology: species.phenology,
            plant_graph: species.plant_graph,
            traits: species.traits,
            advanced_override: species.advanced_override,
        };
        crate::tree::species_def::migrate_species(&mut out, source_version);
        crate::tree::species_def::validate_species(&out)?;
        out.ensure_plant_graph()?;
        Ok(out)
    }

    /// The full composed descriptor view of this species.
    pub fn descriptor(&self) -> crate::tree::species_def::SpeciesDescriptor {
        crate::tree::species_def::descriptor_of(self)
    }

    /// Rebuild a species from a composed descriptor view.
    pub fn from_descriptor(
        descriptor: crate::tree::species_def::SpeciesDescriptor,
    ) -> Result<Self, String> {
        crate::tree::species_def::species_from_descriptor(descriptor)
    }

    /// Validate this descriptor and every block it composes.
    pub fn validate(&self) -> Result<(), String> {
        crate::tree::species_def::validate_species(self)
    }

    /// Keep the descriptor mirror fields in step with the generator and
    /// top-level legacy fields.
    pub fn sync_descriptor(&mut self) {
        crate::tree::species_def::sync_species_descriptor(self);
    }

    /// Make sure the species owns its generated plant graph.
    pub fn ensure_plant_graph(&mut self) -> Result<(), String> {
        crate::tree::species_def::ensure_species_graph(self)
    }

    /// Return a copy carrying its current plant graph.
    pub fn with_plant_graph(mut self) -> Result<Self, String> {
        self.ensure_plant_graph()?;
        Ok(self)
    }
}

/// Drop the fields that do not apply to a form and put their defaults back,
/// so a built species and a reloaded one compare and build the same.
fn tidy_generator(generator: TreeParams, form: PlantForm) -> TreeParams {
    let Ok(mut value) = serde_json::to_value(&generator) else {
        return generator.clamped();
    };
    if let Some(object) = value.as_object_mut() {
        object.remove("form");
        object.remove("seed");
        let allowed = generator_keys(form);
        object.retain(|key, _| allowed.contains(&key.as_str()));
    }
    let mut tidied: TreeParams = serde_json::from_value(value).unwrap_or_default();
    tidied.form = form;
    tidied.seed = generator.seed;
    tidied.clamped()
}

const LEAF_KEYS: &[&str] = &[
    "leaf_kind",
    "leaf_cards",
    "leaf_fold_degrees",
    "leaf_card_width",
    "leaf_card_height",
    "leaf_back_spacing",
    "leaf_shape_kind",
    "leaf_form",
    "leaf_thickness",
    "leaf_stem",
    "leaf_roll_degrees",
    "leaf_pitch_degrees",
    "leaf_scale_variation",
    "leaf_tint_amount",
    "leaf_placement",
    "leaf_count_per_meter",
    "leaf_offset",
    "leaf_spread",
    "leaf_density",
    "leaf_size",
    "leaf_aspect",
    "leaf_mesh",
    "leaf_curl",
    "leaf_cup",
    "leaf_twist_degrees",
    "leaf_fill",
    "leaf_vein_relief",
];

const OUTPUT_KEYS: &[&str] = &[
    "radial_segments",
    "segments_per_branch",
    "cap",
    "lod_switch",
    "billboard_planes",
    "cast_shadow",
    "bark_relief_height",
    "bark_relief_subdiv",
];

const TREE_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "taper",
    "root_flare",
    "curve",
    "lean_degrees",
    "stems",
    "branch_count",
    "branch_start",
    "split_angle",
    "spread",
    "children_per_split",
    "length_ratio",
    "levels",
    "crown_taper",
    "branch_droop",
    "gnarl",
    "displacement_bakes",
    "bend_curve",
    "taper_curve",
    "level_curves",
    "level_bend_curves",
    "level_overrides",
    "zones",
    "forces",
    "prune",
    "knots",
    "habit",
    "roots",
];

const GRASS_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "curve",
    "lean_degrees",
    "spread",
    "branch_droop",
];

const FERN_KEYS: &[&str] = &["trunk_height", "base_radius", "spread", "branch_droop"];

const BUSH_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "spread",
    "branch_droop",
    "gnarl",
];

const PALM_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "taper",
    "curve",
    "lean_degrees",
    "spread",
    "branch_droop",
];

const SHRUB_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "taper",
    "root_flare",
    "curve",
    "lean_degrees",
    "stems",
    "branch_count",
    "spread",
    "branch_droop",
    "gnarl",
    "roots",
];

const GROUND_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "spread",
    "branch_droop",
    "gnarl",
];

const FLOWER_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "taper",
    "curve",
    "lean_degrees",
    "spread",
    "branch_droop",
];

const CLIMBER_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "taper",
    "root_flare",
    "curve",
    "lean_degrees",
    "stems",
    "branch_count",
    "spread",
    "branch_droop",
    "gnarl",
    "roots",
];

const HERB_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "spread",
    "branch_droop",
    "gnarl",
    "curve",
    "lean_degrees",
    "flower_tint",
];

const ROSETTE_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "spread",
    "branch_droop",
    "curve",
    "lean_degrees",
    "flower_tint",
];

const SUCCULENT_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "spread",
    "branch_droop",
    "gnarl",
    "curve",
    "lean_degrees",
    "stems",
    "flower_tint",
    "evergreen",
];

const VINE_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "taper",
    "curve",
    "lean_degrees",
    "spread",
    "branch_droop",
    "gnarl",
    "stems",
    "evergreen",
];

const RHIZOME_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "spread",
    "branch_droop",
    "gnarl",
    "curve",
    "lean_degrees",
    "flower_tint",
];

const AQUATIC_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "spread",
    "branch_droop",
    "curve",
    "lean_degrees",
    "flower_tint",
];

const COLONY_KEYS: &[&str] = &[
    "trunk_height",
    "base_radius",
    "spread",
    "curve",
    "gnarl",
    "branch_droop",
    "evergreen",
];

/// The generator keys that apply to one plant form.
pub fn generator_keys(form: PlantForm) -> Vec<&'static str> {
    let form_keys: &[&str] = match form {
        PlantForm::Tree => TREE_KEYS,
        PlantForm::Grass => GRASS_KEYS,
        PlantForm::Herb => HERB_KEYS,
        PlantForm::Rosette => ROSETTE_KEYS,
        PlantForm::Fern => FERN_KEYS,
        PlantForm::Succulent => SUCCULENT_KEYS,
        PlantForm::Vine => VINE_KEYS,
        PlantForm::Rhizome => RHIZOME_KEYS,
        PlantForm::Aquatic => AQUATIC_KEYS,
        PlantForm::Colony => COLONY_KEYS,
        PlantForm::Bush => BUSH_KEYS,
        PlantForm::Palm => PALM_KEYS,
        PlantForm::Shrub => SHRUB_KEYS,
        PlantForm::Ground => GROUND_KEYS,
        PlantForm::Flower => FLOWER_KEYS,
        PlantForm::Climber => CLIMBER_KEYS,
    };
    let mut keys = Vec::new();
    keys.extend_from_slice(form_keys);
    keys.extend_from_slice(LEAF_KEYS);
    keys.extend_from_slice(OUTPUT_KEYS);
    // Environment-aware growth settings belong to every plant form too.
    keys.push("environment");
    // Hand-placed branch and leaf-cluster overrides travel with every form.
    keys.push("overrides");
    // Seeded crown shape, branch spread and leaf clumping travel too.
    keys.push("crown_variance");
    // A drawn leaf outline from the leaf-mesh editor travels with every form.
    keys.push("custom_leaf");
    // Organ library modules attach to every plant form too.
    keys.push("organs");
    // A named species builder travels with every form so a reloaded species
    // file builds the same variant it was saved from.
    keys.push("species_builder");
    keys
}

/// The variation keys that apply to one plant form.
pub fn variation_keys(form: PlantForm) -> Vec<&'static str> {
    let mut keys = vec![
        "seed",
        "trunk_height",
        "trunk_radius",
        "crown_spread",
        "foliage_size",
        "leaf_color",
        "lean",
        "twist",
        "mutation",
    ];
    if matches!(
        form,
        PlantForm::Tree | PlantForm::Shrub | PlantForm::Climber
    ) {
        keys.push("branch_angle");
        keys.push("branch_count");
    }
    keys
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
        SeedMode::Random => "random".to_owned(),
    }
}
