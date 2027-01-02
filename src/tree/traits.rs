//! Reusable species traits shared by every species file, plant engine and
//! ecosystem placement pass.
//!
//! A [`SpeciesTraits`] value bundles seven reusable trait groups: branching
//! habit, growth form, leaf strategy, root strategy, reproductive structures,
//! environmental tolerances and seasonal behaviour. Named presets in
//! [`presets`] can be applied to species in any compatible engine, and every
//! field can be edited on its own. Traits are stored in the species file,
//! change generation through [`SpeciesTraits::apply_to`], drive ecosystem
//! placement through the tolerances copied into `ForestSpecies` ranges, and are
//! checked against the engine and its organ modules by
//! [`validate_compatibility`]. Incompatible combinations return an actionable
//! message unless the species carries the explicit `advanced_override` flag.

use serde::{Deserialize, Serialize};

use crate::model::{PlantForm, TreeParams};
use crate::tree::organs::{OrganKind, OrganModule};
use crate::tree::plant_graph::GraphEngine;
use crate::tree::species_def::EnvironmentalTolerances;

fn neutral_tolerances() -> EnvironmentalTolerances {
    EnvironmentalTolerances::default()
}

fn tolerance(
    elevation: [f32; 2],
    slope: [f32; 2],
    moisture: [f32; 2],
    light: [f32; 2],
) -> EnvironmentalTolerances {
    EnvironmentalTolerances {
        elevation,
        slope,
        moisture,
        light,
        ..neutral_tolerances()
    }
}

/// How the plant builds its main axes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BranchingHabit {
    /// One dominant trunk or stem.
    #[default]
    SingleStem,
    /// Several stems of similar size from the base.
    MultiStem,
    /// A tight clump of many stems or blades.
    Clumping,
    /// Low and wide, spreading by branch tips or runners.
    Spreading,
    /// Stems that climb, twine or lean on neighbours.
    Climbing,
    /// Growth from creeping underground or surface rhizomes.
    Rhizomatous,
    /// Floating on water with no upright trunk.
    Floating,
    /// A low colony of many small shoots.
    Colonial,
}

impl BranchingHabit {
    pub const ALL: [BranchingHabit; 8] = [
        BranchingHabit::SingleStem,
        BranchingHabit::MultiStem,
        BranchingHabit::Clumping,
        BranchingHabit::Spreading,
        BranchingHabit::Climbing,
        BranchingHabit::Rhizomatous,
        BranchingHabit::Floating,
        BranchingHabit::Colonial,
    ];

    pub fn id(self) -> &'static str {
        match self {
            BranchingHabit::SingleStem => "single_stem",
            BranchingHabit::MultiStem => "multi_stem",
            BranchingHabit::Clumping => "clumping",
            BranchingHabit::Spreading => "spreading",
            BranchingHabit::Climbing => "climbing",
            BranchingHabit::Rhizomatous => "rhizomatous",
            BranchingHabit::Floating => "floating",
            BranchingHabit::Colonial => "colonial",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BranchingHabit::SingleStem => "Single stem",
            BranchingHabit::MultiStem => "Multi-stem",
            BranchingHabit::Clumping => "Clumping",
            BranchingHabit::Spreading => "Spreading",
            BranchingHabit::Climbing => "Climbing",
            BranchingHabit::Rhizomatous => "Rhizomatous",
            BranchingHabit::Floating => "Floating",
            BranchingHabit::Colonial => "Colonial",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|habit| habit.id() == name)
    }

    /// Engines that accept this habit, or None when every engine accepts it.
    pub fn allowed_engines(self) -> Option<&'static [&'static str]> {
        match self {
            BranchingHabit::SingleStem
            | BranchingHabit::MultiStem
            | BranchingHabit::Clumping
            | BranchingHabit::Spreading => None,
            BranchingHabit::Climbing => Some(&["vine", "forms"]),
            BranchingHabit::Rhizomatous => Some(&["rhizome", "frond", "colony", "tuft", "forms"]),
            BranchingHabit::Floating => Some(&["aquatic", "forms"]),
            BranchingHabit::Colonial => Some(&["colony", "forms"]),
        }
    }
}

/// The overall growth form of the plant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrowthForm {
    #[default]
    Tree,
    Shrub,
    Grass,
    Herb,
    Rosette,
    Fern,
    Succulent,
    Cactus,
    Vine,
    Rhizome,
    Aquatic,
    Colony,
}

impl GrowthForm {
    pub const ALL: [GrowthForm; 12] = [
        GrowthForm::Tree,
        GrowthForm::Shrub,
        GrowthForm::Grass,
        GrowthForm::Herb,
        GrowthForm::Rosette,
        GrowthForm::Fern,
        GrowthForm::Succulent,
        GrowthForm::Cactus,
        GrowthForm::Vine,
        GrowthForm::Rhizome,
        GrowthForm::Aquatic,
        GrowthForm::Colony,
    ];

    pub fn id(self) -> &'static str {
        match self {
            GrowthForm::Tree => "tree",
            GrowthForm::Shrub => "shrub",
            GrowthForm::Grass => "grass",
            GrowthForm::Herb => "herb",
            GrowthForm::Rosette => "rosette",
            GrowthForm::Fern => "fern",
            GrowthForm::Succulent => "succulent",
            GrowthForm::Cactus => "cactus",
            GrowthForm::Vine => "vine",
            GrowthForm::Rhizome => "rhizome",
            GrowthForm::Aquatic => "aquatic",
            GrowthForm::Colony => "colony",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            GrowthForm::Tree => "Tree",
            GrowthForm::Shrub => "Shrub",
            GrowthForm::Grass => "Grass",
            GrowthForm::Herb => "Herb",
            GrowthForm::Rosette => "Rosette",
            GrowthForm::Fern => "Fern",
            GrowthForm::Succulent => "Succulent",
            GrowthForm::Cactus => "Cactus",
            GrowthForm::Vine => "Vine",
            GrowthForm::Rhizome => "Rhizome",
            GrowthForm::Aquatic => "Aquatic",
            GrowthForm::Colony => "Colony",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|form| form.id() == name)
    }

    /// Engines that can build this growth form.
    pub fn allowed_engines(self) -> &'static [&'static str] {
        match self {
            GrowthForm::Tree | GrowthForm::Shrub => &["tree", "forms"],
            GrowthForm::Grass => &["tuft", "forms"],
            GrowthForm::Herb => &["tuft", "rosette", "rhizome", "forms"],
            GrowthForm::Rosette => &["rosette", "forms"],
            GrowthForm::Fern => &["frond", "forms"],
            GrowthForm::Succulent | GrowthForm::Cactus => &["succulent", "forms"],
            GrowthForm::Vine => &["vine", "forms"],
            GrowthForm::Rhizome => &["rhizome", "forms"],
            GrowthForm::Aquatic => &["aquatic", "forms"],
            GrowthForm::Colony => &["colony", "forms"],
        }
    }
}

