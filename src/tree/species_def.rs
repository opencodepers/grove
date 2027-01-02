//! Data-driven species definitions: the validated, versioned descriptor that
//! composes morphology, organ modules, generator settings, parameter ranges,
//! environmental tolerances, growth behaviour, phenology, variation and
//! materials. Built-in and user-created species use this same format.

use crate::model::{Materials, PlantForm, TreeParams};
use crate::species::{SPECIES_VERSION, SpeciesFile, Variation};
use crate::tree::organs::{OrganModule, validate_module};
use crate::tree::plant_graph::{
    GraphEngine, GrowthStage, GrowthState, PlantGraph, build_plant_graph_with_growth,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Folder custom species are saved in by the desktop app.
pub const CUSTOM_SPECIES_DIR: &str = "grove_species";

fn default_leaf_out() -> u8 {
    4
}

fn default_leaf_drop() -> u8 {
    10
}

fn default_flowering() -> u8 {
    5
}

fn default_fruiting() -> u8 {
    9
}

/// The morphology block says which engine builds the species and which
/// builder inside that engine creates its base body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MorphologyDescriptor {
    /// `tree` for the branching tree engine, `forms` for the plant forms
    /// engine. Always matches `form`.
    pub engine: String,
    /// Builder name, for example `branching_tree` or `grass_tuft`.
    pub builder: String,
    /// Plant form this descriptor builds.
    pub form: PlantForm,
    /// Free text notes for a custom species.
    pub notes: String,
}

impl Default for MorphologyDescriptor {
    fn default() -> Self {
        Self {
            engine: "tree".to_owned(),
            builder: "branching_tree".to_owned(),
            form: PlantForm::Tree,
            notes: String::new(),
        }
    }
}

impl MorphologyDescriptor {
    pub fn for_form(form: PlantForm) -> Self {
        let builder = match form {
            PlantForm::Tree => "branching_tree",
            PlantForm::Grass => "grass_tuft",
            PlantForm::Herb => "herb_tuft",
            PlantForm::Rosette => "rosette_leaves",
            PlantForm::Fern => "frond_plant",
            PlantForm::Succulent => "segmented_succulent",
            PlantForm::Vine => "climbing_vine",
            PlantForm::Rhizome => "runner_shoots",
            PlantForm::Aquatic => "aquatic_pads",
            PlantForm::Colony => "colony_mat",
            PlantForm::Bush => "bush_canes",
            PlantForm::Palm => "palm_crown",
            PlantForm::Shrub => "shrub_branches",
            PlantForm::Ground => "ground_mat",
            PlantForm::Flower => "flower_stems",
            PlantForm::Climber => "climber_vines",
        };
        Self {
            engine: GraphEngine::for_form(form).id().to_owned(),
            builder: builder.to_owned(),
            form,
            notes: String::new(),
        }
    }

    pub fn expected_engine(form: PlantForm) -> &'static str {
        GraphEngine::for_form(form).id()
    }
}

/// Inclusive range for one parameter.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Range {
    pub min: f32,
    pub max: f32,
}

impl Range {
    pub fn new(min: f32, max: f32) -> Self {
        Self { min, max }
    }

    pub fn symmetric(half: f32) -> Self {
        Self {
            min: -half.abs(),
            max: half.abs(),
        }
    }

    pub fn is_valid(&self) -> bool {
        self.min.is_finite() && self.max.is_finite() && self.min <= self.max
    }
}

/// Ranges for the main generator settings. They tell a forest or a variation
/// pass how far each individual may move from the base plant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParameterRanges {
    pub trunk_height: Range,
    pub trunk_radius: Range,
    pub crown_spread: Range,
    /// Tree-only range; omitted from non-tree species files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch_angle: Option<Range>,
    /// Tree-only range; omitted from non-tree species files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch_count: Option<Range>,
    pub foliage_size: Range,
    pub leaf_color: Range,
    pub lean: Range,
    pub twist: Range,
    pub mutation: Range,
}

impl Default for ParameterRanges {
    fn default() -> Self {
        Self::from_variation(&Variation::small(), &TreeParams::default())
    }
}

impl ParameterRanges {
    /// Build descriptor ranges from a species variation block.
    pub fn from_variation(variation: &Variation, _params: &TreeParams) -> Self {
        let variation = variation.clamped();
        let amount = variation.amount;
        Self {
            trunk_height: Range::symmetric(variation.trunk_height * amount),
            trunk_radius: Range::symmetric(variation.trunk_radius * amount),
            crown_spread: Range::symmetric(variation.crown_spread * amount),
            branch_angle: Some(Range::symmetric(variation.branch_angle * amount)),
            branch_count: Some(Range::symmetric(variation.branch_count * amount)),
            foliage_size: Range::symmetric(variation.foliage_size * amount),
            leaf_color: Range::symmetric(variation.leaf_color * amount),
            lean: Range::symmetric(variation.lean * amount),
            twist: Range::symmetric(variation.twist * amount),
            mutation: Range::new(0.0, (variation.mutation * amount).max(0.0)),
        }
    }

    /// Keep only the parameter ranges that apply to this plant form.
    /// Branches are tree-only; non-tree species carry the other eight ranges.
    pub fn for_form(mut self, form: PlantForm) -> Self {
        if form != PlantForm::Tree {
            self.branch_angle = None;
            self.branch_count = None;
        }
        self
    }

    pub fn ranges(&self) -> [(&'static str, Range); 10] {
        [
            ("trunk_height", self.trunk_height),
            ("trunk_radius", self.trunk_radius),
            ("crown_spread", self.crown_spread),
            (
                "branch_angle",
                self.branch_angle.unwrap_or(Range::new(0.0, 0.0)),
            ),
            (
                "branch_count",
                self.branch_count.unwrap_or(Range::new(0.0, 0.0)),
            ),
            ("foliage_size", self.foliage_size),
            ("leaf_color", self.leaf_color),
            ("lean", self.lean),
            ("twist", self.twist),
            ("mutation", self.mutation),
        ]
    }

    pub fn validate(&self) -> Result<(), String> {
        for (name, range) in self.ranges() {
            if !range.is_valid() {
                return Err(format!(
                    "Parameter range \"{name}\" is invalid: min {} max {}.",
                    range.min, range.max
                ));
            }
            if range.min < -4.0 || range.max > 4.0 {
                return Err(format!(
                    "Parameter range \"{name}\" is outside the accepted -4..4 span."
                ));
            }
        }
        Ok(())
    }
}

/// Where the species can grow: elevation, slope, moisture, light and
/// temperature tolerances.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EnvironmentalTolerances {
    /// Elevation range in metres.
    pub elevation: [f32; 2],
    /// Slope range in degrees.
    pub slope: [f32; 2],
    /// Soil moisture range, 0 dry to 1 wet.
    pub moisture: [f32; 2],
    /// Light range, 0 deep shade to 1 full sun.
    pub light: [f32; 2],
    pub frost_hardy: bool,
    pub drought_tolerant: bool,
    pub min_temperature_c: f32,
    pub max_temperature_c: f32,
}

impl Default for EnvironmentalTolerances {
    fn default() -> Self {
        Self {
            elevation: crate::tree::ecosystem::NEUTRAL_ELEVATION,
            slope: crate::tree::ecosystem::NEUTRAL_SLOPE,
            moisture: crate::tree::ecosystem::NEUTRAL_MOISTURE,
            light: crate::tree::ecosystem::NEUTRAL_LIGHT,
            frost_hardy: true,
            drought_tolerant: false,
            min_temperature_c: -25.0,
            max_temperature_c: 40.0,
        }
    }
}

impl EnvironmentalTolerances {
    pub fn validate(&self) -> Result<(), String> {
        let ranges: [(&str, [f32; 2], f32, f32); 4] = [
            ("elevation", self.elevation, -1500.0, 6000.0),
            ("slope", self.slope, 0.0, 90.0),
            ("moisture", self.moisture, 0.0, 1.0),
            ("light", self.light, 0.0, 1.0),
        ];
        for (name, range, low, high) in ranges {
            if range.iter().any(|value| !value.is_finite())
                || range[0] > range[1]
                || range[0] < low
                || range[1] > high
            {
                return Err(format!(
                    "Tolerance \"{name}\" must be two ordered numbers inside {low}..{high}."
                ));
            }
        }
        if !self.min_temperature_c.is_finite()
            || !self.max_temperature_c.is_finite()
            || self.min_temperature_c > self.max_temperature_c
        {
            return Err("Temperature tolerance must be two ordered finite numbers.".to_owned());
        }
        Ok(())
    }

    /// True when all environmental ranges are the neutral full range.
    pub fn is_neutral(&self) -> bool {
        self.elevation == crate::tree::ecosystem::NEUTRAL_ELEVATION
            && self.slope == crate::tree::ecosystem::NEUTRAL_SLOPE
            && self.moisture == crate::tree::ecosystem::NEUTRAL_MOISTURE
            && self.light == crate::tree::ecosystem::NEUTRAL_LIGHT
    }