/// How the plant makes its leaves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeafStrategy {
    #[default]
    BroadleafDeciduous,
    BroadleafEvergreen,
    NeedleEvergreen,
    ScaleEvergreen,
    GrassBlade,
    Frond,
    Succulent,
    Floating,
    /// No true leaves (moss shoots, lichen crusts).
    Leafless,
}

impl LeafStrategy {
    pub const ALL: [LeafStrategy; 9] = [
        LeafStrategy::BroadleafDeciduous,
        LeafStrategy::BroadleafEvergreen,
        LeafStrategy::NeedleEvergreen,
        LeafStrategy::ScaleEvergreen,
        LeafStrategy::GrassBlade,
        LeafStrategy::Frond,
        LeafStrategy::Succulent,
        LeafStrategy::Floating,
        LeafStrategy::Leafless,
    ];

    pub fn id(self) -> &'static str {
        match self {
            LeafStrategy::BroadleafDeciduous => "broadleaf_deciduous",
            LeafStrategy::BroadleafEvergreen => "broadleaf_evergreen",
            LeafStrategy::NeedleEvergreen => "needle_evergreen",
            LeafStrategy::ScaleEvergreen => "scale_evergreen",
            LeafStrategy::GrassBlade => "grass_blade",
            LeafStrategy::Frond => "frond",
            LeafStrategy::Succulent => "succulent",
            LeafStrategy::Floating => "floating",
            LeafStrategy::Leafless => "leafless",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            LeafStrategy::BroadleafDeciduous => "Broadleaf, deciduous",
            LeafStrategy::BroadleafEvergreen => "Broadleaf, evergreen",
            LeafStrategy::NeedleEvergreen => "Needle, evergreen",
            LeafStrategy::ScaleEvergreen => "Scale, evergreen",
            LeafStrategy::GrassBlade => "Grass blade",
            LeafStrategy::Frond => "Frond",
            LeafStrategy::Succulent => "Succulent",
            LeafStrategy::Floating => "Floating pad",
            LeafStrategy::Leafless => "Leafless",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|leaf| leaf.id() == name)
    }

    pub fn allowed_engines(self) -> &'static [&'static str] {
        match self {
            LeafStrategy::BroadleafDeciduous | LeafStrategy::BroadleafEvergreen => {
                &["tree", "tuft", "rosette", "vine", "rhizome", "forms"]
            }
            LeafStrategy::NeedleEvergreen | LeafStrategy::ScaleEvergreen => &["tree", "forms"],
            LeafStrategy::GrassBlade => &["tuft", "rhizome", "aquatic", "forms"],
            LeafStrategy::Frond => &["frond", "forms"],
            LeafStrategy::Succulent => &["succulent", "forms"],
            LeafStrategy::Floating => &["aquatic", "forms"],
            LeafStrategy::Leafless => &["colony", "forms"],
        }
    }
}

/// How the plant anchors itself and spreads underground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RootStrategy {
    #[default]
    Taproot,
    Fibrous,
    Shallow,
    Rhizome,
    Stolon,
    Adventitious,
    Floating,
    /// No true roots (moss cushions, lichen crusts).
    Rootless,
}

impl RootStrategy {
    pub const ALL: [RootStrategy; 8] = [
        RootStrategy::Taproot,
        RootStrategy::Fibrous,
        RootStrategy::Shallow,
        RootStrategy::Rhizome,
        RootStrategy::Stolon,
        RootStrategy::Adventitious,
        RootStrategy::Floating,
        RootStrategy::Rootless,
    ];

    pub fn id(self) -> &'static str {
        match self {
            RootStrategy::Taproot => "taproot",
            RootStrategy::Fibrous => "fibrous",
            RootStrategy::Shallow => "shallow",
            RootStrategy::Rhizome => "rhizome",
            RootStrategy::Stolon => "stolon",
            RootStrategy::Adventitious => "adventitious",
            RootStrategy::Floating => "floating",
            RootStrategy::Rootless => "rootless",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RootStrategy::Taproot => "Taproot",
            RootStrategy::Fibrous => "Fibrous",
            RootStrategy::Shallow => "Shallow",
            RootStrategy::Rhizome => "Rhizome",
            RootStrategy::Stolon => "Stolon",
            RootStrategy::Adventitious => "Adventitious",
            RootStrategy::Floating => "Floating",
            RootStrategy::Rootless => "Rootless",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|root| root.id() == name)
    }

    pub fn allowed_engines(self) -> &'static [&'static str] {
        match self {
            RootStrategy::Taproot => &["tree", "tuft", "rosette", "vine", "forms"],
            RootStrategy::Fibrous => &[
                "tree",
                "tuft",
                "rosette",
                "frond",
                "succulent",
                "rhizome",
                "aquatic",
                "colony",
                "forms",
            ],
            RootStrategy::Shallow => &["tree", "tuft", "rosette", "succulent", "colony", "forms"],
            RootStrategy::Rhizome => &["rhizome", "frond", "forms"],
            RootStrategy::Stolon => &["rhizome", "tuft", "colony", "forms"],
            RootStrategy::Adventitious => &["tree", "tuft", "vine", "forms"],
            RootStrategy::Floating => &["aquatic", "forms"],
            RootStrategy::Rootless => &["colony", "forms"],
        }
    }
}