    /// Apply the tolerances as ecosystem preferences where Grove already has
    /// matching range fields. Kept as a small helper for the species UI.
    pub fn summary(&self) -> String {
        format!(
            "elev {:.0}..{:.0} m · slope {:.0}..{:.0}° · moisture {:.2}..{:.2} · light {:.2}..{:.2}",
            self.elevation[0],
            self.elevation[1],
            self.slope[0],
            self.slope[1],
            self.moisture[0],
            self.moisture[1],
            self.light[0],
            self.light[1]
        )
    }
}

/// How the species grows through its life. Lifespan and growth rate mirror the
/// top-level species fields; the remaining fields describe growth habit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GrowthBehaviour {
    pub lifespan: f32,
    pub growth_rate: f32,
    /// Overall growth vigour, 0..1.
    pub vigour: f32,
    /// Apical dominance, 0 bushy to 1 strongly upright.
    pub apical_dominance: f32,
    /// True when the plant can sprout from cut stems or roots.
    pub sprouting: bool,
}

impl Default for GrowthBehaviour {
    fn default() -> Self {
        Self {
            lifespan: crate::tree::growth::default_lifespan(),
            growth_rate: crate::tree::growth::default_growth_rate(),
            vigour: 1.0,
            apical_dominance: 0.65,
            sprouting: true,
        }
    }
}

impl GrowthBehaviour {
    pub fn from_legacy(lifespan: f32, growth_rate: f32) -> Self {
        Self {
            lifespan,
            growth_rate,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.lifespan.is_finite() || self.lifespan <= 0.0 {
            return Err("Growth lifespan must be a positive number.".to_owned());
        }
        if !self.growth_rate.is_finite() || self.growth_rate <= 0.0 {
            return Err("Growth rate must be a positive number.".to_owned());
        }
        for (name, value) in [
            ("vigour", self.vigour),
            ("apical_dominance", self.apical_dominance),
        ] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(format!("Growth {name} must be between 0 and 1."));
            }
        }
        Ok(())
    }
}

/// Seasonal timing and leaf habit of a species.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Phenology {
    pub deciduous: bool,
    /// Month leaves come out, 1..12.
    pub leaf_out_month: u8,
    /// Month leaves drop, 1..12.
    #[serde(default = "default_leaf_drop")]
    pub leaf_drop_month: u8,
    /// Peak flowering month, 1..12.
    #[serde(default = "default_flowering")]
    pub flowering_month: u8,
    /// Peak fruiting or seed month, 1..12.
    #[serde(default = "default_fruiting")]
    pub fruiting_month: u8,
    /// Leaf colour shift in autumn.
    pub autumn_color: [f32; 3],
}

impl Default for Phenology {
    fn default() -> Self {
        Self {
            deciduous: true,
            leaf_out_month: default_leaf_out(),
            leaf_drop_month: default_leaf_drop(),
            flowering_month: default_flowering(),
            fruiting_month: default_fruiting(),
            autumn_color: [0.82, 0.42, 0.12],
        }
    }
}

impl Phenology {
    pub fn for_plant(evergreen: bool, form: PlantForm) -> Self {
        let evergreen = evergreen
            || matches!(
                form,
                PlantForm::Palm | PlantForm::Fern | PlantForm::Succulent | PlantForm::Colony
            );
        let mut phenology = Self::default();
        phenology.deciduous = !evergreen;
        if matches!(
            form,
            PlantForm::Grass
                | PlantForm::Ground
                | PlantForm::Flower
                | PlantForm::Herb
                | PlantForm::Rosette
                | PlantForm::Aquatic
        ) {
            phenology.leaf_out_month = 3;
            phenology.leaf_drop_month = 11;
        }
        if matches!(form, PlantForm::Vine | PlantForm::Rhizome) {
            phenology.leaf_out_month = 4;
            phenology.leaf_drop_month = 10;
            phenology.flowering_month = 5;
            phenology.fruiting_month = 9;
        }
        if matches!(form, PlantForm::Herb | PlantForm::Rosette) {
            phenology.flowering_month = 6;
            phenology.fruiting_month = 8;
        }
        if matches!(form, PlantForm::Palm | PlantForm::Fern) {
            phenology.flowering_month = 6;
            phenology.fruiting_month = 10;
        }
        phenology
    }

    pub fn validate(&self) -> Result<(), String> {
        for (name, month) in [
            ("leaf_out_month", self.leaf_out_month),
            ("leaf_drop_month", self.leaf_drop_month),
            ("flowering_month", self.flowering_month),
            ("fruiting_month", self.fruiting_month),
        ] {
            if !(1..=12).contains(&month) {
                return Err(format!("Phenology {name} must be a month from 1 to 12."));
            }
        }
        if self
            .autumn_color
            .iter()
            .any(|c| !c.is_finite() || *c < 0.0 || *c > 4.0)
        {
            return Err("Phenology autumn colour must be finite and non-negative.".to_owned());
        }
        Ok(())
    }

    pub fn summary(&self) -> String {
        let habit = if self.deciduous {
            "deciduous"
        } else {
            "evergreen"
        };
        format!(
            "{habit} · leaf out month {} · drop month {} · flower month {} · fruit month {}",
            self.leaf_out_month, self.leaf_drop_month, self.flowering_month, self.fruiting_month
        )
    }
}

/// The complete species descriptor view: every block composed into one
/// validated object. `SpeciesFile` serializes these same fields directly, and
/// this view is the API used by tools, tests and the descriptor editor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpeciesDescriptor {
    pub id: String,
    pub name: String,
    pub version: u32,
    pub morphology: MorphologyDescriptor,
    pub organs: Vec<OrganModule>,
    pub generator: TreeParams,
    pub parameter_ranges: ParameterRanges,
    pub tolerances: EnvironmentalTolerances,
    pub growth: GrowthBehaviour,
    pub phenology: Phenology,
    pub variation: Variation,
    pub materials: Materials,
    pub seed: crate::species::SeedBehaviour,
    pub season: crate::tree::season::Season,
    pub season_amount: f32,
    pub stage: crate::tree::growth::GrowthStage,
    pub stage_blend: f32,
    pub lifespan: f32,
    pub growth_rate: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plant_graph: Option<PlantGraph>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub traits: Option<crate::tree::traits::SpeciesTraits>,
    #[serde(default, skip_serializing_if = "crate::tree::species::is_false_bool")]
    pub advanced_override: bool,
}

/// Make a stable file and element id from a species name.
pub fn slugify(name: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = false;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        "custom-species".to_owned()
    } else {
        slug
    }
}

/// True when an id contains only lowercase letters, digits, dash or underscore.
pub fn valid_species_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 96
        && id
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == '_')
}

/// Fill the v2 descriptor blocks on a species loaded from an older file (or a
/// hand-written partial file). Existing shape, materials, generator settings
/// and scene references are kept; nothing is rewritten except the derived
/// descriptor fields and the version number.
pub fn migrate_species(species: &mut SpeciesFile, source_version: u32) {
    if species.id.trim().is_empty() {
        species.id = slugify(&species.name);
    }
    let expected_engine = MorphologyDescriptor::expected_engine(species.form);
    if source_version < 2
        || species.morphology.builder.trim().is_empty()
        || species.morphology.engine != expected_engine
        || species.morphology.form != species.form
    {
        // The top-level form is the compatibility source of truth. Keep notes
        // from a newer hand-written descriptor, otherwise start fresh.
        let notes = species.morphology.notes.clone();
        let mut morphology = MorphologyDescriptor::for_form(species.form);
        if source_version >= 2 {
            morphology.notes = notes;
        }
        species.morphology = morphology;
    }
    if species.organs.is_empty() {
        species.organs = species.generator.organs.clone();
    }
    species.generator.organs = species.organs.clone();
    if source_version < 2 {
        species.parameter_ranges =
            ParameterRanges::from_variation(&species.variation, &species.generator)
                .for_form(species.form);
        species.tolerances = EnvironmentalTolerances::default();
        species.growth = GrowthBehaviour::from_legacy(species.lifespan, species.growth_rate);
        species.phenology = Phenology::for_plant(species.generator.evergreen, species.form);
    }
    species.growth.lifespan = species.lifespan;
    species.growth.growth_rate = species.growth_rate;
    if let Some(graph) = species.plant_graph.clone() {
        if graph.engine == GraphEngine::for_form(species.form) {
            if let Ok(migrated) = graph.migrate() {
                species.plant_graph = Some(migrated);
            }
        } else {
            // The graph was built by a different engine than this form now
            // uses: drop it so the next ensure rebuilds it with the right one.
            species.plant_graph = None;
        }
    }
    species.parameter_ranges = species.parameter_ranges.clone().for_form(species.form);
    species.version = SPECIES_VERSION;
}