/// The main reproductive structures the plant shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReproductiveStructures {
    #[default]
    Flowers,
    Catkins,
    Cones,
    Spores,
    SeedHeads,
    Fruit,
    /// Spreads by runners, bulbs or fragments without a showy structure.
    Vegetative,
}

impl ReproductiveStructures {
    pub const ALL: [ReproductiveStructures; 7] = [
        ReproductiveStructures::Flowers,
        ReproductiveStructures::Catkins,
        ReproductiveStructures::Cones,
        ReproductiveStructures::Spores,
        ReproductiveStructures::SeedHeads,
        ReproductiveStructures::Fruit,
        ReproductiveStructures::Vegetative,
    ];

    pub fn id(self) -> &'static str {
        match self {
            ReproductiveStructures::Flowers => "flowers",
            ReproductiveStructures::Catkins => "catkins",
            ReproductiveStructures::Cones => "cones",
            ReproductiveStructures::Spores => "spores",
            ReproductiveStructures::SeedHeads => "seed_heads",
            ReproductiveStructures::Fruit => "fruit",
            ReproductiveStructures::Vegetative => "vegetative",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ReproductiveStructures::Flowers => "Flowers",
            ReproductiveStructures::Catkins => "Catkins",
            ReproductiveStructures::Cones => "Cones",
            ReproductiveStructures::Spores => "Spores",
            ReproductiveStructures::SeedHeads => "Seed heads",
            ReproductiveStructures::Fruit => "Fruit",
            ReproductiveStructures::Vegetative => "Vegetative",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|structure| structure.id() == name)
    }

    pub fn allowed_engines(self) -> &'static [&'static str] {
        match self {
            ReproductiveStructures::Flowers => &[
                "tree",
                "tuft",
                "rosette",
                "succulent",
                "vine",
                "rhizome",
                "aquatic",
                "forms",
            ],
            ReproductiveStructures::Catkins | ReproductiveStructures::Cones => &["tree", "forms"],
            ReproductiveStructures::Spores => &["frond", "colony", "forms"],
            ReproductiveStructures::SeedHeads => &["tuft", "rhizome", "aquatic", "forms"],
            ReproductiveStructures::Fruit => &["tree", "vine", "forms"],
            ReproductiveStructures::Vegetative => &[
                "tree",
                "tuft",
                "rosette",
                "frond",
                "succulent",
                "vine",
                "rhizome",
                "aquatic",
                "colony",
                "forms",
            ],
        }
    }
}

/// What the plant does through the seasons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeasonalBehaviour {
    /// Drops its leaves after an autumn colour change.
    #[default]
    Deciduous,
    /// Keeps its leaves all year.
    Evergreen,
    /// Dies back to the base for winter and regrows in spring.
    WinterDormant,
    /// Rests through a dry summer and flushes in the wet season.
    SummerDormant,
    /// Completes its life in one season.
    Annual,
}

impl SeasonalBehaviour {
    pub const ALL: [SeasonalBehaviour; 5] = [
        SeasonalBehaviour::Deciduous,
        SeasonalBehaviour::Evergreen,
        SeasonalBehaviour::WinterDormant,
        SeasonalBehaviour::SummerDormant,
        SeasonalBehaviour::Annual,
    ];

    pub fn id(self) -> &'static str {
        match self {
            SeasonalBehaviour::Deciduous => "deciduous",
            SeasonalBehaviour::Evergreen => "evergreen",
            SeasonalBehaviour::WinterDormant => "winter_dormant",
            SeasonalBehaviour::SummerDormant => "summer_dormant",
            SeasonalBehaviour::Annual => "annual",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SeasonalBehaviour::Deciduous => "Deciduous",
            SeasonalBehaviour::Evergreen => "Evergreen",
            SeasonalBehaviour::WinterDormant => "Winter dormant",
            SeasonalBehaviour::SummerDormant => "Summer dormant",
            SeasonalBehaviour::Annual => "Annual",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|season| season.id() == name)
    }
}

/// The seven reusable trait groups of a species.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpeciesTraits {
    pub branching_habit: BranchingHabit,
    pub growth_form: GrowthForm,
    pub leaf_strategy: LeafStrategy,
    pub root_strategy: RootStrategy,
    pub reproduction: ReproductiveStructures,
    pub tolerances: EnvironmentalTolerances,
    pub seasonal: SeasonalBehaviour,
}

impl SpeciesTraits {
    /// Sensible default traits for a plant form, its evergreen flag and the
    /// named builder. This is what a species from the live plant receives.
    pub fn for_plant(form: PlantForm, evergreen: bool, builder: &str) -> Self {
        let name = builder.to_ascii_lowercase();
        let conifer = [
            "pine", "fir", "spruce", "larch", "cedar", "cypress", "juniper", "redwood", "yew",
        ]
        .iter()
        .any(|needle| name.contains(needle));
        let scales = name.contains("cypress") || name.contains("juniper");
        let leaf = if conifer {
            if scales {
                LeafStrategy::ScaleEvergreen
            } else {
                LeafStrategy::NeedleEvergreen
            }
        } else if evergreen {
            LeafStrategy::BroadleafEvergreen
        } else {
            LeafStrategy::BroadleafDeciduous
        };
        let season = if evergreen {
            SeasonalBehaviour::Evergreen
        } else {
            SeasonalBehaviour::Deciduous
        };
        let reproduction = if conifer {
            ReproductiveStructures::Cones
        } else {
            ReproductiveStructures::Flowers
        };
        let (branching_habit, growth_form, leaf_strategy, root_strategy, reproduction, seasonal) =
            match form {
                PlantForm::Tree | PlantForm::Palm => (
                    BranchingHabit::SingleStem,
                    GrowthForm::Tree,
                    leaf,
                    RootStrategy::Taproot,
                    reproduction,
                    season,
                ),
                PlantForm::Bush | PlantForm::Shrub => (
                    BranchingHabit::MultiStem,
                    GrowthForm::Shrub,
                    if evergreen {
                        LeafStrategy::BroadleafEvergreen
                    } else {
                        LeafStrategy::BroadleafDeciduous
                    },
                    RootStrategy::Fibrous,
                    ReproductiveStructures::Flowers,
                    season,
                ),
                PlantForm::Grass => (
                    BranchingHabit::Clumping,
                    GrowthForm::Grass,
                    LeafStrategy::GrassBlade,
                    RootStrategy::Fibrous,
                    ReproductiveStructures::SeedHeads,
                    SeasonalBehaviour::WinterDormant,
                ),
                PlantForm::Ground => (
                    BranchingHabit::Spreading,
                    GrowthForm::Herb,
                    if evergreen {
                        LeafStrategy::BroadleafEvergreen
                    } else {
                        LeafStrategy::BroadleafDeciduous
                    },
                    RootStrategy::Fibrous,
                    ReproductiveStructures::Flowers,
                    season,
                ),
                PlantForm::Flower => (
                    BranchingHabit::MultiStem,
                    GrowthForm::Herb,
                    LeafStrategy::BroadleafDeciduous,
                    RootStrategy::Taproot,
                    ReproductiveStructures::Flowers,
                    SeasonalBehaviour::Deciduous,
                ),
                PlantForm::Fern => (
                    BranchingHabit::Rhizomatous,
                    GrowthForm::Fern,
                    LeafStrategy::Frond,
                    RootStrategy::Rhizome,
                    ReproductiveStructures::Spores,
                    SeasonalBehaviour::Deciduous,
                ),
                PlantForm::Climber | PlantForm::Vine => (
                    BranchingHabit::Climbing,
                    GrowthForm::Vine,
                    if evergreen {
                        LeafStrategy::BroadleafEvergreen
                    } else {
                        LeafStrategy::BroadleafDeciduous
                    },
                    RootStrategy::Adventitious,
                    ReproductiveStructures::Flowers,
                    season,
                ),
                PlantForm::Herb => (
                    BranchingHabit::MultiStem,
                    GrowthForm::Herb,
                    if evergreen {
                        LeafStrategy::BroadleafEvergreen
                    } else {
                        LeafStrategy::BroadleafDeciduous
                    },
                    RootStrategy::Taproot,
                    ReproductiveStructures::Flowers,
                    season,
                ),
                PlantForm::Rosette => (
                    BranchingHabit::Spreading,
                    GrowthForm::Rosette,
                    LeafStrategy::BroadleafDeciduous,
                    RootStrategy::Taproot,
                    ReproductiveStructures::Flowers,
                    SeasonalBehaviour::Deciduous,
                ),
                PlantForm::Succulent => (
                    BranchingHabit::SingleStem,
                    GrowthForm::Succulent,
                    LeafStrategy::Succulent,
                    RootStrategy::Shallow,
                    ReproductiveStructures::Flowers,
                    SeasonalBehaviour::Evergreen,
                ),
                PlantForm::Rhizome => (
                    BranchingHabit::Rhizomatous,
                    GrowthForm::Rhizome,
                    LeafStrategy::BroadleafDeciduous,
                    RootStrategy::Rhizome,
                    ReproductiveStructures::Flowers,
                    SeasonalBehaviour::Deciduous,
                ),
                PlantForm::Aquatic => (
                    BranchingHabit::Spreading,
                    GrowthForm::Aquatic,
                    LeafStrategy::Floating,
                    RootStrategy::Floating,
                    ReproductiveStructures::Flowers,
                    SeasonalBehaviour::Deciduous,
                ),
                PlantForm::Colony => (
                    BranchingHabit::Colonial,
                    GrowthForm::Colony,
                    LeafStrategy::Leafless,
                    RootStrategy::Rootless,
                    ReproductiveStructures::Spores,
                    SeasonalBehaviour::Evergreen,
                ),
            };
        Self {
            branching_habit,
            growth_form,
            leaf_strategy,
            root_strategy,
            reproduction,
            tolerances: neutral_tolerances(),
            seasonal,
        }
    }

    /// The traits for the sample preset with this id.
    pub fn from_preset(id: &str) -> Option<Self> {
        preset(id).map(|preset| preset.traits)
    }

    /// Check the tolerance ranges. Enum fields are closed sets and always
    /// valid on their own; engine compatibility is checked separately.
    pub fn validate(&self) -> Result<(), String> {
        self.tolerances.validate()
    }

    /// True when the traits are the plain `Default` value with neutral
    /// tolerances.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// A compact one-line summary for cards, reports and the trait editor.
    pub fn summary(&self) -> String {
        format!(
            "{} · {} · {} · {} · {} · {} · {}",
            self.branching_habit.label(),
            self.growth_form.label(),
            self.leaf_strategy.label(),
            self.root_strategy.label(),
            self.reproduction.label(),
            self.seasonal.label(),
            self.tolerances.summary()
        )
    }