/// Tidy a species so its descriptor mirrors the legacy generator fields.
pub fn sync_species_descriptor(species: &mut SpeciesFile) {
    if species.id.trim().is_empty() {
        species.id = slugify(&species.name);
    }
    if species.morphology.builder.trim().is_empty() {
        species.morphology = MorphologyDescriptor::for_form(species.form);
    }
    if species.organs.is_empty() && !species.generator.organs.is_empty() {
        species.organs = species.generator.organs.clone();
    }
    species.generator.organs = species.organs.clone();
    species.growth.lifespan = species.lifespan;
    species.growth.growth_rate = species.growth_rate;
    species.morphology.form = species.form;
    species.parameter_ranges = std::mem::take(&mut species.parameter_ranges).for_form(species.form);
}

/// Validate a species descriptor and every block it composes.
pub fn validate_species(species: &SpeciesFile) -> Result<(), String> {
    if species.version != SPECIES_VERSION {
        return Err(format!(
            "Species version {} is not supported (expected {}).",
            species.version, SPECIES_VERSION
        ));
    }
    if species.name.trim().is_empty() {
        return Err("Species name must not be empty.".to_owned());
    }
    if !valid_species_id(&species.id) {
        return Err(format!(
            "Species id \"{}\" must use lowercase letters, digits, dash or underscore.",
            species.id
        ));
    }
    let expected = MorphologyDescriptor::expected_engine(species.form);
    if species.morphology.engine != expected {
        return Err(format!(
            "Morphology engine \"{}\" does not match form {:?} (expected \"{expected}\").",
            species.morphology.engine, species.form
        ));
    }
    if species.morphology.form != species.form {
        return Err("Morphology form does not match the species form.".to_owned());
    }
    if species.morphology.builder.trim().is_empty() {
        return Err("Morphology builder must not be empty.".to_owned());
    }
    species.parameter_ranges.validate()?;
    species.tolerances.validate()?;
    species.growth.validate()?;
    species.phenology.validate()?;
    let effective_traits = match &species.traits {
        Some(traits) => {
            traits.validate()?;
            traits.clone()
        }
        None => species.effective_traits(),
    };
    crate::tree::traits::validate_compatibility(
        &expected,
        &effective_traits,
        &species.organs,
        species.advanced_override,
    )?;
    if species.generator.organs != species.organs {
        return Err("Generator organs and descriptor organs are out of step.".to_owned());
    }
    let mut ids = std::collections::BTreeSet::new();
    for (index, module) in species.organs.iter().enumerate() {
        let tidied = validate_module(module, index)?;
        if tidied != *module {
            return Err(format!(
                "Organ module \"{}\" has parameters outside the accepted range.",
                module.id
            ));
        }
        if !ids.insert(module.id.clone()) {
            return Err(format!("Duplicate organ module id \"{}\".", module.id));
        }
        if module.material_slot.trim().is_empty() {
            return Err(format!(
                "Organ module \"{}\" has an empty material slot.",
                module.id
            ));
        }
    }
    if let Some(graph) = &species.plant_graph {
        graph.validate()?;
        if graph.engine.id() != expected {
            return Err(format!(
                "Plant graph engine \"{}\" does not match the species morphology engine \"{expected}\".",
                graph.engine.id()
            ));
        }
    }
    Ok(())
}

/// Build a custom species from a live plant using the same descriptor format
/// as the built-in library.
pub fn create_custom_species(
    name: &str,
    params: &TreeParams,
    materials: &Materials,
) -> Result<SpeciesFile, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Give the custom species a name.".to_owned());
    }
    let mut species = SpeciesFile::from_plant(name, params, materials);
    let base = slugify(name);
    let mut id = base.clone();
    if id.is_empty() {
        id = "custom-species".to_owned();
    }
    // Keep the first generated id deterministic and readable; a caller that
    // saves into a folder with an existing id uses `unique_species_id`.
    species.id = id;
    species.morphology = MorphologyDescriptor::for_form(params.form);
    species.morphology.builder = format!("{}_custom", species.morphology.builder);
    species.morphology.notes = "User-created species descriptor.".to_owned();
    species.organs = species.generator.organs.clone();
    species.parameter_ranges =
        ParameterRanges::from_variation(&species.variation, &species.generator)
            .for_form(species.form);
    species.growth.lifespan = species.lifespan;
    species.growth.growth_rate = species.growth_rate;
    species.phenology = Phenology::for_plant(params.evergreen, params.form);
    species.plant_graph = None;
    validate_species(&species)?;
    Ok(species)
}

/// Return an id that does not clash with an existing species file in `dir`.
pub fn unique_species_id(dir: &Path, name: &str) -> String {
    let base = slugify(name);
    let mut id = base.clone();
    let mut suffix = 2u32;
    while dir.join(format!("{id}.species.json")).exists() {
        id = format!("{base}-{suffix}");
        suffix += 1;
    }
    id
}