    /// Apply the traits to generator settings before a mesh is built. This is
    /// called by `SpeciesFile::params`, so every generation path (shadow
    /// preview, viewport, thumbnails, forest and export) uses the same traits.
    pub fn apply_to(&self, params: &mut TreeParams) {
        let mut p = params.clone();

        // Branching habit: stem count, spread and posture.
        match self.branching_habit {
            BranchingHabit::SingleStem => {
                p.stems = p.stems.max(1);
            }
            BranchingHabit::MultiStem => {
                p.stems = p.stems.max(3);
            }
            BranchingHabit::Clumping => {
                p.stems = p.stems.max(4);
                p.spread *= 0.92;
            }
            BranchingHabit::Spreading => {
                p.spread = p.spread * 1.06 + 0.02;
                p.branch_droop = (p.branch_droop + 0.04).min(1.0);
            }
            BranchingHabit::Climbing => {
                p.curve = (p.curve + 0.08).clamp(-1.0, 1.0);
                p.branch_droop *= 0.85;
            }
            BranchingHabit::Rhizomatous => {
                p.spread = p.spread * 1.08 + 0.02;
                p.trunk_height *= 0.92;
            }
            BranchingHabit::Floating => {
                p.root_flare *= 0.6;
                p.leaf_spread = (p.leaf_spread + 0.05).min(1.0);
            }
            BranchingHabit::Colonial => {
                p.spread = p.spread * 0.8 + 0.05;
                p.trunk_height *= 0.8;
            }
        }

        // Leaf strategy: evergreen flag and blade proportions.
        match self.leaf_strategy {
            LeafStrategy::BroadleafDeciduous => {
                p.evergreen = false;
            }
            LeafStrategy::BroadleafEvergreen => {
                p.evergreen = true;
            }
            LeafStrategy::NeedleEvergreen => {
                p.evergreen = true;
                p.leaf_aspect = p.leaf_aspect.min(0.3);
                p.leaf_size *= 0.94;
            }
            LeafStrategy::ScaleEvergreen => {
                p.evergreen = true;
                p.leaf_aspect = p.leaf_aspect.min(0.4);
                p.leaf_size *= 0.9;
            }
            LeafStrategy::GrassBlade => {
                p.evergreen = false;
                p.leaf_aspect = p.leaf_aspect.min(0.22);
                p.leaf_density = (p.leaf_density + 0.04).min(1.0);
            }
            LeafStrategy::Frond => {
                p.leaf_aspect *= 0.85;
                p.leaf_size *= 1.05;
            }
            LeafStrategy::Succulent => {
                p.evergreen = true;
                p.leaf_size *= 1.08;
                p.leaf_density *= 0.92;
            }
            LeafStrategy::Floating => {
                p.evergreen = false;
                p.leaf_fill = (p.leaf_fill + 0.06).min(1.0);
            }
            LeafStrategy::Leafless => {
                p.leaf_density *= 0.6;
            }
        }

        // Root strategy: anchor flare and root system shape. Root meshes only
        // draw when roots are on, but the generator settings always change.
        let root_flare = match self.root_strategy {
            RootStrategy::Taproot => {
                p.roots.tap.count = p.roots.tap.count.max(1);
                1.0
            }
            RootStrategy::Fibrous => {
                p.roots.lateral.count = p.roots.lateral.count.max(4);
                p.roots.spread = (p.roots.spread * 1.1).min(6.0);
                p.roots.depth *= 0.85;
                0.96
            }
            RootStrategy::Shallow => {
                p.roots.depth *= 0.45;
                p.roots.spread = (p.roots.spread * 1.25).min(6.0);
                0.85
            }
            RootStrategy::Rhizome => {
                p.roots.lateral.count = p.roots.lateral.count.max(6);
                p.roots.spread = (p.roots.spread * 1.5).min(6.0);
                p.roots.depth *= 0.5;
                0.8
            }
            RootStrategy::Stolon => {
                p.roots.lateral.count = p.roots.lateral.count.max(8);
                p.roots.spread = (p.roots.spread * 1.8).min(6.0);
                p.roots.depth *= 0.4;
                0.75
            }
            RootStrategy::Adventitious => {
                p.roots.lateral.count = p.roots.lateral.count.max(5);
                p.roots.spread = (p.roots.spread * 1.2).min(6.0);
                0.92
            }
            RootStrategy::Floating => {
                p.roots.depth *= 0.5;
                p.roots.spread *= 0.8;
                0.6
            }
            RootStrategy::Rootless => {
                p.roots.on = false;
                0.5
            }
        };
        p.root_flare *= root_flare;

        // Reproductive structures: bloom tint and, where it shows, density.
        match self.reproduction {
            ReproductiveStructures::Flowers => {}
            ReproductiveStructures::Catkins => {
                p.flower_tint = [0.62, 0.52, 0.3];
                p.leaf_size *= 0.98;
            }
            ReproductiveStructures::Cones => {
                p.flower_tint = [0.5, 0.38, 0.22];
                p.leaf_size *= 0.97;
            }
            ReproductiveStructures::Spores => {
                p.flower_tint = [0.42, 0.38, 0.24];
                p.leaf_density *= 0.98;
            }
            ReproductiveStructures::SeedHeads => {
                p.flower_tint = [0.74, 0.64, 0.34];
                p.leaf_density *= 0.98;
            }
            ReproductiveStructures::Fruit => {
                p.flower_tint = [0.85, 0.3, 0.24];
            }
            ReproductiveStructures::Vegetative => {
                p.flower_tint = [0.45, 0.55, 0.32];
            }
        }

        // Seasonal behaviour: the strongest say on leaf persistence.
        match self.seasonal {
            SeasonalBehaviour::Deciduous => {
                p.evergreen = false;
            }
            SeasonalBehaviour::Evergreen => {
                p.evergreen = true;
            }
            SeasonalBehaviour::WinterDormant => {
                p.evergreen = false;
                p.leaf_density *= 0.92;
            }
            SeasonalBehaviour::SummerDormant => {
                p.evergreen = false;
                p.leaf_density *= 0.82;
                p.leaf_size *= 0.92;
            }
            SeasonalBehaviour::Annual => {
                p.evergreen = false;
                p.leaf_size *= 0.88;
                p.leaf_density = (p.leaf_density + 0.04).min(1.0);
            }
        }

        *params = p.clamped();
    }
}

/// A reusable named trait set that can be applied to species in any engine
/// listed in `engines`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TraitPreset {
    pub id: String,
    pub label: String,
    pub summary: String,
    /// Engine ids this preset is compatible with.
    pub engines: Vec<String>,
    pub traits: SpeciesTraits,
}

impl TraitPreset {
    pub fn compatible_with(&self, engine_id: &str) -> bool {
        self.engines.iter().any(|engine| engine == engine_id)
    }
}

/// The built-in reusable trait presets, shared across species and engines.
pub fn presets() -> Vec<TraitPreset> {
    let make = |id: &str, label: &str, summary: &str, engines: &[&str], traits: SpeciesTraits| {
        TraitPreset {
            id: id.to_owned(),
            label: label.to_owned(),
            summary: summary.to_owned(),
            engines: engines.iter().map(|engine| (*engine).to_owned()).collect(),
            traits,
        }
    };
    vec![
        make(
            "woodland_tree",
            "Woodland tree",
            "Single trunk, broad deciduous crown, taproot, spring flowers.",
            &["tree", "forms"],
            SpeciesTraits {
                branching_habit: BranchingHabit::SingleStem,
                growth_form: GrowthForm::Tree,
                leaf_strategy: LeafStrategy::BroadleafDeciduous,
                root_strategy: RootStrategy::Taproot,
                reproduction: ReproductiveStructures::Flowers,
                tolerances: tolerance([-100.0, 1800.0], [0.0, 35.0], [0.25, 0.75], [0.3, 1.0]),
                seasonal: SeasonalBehaviour::Deciduous,
            },
        ),
        make(
            "evergreen_woody",
            "Evergreen woody",
            "Multi-stem or single trunk with leathery evergreen leaves, reused by trees and shrubs.",
            &["tree", "forms"],
            SpeciesTraits {
                branching_habit: BranchingHabit::MultiStem,
                growth_form: GrowthForm::Shrub,
                leaf_strategy: LeafStrategy::BroadleafEvergreen,
                root_strategy: RootStrategy::Fibrous,
                reproduction: ReproductiveStructures::Flowers,
                tolerances: tolerance([-50.0, 2200.0], [0.0, 40.0], [0.15, 0.7], [0.2, 1.0]),
                seasonal: SeasonalBehaviour::Evergreen,
            },
        ),
        make(
            "meadow_tuft",
            "Meadow tuft",
            "Clumping grass blades, fibrous roots, seed heads, dies back in winter.",
            &["tuft", "forms"],
            SpeciesTraits {
                branching_habit: BranchingHabit::Clumping,
                growth_form: GrowthForm::Grass,
                leaf_strategy: LeafStrategy::GrassBlade,
                root_strategy: RootStrategy::Fibrous,
                reproduction: ReproductiveStructures::SeedHeads,
                tolerances: tolerance([-100.0, 2600.0], [0.0, 45.0], [0.15, 0.85], [0.45, 1.0]),
                seasonal: SeasonalBehaviour::WinterDormant,
            },
        ),
        make(
            "woodland_fern",
            "Woodland fern",
            "Rhizome crown, arching fronds, spores, shade and moist soil.",
            &["frond", "forms"],
            SpeciesTraits {
                branching_habit: BranchingHabit::Rhizomatous,
                growth_form: GrowthForm::Fern,
                leaf_strategy: LeafStrategy::Frond,
                root_strategy: RootStrategy::Rhizome,
                reproduction: ReproductiveStructures::Spores,
                tolerances: tolerance([-50.0, 1800.0], [0.0, 40.0], [0.45, 0.95], [0.05, 0.65]),
                seasonal: SeasonalBehaviour::Deciduous,
            },
        ),
        make(
            "rosette_herb",
            "Rosette herb",
            "Low spreading rosette or tuft of broad leaves, taproot, insect flowers.",
            &["rosette", "tuft", "forms"],
            SpeciesTraits {
                branching_habit: BranchingHabit::Spreading,
                growth_form: GrowthForm::Herb,
                leaf_strategy: LeafStrategy::BroadleafDeciduous,
                root_strategy: RootStrategy::Taproot,
                reproduction: ReproductiveStructures::Flowers,
                tolerances: tolerance([-50.0, 2200.0], [0.0, 35.0], [0.2, 0.8], [0.3, 1.0]),
                seasonal: SeasonalBehaviour::Deciduous,
            },
        ),
        make(
            "xeric_succulent",
            "Xeric succulent",
            "Thick water-storing leaves, shallow roots, dry sun and warm winters.",
            &["succulent", "forms"],
            SpeciesTraits {
                branching_habit: BranchingHabit::Clumping,
                growth_form: GrowthForm::Succulent,
                leaf_strategy: LeafStrategy::Succulent,
                root_strategy: RootStrategy::Shallow,
                reproduction: ReproductiveStructures::Flowers,
                tolerances: EnvironmentalTolerances {
                    elevation: [0.0, 2800.0],
                    slope: [0.0, 45.0],
                    moisture: [0.0, 0.28],
                    light: [0.6, 1.0],
                    frost_hardy: false,
                    drought_tolerant: true,
                    min_temperature_c: 2.0,
                    max_temperature_c: 48.0,
                },
                seasonal: SeasonalBehaviour::Evergreen,
            },
        ),
        make(
            "climbing_vine",
            "Climbing vine",
            "Twining climbing stems, adventitious roots, broad leaves, fruit or flowers.",
            &["vine", "forms"],
            SpeciesTraits {
                branching_habit: BranchingHabit::Climbing,
                growth_form: GrowthForm::Vine,
                leaf_strategy: LeafStrategy::BroadleafDeciduous,
                root_strategy: RootStrategy::Adventitious,
                reproduction: ReproductiveStructures::Fruit,
                tolerances: tolerance([-50.0, 1600.0], [0.0, 35.0], [0.3, 0.8], [0.2, 0.95]),
                seasonal: SeasonalBehaviour::Deciduous,
            },
        ),
        make(
            "wetland_aquatic",
            "Wetland aquatic",
            "Floating or emergent leaves, floating roots, flowers in still fresh water.",
            &["aquatic", "forms"],
            SpeciesTraits {
                branching_habit: BranchingHabit::Spreading,
                growth_form: GrowthForm::Aquatic,
                leaf_strategy: LeafStrategy::Floating,
                root_strategy: RootStrategy::Floating,
                reproduction: ReproductiveStructures::Flowers,
                tolerances: tolerance([-50.0, 900.0], [0.0, 8.0], [0.8, 1.0], [0.5, 1.0]),
                seasonal: SeasonalBehaviour::Deciduous,
            },
        ),
        make(
            "ground_colony",
            "Ground colony",
            "Low colonial mat of tiny shoots, leafless, rootless, spores, shade tolerant.",
            &["colony", "forms"],
            SpeciesTraits {
                branching_habit: BranchingHabit::Colonial,
                growth_form: GrowthForm::Colony,
                leaf_strategy: LeafStrategy::Leafless,
                root_strategy: RootStrategy::Rootless,
                reproduction: ReproductiveStructures::Spores,
                tolerances: tolerance([-50.0, 1800.0], [0.0, 45.0], [0.2, 0.9], [0.05, 0.75]),
                seasonal: SeasonalBehaviour::Evergreen,
            },
        ),
        make(
            "rhizome_spreader",
            "Rhizome spreader",
            "Creeping rhizomes, paired basal leaves, spring flowers, moist shade.",
            &["rhizome", "forms"],
            SpeciesTraits {
                branching_habit: BranchingHabit::Rhizomatous,
                growth_form: GrowthForm::Rhizome,
                leaf_strategy: LeafStrategy::BroadleafDeciduous,
                root_strategy: RootStrategy::Rhizome,
                reproduction: ReproductiveStructures::Flowers,
                tolerances: tolerance([-50.0, 1800.0], [0.0, 35.0], [0.35, 0.85], [0.1, 0.8]),
                seasonal: SeasonalBehaviour::Deciduous,
            },
        ),
    ]
}