/// Compute the plant graph of a species from its current descriptor and store
/// it on the species. Used by save, export and the UI descriptor window.
pub fn ensure_species_graph(species: &mut SpeciesFile) -> Result<(), String> {
    sync_species_descriptor(species);
    if species.plant_graph.is_none() {
        let params = species.params();
        let growth = species_growth_state(species);
        let graph = build_plant_graph_with_growth(&params, growth);
        graph.validate()?;
        species.plant_graph = Some(graph);
    }
    Ok(())
}

fn species_growth_state(species: &SpeciesFile) -> GrowthState {
    let (stage, blend) = species.effective_stage();
    let growth_stage = match stage {
        crate::tree::growth::GrowthStage::Seedling | crate::tree::growth::GrowthStage::Sapling => {
            GrowthStage::Seedling
        }
        crate::tree::growth::GrowthStage::Young => GrowthStage::Young,
        crate::tree::growth::GrowthStage::Old => GrowthStage::Ancient,
        crate::tree::growth::GrowthStage::Mature => GrowthStage::Mature,
    };
    let growth = match growth_stage {
        GrowthStage::Seedling => 0.18,
        GrowthStage::Young => 0.45,
        GrowthStage::Mature => 0.85,
        GrowthStage::Ancient => 1.0,
    } + blend * 0.05;
    GrowthState {
        growth: growth.clamp(0.0, 1.0),
        stage: growth_stage,
        age: species.age_years(),
        vigour: species.growth.vigour,
        season: format!("{:?}", species.season).to_lowercase(),
    }
}

/// Write a custom species descriptor into `dir`, creating the folder when
/// needed. The id is made unique if a different species already uses the name.
pub fn save_custom_species(
    dir: &Path,
    name: &str,
    params: &TreeParams,
    materials: &Materials,
) -> Result<(PathBuf, SpeciesFile), String> {
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("Cannot create {}: {error}", dir.display()))?;
    let mut species = create_custom_species(name, params, materials)?;
    let base = slugify(name);
    let mut id = unique_species_id(dir, name);
    let existing_same = std::fs::read_to_string(dir.join(format!("{base}.species.json")))
        .ok()
        .and_then(|text| SpeciesFile::from_json(&text).ok())
        .is_some_and(|existing| existing.name == species.name);
    if existing_same {
        id = base.clone();
    }
    species.id = id;
    ensure_species_graph(&mut species)?;
    validate_species(&species)?;
    let path = dir.join(format!("{}.species.json", species.id));
    crate::species::save_species_file(&path, &species)?;
    Ok((path, species))
}

/// Load a custom species by id or file name from `dir`.
pub fn load_custom_species(dir: &Path, id: &str) -> Result<SpeciesFile, String> {
    let clean = id.trim();
    let file = if clean.ends_with(".json") {
        clean.to_owned()
    } else {
        format!("{clean}.species.json")
    };
    let path = dir.join(file);
    let species = crate::species::load_species_file(&path)?;
    validate_species(&species)?;
    Ok(species)
}

/// List custom species files in `dir`, sorted by name. Read failures are
/// reported as `Err` entries so one bad file never hides the rest.
pub fn list_custom_species(dir: &Path) -> Vec<Result<SpeciesFile, String>> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".species.json"))
        })
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let species = crate::species::load_species_file(&path)?;
            validate_species(&species)?;
            Ok(species)
        })
        .collect()
}

/// Apply a species descriptor to the live plant, keeping the given materials
/// if the species has none set. Returns the applied params.
pub fn apply_species_to_plant(
    species: &SpeciesFile,
    params: &mut TreeParams,
    materials: &mut Materials,
) -> Result<(), String> {
    validate_species(species)?;
    *params = species.params();
    *materials = species.materials.clone();
    Ok(())
}

/// Load a species descriptor from JSON text and validate it. This is the
/// sharing path: the same bytes work as a file, a clipboard payload or an
/// embedded forest species definition.
pub fn species_from_descriptor_json(text: &str) -> Result<SpeciesFile, String> {
    let species = SpeciesFile::from_json(text)?;
    validate_species(&species)?;
    Ok(species)
}