/// One reusable preset by id.
pub fn preset(id: &str) -> Option<TraitPreset> {
    presets().into_iter().find(|preset| preset.id == id)
}

/// The presets that can be applied to a species in this engine.
pub fn presets_for_engine(engine_id: &str) -> Vec<TraitPreset> {
    presets()
        .into_iter()
        .filter(|preset| preset.compatible_with(engine_id))
        .collect()
}

/// Engines that accept each organ kind. Every organ attachment is checked
/// against this table when a species is saved or edited.
pub fn organ_allowed_engines(kind: OrganKind) -> &'static [&'static str] {
    match kind {
        OrganKind::Trunk | OrganKind::Branch | OrganKind::Cone => &["tree", "forms"],
        OrganKind::Root => &[
            "tree", "tuft", "rosette", "vine", "rhizome", "aquatic", "forms",
        ],
        OrganKind::Stem => &[
            "tree",
            "tuft",
            "rosette",
            "frond",
            "succulent",
            "vine",
            "rhizome",
            "aquatic",
            "colony",
            "forms",
        ],
        OrganKind::SimpleLeaf => &[
            "tree",
            "tuft",
            "rosette",
            "frond",
            "succulent",
            "vine",
            "rhizome",
            "aquatic",
            "colony",
            "forms",
        ],
        OrganKind::CompoundLeaf => &["tree", "vine", "forms"],
        OrganKind::Needle => &["tree", "forms"],
        OrganKind::Scale => &["tree", "colony", "forms"],
        OrganKind::GrassBlade => &["tuft", "rhizome", "aquatic", "forms"],
        OrganKind::Frond => &["frond", "forms"],
        OrganKind::Flower | OrganKind::Petal => &[
            "tree",
            "tuft",
            "rosette",
            "succulent",
            "vine",
            "rhizome",
            "aquatic",
            "forms",
        ],
        OrganKind::Inflorescence => &[
            "tree",
            "tuft",
            "rosette",
            "succulent",
            "rhizome",
            "aquatic",
            "forms",
        ],
        OrganKind::Fruit => &["tree", "vine", "succulent", "forms"],
        OrganKind::SeedHead => &["tuft", "rhizome", "aquatic", "forms"],
        OrganKind::Thorn => &["tree", "forms"],
        OrganKind::Spine => &["succulent", "forms"],
        OrganKind::Tendril => &["vine", "forms"],
        OrganKind::Rhizome | OrganKind::Stolon => &["rhizome", "colony", "forms"],
        OrganKind::Bark | OrganKind::SurfaceDetail => &[
            "tree",
            "tuft",
            "rosette",
            "frond",
            "succulent",
            "vine",
            "rhizome",
            "aquatic",
            "colony",
            "forms",
        ],
    }
}

/// One reason a trait set and organ list cannot be used on an engine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompatibilityIssue {
    pub code: String,
    pub organ: Option<String>,
    pub message: String,
}

/// Hint appended to every rejection so the message is actionable.
pub const ADVANCED_OVERRIDE_HINT: &str =
    "Change the trait, move the organ to a compatible engine, or turn on the advanced override.";

/// Every incompatible trait or organ for `engine_id`. An empty list means the
/// combination is valid.
pub fn compatibility_issues(
    engine_id: &str,
    traits: &SpeciesTraits,
    organs: &[OrganModule],
) -> Vec<CompatibilityIssue> {
    let mut issues = Vec::new();
    let mut check = |code: &str, label: &str, allowed: &[&str], organ: Option<String>| {
        if !allowed.contains(&engine_id) {
            issues.push(CompatibilityIssue {
                code: code.to_owned(),
                organ: organ.clone(),
                message: format!(
                    "{label} is not compatible with the \"{engine_id}\" engine. It works on: {}. {ADVANCED_OVERRIDE_HINT}",
                    allowed.join(", ")
                ),
            });
        }
    };
    if let Some(allowed) = traits.branching_habit.allowed_engines() {
        check(
            "branching_habit",
            &format!("Branching habit \"{}\"", traits.branching_habit.label()),
            allowed,
            None,
        );
    }
    check(
        "growth_form",
        &format!("Growth form \"{}\"", traits.growth_form.label()),
        traits.growth_form.allowed_engines(),
        None,
    );
    check(
        "leaf_strategy",
        &format!("Leaf strategy \"{}\"", traits.leaf_strategy.label()),
        traits.leaf_strategy.allowed_engines(),
        None,
    );
    check(
        "root_strategy",
        &format!("Root strategy \"{}\"", traits.root_strategy.label()),
        traits.root_strategy.allowed_engines(),
        None,
    );
    check(
        "reproduction",
        &format!("Reproductive structure \"{}\"", traits.reproduction.label()),
        traits.reproduction.allowed_engines(),
        None,
    );
    for module in organs {
        let Some(kind) = module.kind() else {
            continue;
        };
        let allowed = organ_allowed_engines(kind);
        if !allowed.contains(&engine_id) {
            issues.push(CompatibilityIssue {
                code: "organ".to_owned(),
                organ: Some(module.id.clone()),
                message: format!(
                    "Organ \"{}\" ({}) is not compatible with the \"{engine_id}\" engine. It works on: {}. {ADVANCED_OVERRIDE_HINT}",
                    module.id,
                    kind.label(),
                    allowed.join(", ")
                ),
            });
        }
    }
    issues
}

/// Reject incompatible trait, organ and engine combinations with an
/// actionable message. `advanced_override` accepts the combination as an
/// explicit expert choice.
pub fn validate_compatibility(
    engine_id: &str,
    traits: &SpeciesTraits,
    organs: &[OrganModule],
    advanced_override: bool,
) -> Result<(), String> {
    let issues = compatibility_issues(engine_id, traits, organs);
    if issues.is_empty() || advanced_override {
        return Ok(());
    }
    Err(issues
        .iter()
        .map(|issue| issue.message.clone())
        .collect::<Vec<_>>()
        .join(" "))
}

/// Engine id for a plant form, for callers checking a species before it has a
/// morphology descriptor.
pub fn engine_for_form(form: PlantForm) -> &'static str {
    GraphEngine::for_form(form).id()
}

/// Wasm and desktop smoke report for the reusable trait system. Returns JSON
/// with the preset count, engine coverage, generation change, species-file
/// round trip, rejection message, override round trip and ecosystem placement
/// change.
pub fn traits_smoke_report() -> String {
    use std::collections::BTreeSet;

    let preset_list = presets();
    let mut engines_covered: BTreeSet<String> = BTreeSet::new();
    let mut presets_valid = true;
    for item in &preset_list {
        for engine in &item.engines {
            engines_covered.insert(engine.clone());
            if validate_compatibility(engine, &item.traits, &[], false).is_err() {
                presets_valid = false;
            }
        }
    }
    let engine_count = crate::tree::morphology::engines().len();
    let base = crate::tree::library::build_species("lavender").unwrap_or_default();
    let mut meadow = base.clone();
    let meadow_ok = preset("meadow_tuft")
        .map(|item| meadow.set_traits(item.traits).is_ok())
        .unwrap_or(false);
    let mut herb = base.clone();
    let herb_ok = preset("rosette_herb")
        .map(|item| herb.set_traits(item.traits).is_ok())
        .unwrap_or(false);
    let fingerprint = |mesh: &crate::mesh::TreeMesh| -> u64 {
        let mut value = 0xcbf2_9ce4_8422_2325u64;
        for (positions, indices) in [
            (&mesh.bark.positions, &mesh.bark.indices),
            (&mesh.leaves.positions, &mesh.leaves.indices),
        ] {
            for position in positions {
                for channel in position {
                    value = (value ^ u64::from(channel.to_bits())).wrapping_mul(0x100_0000_01b3);
                }
            }
            for index in indices {
                value = (value ^ u64::from(*index)).wrapping_mul(0x100_0000_01b3);
            }
        }
        value
    };
    let mesh_a = crate::tree::generator::generate_level(&meadow.params(), 0, 1.0);
    let mesh_b = crate::tree::generator::generate_level(&herb.params(), 0, 1.0);
    let generation_changed = meadow_ok && herb_ok && fingerprint(&mesh_a) != fingerprint(&mesh_b);
    let round_trip_ok = meadow
        .to_json()
        .ok()
        .and_then(|text| crate::tree::species::SpeciesFile::from_json(&text).ok())
        .map(|restored| restored.traits == meadow.traits && !restored.advanced_override)
        .unwrap_or(false);
    let mut rejected = base.clone();
    let rejection = preset("xeric_succulent")
        .and_then(|item| rejected.set_traits(item.traits).err())
        .unwrap_or_default();
    let rejected_unchanged = rejected.traits == base.traits;
    let mut overridden = rejected.clone();
    let override_accepts = overridden.set_advanced_override(true).is_ok()
        && preset("xeric_succulent")
            .map(|item| overridden.set_traits(item.traits).is_ok())
            .unwrap_or(false)
        && overridden.validate().is_ok();
    let override_round_trip = overridden
        .to_json()
        .ok()
        .and_then(|text| crate::tree::species::SpeciesFile::from_json(&text).ok())
        .map(|restored| restored.advanced_override && restored.validate().is_ok())
        .unwrap_or(false);

    let forest = |species: crate::tree::species::SpeciesFile| crate::tree::forest::ForestParams {
        count: 12,
        width: 24.0,
        depth: 24.0,
        species: vec![crate::tree::forest::ForestSpecies::from_definition(
            species, 1.0,
        )],
        ..crate::tree::forest::ForestParams::default()
    };
    let mut dry_traits = preset("meadow_tuft")
        .map(|item| item.traits)
        .unwrap_or_default();
    dry_traits.tolerances.moisture = [0.95, 1.0];
    let mut dry = base.clone();
    let dry_ok = dry.set_traits(dry_traits).is_ok();
    let dry_placed = crate::tree::forest::instances(&forest(dry)).len();
    let mut neutral_traits = preset("meadow_tuft")
        .map(|item| item.traits)
        .unwrap_or_default();
    neutral_traits.tolerances = EnvironmentalTolerances::default();
    let mut neutral = base.clone();
    let neutral_ok = neutral.set_traits(neutral_traits).is_ok();
    let neutral_placed = crate::tree::forest::instances(&forest(neutral)).len();
    let placement_changed = dry_ok && neutral_ok && dry_placed == 0 && neutral_placed > 0;
    let species_with_traits = crate::tree::library::all()
        .iter()
        .filter(|entry| entry.species().traits.is_some())
        .count();
    let species_total = crate::tree::library::all().len();

    serde_json::json!({
        "presets": preset_list.len(),
        "presets_valid": presets_valid,
        "engines_covered": engines_covered.len(),
        "engines": engine_count,
        "generation_changed": generation_changed,
        "round_trip": round_trip_ok,
        "rejection_actionable": rejection.contains("not compatible") && rejection.contains("advanced override"),
        "rejected_unchanged": rejected_unchanged,
        "override_accepts": override_accepts,
        "override_round_trip": override_round_trip,
        "placement_changed": placement_changed,
        "dry_placed": dry_placed,
        "neutral_placed": neutral_placed,
        "species_with_traits": species_with_traits,
        "species_total": species_total,
    })
    .to_string()
}