/// The descriptor view of a species.
pub fn descriptor_of(species: &SpeciesFile) -> SpeciesDescriptor {
    SpeciesDescriptor {
        id: species.id.clone(),
        name: species.name.clone(),
        version: species.version,
        morphology: species.morphology.clone(),
        organs: species.organs.clone(),
        generator: species.generator.clone(),
        parameter_ranges: species.parameter_ranges.clone(),
        tolerances: species.tolerances.clone(),
        growth: species.growth.clone(),
        phenology: species.phenology.clone(),
        variation: species.variation.clone(),
        materials: species.materials.clone(),
        seed: species.seed,
        season: species.season,
        season_amount: species.season_amount,
        stage: species.stage,
        stage_blend: species.stage_blend,
        lifespan: species.lifespan,
        growth_rate: species.growth_rate,
        age: species.age,
        plant_graph: species.plant_graph.clone(),
        traits: species.traits.clone(),
        advanced_override: species.advanced_override,
    }
}

/// Build a species from a full descriptor view.
pub fn species_from_descriptor(descriptor: SpeciesDescriptor) -> Result<SpeciesFile, String> {
    let species = SpeciesFile {
        version: descriptor.version,
        name: descriptor.name,
        form: descriptor.morphology.form,
        seed: descriptor.seed,
        variation: descriptor.variation,
        generator: descriptor.generator,
        materials: descriptor.materials,
        season: descriptor.season,
        season_amount: descriptor.season_amount,
        stage: descriptor.stage,
        stage_blend: descriptor.stage_blend,
        lifespan: descriptor.lifespan,
        growth_rate: descriptor.growth_rate,
        age: descriptor.age,
        id: descriptor.id,
        morphology: descriptor.morphology,
        organs: descriptor.organs,
        parameter_ranges: descriptor.parameter_ranges,
        tolerances: descriptor.tolerances,
        growth: descriptor.growth,
        phenology: descriptor.phenology,
        plant_graph: descriptor.plant_graph,
        traits: descriptor.traits,
        advanced_override: descriptor.advanced_override,
    };
    validate_species(&species)?;
    Ok(species)
}

/// Build the shared mixed-ecosystem species entry for a custom species.
pub fn custom_forest_species(
    species: SpeciesFile,
    share: f32,
) -> crate::tree::forest::ForestSpecies {
    let mut entry = crate::tree::forest::ForestSpecies::default();
    entry.name = species.name.clone();
    entry.species = format!("{}.species.json", species.id);
    entry.share = if share.is_finite() {
        share.max(0.0)
    } else {
        1.0
    };
    entry.definition = Some(species);
    entry
}

/// Smoke report for the browser and CLI: creates a custom species from a live
/// plant, validates it, saves it to JSON, reopens and shares it, applies it,
/// regenerates its graph, validates an old v1 migration and builds a mixed
/// species list with a built-in oak plus the custom species.
pub fn species_descriptor_smoke_report() -> String {
    let mut params = TreeParams::default();
    params.trunk_height = 4.5;
    params.branch_count = 6;
    params.levels = 2;
    params.leaf_density = 0.25;
    let flower = crate::tree::organs::find_organ("flower.radial").expect("flower organ");
    let mut module = crate::tree::organs::OrganModule::from_def(&flower, "custom-blossom");
    module.params.count = 4;
    params.organs.push(module);
    let materials = Materials::default();
    let mut species = match create_custom_species("Grove test birch", &params, &materials) {
        Ok(species) => species,
        Err(error) => return serde_json::json!({"ok": false, "error": error}).to_string(),
    };
    let created_ok = validate_species(&species).is_ok();
    let graph_ok = ensure_species_graph(&mut species).is_ok() && species.plant_graph.is_some();
    let json = match species.to_json() {
        Ok(json) => json,
        Err(error) => return serde_json::json!({"ok": false, "error": error}).to_string(),
    };
    let reopened = species_from_descriptor_json(&json);
    let reopened_ok = reopened.as_ref().is_ok_and(|back| {
        back.name == species.name
            && back.id == species.id
            && back.organs == species.organs
            && back.plant_graph.is_some()
            && back.morphology.builder == species.morphology.builder
    });
    let descriptor_ok = reopened
        .as_ref()
        .ok()
        .map(|back| descriptor_of(back))
        .and_then(|descriptor| species_from_descriptor(descriptor).ok())
        .is_some_and(|back| back.name == species.name);
    let applied_ok = reopened
        .as_ref()
        .ok()
        .map(|back| {
            let mut live = TreeParams::default();
            let mut live_materials = Materials::default();
            apply_species_to_plant(back, &mut live, &mut live_materials).is_ok()
                && live.organs.len() == 1
                && live.trunk_height == species.generator.trunk_height
        })
        .unwrap_or(false);
    let legacy_v1 = serde_json::json!({
        "version": 1,
        "name": "Legacy pine",
        "form": "tree",
        "seed": {"mode": "fixed", "value": 77},
        "variation": {"seed": 77, "trunk_height": 0.1},
        "generator": {"trunk_height": 9.0, "leaf_size": 0.2},
        "materials": {"bark_color": [0.3, 0.2, 0.15], "leaf_color": [0.2, 0.45, 0.15]},
        "lifespan": 140.0,
        "growth_rate": 1.1
    });
    let migrated = SpeciesFile::from_json(&legacy_v1.to_string());
    let migration_ok = migrated.as_ref().is_ok_and(|old| {
        old.version == SPECIES_VERSION
            && old.id == "legacy-pine"
            && old.morphology.engine == "tree"
            && old.morphology.builder == "branching_tree"
            && old.growth.lifespan == old.lifespan
            && old.tolerances.is_neutral()
            && validate_species(old).is_ok()
    });
    let mixed_ok = reopened.as_ref().ok().is_some_and(|custom| {
        let custom_entry = custom_forest_species(custom.clone(), 0.4);
        custom_entry.definition.is_some()
            && custom_entry.name == "Grove test birch"
            && custom_entry.share == 0.4
            && custom_entry.species.ends_with(".species.json")
    });
    let ok = created_ok
        && graph_ok
        && reopened_ok
        && descriptor_ok
        && applied_ok
        && migration_ok
        && mixed_ok;
    serde_json::json!({
        "ok": ok,
        "version": SPECIES_VERSION,
        "created": created_ok,
        "graph": graph_ok,
        "reopened": reopened_ok,
        "descriptor": descriptor_ok,
        "applied": applied_ok,
        "migration_v1": migration_ok,
        "shared_mixed_ecosystem": mixed_ok,
        "id": species.id,
        "name": species.name,
        "morphology": species.morphology,
        "organs": species.organs.iter().map(|module| module.organ.clone()).collect::<Vec<_>>(),
        "graph_summary": species.plant_graph.as_ref().map(|graph| graph.summary()),
        "json_bytes": json.len(),
    })
    .to_string()
}

/// Re-export the variation type helper used by descriptor migrations.
pub fn default_ranges(variation: &Variation, params: &TreeParams) -> ParameterRanges {
    ParameterRanges::from_variation(variation, params)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn species_descriptor_smoke_is_green() {
        let report: serde_json::Value =
            serde_json::from_str(&species_descriptor_smoke_report()).expect("valid report");
        assert_eq!(report["ok"], true, "{report}");
    }
}

/// Browser localStorage key for custom species (wasm build).
#[cfg(target_arch = "wasm32")]
const SPECIES_STORAGE_KEY: &str = "grove_custom_species_v2";

#[cfg(target_arch = "wasm32")]
fn browser_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// List custom species stored in the browser library.
#[cfg(target_arch = "wasm32")]
pub fn list_browser_custom_species() -> Vec<SpeciesFile> {
    let Some(store) = browser_storage() else {
        return Vec::new();
    };
    store
        .get_item(SPECIES_STORAGE_KEY)
        .ok()
        .flatten()
        .and_then(|text| serde_json::from_str::<Vec<SpeciesFile>>(&text).ok())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|species| SpeciesFile::from_json(&serde_json::to_string(&species).ok()?).ok())
        .collect()
}

/// Save a custom species into the browser library, replacing an entry with the
/// same id. Returns the stored count.
#[cfg(target_arch = "wasm32")]
pub fn save_browser_custom_species(species: &SpeciesFile) -> Result<usize, String> {
    validate_species(species)?;
    let store =
        browser_storage().ok_or_else(|| "Browser localStorage is not available.".to_owned())?;
    let mut species_list = list_browser_custom_species();
    species_list.retain(|entry| entry.id != species.id);
    species_list.push(species.clone());
    let text = serde_json::to_string(&species_list)
        .map_err(|error| format!("Cannot write the species library: {error}"))?;
    store
        .set_item(SPECIES_STORAGE_KEY, &text)
        .map_err(|_| "Browser localStorage refused the species library.".to_owned())?;
    Ok(species_list.len())
}

/// Store one export text in browser storage (plant graph export).
#[cfg(target_arch = "wasm32")]
pub fn store_browser_text(key: &str, value: &str) -> Result<(), String> {
    let store =
        browser_storage().ok_or_else(|| "Browser localStorage is not available.".to_owned())?;
    store
        .set_item(key, value)
        .map_err(|_| "Browser localStorage refused the value.".to_owned())
}

/// True when the browser custom species storage exists.
#[cfg(target_arch = "wasm32")]
pub fn browser_storage_available() -> bool {
    browser_storage().is_some()
}
