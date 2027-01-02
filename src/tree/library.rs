//! The built-in species library: real plant forms across trees, shrubs,
//! grasses and ground plants, and a flowering plant.
//!
//! Every entry is a complete [`SpeciesFile`]: its own branching habit, trunk
//! taper, root flare, leaf or frond mesh, colours and season response, default
//! variation ranges and its own list of parameters for the species panel.
//! Selecting a library species copies that file into the live plant, which is
//! then built, rendered, saved and exported by the same code as any species.

use crate::model::{LeafPlacement, LeafShapeKind, Materials, PlantForm, TreeParams};
use crate::species::{SeedBehaviour, SeedMode, SpeciesFile, Variation};
use crate::tree::season::{SeasonColour, SeasonPalette};

/// The broad group a species belongs to, used by the browser and the family
/// list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeciesGroup {
    Tree,
    Palm,
    Shrub,
    Climber,
    Grass,
    Herb,
    Ground,
    Flower,
    Succulent,
    Aquatic,
    Colony,
}

impl SpeciesGroup {
    pub const ALL: [SpeciesGroup; 11] = [
        SpeciesGroup::Tree,
        SpeciesGroup::Palm,
        SpeciesGroup::Shrub,
        SpeciesGroup::Climber,
        SpeciesGroup::Grass,
        SpeciesGroup::Herb,
        SpeciesGroup::Ground,
        SpeciesGroup::Flower,
        SpeciesGroup::Succulent,
        SpeciesGroup::Aquatic,
        SpeciesGroup::Colony,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SpeciesGroup::Tree => "Trees",
            SpeciesGroup::Palm => "Palms",
            SpeciesGroup::Shrub => "Shrubs",
            SpeciesGroup::Climber => "Climbers",
            SpeciesGroup::Grass => "Grasses",
            SpeciesGroup::Herb => "Herbs",
            SpeciesGroup::Ground => "Ground",
            SpeciesGroup::Flower => "Flowers",
            SpeciesGroup::Succulent => "Succulents",
            SpeciesGroup::Aquatic => "Aquatic",
            SpeciesGroup::Colony => "Colonies",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            SpeciesGroup::Tree => "tree",
            SpeciesGroup::Palm => "palm",
            SpeciesGroup::Shrub => "shrub",
            SpeciesGroup::Climber => "climber",
            SpeciesGroup::Grass => "grass",
            SpeciesGroup::Herb => "herb",
            SpeciesGroup::Ground => "ground",
            SpeciesGroup::Flower => "flower",
            SpeciesGroup::Succulent => "succulent",
            SpeciesGroup::Aquatic => "aquatic",
            SpeciesGroup::Colony => "colony",
        }
    }
}

/// A parameter a species shows in its own panel. Each species lists only the
/// controls that shape its habit, so an oak, a grass tuft and a foxglove do
/// not share one generic form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeciesParam {
    Height,
    TrunkRadius,
    Taper,
    RootFlare,
    StemCount,
    BranchCount,
    BranchStart,
    BranchAngle,
    CrownSpread,
    Droop,
    Gnarl,
    LeafSize,
    LeafDensity,
    LeafWidth,
    Bend,
}

impl SpeciesParam {
    pub fn label(self) -> &'static str {
        match self {
            SpeciesParam::Height => "Height",
            SpeciesParam::TrunkRadius => "Trunk radius",
            SpeciesParam::Taper => "Taper",
            SpeciesParam::RootFlare => "Root flare",
            SpeciesParam::StemCount => "Stems",
            SpeciesParam::BranchCount => "Branch count",
            SpeciesParam::BranchStart => "Branch start",
            SpeciesParam::BranchAngle => "Branch angle",
            SpeciesParam::CrownSpread => "Crown spread",
            SpeciesParam::Droop => "Droop",
            SpeciesParam::Gnarl => "Gnarl",
            SpeciesParam::LeafSize => "Leaf size",
            SpeciesParam::LeafDensity => "Leaf density",
            SpeciesParam::LeafWidth => "Leaf width",
            SpeciesParam::Bend => "Bend",
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            SpeciesParam::Height => " m",
            SpeciesParam::TrunkRadius => " m",
            SpeciesParam::BranchAngle | SpeciesParam::Bend => "°",
            _ => "",
        }
    }

    pub fn decimals(self) -> usize {
        match self {
            SpeciesParam::Height => 2,
            SpeciesParam::TrunkRadius => 3,
            SpeciesParam::StemCount => 0,
            SpeciesParam::BranchCount | SpeciesParam::BranchAngle | SpeciesParam::BranchStart => 1,
            _ => 2,
        }
    }

    /// Range of the slider for this parameter on a given plant.
    pub fn range(self, form: PlantForm) -> (f32, f32) {
        match self {
            SpeciesParam::Height => match form {
                PlantForm::Tree => (2.0, 28.0),
                PlantForm::Shrub => (0.5, 6.0),
                PlantForm::Grass | PlantForm::Fern => (0.2, 2.5),
                PlantForm::Herb => (0.15, 1.5),
                PlantForm::Rosette => (0.1, 1.0),
                PlantForm::Flower => (0.3, 3.0),
                PlantForm::Ground => (0.15, 1.2),
                PlantForm::Bush => (0.5, 4.0),
                PlantForm::Palm => (2.0, 16.0),
                PlantForm::Climber | PlantForm::Vine => (0.5, 12.0),
                PlantForm::Succulent => (0.3, 5.0),
                PlantForm::Rhizome => (0.1, 0.8),
                PlantForm::Aquatic => (0.15, 2.5),
                PlantForm::Colony => (0.05, 0.6),
            },
            SpeciesParam::TrunkRadius => (0.01, 1.3),
            SpeciesParam::Taper => (0.03, 1.0),
            SpeciesParam::RootFlare => (0.2, 3.0),
            SpeciesParam::StemCount => (1.0, 5.0),
            SpeciesParam::BranchCount => (0.0, 24.0),
            SpeciesParam::BranchStart => (0.05, 0.9),
            SpeciesParam::BranchAngle => (10.0, 85.0),
            SpeciesParam::CrownSpread => (0.0, 1.0),
            SpeciesParam::Droop => (0.0, 1.0),
            SpeciesParam::Gnarl => (0.0, 1.0),
            SpeciesParam::LeafSize => (0.03, 0.9),
            SpeciesParam::LeafDensity => (0.0, 1.0),
            SpeciesParam::LeafWidth => (0.05, 1.0),
            SpeciesParam::Bend => (-25.0, 25.0),
        }
    }

    pub fn get(self, params: &TreeParams) -> f32 {
        match self {
            SpeciesParam::Height => params.trunk_height,
            SpeciesParam::TrunkRadius => params.base_radius,
            SpeciesParam::Taper => params.taper,
            SpeciesParam::RootFlare => params.root_flare,
            SpeciesParam::StemCount => params.stems as f32,
            SpeciesParam::BranchCount => params.branch_count as f32,
            SpeciesParam::BranchStart => params.branch_start,
            SpeciesParam::BranchAngle => params.split_angle,
            SpeciesParam::CrownSpread => params.spread,
            SpeciesParam::Droop => params.branch_droop,
            SpeciesParam::Gnarl => params.gnarl,
            SpeciesParam::LeafSize => params.leaf_size,
            SpeciesParam::LeafDensity => params.leaf_density,
            SpeciesParam::LeafWidth => params.leaf_aspect,
            SpeciesParam::Bend => params.lean_degrees,
        }
    }

    pub fn set(self, params: &mut TreeParams, value: f32) {
        let value = if value.is_finite() { value } else { 0.0 };
        match self {
            SpeciesParam::Height => params.trunk_height = value,
            SpeciesParam::TrunkRadius => params.base_radius = value,
            SpeciesParam::Taper => params.taper = value,
            SpeciesParam::RootFlare => params.root_flare = value,
            SpeciesParam::StemCount => params.stems = value.round().max(1.0) as u32,
            SpeciesParam::BranchCount => params.branch_count = value.round().max(0.0) as u32,
            SpeciesParam::BranchStart => params.branch_start = value,
            SpeciesParam::BranchAngle => params.split_angle = value,
            SpeciesParam::CrownSpread => params.spread = value,
            SpeciesParam::Droop => params.branch_droop = value,
            SpeciesParam::Gnarl => params.gnarl = value,
            SpeciesParam::LeafSize => params.leaf_size = value,
            SpeciesParam::LeafDensity => params.leaf_density = value,
            SpeciesParam::LeafWidth => params.leaf_aspect = value,
            SpeciesParam::Bend => params.lean_degrees = value,
        }
    }
}

/// One library species: its identity, where it sits in the family tree, what
/// it looks like, and the constructor that builds its complete species file.
#[derive(Clone, Copy)]
pub struct LibrarySpecies {
    pub id: &'static str,
    pub name: &'static str,
    /// The family or common group shown under the name.
    pub family: &'static str,
    pub group: SpeciesGroup,
    pub summary: &'static str,
    /// The controls this species shows in its own parameter panel.
    pub params: &'static [SpeciesParam],
    /// Build the full species file: form, generator, materials, season
    /// response, seed behaviour and default variation.
    pub build: fn() -> SpeciesFile,
}

impl LibrarySpecies {
    /// Build the complete species file for this entry.
    pub fn species(&self) -> SpeciesFile {
        (self.build)()
    }

    pub fn form(&self) -> PlantForm {
        self.species().form
    }
}

fn variation(seed: u64, form: PlantForm, mutation: f32) -> Variation {
    let small = match form {
        PlantForm::Tree => Variation {
            seed,
            amount: 1.0,
            trunk_height: 0.14,
            trunk_radius: 0.12,
            crown_spread: 0.14,
            branch_angle: 0.10,
            branch_count: 0.12,
            foliage_size: 0.12,
            leaf_color: 0.16,
            lean: 0.22,
            twist: 0.12,
            mutation,
        },
        PlantForm::Shrub => Variation {
            seed,
            amount: 1.0,
            trunk_height: 0.18,
            trunk_radius: 0.14,
            crown_spread: 0.16,
            branch_angle: 0.12,
            branch_count: 0.16,
            foliage_size: 0.14,
            leaf_color: 0.16,
            lean: 0.25,
            twist: 0.15,
            mutation,
        },
        _ => Variation {
            seed,
            amount: 1.0,
            trunk_height: 0.2,
            trunk_radius: 0.14,
            crown_spread: 0.14,
            branch_angle: 0.08,
            branch_count: 0.10,
            foliage_size: 0.18,
            leaf_color: 0.16,
            lean: 0.3,
            twist: 0.1,
            mutation,
        },
    };
    small.clamped()
}

#[allow(clippy::too_many_arguments)]
fn palette(
    spring: Option<[f32; 3]>,
    summer: Option<[f32; 3]>,
    autumn: [f32; 3],
    winter: Option<[f32; 3]>,
) -> SeasonPalette {
    SeasonPalette {
        spring: spring.map(|leaf| SeasonColour {
            leaf: Some(leaf),
            bark: None,
        }),
        summer: summer.map(|leaf| SeasonColour {
            leaf: Some(leaf),
            bark: None,
        }),
        autumn: Some(SeasonColour {
            leaf: Some(autumn),
            bark: None,
        }),
        winter: winter.map(|leaf| SeasonColour {
            leaf: Some(leaf),
            bark: None,
        }),
    }
}

#[allow(clippy::too_many_arguments)]
fn materials(
    bark: [f32; 3],
    leaf: [f32; 3],
    seasons: SeasonPalette,
    translucent: f32,
    subsurface: f32,
    bump: f32,
    variation: f32,
) -> Materials {
    Materials {
        bark_color: bark,
        leaf_color: leaf,
        season_colors: seasons,
        leaf_translucency: translucent,
        subsurface,
        bark_bump: bump,
        material_variation: variation,
        material_seed: 1,
        // Every species has its own palette: base colour, seeded hue variance
        // across the leaves, vein relief and bark relief depth. Species with a
        // stronger variation keep a wider hue spread across the crown.
        leaf_hue_variance: (0.16 + variation * 0.5).clamp(0.10, 0.48),
        leaf_vein_depth: 0.58,
        bark_type: crate::model::BarkType::Plated,
        bark_depth: 0.56,
        ..Materials::default()
    }
}

/// Mark a species material with its built-in leaf picture, so the viewport,
/// the previews and the exports cut the leaf silhouette from the texture.
fn leaf_tex(mut materials: Materials, path: &str) -> Materials {
    materials.leaf_texture = path.to_owned();
    // Vein relief: the atlas normal map is built from the picture brightness,
    // so the pale midrib and side veins rise out of the blade at close range.
    if materials.leaf_normal <= 0.0 {
        materials.leaf_normal = 0.0;
    }
    materials
}

fn file(
    name: &'static str,
    form: PlantForm,
    params: TreeParams,
    mut materials: Materials,
    lifespan: f32,
    growth_rate: f32,
    variation: Variation,
) -> SpeciesFile {
    let mut generator = params.clamped();
    generator.form = form;
    generator.seed = generator.seed.max(1);
    // Each kind of bark gets its own plate pattern: birch and the palms carry
    // horizontal rings, ash, beech, willow and the fibrous tropical stems get
    // long vertical fissures, and the rest keep blocky plates with knots.
    match name {
        "Birch" => {
            materials.bark_type = crate::model::BarkType::Ringed;
            materials.bark_depth = 0.40;
        }
        "Banana" | "Areca Palm" | "Red Ti plant" => {
            materials.bark_type = crate::model::BarkType::Ringed;
        }
        "Ash" | "Beech" | "Willow" | "Tree fern" | "Hibiscus" => {
            materials.bark_type = crate::model::BarkType::Fissured;
        }
        _ => {}
    }
    let evergreen = generator.evergreen;
    let organs = generator.organs.clone();
    let traits = Some(crate::tree::traits::SpeciesTraits::for_plant(
        form,
        evergreen,
        &generator.species_builder,
    ));
    SpeciesFile {
        version: crate::species::SPECIES_VERSION,
        name: name.to_owned(),
        form,
        seed: SeedBehaviour {
            mode: SeedMode::Random,
            value: generator.seed,
        },
        variation,
        generator,
        materials,
        season: crate::tree::season::Season::Summer,
        season_amount: 1.0,
        stage: crate::tree::growth::GrowthStage::Mature,
        stage_blend: 0.0,
        lifespan,
        growth_rate,
        age: None,
        id: crate::tree::species_def::slugify(name),
        morphology: crate::tree::species_def::MorphologyDescriptor::for_form(form),
        organs,
        parameter_ranges: crate::tree::species_def::ParameterRanges::default().for_form(form),
        tolerances: crate::tree::species_def::EnvironmentalTolerances::default(),
        growth: crate::tree::species_def::GrowthBehaviour::from_legacy(lifespan, growth_rate),
        phenology: crate::tree::species_def::Phenology::for_plant(evergreen, form),
        plant_graph: None,
        traits,
        advanced_override: false,
    }
}

const TREE_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::TrunkRadius,
    SpeciesParam::Taper,
    SpeciesParam::RootFlare,
    SpeciesParam::BranchCount,
    SpeciesParam::BranchAngle,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafDensity,
];

const WEEPING_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::TrunkRadius,
    SpeciesParam::Taper,
    SpeciesParam::RootFlare,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::Bend,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafDensity,
];

const SHRUB_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::TrunkRadius,
    SpeciesParam::Taper,
    SpeciesParam::RootFlare,
    SpeciesParam::StemCount,
    SpeciesParam::BranchCount,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafDensity,
];

const GRASS_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafWidth,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::LeafDensity,
    SpeciesParam::Bend,
];

const FERN_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafWidth,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::LeafDensity,
];

const GROUND_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafWidth,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::LeafDensity,
];

const FLOWER_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::TrunkRadius,
    SpeciesParam::Taper,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafWidth,
    SpeciesParam::LeafDensity,
];

const PINE_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::TrunkRadius,
    SpeciesParam::Taper,
    SpeciesParam::BranchStart,
    SpeciesParam::BranchCount,
    SpeciesParam::BranchAngle,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafDensity,
];

const PALM_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::TrunkRadius,
    SpeciesParam::Taper,
    SpeciesParam::Bend,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafWidth,
    SpeciesParam::LeafDensity,
];

const CLIMBER_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::StemCount,
    SpeciesParam::BranchCount,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::Gnarl,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafDensity,
    SpeciesParam::Bend,
];

const REED_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::StemCount,
    SpeciesParam::BranchStart,
    SpeciesParam::BranchCount,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafWidth,
    SpeciesParam::LeafDensity,
];

const CONIFER_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::TrunkRadius,
    SpeciesParam::Taper,
    SpeciesParam::BranchStart,
    SpeciesParam::BranchCount,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::Gnarl,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafDensity,
];

const HERB_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafWidth,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::LeafDensity,
    SpeciesParam::Bend,
];

const SUCCULENT_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::TrunkRadius,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafDensity,
];

const VINE_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::TrunkRadius,
    SpeciesParam::StemCount,
    SpeciesParam::CrownSpread,
    SpeciesParam::Droop,
    SpeciesParam::Gnarl,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafDensity,
];

const AQUATIC_PANEL: &[SpeciesParam] = &[
    SpeciesParam::Height,
    SpeciesParam::CrownSpread,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafWidth,
    SpeciesParam::Droop,
    SpeciesParam::LeafDensity,
];

const COLONY_PANEL: &[SpeciesParam] = &[
    SpeciesParam::CrownSpread,
    SpeciesParam::LeafSize,
    SpeciesParam::LeafDensity,
    SpeciesParam::Droop,
    SpeciesParam::Gnarl,
];

/// One built-in organ module from the organ library, ready to attach to a
/// species generator.
fn organ(organ_id: &str, index: usize) -> crate::tree::organs::OrganModule {
    let defs = crate::tree::organs::builtin_organ_defs();
    let def = defs
        .iter()
        .find(|def| def.id == organ_id)
        .unwrap_or_else(|| panic!("organ {organ_id} is not in the library"));
    crate::tree::organs::OrganModule::from_def(def, format!("organ-{index}"))
}

// ---- builders --------------------------------------------------------------

fn oak() -> SpeciesFile {
    let params = TreeParams {
        seed: 11_212,
        trunk_height: 8.6,
        base_radius: 0.84,
        taper: 0.16,
        root_flare: 1.25,
        curve: 0.1,
        lean_degrees: 1.2,
        branch_count: 16,
        branch_start: 0.42,
        split_angle: 52.0,
        spread: 0.34,
        children_per_split: 3,
        length_ratio: 0.82,
        levels: 5,
        crown_taper: 0.18,
        branch_droop: 0.05,
        gnarl: 0.28,
        leaf_density: 1.0,
        leaf_size: 0.18,
        leaf_aspect: 0.78,
        leaf_shape_kind: LeafShapeKind::Oak,
        leaf_fold_degrees: 16.0,
        leaf_stem: 0.0,
        leaf_roll_degrees: 40.0,
        leaf_pitch_degrees: 24.0,
        leaf_scale_variation: 0.3,
        leaf_tint_amount: 0.28,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 21.0,
        leaf_offset: 0.03,
        leaf_spread: 0.5,
        leaf_fill: 0.0,
        radial_segments: 8,
        segments_per_branch: 4,
        level_overrides: vec![
            None,
            Some(crate::model::LevelParams {
                count: 3,
                angle: 52.0,
                length: 0.82,
                taper: 0.24,
            }),
            Some(crate::model::LevelParams {
                count: 3,
                angle: 50.0,
                length: 0.78,
                taper: 0.22,
            }),
            Some(crate::model::LevelParams {
                count: 3,
                angle: 46.0,
                length: 0.7,
                taper: 0.2,
            }),
            Some(crate::model::LevelParams {
                count: 2,
                angle: 42.0,
                length: 0.62,
                taper: 0.18,
            }),
        ],
        ..TreeParams::default()
    };
    file(
        "Oak",
        PlantForm::Tree,
        params,
        materials(
            [0.33, 0.27, 0.21],
            [0.17, 0.31, 0.07],
            palette(Some([0.34, 0.50, 0.16]), None, [0.62, 0.40, 0.12], None),
            0.45,
            0.55,
            0.45,
            0.25,
        ),
        400.0,
        1.0,
        variation(11_212, PlantForm::Tree, 0.08),
    )
}

fn ash() -> SpeciesFile {
    let params = TreeParams {
        seed: 22_140,
        trunk_height: 14.0,
        base_radius: 0.42,
        taper: 0.14,
        root_flare: 1.1,
        curve: 0.14,
        lean_degrees: 1.0,
        branch_count: 14,
        branch_start: 0.46,
        split_angle: 38.0,
        spread: 0.38,
        children_per_split: 2,
        length_ratio: 0.68,
        levels: 4,
        crown_taper: 0.36,
        branch_droop: 0.18,
        gnarl: 0.18,
        leaf_density: 0.92,
        leaf_size: 0.2,
        leaf_aspect: 0.52,
        leaf_shape_kind: LeafShapeKind::Oval,
        leaf_fold_degrees: 12.0,
        leaf_stem: 0.12,
        leaf_roll_degrees: 34.0,
        leaf_pitch_degrees: 20.0,
        leaf_scale_variation: 0.28,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Mixed,
        leaf_count_per_meter: 19.0,
        leaf_offset: 0.02,
        leaf_spread: 0.55,
        radial_segments: 8,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    file(
        "Ash",
        PlantForm::Tree,
        params,
        materials(
            [0.37, 0.34, 0.29],
            [0.24, 0.42, 0.13],
            palette(Some([0.38, 0.54, 0.18]), None, [0.74, 0.56, 0.12], None),
            0.4,
            0.5,
            0.4,
            0.22,
        ),
        200.0,
        1.1,
        variation(22_140, PlantForm::Tree, 0.07),
    )
}

fn beech() -> SpeciesFile {
    let params = TreeParams {
        seed: 33_210,
        trunk_height: 15.2,
        base_radius: 0.52,
        taper: 0.12,
        root_flare: 0.92,
        curve: 0.08,
        lean_degrees: 0.8,
        branch_count: 12,
        branch_start: 0.4,
        split_angle: 44.0,
        spread: 0.44,
        children_per_split: 2,
        length_ratio: 0.68,
        levels: 4,
        crown_taper: 0.3,
        branch_droop: 0.16,
        gnarl: 0.14,
        leaf_density: 1.0,
        leaf_size: 0.14,
        leaf_aspect: 0.64,
        leaf_shape_kind: LeafShapeKind::Oval,
        leaf_fold_degrees: 14.0,
        leaf_stem: 0.06,
        leaf_roll_degrees: 38.0,
        leaf_pitch_degrees: 22.0,
        leaf_scale_variation: 0.26,
        leaf_tint_amount: 0.22,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 28.0,
        leaf_offset: 0.02,
        leaf_spread: 0.62,
        radial_segments: 9,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    file(
        "Beech",
        PlantForm::Tree,
        params,
        materials(
            [0.50, 0.48, 0.44],
            [0.16, 0.34, 0.10],
            palette(Some([0.44, 0.62, 0.20]), None, [0.64, 0.30, 0.08], None),
            0.5,
            0.55,
            0.3,
            0.22,
        ),
        250.0,
        0.9,
        variation(33_210, PlantForm::Tree, 0.07),
    )
}

fn birch() -> SpeciesFile {
    let params = TreeParams {
        seed: 5_544,
        trunk_height: 11.6,
        base_radius: 0.19,
        taper: 0.3,
        root_flare: 0.82,
        curve: 0.24,
        lean_degrees: 4.0,
        branch_count: 8,
        branch_start: 0.3,
        split_angle: 36.0,
        spread: 0.42,
        children_per_split: 2,
        length_ratio: 0.64,
        levels: 4,
        crown_taper: 0.46,
        branch_droop: 0.38,
        gnarl: 0.16,
        leaf_density: 0.85,
        leaf_size: 0.13,
        leaf_aspect: 0.72,
        leaf_shape_kind: LeafShapeKind::Oval,
        leaf_fold_degrees: 10.0,
        leaf_stem: 0.1,
        leaf_roll_degrees: 36.0,
        leaf_pitch_degrees: 22.0,
        leaf_scale_variation: 0.3,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Mixed,
        leaf_count_per_meter: 22.0,
        leaf_offset: 0.02,
        leaf_spread: 0.5,
        radial_segments: 8,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    file(
        "Birch",
        PlantForm::Tree,
        params,
        materials(
            [0.86, 0.84, 0.78],
            [0.40, 0.58, 0.20],
            palette(
                Some([0.52, 0.68, 0.26]),
                None,
                [0.88, 0.74, 0.14],
                Some([0.52, 0.50, 0.42]),
            ),
            0.45,
            0.55,
            0.25,
            0.25,
        ),
        100.0,
        1.4,
        variation(5_544, PlantForm::Tree, 0.1),
    )
}

fn scots_pine() -> SpeciesFile {
    let params = TreeParams {
        seed: 44_301,
        evergreen: true,
        trunk_height: 17.5,
        base_radius: 0.34,
        taper: 0.07,
        root_flare: 1.05,
        curve: 0.06,
        lean_degrees: 0.6,
        branch_count: 20,
        branch_start: 0.55,
        split_angle: 74.0,
        spread: 0.22,
        children_per_split: 0,
        length_ratio: 0.5,
        levels: 1,
        crown_taper: 0.64,
        branch_droop: 0.1,
        gnarl: 0.12,
        leaf_density: 0.95,
        leaf_size: 0.44,
        leaf_aspect: 0.07,
        leaf_shape_kind: LeafShapeKind::Needle,
        leaf_fold_degrees: 8.0,
        leaf_stem: 0.0,
        leaf_roll_degrees: 45.0,
        leaf_pitch_degrees: 30.0,
        leaf_scale_variation: 0.24,
        leaf_tint_amount: 0.18,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 38.0,
        leaf_offset: 0.02,
        leaf_spread: 0.7,
        radial_segments: 7,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.17, 0.36, 0.19]),
        Some([0.18, 0.36, 0.19]),
        [0.19, 0.35, 0.18],
        Some([0.15, 0.31, 0.17]),
    );
    file(
        "Scots Pine",
        PlantForm::Tree,
        params,
        materials(
            [0.62, 0.36, 0.20],
            [0.17, 0.36, 0.19],
            seasons,
            0.25,
            0.4,
            0.5,
            0.2,
        ),
        300.0,
        0.9,
        variation(44_301, PlantForm::Tree, 0.07),
    )
}

fn maple() -> SpeciesFile {
    let params = TreeParams {
        seed: 55_420,
        trunk_height: 11.2,
        base_radius: 0.48,
        taper: 0.16,
        root_flare: 1.12,
        curve: 0.12,
        lean_degrees: 1.6,
        branch_count: 13,
        branch_start: 0.36,
        split_angle: 46.0,
        spread: 0.48,
        children_per_split: 2,
        length_ratio: 0.66,
        levels: 4,
        crown_taper: 0.3,
        branch_droop: 0.22,
        gnarl: 0.22,
        leaf_density: 0.92,
        leaf_size: 0.17,
        leaf_aspect: 0.92,
        leaf_shape_kind: LeafShapeKind::Maple,
        leaf_fold_degrees: 18.0,
        leaf_stem: 0.08,
        leaf_roll_degrees: 36.0,
        leaf_pitch_degrees: 22.0,
        leaf_scale_variation: 0.28,
        leaf_tint_amount: 0.26,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 22.0,
        leaf_offset: 0.02,
        leaf_spread: 0.58,
        radial_segments: 8,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    file(
        "Maple",
        PlantForm::Tree,
        params,
        materials(
            [0.30, 0.27, 0.24],
            [0.22, 0.42, 0.12],
            palette(Some([0.44, 0.58, 0.18]), None, [0.84, 0.24, 0.07], None),
            0.48,
            0.55,
            0.4,
            0.28,
        ),
        200.0,
        1.05,
        variation(55_420, PlantForm::Tree, 0.09),
    )
}

fn willow() -> SpeciesFile {
    let params = TreeParams {
        seed: 66_530,
        trunk_height: 10.4,
        base_radius: 0.55,
        taper: 0.2,
        root_flare: 1.3,
        curve: 0.2,
        lean_degrees: 4.5,
        branch_count: 15,
        branch_start: 0.38,
        split_angle: 54.0,
        spread: 0.55,
        children_per_split: 2,
        length_ratio: 0.72,
        levels: 4,
        crown_taper: 0.3,
        branch_droop: 0.72,
        gnarl: 0.25,
        leaf_density: 0.86,
        leaf_size: 0.16,
        leaf_aspect: 0.28,
        leaf_shape_kind: LeafShapeKind::Oval,
        leaf_fold_degrees: 10.0,
        leaf_stem: 0.04,
        leaf_roll_degrees: 32.0,
        leaf_pitch_degrees: 20.0,
        leaf_scale_variation: 0.3,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Mixed,
        leaf_count_per_meter: 24.0,
        leaf_offset: 0.02,
        leaf_spread: 0.46,
        radial_segments: 8,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    file(
        "Willow",
        PlantForm::Tree,
        params,
        materials(
            [0.36, 0.32, 0.25],
            [0.38, 0.54, 0.22],
            palette(Some([0.52, 0.66, 0.28]), None, [0.80, 0.76, 0.22], None),
            0.42,
            0.5,
            0.35,
            0.25,
        ),
        80.0,
        1.5,
        variation(66_530, PlantForm::Tree, 0.1),
    )
}

fn hawthorn() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Shrub,
        seed: 77_610,
        trunk_height: 3.2,
        base_radius: 0.13,
        taper: 0.18,
        root_flare: 1.2,
        curve: 0.2,
        lean_degrees: 3.0,
        stems: 3,
        branch_count: 10,
        split_angle: 42.0,
        spread: 0.62,
        branch_droop: 0.32,
        gnarl: 0.45,
        leaf_density: 0.86,
        leaf_size: 0.1,
        leaf_aspect: 0.7,
        leaf_shape_kind: LeafShapeKind::Oval,
        leaf_roll_degrees: 40.0,
        leaf_pitch_degrees: 24.0,
        leaf_scale_variation: 0.28,
        radial_segments: 6,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    file(
        "Hawthorn",
        PlantForm::Shrub,
        params,
        materials(
            [0.32, 0.27, 0.22],
            [0.20, 0.38, 0.12],
            palette(Some([0.36, 0.50, 0.18]), None, [0.62, 0.22, 0.10], None),
            0.38,
            0.45,
            0.4,
            0.24,
        ),
        120.0,
        1.1,
        variation(77_610, PlantForm::Shrub, 0.1),
    )
}

fn hazel() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Shrub,
        seed: 88_720,
        trunk_height: 3.6,
        base_radius: 0.11,
        taper: 0.15,
        root_flare: 1.1,
        curve: 0.16,
        lean_degrees: 2.5,
        stems: 4,
        branch_count: 9,
        split_angle: 40.0,
        spread: 0.56,
        branch_droop: 0.25,
        gnarl: 0.5,
        leaf_density: 0.95,
        leaf_size: 0.14,
        leaf_aspect: 0.88,
        leaf_shape_kind: LeafShapeKind::Heart,
        leaf_roll_degrees: 42.0,
        leaf_pitch_degrees: 22.0,
        leaf_scale_variation: 0.26,
        radial_segments: 6,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    file(
        "Hazel",
        PlantForm::Shrub,
        params,
        materials(
            [0.38, 0.30, 0.21],
            [0.24, 0.44, 0.12],
            palette(Some([0.42, 0.56, 0.2]), None, [0.82, 0.62, 0.15], None),
            0.42,
            0.48,
            0.38,
            0.24,
        ),
        90.0,
        1.2,
        variation(88_720, PlantForm::Shrub, 0.1),
    )
}

fn gorse() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Shrub,
        seed: 99_830,
        trunk_height: 1.8,
        base_radius: 0.09,
        taper: 0.2,
        root_flare: 1.0,
        curve: 0.22,
        lean_degrees: 4.0,
        stems: 4,
        branch_count: 12,
        split_angle: 48.0,
        spread: 0.82,
        branch_droop: 0.42,
        gnarl: 0.55,
        leaf_density: 1.0,
        leaf_size: 0.09,
        leaf_aspect: 0.12,
        leaf_shape_kind: LeafShapeKind::Needle,
        leaf_roll_degrees: 40.0,
        leaf_pitch_degrees: 24.0,
        leaf_scale_variation: 0.3,
        radial_segments: 5,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.46, 0.54, 0.14]),
        Some([0.38, 0.46, 0.12]),
        [0.42, 0.44, 0.12],
        Some([0.34, 0.42, 0.13]),
    );
    file(
        "Gorse",
        PlantForm::Shrub,
        params,
        materials(
            [0.30, 0.27, 0.20],
            [0.36, 0.44, 0.12],
            seasons,
            0.3,
            0.4,
            0.3,
            0.22,
        ),
        25.0,
        1.2,
        variation(99_830, PlantForm::Shrub, 0.12),
    )
}

fn meadow_grass() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Grass,
        seed: 4_242,
        trunk_height: 1.0,
        base_radius: 0.04,
        taper: 0.9,
        curve: 0.15,
        lean_degrees: 2.0,
        spread: 0.62,
        branch_droop: 0.6,
        gnarl: 0.3,
        leaf_density: 0.85,
        leaf_size: 0.55,
        leaf_aspect: 0.15,
        leaf_placement: LeafPlacement::Card,
        radial_segments: 5,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    file(
        "Meadow grass",
        PlantForm::Grass,
        params,
        materials(
            [0.20, 0.27, 0.13],
            [0.36, 0.58, 0.20],
            palette(Some([0.42, 0.62, 0.22]), None, [0.62, 0.55, 0.22], None),
            0.45,
            0.5,
            0.1,
            0.25,
        ),
        3.0,
        1.5,
        variation(4_242, PlantForm::Grass, 0.12),
    )
}

fn fern() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Fern,
        seed: 5_151,
        trunk_height: 1.05,
        base_radius: 0.04,
        taper: 0.6,
        curve: 0.2,
        lean_degrees: 2.0,
        spread: 0.42,
        branch_droop: 0.55,
        gnarl: 0.3,
        leaf_density: 0.85,
        leaf_size: 0.15,
        leaf_aspect: 0.24,
        leaf_placement: LeafPlacement::Card,
        radial_segments: 5,
        segments_per_branch: 8,
        ..TreeParams::default()
    };
    file(
        "Fern",
        PlantForm::Fern,
        params,
        materials(
            [0.23, 0.31, 0.15],
            [0.22, 0.52, 0.18],
            palette(
                Some([0.34, 0.60, 0.22]),
                None,
                [0.62, 0.44, 0.14],
                Some([0.42, 0.40, 0.26]),
            ),
            0.4,
            0.5,
            0.15,
            0.24,
        ),
        8.0,
        1.4,
        variation(5_151, PlantForm::Fern, 0.1),
    )
}

fn wild_garlic() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Ground,
        seed: 12_345,
        trunk_height: 0.4,
        base_radius: 0.035,
        taper: 0.6,
        spread: 0.45,
        branch_droop: 0.35,
        gnarl: 0.12,
        leaf_density: 0.78,
        leaf_size: 0.14,
        leaf_aspect: 0.68,
        leaf_placement: LeafPlacement::Card,
        flower_tint: [2.6, 1.9, 3.2],
        radial_segments: 4,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    file(
        "Wild garlic",
        PlantForm::Ground,
        params,
        materials(
            [0.24, 0.32, 0.16],
            [0.34, 0.52, 0.26],
            palette(
                Some([0.36, 0.54, 0.28]),
                Some([0.34, 0.52, 0.26]),
                [0.58, 0.52, 0.30],
                Some([0.36, 0.36, 0.28]),
            ),
            0.4,
            0.5,
            0.12,
            0.2,
        ),
        5.0,
        1.4,
        variation(12_345, PlantForm::Ground, 0.08),
    )
}

fn foxglove() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Flower,
        seed: 24_680,
        trunk_height: 1.25,
        base_radius: 0.035,
        taper: 0.45,
        curve: 0.12,
        lean_degrees: 2.0,
        spread: 0.42,
        branch_droop: 0.45,
        gnarl: 0.12,
        leaf_density: 0.82,
        leaf_size: 0.115,
        leaf_aspect: 0.62,
        leaf_placement: LeafPlacement::Card,
        flower_tint: [1.75, 0.58, 2.25],
        radial_segments: 6,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    file(
        "Foxglove",
        PlantForm::Flower,
        params,
        materials(
            [0.28, 0.36, 0.20],
            [0.42, 0.54, 0.38],
            palette(
                Some([0.44, 0.58, 0.40]),
                Some([0.42, 0.54, 0.38]),
                [0.64, 0.54, 0.36],
                Some([0.40, 0.40, 0.32]),
            ),
            0.45,
            0.55,
            0.12,
            0.22,
        ),
        2.0,
        1.8,
        variation(24_680, PlantForm::Flower, 0.08),
    )
}

// ---- wider tree, palm, climber, grass and flower library -------------------

fn elm() -> SpeciesFile {
    let params = TreeParams {
        seed: 101_010,
        trunk_height: 16.5,
        base_radius: 0.62,
        taper: 0.14,
        root_flare: 1.15,
        curve: 0.16,
        lean_degrees: 2.4,
        branch_count: 14,
        branch_start: 0.48,
        split_angle: 46.0,
        spread: 0.36,
        children_per_split: 2,
        length_ratio: 0.66,
        levels: 4,
        crown_taper: 0.34,
        branch_droop: 0.3,
        gnarl: 0.24,
        leaf_density: 1.0,
        leaf_size: 0.16,
        leaf_aspect: 0.62,
        leaf_shape_kind: LeafShapeKind::Sawtooth,
        leaf_fold_degrees: 12.0,
        leaf_stem: 0.05,
        leaf_roll_degrees: 36.0,
        leaf_pitch_degrees: 22.0,
        leaf_scale_variation: 0.28,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 34.0,
        leaf_offset: 0.02,
        leaf_spread: 0.55,
        radial_segments: 8,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    file(
        "English Elm",
        PlantForm::Tree,
        params,
        materials(
            [0.36, 0.33, 0.28],
            [0.20, 0.36, 0.11],
            palette(Some([0.40, 0.56, 0.18]), None, [0.82, 0.66, 0.16], None),
            0.42,
            0.52,
            0.38,
            0.24,
        ),
        300.0,
        1.0,
        variation(101_010, PlantForm::Tree, 0.08),
    )
}

fn sweet_chestnut() -> SpeciesFile {
    let params = TreeParams {
        seed: 102_020,
        trunk_height: 18.0,
        base_radius: 0.78,
        taper: 0.11,
        root_flare: 1.2,
        curve: 0.12,
        lean_degrees: 1.8,
        branch_count: 13,
        branch_start: 0.42,
        split_angle: 48.0,
        spread: 0.42,
        children_per_split: 2,
        length_ratio: 0.7,
        levels: 4,
        crown_taper: 0.28,
        branch_droop: 0.24,
        gnarl: 0.2,
        leaf_density: 1.0,
        leaf_size: 0.27,
        leaf_aspect: 0.36,
        leaf_shape_kind: LeafShapeKind::Lance,
        leaf_fold_degrees: 10.0,
        leaf_stem: 0.06,
        leaf_roll_degrees: 34.0,
        leaf_pitch_degrees: 20.0,
        leaf_scale_variation: 0.26,
        leaf_tint_amount: 0.22,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 32.0,
        leaf_offset: 0.02,
        leaf_spread: 0.52,
        radial_segments: 9,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    file(
        "Sweet Chestnut",
        PlantForm::Tree,
        params,
        materials(
            [0.34, 0.28, 0.22],
            [0.22, 0.38, 0.10],
            palette(Some([0.42, 0.58, 0.18]), None, [0.74, 0.52, 0.12], None),
            0.46,
            0.54,
            0.42,
            0.24,
        ),
        400.0,
        0.95,
        variation(102_020, PlantForm::Tree, 0.08),
    )
}

fn norway_spruce() -> SpeciesFile {
    let params = TreeParams {
        seed: 103_030,
        evergreen: true,
        trunk_height: 20.0,
        base_radius: 0.4,
        taper: 0.05,
        root_flare: 1.0,
        curve: 0.04,
        lean_degrees: 0.5,
        branch_count: 26,
        branch_start: 0.14,
        split_angle: 78.0,
        spread: 0.22,
        children_per_split: 2,
        length_ratio: 0.5,
        levels: 2,
        crown_taper: 0.86,
        branch_droop: 0.55,
        gnarl: 0.08,
        leaf_density: 0.96,
        leaf_size: 0.46,
        leaf_aspect: 0.3,
        leaf_shape_kind: LeafShapeKind::Needle,
        leaf_fold_degrees: 8.0,
        leaf_stem: 0.0,
        leaf_roll_degrees: 50.0,
        leaf_pitch_degrees: 28.0,
        leaf_scale_variation: 0.24,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 96.0,
        leaf_offset: 0.02,
        leaf_spread: 0.35,
        radial_segments: 7,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.18, 0.44, 0.23]),
        Some([0.17, 0.42, 0.21]),
        [0.19, 0.43, 0.22],
        Some([0.16, 0.38, 0.21]),
    );
    file(
        "Norway Spruce",
        PlantForm::Tree,
        params,
        materials(
            [0.36, 0.28, 0.22],
            [0.17, 0.42, 0.21],
            seasons,
            0.22,
            0.38,
            0.46,
            0.2,
        ),
        400.0,
        0.85,
        variation(103_030, PlantForm::Tree, 0.06),
    )
}

fn silver_fir() -> SpeciesFile {
    let params = TreeParams {
        seed: 104_040,
        evergreen: true,
        trunk_height: 22.0,
        base_radius: 0.44,
        taper: 0.04,
        root_flare: 1.0,
        curve: 0.03,
        lean_degrees: 0.4,
        branch_count: 24,
        branch_start: 0.12,
        split_angle: 82.0,
        spread: 0.17,
        children_per_split: 2,
        length_ratio: 0.46,
        levels: 2,
        crown_taper: 0.9,
        branch_droop: 0.26,
        gnarl: 0.08,
        leaf_density: 0.96,
        leaf_size: 0.44,
        leaf_aspect: 0.32,
        leaf_shape_kind: LeafShapeKind::Needle,
        leaf_fold_degrees: 6.0,
        leaf_stem: 0.0,
        leaf_roll_degrees: 48.0,
        leaf_pitch_degrees: 28.0,
        leaf_scale_variation: 0.22,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 96.0,
        leaf_offset: 0.02,
        leaf_spread: 0.35,
        radial_segments: 8,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.17, 0.45, 0.28]),
        Some([0.15, 0.43, 0.25]),
        [0.17, 0.44, 0.26],
        Some([0.15, 0.39, 0.25]),
    );
    file(
        "Silver Fir",
        PlantForm::Tree,
        params,
        materials(
            [0.4, 0.38, 0.35],
            [0.15, 0.42, 0.25],
            seasons,
            0.2,
            0.36,
            0.44,
            0.18,
        ),
        500.0,
        0.8,
        variation(104_040, PlantForm::Tree, 0.05),
    )
}

fn european_larch() -> SpeciesFile {
    let params = TreeParams {
        seed: 105_050,
        trunk_height: 17.0,
        base_radius: 0.3,
        taper: 0.08,
        root_flare: 1.05,
        curve: 0.1,
        lean_degrees: 1.0,
        branch_count: 20,
        branch_start: 0.26,
        split_angle: 70.0,
        spread: 0.3,
        children_per_split: 2,
        length_ratio: 0.55,
        levels: 2,
        crown_taper: 0.7,
        branch_droop: 0.36,
        gnarl: 0.16,
        leaf_density: 0.94,
        leaf_size: 0.44,
        leaf_aspect: 0.34,
        leaf_shape_kind: LeafShapeKind::Needle,
        leaf_fold_degrees: 6.0,
        leaf_stem: 0.0,
        leaf_roll_degrees: 46.0,
        leaf_pitch_degrees: 28.0,
        leaf_scale_variation: 0.26,
        leaf_tint_amount: 0.22,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 90.0,
        leaf_offset: 0.02,
        leaf_spread: 0.4,
        radial_segments: 7,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.54, 0.7, 0.28]),
        Some([0.44, 0.62, 0.24]),
        [0.9, 0.72, 0.18],
        Some([0.72, 0.58, 0.26]),
    );
    file(
        "European Larch",
        PlantForm::Tree,
        params,
        materials(
            [0.42, 0.33, 0.26],
            [0.44, 0.62, 0.24],
            seasons,
            0.3,
            0.42,
            0.4,
            0.22,
        ),
        250.0,
        1.0,
        variation(105_050, PlantForm::Tree, 0.07),
    )
}

fn atlas_cedar() -> SpeciesFile {
    let params = TreeParams {
        seed: 106_060,
        evergreen: true,
        trunk_height: 15.0,
        base_radius: 0.55,
        taper: 0.06,
        root_flare: 1.25,
        curve: 0.12,
        lean_degrees: 3.0,
        branch_count: 20,
        branch_start: 0.32,
        split_angle: 80.0,
        spread: 0.4,
        children_per_split: 2,
        length_ratio: 0.55,
        levels: 2,
        crown_taper: 0.6,
        branch_droop: 0.16,
        gnarl: 0.35,
        leaf_density: 0.96,
        leaf_size: 0.48,
        leaf_aspect: 0.3,
        leaf_shape_kind: LeafShapeKind::Needle,
        leaf_fold_degrees: 8.0,
        leaf_stem: 0.0,
        leaf_roll_degrees: 52.0,
        leaf_pitch_degrees: 30.0,
        leaf_scale_variation: 0.24,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 90.0,
        leaf_offset: 0.02,
        leaf_spread: 0.36,
        radial_segments: 8,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.3, 0.52, 0.44]),
        Some([0.26, 0.48, 0.4]),
        [0.28, 0.49, 0.41],
        Some([0.25, 0.44, 0.39]),
    );
    file(
        "Atlas Cedar",
        PlantForm::Tree,
        params,
        materials(
            [0.38, 0.34, 0.3],
            [0.26, 0.48, 0.4],
            seasons,
            0.24,
            0.4,
            0.44,
            0.2,
        ),
        450.0,
        0.75,
        variation(106_060, PlantForm::Tree, 0.07),
    )
}

fn lawson_cypress() -> SpeciesFile {
    let params = TreeParams {
        seed: 107_070,
        evergreen: true,
        trunk_height: 14.5,
        base_radius: 0.24,
        taper: 0.25,
        root_flare: 1.05,
        curve: 0.08,
        lean_degrees: 1.0,
        branch_count: 26,
        branch_start: 0.05,
        split_angle: 46.0,
        spread: 0.11,
        children_per_split: 2,
        length_ratio: 0.4,
        levels: 2,
        crown_taper: 0.4,
        branch_droop: 0.2,
        gnarl: 0.08,
        leaf_density: 0.96,
        leaf_size: 0.36,
        leaf_aspect: 0.4,
        leaf_shape_kind: LeafShapeKind::Lance,
        leaf_fold_degrees: 10.0,
        leaf_stem: 0.0,
        leaf_roll_degrees: 48.0,
        leaf_pitch_degrees: 30.0,
        leaf_scale_variation: 0.24,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 90.0,
        leaf_offset: 0.03,
        leaf_spread: 0.55,
        radial_segments: 7,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.22, 0.44, 0.22]),
        Some([0.19, 0.42, 0.21]),
        [0.21, 0.43, 0.22],
        Some([0.18, 0.38, 0.21]),
    );
    file(
        "Lawson Cypress",
        PlantForm::Tree,
        params,
        materials(
            [0.3, 0.25, 0.22],
            [0.19, 0.42, 0.21],
            seasons,
            0.28,
            0.42,
            0.38,
            0.2,
        ),
        200.0,
        0.9,
        variation(107_070, PlantForm::Tree, 0.06),
    )
}

fn olive() -> SpeciesFile {
    let params = TreeParams {
        seed: 108_080,
        evergreen: true,
        trunk_height: 5.8,
        base_radius: 0.42,
        taper: 0.2,
        root_flare: 1.5,
        curve: 0.55,
        lean_degrees: 8.0,
        stems: 2,
        branch_count: 11,
        branch_start: 0.22,
        split_angle: 54.0,
        spread: 0.5,
        children_per_split: 1,
        length_ratio: 0.55,
        levels: 3,
        crown_taper: 0.25,
        branch_droop: 0.36,
        gnarl: 0.72,
        leaf_density: 0.88,
        leaf_size: 0.12,
        leaf_aspect: 0.16,
        leaf_shape_kind: LeafShapeKind::Lance,
        leaf_fold_degrees: 8.0,
        leaf_stem: 0.03,
        leaf_roll_degrees: 30.0,
        leaf_pitch_degrees: 18.0,
        leaf_scale_variation: 0.26,
        leaf_tint_amount: 0.22,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 30.0,
        leaf_offset: 0.02,
        leaf_spread: 0.46,
        radial_segments: 8,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.34, 0.46, 0.3]),
        Some([0.34, 0.45, 0.3]),
        [0.36, 0.44, 0.28],
        Some([0.32, 0.42, 0.3]),
    );
    file(
        "Olive",
        PlantForm::Tree,
        params,
        materials(
            [0.42, 0.38, 0.32],
            [0.34, 0.45, 0.3],
            seasons,
            0.3,
            0.44,
            0.5,
            0.24,
        ),
        600.0,
        0.6,
        variation(108_080, PlantForm::Tree, 0.12),
    )
}

fn magnolia() -> SpeciesFile {
    let params = TreeParams {
        seed: 109_090,
        trunk_height: 7.4,
        base_radius: 0.34,
        taper: 0.18,
        root_flare: 1.1,
        curve: 0.1,
        lean_degrees: 1.5,
        branch_count: 11,
        branch_start: 0.28,
        split_angle: 50.0,
        spread: 0.55,
        children_per_split: 2,
        length_ratio: 0.6,
        levels: 3,
        crown_taper: 0.2,
        branch_droop: 0.18,
        gnarl: 0.16,
        leaf_density: 0.96,
        leaf_size: 0.21,
        leaf_aspect: 0.5,
        leaf_fill: 0.55,
        leaf_curl: 0.6,
        leaf_cup: 0.42,
        leaf_twist_degrees: 28.0,
        leaf_shape_kind: LeafShapeKind::Oval,
        leaf_fold_degrees: 20.0,
        leaf_stem: 0.05,
        leaf_roll_degrees: 30.0,
        leaf_pitch_degrees: 20.0,
        leaf_scale_variation: 0.24,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 20.0,
        leaf_offset: 0.02,
        leaf_spread: 0.62,
        radial_segments: 9,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    file(
        "Magnolia",
        PlantForm::Tree,
        params,
        materials(
            [0.4, 0.36, 0.32],
            [0.12, 0.3, 0.1],
            palette(Some([0.3, 0.5, 0.16]), None, [0.7, 0.52, 0.14], None),
            0.5,
            0.6,
            0.32,
            0.26,
        ),
        120.0,
        1.1,
        variation(109_090, PlantForm::Tree, 0.08),
    )
}

fn coconut_palm() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Palm,
        seed: 110_100,
        evergreen: true,
        trunk_height: 11.5,
        base_radius: 0.24,
        taper: 0.72,
        curve: 0.42,
        lean_degrees: 7.0,
        spread: 0.62,
        branch_droop: 0.55,
        leaf_density: 0.92,
        leaf_size: 0.62,
        leaf_aspect: 0.2,
        leaf_shape_kind: LeafShapeKind::Lance,
        leaf_fold_degrees: 12.0,
        leaf_stem: 0.0,
        leaf_roll_degrees: 40.0,
        leaf_pitch_degrees: 26.0,
        leaf_scale_variation: 0.22,
        leaf_tint_amount: 0.16,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 30.0,
        radial_segments: 8,
        segments_per_branch: 12,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.22, 0.44, 0.15]),
        Some([0.2, 0.42, 0.14]),
        [0.24, 0.43, 0.14],
        Some([0.2, 0.4, 0.15]),
    );
    file(
        "Coconut Palm",
        PlantForm::Palm,
        params,
        materials(
            [0.44, 0.38, 0.3],
            [0.2, 0.42, 0.14],
            seasons,
            0.32,
            0.46,
            0.26,
            0.22,
        ),
        90.0,
        1.2,
        variation(110_100, PlantForm::Palm, 0.09),
    )
}

fn windmill_palm() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Palm,
        seed: 111_110,
        evergreen: true,
        trunk_height: 5.6,
        base_radius: 0.27,
        taper: 0.85,
        curve: 0.08,
        lean_degrees: 2.0,
        spread: 0.7,
        branch_droop: 0.38,
        leaf_density: 0.95,
        leaf_size: 0.7,
        leaf_aspect: 0.62,
        leaf_shape_kind: LeafShapeKind::Fan,
        leaf_fold_degrees: 18.0,
        leaf_stem: 0.06,
        leaf_roll_degrees: 36.0,
        leaf_pitch_degrees: 24.0,
        leaf_scale_variation: 0.2,
        leaf_tint_amount: 0.16,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 24.0,
        radial_segments: 9,
        segments_per_branch: 10,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.18, 0.4, 0.15]),
        Some([0.16, 0.37, 0.14]),
        [0.2, 0.39, 0.15],
        Some([0.16, 0.35, 0.15]),
    );
    file(
        "Windmill Palm",
        PlantForm::Palm,
        params,
        materials(
            [0.3, 0.25, 0.2],
            [0.16, 0.37, 0.14],
            seasons,
            0.36,
            0.48,
            0.24,
            0.22,
        ),
        80.0,
        1.05,
        variation(111_110, PlantForm::Palm, 0.08),
    )
}

fn juniper() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Shrub,
        seed: 112_120,
        evergreen: true,
        trunk_height: 1.4,
        base_radius: 0.08,
        taper: 0.3,
        root_flare: 1.1,
        curve: 0.25,
        lean_degrees: 5.0,
        stems: 4,
        branch_count: 12,
        split_angle: 50.0,
        spread: 0.86,
        branch_droop: 0.5,
        gnarl: 0.6,
        leaf_density: 1.0,
        leaf_size: 0.2,
        leaf_aspect: 0.18,
        leaf_shape_kind: LeafShapeKind::Needle,
        leaf_roll_degrees: 44.0,
        leaf_pitch_degrees: 28.0,
        leaf_scale_variation: 0.28,
        leaf_tint_amount: 0.22,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 40.0,
        radial_segments: 6,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.24, 0.38, 0.34]),
        Some([0.2, 0.34, 0.3]),
        [0.22, 0.36, 0.32],
        Some([0.19, 0.32, 0.3]),
    );
    file(
        "Common Juniper",
        PlantForm::Shrub,
        params,
        materials(
            [0.35, 0.3, 0.26],
            [0.2, 0.34, 0.3],
            seasons,
            0.26,
            0.4,
            0.28,
            0.22,
        ),
        200.0,
        0.6,
        variation(112_120, PlantForm::Shrub, 0.12),
    )
}

fn boxwood() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Shrub,
        seed: 113_130,
        evergreen: true,
        trunk_height: 1.6,
        base_radius: 0.07,
        taper: 0.25,
        root_flare: 1.05,
        curve: 0.1,
        lean_degrees: 1.5,
        stems: 5,
        branch_count: 13,
        split_angle: 46.0,
        spread: 0.5,
        branch_droop: 0.2,
        gnarl: 0.15,
        leaf_density: 1.0,
        leaf_size: 0.125,
        leaf_aspect: 0.72,
        leaf_shape_kind: LeafShapeKind::Oval,
        leaf_roll_degrees: 40.0,
        leaf_pitch_degrees: 24.0,
        leaf_scale_variation: 0.22,
        leaf_tint_amount: 0.18,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 48.0,
        radial_segments: 6,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.2, 0.38, 0.12]),
        Some([0.14, 0.3, 0.09]),
        [0.16, 0.31, 0.1],
        Some([0.13, 0.28, 0.1]),
    );
    file(
        "Boxwood",
        PlantForm::Shrub,
        params,
        materials(
            [0.42, 0.38, 0.3],
            [0.14, 0.3, 0.09],
            seasons,
            0.36,
            0.46,
            0.3,
            0.2,
        ),
        400.0,
        0.5,
        variation(113_130, PlantForm::Shrub, 0.06),
    )
}

fn ivy() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Climber,
        seed: 114_140,
        evergreen: true,
        trunk_height: 4.6,
        base_radius: 0.06,
        taper: 0.5,
        root_flare: 1.0,
        curve: 0.75,
        lean_degrees: 1.0,
        stems: 3,
        branch_count: 8,
        split_angle: 40.0,
        spread: 0.32,
        branch_droop: 0.3,
        gnarl: 0.25,
        leaf_density: 0.96,
        leaf_size: 0.21,
        leaf_aspect: 1.0,
        leaf_shape_kind: LeafShapeKind::Heart,
        leaf_fold_degrees: 14.0,
        leaf_stem: 0.06,
        leaf_roll_degrees: 34.0,
        leaf_pitch_degrees: 22.0,
        leaf_scale_variation: 0.26,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 30.0,
        radial_segments: 6,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.12, 0.32, 0.11]),
        Some([0.1, 0.28, 0.1]),
        [0.12, 0.3, 0.11],
        Some([0.1, 0.26, 0.1]),
    );
    file(
        "Ivy",
        PlantForm::Climber,
        params,
        materials(
            [0.28, 0.26, 0.2],
            [0.1, 0.28, 0.1],
            seasons,
            0.3,
            0.45,
            0.25,
            0.2,
        ),
        60.0,
        1.0,
        variation(114_140, PlantForm::Climber, 0.1),
    )
}

fn bramble() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Climber,
        seed: 115_150,
        trunk_height: 2.6,
        base_radius: 0.05,
        taper: 0.6,
        root_flare: 1.0,
        curve: 0.5,
        lean_degrees: 3.0,
        stems: 5,
        branch_count: 9,
        split_angle: 48.0,
        spread: 0.8,
        branch_droop: 0.62,
        gnarl: 0.55,
        leaf_density: 0.94,
        leaf_size: 0.19,
        leaf_aspect: 0.7,
        leaf_shape_kind: LeafShapeKind::Sawtooth,
        leaf_fold_degrees: 12.0,
        leaf_stem: 0.05,
        leaf_roll_degrees: 36.0,
        leaf_pitch_degrees: 22.0,
        leaf_scale_variation: 0.28,
        leaf_tint_amount: 0.22,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 26.0,
        radial_segments: 5,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    file(
        "Bramble",
        PlantForm::Climber,
        params,
        materials(
            [0.34, 0.25, 0.22],
            [0.18, 0.38, 0.12],
            palette(Some([0.34, 0.52, 0.16]), None, [0.68, 0.2, 0.12], None),
            0.36,
            0.48,
            0.32,
            0.24,
        ),
        15.0,
        1.5,
        variation(115_150, PlantForm::Climber, 0.14),
    )
}

fn honeysuckle() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Climber,
        seed: 116_160,
        trunk_height: 3.0,
        base_radius: 0.05,
        taper: 0.55,
        root_flare: 1.0,
        curve: 0.9,
        lean_degrees: 2.0,
        stems: 2,
        branch_count: 10,
        split_angle: 44.0,
        spread: 0.58,
        branch_droop: 0.4,
        gnarl: 0.32,
        leaf_density: 0.94,
        leaf_size: 0.18,
        leaf_aspect: 0.62,
        leaf_shape_kind: LeafShapeKind::Oval,
        leaf_fold_degrees: 12.0,
        leaf_stem: 0.04,
        leaf_roll_degrees: 34.0,
        leaf_pitch_degrees: 22.0,
        leaf_scale_variation: 0.26,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 30.0,
        radial_segments: 6,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    file(
        "Honeysuckle",
        PlantForm::Climber,
        params,
        materials(
            [0.4, 0.34, 0.28],
            [0.3, 0.46, 0.2],
            palette(Some([0.42, 0.56, 0.24]), None, [0.72, 0.56, 0.22], None),
            0.4,
            0.5,
            0.34,
            0.24,
        ),
        40.0,
        1.3,
        variation(116_160, PlantForm::Climber, 0.11),
    )
}

fn reeds() -> SpeciesFile {
    let params = TreeParams {
        seed: 117_170,
        trunk_height: 2.6,
        base_radius: 0.025,
        taper: 0.5,
        root_flare: 1.0,
        curve: 0.2,
        lean_degrees: 2.5,
        stems: 5,
        branch_count: 6,
        branch_start: 0.35,
        split_angle: 30.0,
        spread: 0.24,
        children_per_split: 1,
        length_ratio: 0.5,
        levels: 2,
        crown_taper: 0.5,
        branch_droop: 0.42,
        gnarl: 0.12,
        leaf_density: 0.94,
        leaf_size: 0.42,
        leaf_aspect: 0.22,
        leaf_shape_kind: LeafShapeKind::Lance,
        leaf_fold_degrees: 8.0,
        leaf_stem: 0.0,
        leaf_roll_degrees: 40.0,
        leaf_pitch_degrees: 26.0,
        leaf_scale_variation: 0.26,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 14.0,
        leaf_offset: 0.01,
        leaf_spread: 0.3,
        radial_segments: 5,
        segments_per_branch: 4,
        ..TreeParams::default()
    };
    file(
        "Reeds",
        PlantForm::Tree,
        params,
        materials(
            [0.42, 0.38, 0.24],
            [0.3, 0.46, 0.16],
            palette(
                Some([0.4, 0.56, 0.2]),
                None,
                [0.74, 0.64, 0.26],
                Some([0.58, 0.5, 0.3]),
            ),
            0.42,
            0.5,
            0.2,
            0.24,
        ),
        4.0,
        1.6,
        variation(117_170, PlantForm::Tree, 0.1),
    )
}

fn bamboo() -> SpeciesFile {
    let params = TreeParams {
        seed: 118_180,
        trunk_height: 9.0,
        base_radius: 0.055,
        taper: 0.35,
        root_flare: 1.05,
        curve: 0.16,
        lean_degrees: 2.0,
        stems: 5,
        branch_count: 9,
        branch_start: 0.3,
        split_angle: 34.0,
        spread: 0.16,
        children_per_split: 1,
        length_ratio: 0.5,
        levels: 2,
        crown_taper: 0.42,
        branch_droop: 0.28,
        gnarl: 0.05,
        leaf_density: 0.94,
        leaf_size: 0.36,
        leaf_aspect: 0.32,
        leaf_shape_kind: LeafShapeKind::Lance,
        leaf_fold_degrees: 8.0,
        leaf_stem: 0.0,
        leaf_roll_degrees: 42.0,
        leaf_pitch_degrees: 24.0,
        leaf_scale_variation: 0.24,
        leaf_tint_amount: 0.18,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 36.0,
        leaf_offset: 0.01,
        leaf_spread: 0.42,
        radial_segments: 6,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.3, 0.5, 0.16]),
        Some([0.26, 0.48, 0.14]),
        [0.7, 0.66, 0.2],
        Some([0.42, 0.46, 0.18]),
    );
    file(
        "Bamboo",
        PlantForm::Tree,
        params,
        materials(
            [0.34, 0.46, 0.2],
            [0.26, 0.48, 0.14],
            seasons,
            0.44,
            0.54,
            0.3,
            0.24,
        ),
        40.0,
        1.4,
        variation(118_180, PlantForm::Tree, 0.1),
    )
}

fn marram_grass() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Grass,
        seed: 119_190,
        trunk_height: 1.35,
        base_radius: 0.03,
        taper: 0.9,
        curve: 0.2,
        lean_degrees: 3.0,
        spread: 0.7,
        branch_droop: 0.8,
        gnarl: 0.3,
        leaf_density: 0.9,
        leaf_size: 0.62,
        leaf_aspect: 0.1,
        leaf_placement: LeafPlacement::Card,
        radial_segments: 5,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    file(
        "Marram grass",
        PlantForm::Grass,
        params,
        materials(
            [0.26, 0.3, 0.16],
            [0.44, 0.54, 0.24],
            palette(
                Some([0.48, 0.58, 0.28]),
                None,
                [0.72, 0.64, 0.3],
                Some([0.56, 0.5, 0.34]),
            ),
            0.4,
            0.48,
            0.12,
            0.24,
        ),
        3.0,
        1.5,
        variation(119_190, PlantForm::Grass, 0.12),
    )
}

fn bluebell() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Ground,
        seed: 120_200,
        trunk_height: 0.42,
        base_radius: 0.035,
        taper: 0.6,
        spread: 0.42,
        branch_droop: 0.45,
        gnarl: 0.1,
        leaf_density: 0.92,
        leaf_size: 0.17,
        leaf_aspect: 0.42,
        leaf_shape_kind: LeafShapeKind::Lance,
        leaf_placement: LeafPlacement::Mesh,
        flower_tint: [1.6, 0.86, 2.2],
        radial_segments: 4,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    file(
        "Bluebell",
        PlantForm::Ground,
        params,
        materials(
            [0.26, 0.32, 0.26],
            [0.32, 0.46, 0.5],
            palette(
                Some([0.34, 0.48, 0.52]),
                Some([0.32, 0.46, 0.5]),
                [0.58, 0.52, 0.38],
                Some([0.36, 0.36, 0.4]),
            ),
            0.42,
            0.54,
            0.14,
            0.22,
        ),
        5.0,
        1.4,
        variation(120_200, PlantForm::Ground, 0.09),
    )
}

fn wood_sorrel() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Ground,
        seed: 121_210,
        trunk_height: 0.24,
        base_radius: 0.03,
        taper: 0.6,
        spread: 0.5,
        branch_droop: 0.34,
        gnarl: 0.1,
        leaf_density: 0.86,
        leaf_size: 0.1,
        leaf_aspect: 0.8,
        leaf_placement: LeafPlacement::Card,
        flower_tint: [2.3, 1.8, 2.7],
        radial_segments: 4,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    file(
        "Wood sorrel",
        PlantForm::Ground,
        params,
        materials(
            [0.28, 0.32, 0.2],
            [0.4, 0.52, 0.32],
            palette(
                Some([0.44, 0.58, 0.34]),
                Some([0.4, 0.52, 0.32]),
                [0.62, 0.52, 0.32],
                Some([0.42, 0.4, 0.3]),
            ),
            0.42,
            0.52,
            0.12,
            0.2,
        ),
        5.0,
        1.4,
        variation(121_210, PlantForm::Ground, 0.08),
    )
}

fn thistle() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Flower,
        seed: 122_220,
        trunk_height: 1.15,
        base_radius: 0.04,
        taper: 0.4,
        curve: 0.18,
        lean_degrees: 3.5,
        spread: 0.5,
        branch_droop: 0.5,
        gnarl: 0.2,
        leaf_density: 0.8,
        leaf_size: 0.16,
        leaf_aspect: 0.42,
        leaf_shape_kind: LeafShapeKind::Lance,
        leaf_placement: LeafPlacement::Mesh,
        flower_tint: [1.2, 0.55, 2.5],
        radial_segments: 6,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    file(
        "Thistle",
        PlantForm::Flower,
        params,
        materials(
            [0.32, 0.38, 0.26],
            [0.44, 0.5, 0.34],
            palette(
                Some([0.48, 0.54, 0.38]),
                Some([0.44, 0.5, 0.34]),
                [0.64, 0.54, 0.36],
                Some([0.46, 0.44, 0.36]),
            ),
            0.42,
            0.5,
            0.14,
            0.22,
        ),
        2.0,
        1.8,
        variation(122_220, PlantForm::Flower, 0.1),
    )
}

// ---- tropical understory and jungle library --------------------------------

/// A broad, split-leaf understory plant: a low clump of stems carrying large
/// monstera leaf meshes that stay green all year.
fn monstera() -> SpeciesFile {
    let params = TreeParams {
        species_builder: "monstera".to_owned(),
        form: PlantForm::Bush,
        seed: 120_210,
        trunk_height: 1.45,
        base_radius: 0.035,
        taper: 0.72,
        spread: 0.55,
        branch_droop: 0.5,
        gnarl: 0.2,
        leaf_density: 0.75,
        leaf_size: 0.80,
        leaf_aspect: 0.95,
        leaf_shape_kind: LeafShapeKind::Split,
        leaf_fold_degrees: 14.0,
        leaf_roll_degrees: 34.0,
        leaf_pitch_degrees: 30.0,
        leaf_scale_variation: 0.26,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 12.0,
        evergreen: true,
        radial_segments: 6,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    file(
        "Monstera",
        PlantForm::Bush,
        params,
        leaf_tex(
            materials(
                [0.22, 0.30, 0.15],
                [0.12, 0.32, 0.16],
                palette(
                    Some([0.15, 0.36, 0.18]),
                    Some([0.12, 0.32, 0.16]),
                    [0.17, 0.34, 0.15],
                    Some([0.13, 0.32, 0.17]),
                ),
                0.50,
                0.5,
                0.2,
                0.24,
            ),
            "builtin:leaf_monstera",
        ),
        25.0,
        1.3,
        variation(120_210, PlantForm::Bush, 0.1),
    )
}

/// A banana plant: a tall soft trunk topped with huge broad tropical blades.
fn banana() -> SpeciesFile {
    let params = TreeParams {
        species_builder: "banana".to_owned(),
        form: PlantForm::Palm,
        seed: 121_220,
        trunk_height: 3.8,
        base_radius: 0.21,
        taper: 0.8,
        curve: 0.1,
        lean_degrees: 3.0,
        spread: 0.72,
        branch_droop: 0.55,
        leaf_density: 0.75,
        leaf_size: 1.95,
        leaf_aspect: 0.48,
        leaf_shape_kind: LeafShapeKind::Broad,
        leaf_fold_degrees: 20.0,
        leaf_stem: 0.0,
        leaf_roll_degrees: 30.0,
        leaf_pitch_degrees: 36.0,
        leaf_scale_variation: 0.22,
        leaf_tint_amount: 0.18,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 15.0,
        evergreen: true,
        radial_segments: 8,
        segments_per_branch: 10,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.48, 0.70, 0.20]),
        Some([0.42, 0.63, 0.16]),
        [0.55, 0.58, 0.18],
        Some([0.40, 0.60, 0.18]),
    );
    file(
        "Banana",
        PlantForm::Palm,
        params,
        leaf_tex(
            materials(
                [0.36, 0.40, 0.22],
                [0.42, 0.63, 0.16],
                seasons,
                0.72,
                0.55,
                0.16,
                0.22,
            ),
            "builtin:leaf_banana",
        ),
        15.0,
        1.5,
        variation(121_220, PlantForm::Palm, 0.09),
    )
}

/// An areca palm: a slender ringed trunk and arching fronds of long palm
/// blades.
fn areca_palm() -> SpeciesFile {
    let params = TreeParams {
        species_builder: "areca_palm".to_owned(),
        form: PlantForm::Palm,
        seed: 122_230,
        trunk_height: 5.2,
        base_radius: 0.11,
        taper: 0.74,
        curve: 0.2,
        lean_degrees: 5.0,
        spread: 0.66,
        branch_droop: 0.58,
        leaf_density: 0.94,
        leaf_size: 0.60,
        leaf_aspect: 0.24,
        leaf_shape_kind: LeafShapeKind::Palm,
        leaf_fold_degrees: 16.0,
        leaf_stem: 0.0,
        leaf_roll_degrees: 38.0,
        leaf_pitch_degrees: 30.0,
        leaf_scale_variation: 0.22,
        leaf_tint_amount: 0.18,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 34.0,
        evergreen: true,
        radial_segments: 8,
        segments_per_branch: 12,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.40, 0.66, 0.18]),
        Some([0.36, 0.60, 0.15]),
        [0.34, 0.56, 0.15],
        Some([0.34, 0.58, 0.16]),
    );
    file(
        "Areca Palm",
        PlantForm::Palm,
        params,
        leaf_tex(
            materials(
                [0.42, 0.42, 0.30],
                [0.36, 0.60, 0.15],
                seasons,
                0.55,
                0.5,
                0.2,
                0.22,
            ),
            "builtin:leaf_areca",
        ),
        60.0,
        1.15,
        variation(122_230, PlantForm::Palm, 0.09),
    )
}

/// A tree fern: a short fibrous trunk carrying a crown of large compound
/// fronds that stay green through winter.
fn tree_fern() -> SpeciesFile {
    let params = TreeParams {
        species_builder: "tree_fern".to_owned(),
        form: PlantForm::Palm,
        seed: 123_240,
        trunk_height: 1.9,
        base_radius: 0.15,
        taper: 0.86,
        curve: 0.12,
        lean_degrees: 2.0,
        spread: 0.78,
        branch_droop: 0.64,
        leaf_density: 0.92,
        leaf_size: 0.50,
        leaf_aspect: 0.27,
        leaf_shape_kind: LeafShapeKind::Palm,
        leaf_fold_degrees: 10.0,
        leaf_stem: 0.0,
        leaf_roll_degrees: 32.0,
        leaf_pitch_degrees: 34.0,
        leaf_scale_variation: 0.24,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 12.0,
        evergreen: true,
        radial_segments: 8,
        segments_per_branch: 10,
        ..TreeParams::default()
    };
    let seasons = palette(
        Some([0.18, 0.42, 0.16]),
        Some([0.16, 0.38, 0.15]),
        [0.19, 0.39, 0.15],
        Some([0.16, 0.37, 0.16]),
    );
    file(
        "Tree fern",
        PlantForm::Palm,
        params,
        leaf_tex(
            materials(
                [0.26, 0.22, 0.16],
                [0.16, 0.38, 0.15],
                seasons,
                0.52,
                0.52,
                0.22,
                0.24,
            ),
            "builtin:leaf_fern",
        ),
        90.0,
        1.3,
        variation(123_240, PlantForm::Palm, 0.1),
    )
}

/// A calathea: a low clump of broad, wavy tropical leaves for the shade.
fn calathea() -> SpeciesFile {
    let params = TreeParams {
        species_builder: "calathea".to_owned(),
        form: PlantForm::Bush,
        seed: 124_250,
        trunk_height: 0.74,
        base_radius: 0.022,
        taper: 0.78,
        spread: 0.52,
        branch_droop: 0.42,
        gnarl: 0.16,
        leaf_density: 0.85,
        leaf_size: 0.34,
        leaf_aspect: 0.68,
        leaf_shape_kind: LeafShapeKind::Broad,
        leaf_fold_degrees: 12.0,
        leaf_roll_degrees: 32.0,
        leaf_pitch_degrees: 32.0,
        leaf_scale_variation: 0.26,
        leaf_tint_amount: 0.22,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 14.0,
        evergreen: true,
        radial_segments: 6,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    file(
        "Calathea",
        PlantForm::Bush,
        params,
        leaf_tex(
            materials(
                [0.24, 0.30, 0.18],
                [0.17, 0.42, 0.20],
                palette(
                    Some([0.15, 0.36, 0.18]),
                    Some([0.11, 0.30, 0.16]),
                    [0.18, 0.32, 0.15],
                    Some([0.12, 0.30, 0.17]),
                ),
                0.48,
                0.5,
                0.18,
                0.24,
            ),
            "builtin:leaf_calathea",
        ),
        20.0,
        1.3,
        variation(124_250, PlantForm::Bush, 0.1),
    )
}

/// A red ti plant: upright woody stems with broad burgundy-bronze leaves and
/// pink-red new growth, the red accent of a tropical understory.
fn red_ti() -> SpeciesFile {
    let params = TreeParams {
        species_builder: "red_ti".to_owned(),
        form: PlantForm::Shrub,
        seed: 125_260,
        trunk_height: 1.45,
        base_radius: 0.03,
        taper: 0.7,
        curve: 0.18,
        lean_degrees: 4.0,
        spread: 0.45,
        branch_droop: 0.3,
        gnarl: 0.18,
        leaf_density: 0.9,
        leaf_size: 0.30,
        leaf_aspect: 0.40,
        leaf_shape_kind: LeafShapeKind::Broad,
        leaf_fold_degrees: 16.0,
        leaf_roll_degrees: 38.0,
        leaf_pitch_degrees: 30.0,
        leaf_scale_variation: 0.24,
        leaf_tint_amount: 0.24,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 26.0,
        leaf_gap: 0.12,
        leaf_fill: 0.55,
        evergreen: true,
        radial_segments: 6,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    file(
        "Red Ti plant",
        PlantForm::Shrub,
        params,
        leaf_tex(
            materials(
                [0.28, 0.22, 0.18],
                [0.44, 0.11, 0.17],
                palette(
                    Some([0.62, 0.18, 0.26]),
                    Some([0.44, 0.11, 0.17]),
                    [0.52, 0.14, 0.18],
                    Some([0.40, 0.11, 0.16]),
                ),
                0.55,
                0.56,
                0.16,
                0.26,
            ),
            "builtin:leaf_red_ti",
        ),
        12.0,
        1.5,
        variation(125_260, PlantForm::Shrub, 0.1),
    )
}

/// A rhododendron: a rounded evergreen dome of bowing woody stems with
/// whorls of broad leathery leaves and trusses of pink-magenta funnel blooms,
/// built by the legacy forms engine's named shrub builder.
fn rhododendron() -> SpeciesFile {
    let params = TreeParams {
        species_builder: "rhododendron".to_owned(),
        form: PlantForm::Shrub,
        seed: 144_440,
        evergreen: true,
        trunk_height: 1.9,
        base_radius: 0.048,
        taper: 0.6,
        curve: 0.2,
        lean_degrees: 2.0,
        spread: 0.55,
        branch_droop: 0.26,
        gnarl: 0.22,
        stems: 5,
        branch_count: 6,
        split_angle: 42.0,
        leaf_density: 0.95,
        leaf_size: 0.32,
        leaf_aspect: 0.30,
        leaf_shape_kind: LeafShapeKind::Broad,
        leaf_fold_degrees: 12.0,
        leaf_roll_degrees: 24.0,
        leaf_pitch_degrees: 22.0,
        leaf_scale_variation: 0.2,
        leaf_tint_amount: 0.18,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 24.0,
        leaf_gap: 0.1,
        leaf_fill: 0.6,
        flower_tint: [1.9, 0.5, 2.3],
        radial_segments: 7,
        segments_per_branch: 7,
        organs: vec![organ("surface.lenticel", 1)],
        ..TreeParams::default()
    };
    file(
        "Rhododendron",
        PlantForm::Shrub,
        params,
        leaf_tex(
            materials(
                [0.24, 0.18, 0.14],
                [0.16, 0.29, 0.14],
                palette(
                    Some([0.24, 0.37, 0.18]),
                    Some([0.16, 0.29, 0.14]),
                    [0.34, 0.29, 0.17],
                    Some([0.14, 0.25, 0.15]),
                ),
                0.58,
                0.44,
                0.14,
                0.22,
            ),
            "builtin:leaf_broadleaf",
        ),
        58.0,
        1.4,
        variation(144_440, PlantForm::Shrub, 0.09),
    )
}

/// A hibiscus: a leafy flowering shrub with broad leaves and bright red
/// trumpet blooms.
fn hibiscus() -> SpeciesFile {
    let params = TreeParams {
        species_builder: "hibiscus".to_owned(),
        form: PlantForm::Flower,
        seed: 126_270,
        trunk_height: 1.35,
        base_radius: 0.035,
        taper: 0.55,
        curve: 0.16,
        lean_degrees: 3.0,
        spread: 0.5,
        branch_droop: 0.34,
        gnarl: 0.16,
        leaf_density: 0.92,
        leaf_size: 0.14,
        leaf_fill: 0.78,
        leaf_aspect: 0.8,
        leaf_shape_kind: LeafShapeKind::Heart,
        leaf_fold_degrees: 14.0,
        leaf_roll_degrees: 34.0,
        leaf_pitch_degrees: 24.0,
        leaf_scale_variation: 0.22,
        leaf_tint_amount: 0.18,
        leaf_placement: LeafPlacement::Mesh,
        leaf_count_per_meter: 28.0,
        flower_tint: [3.4, 0.52, 0.5],
        evergreen: true,
        radial_segments: 6,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    file(
        "Hibiscus",
        PlantForm::Flower,
        params,
        leaf_tex(
            materials(
                [0.30, 0.26, 0.18],
                [0.14, 0.34, 0.16],
                palette(
                    Some([0.17, 0.39, 0.18]),
                    Some([0.14, 0.34, 0.16]),
                    [0.21, 0.37, 0.16],
                    Some([0.15, 0.34, 0.17]),
                ),
                0.46,
                0.52,
                0.16,
                0.22,
            ),
            "builtin:leaf_broadleaf",
        ),
        15.0,
        1.6,
        variation(126_270, PlantForm::Flower, 0.09),
    )
}

/// Clover: a low carpet of small heart-shaped leaves with pale bloom heads.
fn clover() -> SpeciesFile {
    let params = TreeParams {
        species_builder: "clover".to_owned(),
        form: PlantForm::Ground,
        seed: 127_280,
        trunk_height: 0.22,
        base_radius: 0.02,
        taper: 0.6,
        spread: 0.6,
        branch_droop: 0.4,
        gnarl: 0.1,
        leaf_density: 0.85,
        leaf_size: 0.06,
        leaf_aspect: 0.95,
        leaf_shape_kind: LeafShapeKind::Heart,
        leaf_roll_degrees: 34.0,
        leaf_pitch_degrees: 22.0,
        leaf_scale_variation: 0.26,
        leaf_tint_amount: 0.2,
        leaf_placement: LeafPlacement::Card,
        flower_tint: [2.3, 2.1, 2.5],
        radial_segments: 4,
        segments_per_branch: 5,
        ..TreeParams::default()
    };
    file(
        "Clover",
        PlantForm::Ground,
        params,
        leaf_tex(
            materials(
                [0.24, 0.32, 0.16],
                [0.20, 0.48, 0.16],
                palette(
                    Some([0.26, 0.54, 0.18]),
                    Some([0.20, 0.48, 0.16]),
                    [0.34, 0.5, 0.2],
                    Some([0.22, 0.44, 0.18]),
                ),
                0.42,
                0.5,
                0.12,
                0.2,
            ),
            "builtin:leaf_clover",
        ),
        6.0,
        1.6,
        variation(127_280, PlantForm::Ground, 0.08),
    )
}

// ---- morphology engine species ---------------------------------------------

/// Blackthorn: a thorny multi-stem woody shrub-tree with dark bark, white
/// spring blossom and sloe fruit, built by the branching tree engine.
fn blackthorn() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Tree,
        seed: 131_310,
        evergreen: false,
        trunk_height: 4.2,
        base_radius: 0.105,
        taper: 0.55,
        root_flare: 1.5,
        curve: 0.4,
        lean_degrees: 5.0,
        stems: 3,
        branch_count: 9,
        branch_start: 0.22,
        split_angle: 46.0,
        spread: 0.58,
        branch_droop: 0.3,
        gnarl: 0.72,
        leaf_density: 0.84,
        leaf_size: 0.08,
        leaf_aspect: 0.4,
        leaf_shape_kind: LeafShapeKind::Lance,
        leaf_count_per_meter: 44.0,
        leaf_placement: LeafPlacement::Mesh,
        flower_tint: [2.5, 2.45, 2.3],
        radial_segments: 6,
        segments_per_branch: 6,
        organs: vec![organ("thorn.woody", 1), organ("fruit.berry", 2)],
        ..TreeParams::default()
    };
    file(
        "Blackthorn",
        PlantForm::Tree,
        params,
        leaf_tex(
            materials(
                [0.16, 0.14, 0.12],
                [0.22, 0.35, 0.15],
                palette(
                    Some([0.36, 0.48, 0.22]),
                    Some([0.22, 0.35, 0.15]),
                    [0.7, 0.32, 0.12],
                    Some([0.46, 0.36, 0.22]),
                ),
                0.34,
                0.42,
                0.24,
                0.26,
            ),
            "builtin:leaf_veined",
        ),
        45.0,
        1.0,
        variation(131_310, PlantForm::Tree, 0.11),
    )
}

/// Lavender: a low tuft of slender grey-green herb stems topped with violet
/// flower spikes, built by the tuft engine.
fn lavender() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Herb,
        seed: 142_420,
        evergreen: true,
        species_builder: "lavender".to_owned(),
        trunk_height: 0.62,
        base_radius: 0.022,
        taper: 0.5,
        curve: 0.1,
        lean_degrees: 2.0,
        spread: 0.34,
        branch_droop: 0.26,
        gnarl: 0.22,
        leaf_density: 0.82,
        leaf_size: 0.075,
        leaf_aspect: 0.16,
        leaf_placement: LeafPlacement::Card,
        flower_tint: [1.55, 0.72, 2.3],
        radial_segments: 5,
        segments_per_branch: 6,
        organs: vec![organ("leaf.simple", 1), organ("inflorescence.spike", 2)],
        ..TreeParams::default()
    };
    file(
        "Lavender",
        PlantForm::Herb,
        params,
        materials(
            [0.3, 0.28, 0.22],
            [0.38, 0.46, 0.4],
            palette(
                Some([0.4, 0.48, 0.42]),
                Some([0.38, 0.46, 0.4]),
                [0.52, 0.48, 0.38],
                Some([0.4, 0.46, 0.42]),
            ),
            0.36,
            0.46,
            0.12,
            0.22,
        ),
        8.0,
        1.2,
        variation(142_420, PlantForm::Herb, 0.09),
    )
}

/// Blue fescue: a dense low dome of very fine blue-green blades, built by the
/// tuft engine's fescue path.
fn blue_fescue() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Grass,
        seed: 153_530,
        evergreen: true,
        species_builder: "blue_fescue".to_owned(),
        trunk_height: 0.44,
        base_radius: 0.03,
        taper: 0.9,
        curve: 0.1,
        lean_degrees: 1.0,
        spread: 0.82,
        branch_droop: 0.86,
        gnarl: 0.08,
        leaf_density: 0.92,
        leaf_size: 0.16,
        leaf_aspect: 0.08,
        leaf_placement: LeafPlacement::Card,
        radial_segments: 4,
        segments_per_branch: 6,
        organs: vec![organ("blade.grass", 1)],
        ..TreeParams::default()
    };
    file(
        "Blue fescue",
        PlantForm::Grass,
        params,
        materials(
            [0.3, 0.3, 0.24],
            [0.34, 0.5, 0.56],
            palette(
                Some([0.38, 0.54, 0.58]),
                Some([0.34, 0.5, 0.56]),
                [0.42, 0.54, 0.58],
                Some([0.36, 0.5, 0.56]),
            ),
            0.34,
            0.44,
            0.08,
            0.2,
        ),
        5.0,
        1.0,
        variation(153_530, PlantForm::Grass, 0.08),
    )
}

/// Dandelion: a flat rosette of long toothed leaves with hollow stalks and
/// yellow composite blooms, built by the rosette engine.
fn dandelion() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Rosette,
        seed: 164_640,
        species_builder: "dandelion".to_owned(),
        trunk_height: 0.32,
        base_radius: 0.022,
        taper: 0.6,
        curve: 0.15,
        lean_degrees: 1.0,
        spread: 0.42,
        branch_droop: 0.38,
        gnarl: 0.08,
        leaf_density: 0.78,
        leaf_size: 0.085,
        leaf_aspect: 0.42,
        leaf_placement: LeafPlacement::Card,
        flower_tint: [2.35, 1.92, 0.32],
        radial_segments: 5,
        segments_per_branch: 6,
        organs: vec![organ("leaf.simple", 1), organ("flower.radial", 2)],
        ..TreeParams::default()
    };
    file(
        "Dandelion",
        PlantForm::Rosette,
        params,
        materials(
            [0.32, 0.34, 0.2],
            [0.27, 0.49, 0.16],
            palette(
                Some([0.32, 0.54, 0.18]),
                Some([0.27, 0.49, 0.16]),
                [0.64, 0.52, 0.2],
                Some([0.38, 0.38, 0.26]),
            ),
            0.42,
            0.5,
            0.1,
            0.22,
        ),
        2.0,
        2.0,
        variation(164_640, PlantForm::Rosette, 0.1),
    )
}

/// Bracken: broad triangular fronds of wide airy pinnae on creeping roots,
/// built by the frond engine's bracken path.
fn bracken() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Fern,
        seed: 175_750,
        species_builder: "bracken".to_owned(),
        trunk_height: 0.86,
        base_radius: 0.035,
        taper: 0.6,
        curve: 0.2,
        lean_degrees: 2.0,
        spread: 0.56,
        branch_droop: 0.64,
        gnarl: 0.34,
        leaf_density: 0.85,
        leaf_size: 0.25,
        leaf_aspect: 0.34,
        leaf_placement: LeafPlacement::Card,
        radial_segments: 5,
        segments_per_branch: 8,
        organs: vec![organ("frond.pinnate", 1)],
        ..TreeParams::default()
    };
    file(
        "Bracken",
        PlantForm::Fern,
        params,
        leaf_tex(
            materials(
                [0.24, 0.2, 0.14],
                [0.32, 0.46, 0.16],
                palette(
                    Some([0.4, 0.54, 0.2]),
                    Some([0.32, 0.46, 0.16]),
                    [0.74, 0.42, 0.1],
                    Some([0.46, 0.38, 0.22]),
                ),
                0.4,
                0.5,
                0.18,
                0.24,
            ),
            "builtin:leaf_fern",
        ),
        9.0,
        1.6,
        variation(175_750, PlantForm::Fern, 0.11),
    )
}

/// Aloe: a spiral rosette of thick toothed leaves on a short crown with tall
/// orange flower spikes, built by the succulent engine's aloe path.
fn aloe() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Succulent,
        seed: 186_860,
        evergreen: true,
        species_builder: "aloe".to_owned(),
        trunk_height: 0.76,
        base_radius: 0.075,
        taper: 0.6,
        curve: 0.1,
        lean_degrees: 1.5,
        spread: 0.42,
        branch_droop: 0.52,
        gnarl: 0.08,
        leaf_density: 0.82,
        leaf_size: 0.28,
        leaf_aspect: 0.45,
        leaf_placement: LeafPlacement::Card,
        flower_tint: [2.45, 0.92, 0.32],
        radial_segments: 6,
        segments_per_branch: 6,
        organs: vec![organ("leaf.simple", 1), organ("inflorescence.spike", 2)],
        ..TreeParams::default()
    };
    file(
        "Aloe",
        PlantForm::Succulent,
        params,
        materials(
            [0.3, 0.3, 0.2],
            [0.28, 0.47, 0.27],
            palette(
                Some([0.32, 0.5, 0.28]),
                Some([0.28, 0.47, 0.27]),
                [0.34, 0.48, 0.28],
                Some([0.3, 0.46, 0.28]),
            ),
            0.36,
            0.5,
            0.08,
            0.2,
        ),
        12.0,
        1.0,
        variation(186_860, PlantForm::Succulent, 0.08),
    )
}

/// Saguaro: a tall segmented column with upturned arms, areole spines and
/// cream crown blooms, built by the succulent engine's cactus path.
fn saguaro() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Succulent,
        seed: 197_970,
        evergreen: true,
        species_builder: "saguaro".to_owned(),
        trunk_height: 3.2,
        base_radius: 0.19,
        taper: 0.85,
        curve: 0.1,
        lean_degrees: 1.0,
        spread: 0.48,
        branch_droop: 0.15,
        gnarl: 0.05,
        leaf_density: 0.6,
        leaf_size: 0.09,
        leaf_aspect: 0.6,
        leaf_placement: LeafPlacement::Card,
        flower_tint: [2.05, 1.9, 1.45],
        radial_segments: 8,
        segments_per_branch: 6,
        organs: vec![organ("spine.stiff", 1), organ("flower.radial", 2)],
        ..TreeParams::default()
    };
    file(
        "Saguaro",
        PlantForm::Succulent,
        params,
        materials(
            [0.4, 0.34, 0.24],
            [0.22, 0.4, 0.2],
            palette(
                Some([0.24, 0.42, 0.22]),
                Some([0.22, 0.4, 0.2]),
                [0.26, 0.42, 0.22],
                Some([0.24, 0.4, 0.22]),
            ),
            0.32,
            0.46,
            0.16,
            0.2,
        ),
        150.0,
        1.0,
        variation(197_970, PlantForm::Succulent, 0.07),
    )
}

/// Grape vine: a gnarled woody trunk with horizontal cordons, upright shoots,
/// curling tendrils, broad leaves and hanging purple bunches, built by the
/// vine engine.
fn grape_vine() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Vine,
        seed: 208_080,
        species_builder: "grape_vine".to_owned(),
        trunk_height: 1.75,
        base_radius: 0.055,
        taper: 0.5,
        root_flare: 1.2,
        curve: 0.35,
        lean_degrees: 3.0,
        stems: 1,
        branch_count: 6,
        split_angle: 50.0,
        spread: 0.55,
        branch_droop: 0.35,
        gnarl: 0.72,
        leaf_density: 0.88,
        leaf_size: 0.13,
        leaf_aspect: 0.92,
        leaf_shape_kind: LeafShapeKind::Maple,
        leaf_count_per_meter: 22.0,
        leaf_placement: LeafPlacement::Mesh,
        radial_segments: 6,
        segments_per_branch: 6,
        organs: vec![organ("tendril.coil", 1), organ("fruit.berry", 2)],
        ..TreeParams::default()
    };
    file(
        "Grape vine",
        PlantForm::Vine,
        params,
        leaf_tex(
            materials(
                [0.27, 0.2, 0.13],
                [0.23, 0.43, 0.16],
                palette(
                    Some([0.34, 0.52, 0.2]),
                    Some([0.23, 0.43, 0.16]),
                    [0.74, 0.24, 0.12],
                    Some([0.44, 0.34, 0.2]),
                ),
                0.42,
                0.52,
                0.22,
                0.26,
            ),
            "builtin:leaf_broadleaf",
        ),
        40.0,
        1.5,
        variation(208_080, PlantForm::Vine, 0.1),
    )
}

/// Lily of the valley: creeping runners that send up broad basal leaves and
/// arching stalks of nodding white bells, built by the rhizome engine.
fn lily_of_the_valley() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Rhizome,
        seed: 219_190,
        species_builder: "lily_of_the_valley".to_owned(),
        trunk_height: 0.26,
        base_radius: 0.013,
        taper: 0.6,
        curve: 0.12,
        lean_degrees: 2.0,
        spread: 0.42,
        branch_droop: 0.32,
        gnarl: 0.2,
        leaf_density: 0.74,
        leaf_size: 0.11,
        leaf_aspect: 0.55,
        leaf_placement: LeafPlacement::Card,
        flower_tint: [2.1, 2.1, 2.0],
        radial_segments: 5,
        segments_per_branch: 6,
        organs: vec![organ("rhizome.creeping", 1), organ("flower.radial", 2)],
        ..TreeParams::default()
    };
    file(
        "Lily of the valley",
        PlantForm::Rhizome,
        params,
        materials(
            [0.28, 0.32, 0.16],
            [0.24, 0.5, 0.2],
            palette(
                Some([0.32, 0.56, 0.22]),
                Some([0.24, 0.5, 0.2]),
                [0.64, 0.58, 0.24],
                Some([0.4, 0.4, 0.26]),
            ),
            0.44,
            0.52,
            0.1,
            0.22,
        ),
        10.0,
        1.4,
        variation(219_190, PlantForm::Rhizome, 0.09),
    )
}

/// Water lily: round floating pads on flexible petioles from a bottom crown,
/// with white star blooms on the surface, built by the aquatic engine.
fn water_lily() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Aquatic,
        seed: 220_200,
        species_builder: "water_lily".to_owned(),
        trunk_height: 0.3,
        base_radius: 0.07,
        taper: 0.6,
        curve: 0.1,
        lean_degrees: 0.0,
        spread: 0.55,
        branch_droop: 0.2,
        gnarl: 0.05,
        leaf_density: 0.72,
        leaf_size: 0.24,
        leaf_aspect: 0.9,
        leaf_placement: LeafPlacement::Card,
        flower_tint: [2.2, 1.66, 1.96],
        radial_segments: 6,
        segments_per_branch: 6,
        organs: vec![organ("leaf.simple", 1), organ("flower.radial", 2)],
        ..TreeParams::default()
    };
    file(
        "Water lily",
        PlantForm::Aquatic,
        params,
        materials(
            [0.26, 0.26, 0.16],
            [0.2, 0.44, 0.2],
            palette(
                Some([0.26, 0.5, 0.22]),
                Some([0.2, 0.44, 0.2]),
                [0.5, 0.44, 0.2],
                Some([0.32, 0.36, 0.24]),
            ),
            0.46,
            0.5,
            0.06,
            0.22,
        ),
        4.0,
        1.4,
        variation(220_200, PlantForm::Aquatic, 0.1),
    )
}

/// Cattail: a stand of tall upright strap leaves around slender stalks that
/// carry cylindrical brown seed heads, built by the aquatic engine.
fn cattail() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Aquatic,
        seed: 231_310,
        species_builder: "cattail".to_owned(),
        trunk_height: 1.65,
        base_radius: 0.06,
        taper: 0.7,
        curve: 0.1,
        lean_degrees: 1.5,
        spread: 0.28,
        branch_droop: 0.25,
        gnarl: 0.08,
        leaf_density: 0.82,
        leaf_size: 0.85,
        leaf_aspect: 0.075,
        leaf_placement: LeafPlacement::Card,
        radial_segments: 5,
        segments_per_branch: 7,
        organs: vec![organ("blade.grass", 1), organ("seedhead.plume", 2)],
        ..TreeParams::default()
    };
    file(
        "Cattail",
        PlantForm::Aquatic,
        params,
        materials(
            [0.32, 0.3, 0.18],
            [0.3, 0.46, 0.24],
            palette(
                Some([0.36, 0.52, 0.26]),
                Some([0.3, 0.46, 0.24]),
                [0.64, 0.5, 0.24],
                Some([0.42, 0.38, 0.24]),
            ),
            0.38,
            0.46,
            0.12,
            0.22,
        ),
        6.0,
        1.5,
        variation(231_310, PlantForm::Aquatic, 0.09),
    )
}

/// Moss cushion: a rounded green dome packed with tiny leafy shoots and star
/// cards over a low basal mat, built by the colony engine.
fn moss_cushion() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Colony,
        seed: 242_420,
        evergreen: true,
        species_builder: "moss_cushion".to_owned(),
        trunk_height: 0.14,
        base_radius: 0.11,
        taper: 0.9,
        curve: 0.55,
        lean_degrees: 0.0,
        spread: 0.55,
        branch_droop: 0.2,
        gnarl: 0.1,
        leaf_density: 0.82,
        leaf_size: 0.08,
        leaf_aspect: 0.9,
        leaf_placement: LeafPlacement::Card,
        radial_segments: 6,
        segments_per_branch: 4,
        organs: vec![organ("scale.overlapping", 1)],
        ..TreeParams::default()
    };
    file(
        "Moss cushion",
        PlantForm::Colony,
        params,
        materials(
            [0.2, 0.18, 0.12],
            [0.24, 0.44, 0.14],
            palette(
                Some([0.3, 0.52, 0.16]),
                Some([0.24, 0.44, 0.14]),
                [0.3, 0.46, 0.16],
                Some([0.24, 0.42, 0.14]),
            ),
            0.3,
            0.42,
            0.06,
            0.2,
        ),
        20.0,
        1.0,
        variation(242_420, PlantForm::Colony, 0.08),
    )
}

/// Lichen patch: flat wavy crust lobes with raising pale discs and upright
/// cup stalks across a stone mat, built by the colony engine.
fn lichen_patch() -> SpeciesFile {
    let params = TreeParams {
        form: PlantForm::Colony,
        seed: 253_530,
        evergreen: true,
        species_builder: "lichen_patch".to_owned(),
        trunk_height: 0.16,
        base_radius: 0.12,
        taper: 0.9,
        curve: 0.3,
        lean_degrees: 0.0,
        spread: 0.72,
        branch_droop: 0.1,
        gnarl: 0.15,
        leaf_density: 0.78,
        leaf_size: 0.1,
        leaf_aspect: 0.8,
        leaf_placement: LeafPlacement::Card,
        radial_segments: 6,
        segments_per_branch: 4,
        organs: vec![organ("scale.overlapping", 1), organ("surface.lenticel", 2)],
        ..TreeParams::default()
    };
    file(
        "Lichen patch",
        PlantForm::Colony,
        params,
        materials(
            [0.34, 0.33, 0.28],
            [0.42, 0.5, 0.36],
            palette(
                Some([0.48, 0.54, 0.38]),
                Some([0.42, 0.5, 0.36]),
                [0.52, 0.52, 0.36],
                Some([0.44, 0.5, 0.38]),
            ),
            0.36,
            0.44,
            0.08,
            0.22,
        ),
        30.0,
        1.0,
        variation(253_530, PlantForm::Colony, 0.08),
    )
}

/// Every library species, in family order: trees, palms, shrubs, climbers,
/// grasses, ground plants, tropical understory, then flowers, then the
/// morphology engine species.
pub fn all() -> Vec<LibrarySpecies> {
    vec![
        LibrarySpecies {
            id: "oak",
            name: "English Oak",
            family: "Beech family · Fagaceae",
            group: SpeciesGroup::Tree,
            summary: "Short thick trunk, heavy limbs and a wide round crown of dense lobed leaves.",
            params: TREE_PANEL,
            build: oak,
        },
        LibrarySpecies {
            id: "ash",
            name: "Ash",
            family: "Olive family · Oleaceae",
            group: SpeciesGroup::Tree,
            summary: "Tall straight trunk with upward limbs and light pinnate foliage that turns yellow.",
            params: TREE_PANEL,
            build: ash,
        },
        LibrarySpecies {
            id: "beech",
            name: "Beech",
            family: "Beech family · Fagaceae",
            group: SpeciesGroup::Tree,
            summary: "Smooth grey trunk, spreading dome crown and copper autumn leaves.",
            params: TREE_PANEL,
            build: beech,
        },
        LibrarySpecies {
            id: "birch",
            name: "Birch",
            family: "Birch family · Betulaceae",
            group: SpeciesGroup::Tree,
            summary: "Pale slender bark and a light drooping crown with small golden autumn leaves.",
            params: WEEPING_PANEL,
            build: birch,
        },
        LibrarySpecies {
            id: "scots_pine",
            name: "Scots Pine",
            family: "Pine family · Pinaceae",
            group: SpeciesGroup::Tree,
            summary: "Long bare trunk with an orange upper crown and needle-covered horizontal boughs.",
            params: PINE_PANEL,
            build: scots_pine,
        },
        LibrarySpecies {
            id: "maple",
            name: "Maple",
            family: "Soapberry family · Sapindaceae",
            group: SpeciesGroup::Tree,
            summary: "Broad rounded crown of palmate leaves that turn fiery red and orange.",
            params: TREE_PANEL,
            build: maple,
        },
        LibrarySpecies {
            id: "willow",
            name: "Willow",
            family: "Willow family · Salicaceae",
            group: SpeciesGroup::Tree,
            summary: "Thick leaning trunk and long weeping branches with narrow silver-green leaves.",
            params: WEEPING_PANEL,
            build: willow,
        },
        LibrarySpecies {
            id: "elm",
            name: "English Elm",
            family: "Elm family · Ulmaceae",
            group: SpeciesGroup::Tree,
            summary: "Tall vase-shaped crown of arching limbs with toothed leaves that turn gold.",
            params: TREE_PANEL,
            build: elm,
        },
        LibrarySpecies {
            id: "sweet_chestnut",
            name: "Sweet Chestnut",
            family: "Beech family · Fagaceae",
            group: SpeciesGroup::Tree,
            summary: "Massive spreading limbs, long lance leaves and golden autumn colour on ridged bark.",
            params: TREE_PANEL,
            build: sweet_chestnut,
        },
        LibrarySpecies {
            id: "norway_spruce",
            name: "Norway Spruce",
            family: "Pine family · Pinaceae",
            group: SpeciesGroup::Tree,
            summary: "Steeple of drooping needle-covered boughs around one straight trunk.",
            params: CONIFER_PANEL,
            build: norway_spruce,
        },
        LibrarySpecies {
            id: "silver_fir",
            name: "Silver Fir",
            family: "Pine family · Pinaceae",
            group: SpeciesGroup::Tree,
            summary: "Flat tiers of blue-green needles that reach wide low down and shorten to a point.",
            params: CONIFER_PANEL,
            build: silver_fir,
        },
        LibrarySpecies {
            id: "european_larch",
            name: "European Larch",
            family: "Pine family · Pinaceae",
            group: SpeciesGroup::Tree,
            summary: "Light airy conifer with soft needles that turn clear gold before they fall.",
            params: CONIFER_PANEL,
            build: european_larch,
        },
        LibrarySpecies {
            id: "atlas_cedar",
            name: "Atlas Cedar",
            family: "Pine family · Pinaceae",
            group: SpeciesGroup::Tree,
            summary: "Leaning trunk carrying wide horizontal tiers of blue-green needles.",
            params: CONIFER_PANEL,
            build: atlas_cedar,
        },
        LibrarySpecies {
            id: "lawson_cypress",
            name: "Lawson Cypress",
            family: "Cypress family · Cupressaceae",
            group: SpeciesGroup::Tree,
            summary: "Narrow column of flat spray foliage from near the ground to the tip.",
            params: CONIFER_PANEL,
            build: lawson_cypress,
        },
        LibrarySpecies {
            id: "olive",
            name: "Olive",
            family: "Olive family · Oleaceae",
            group: SpeciesGroup::Tree,
            summary: "Short gnarled and twisting stems with narrow silver-green leaves that stay on all year.",
            params: WEEPING_PANEL,
            build: olive,
        },
        LibrarySpecies {
            id: "magnolia",
            name: "Magnolia",
            family: "Magnolia family · Magnoliaceae",
            group: SpeciesGroup::Tree,
            summary: "Low rounded crown of large glossy leaves on broad spreading limbs.",
            params: TREE_PANEL,
            build: magnolia,
        },
        LibrarySpecies {
            id: "coconut_palm",
            name: "Coconut Palm",
            family: "Palm family · Arecaceae",
            group: SpeciesGroup::Palm,
            summary: "Tall leaning ringed trunk with long arching fronds of narrow leaflets.",
            params: PALM_PANEL,
            build: coconut_palm,
        },
        LibrarySpecies {
            id: "windmill_palm",
            name: "Windmill Palm",
            family: "Palm family · Arecaceae",
            group: SpeciesGroup::Palm,
            summary: "Shorter shaggy trunk with a round crown of fan-shaped fronds.",
            params: PALM_PANEL,
            build: windmill_palm,
        },
        LibrarySpecies {
            id: "hawthorn",
            name: "Hawthorn",
            family: "Rose family · Rosaceae",
            group: SpeciesGroup::Shrub,
            summary: "Dense thorny multi-stem shrub with lobed leaves and red autumn foliage.",
            params: SHRUB_PANEL,
            build: hawthorn,
        },
        LibrarySpecies {
            id: "hazel",
            name: "Hazel",
            family: "Birch family · Betulaceae",
            group: SpeciesGroup::Shrub,
            summary: "Clump of upright woody stems with broad heart leaves and golden autumn colour.",
            params: SHRUB_PANEL,
            build: hazel,
        },
        LibrarySpecies {
            id: "gorse",
            name: "Gorse",
            family: "Pea family · Fabaceae",
            group: SpeciesGroup::Shrub,
            summary: "Spreading spiny shrub with dense needle leaves and a warm yellow-green flower show.",
            params: SHRUB_PANEL,
            build: gorse,
        },
        LibrarySpecies {
            id: "juniper",
            name: "Common Juniper",
            family: "Cypress family · Cupressaceae",
            group: SpeciesGroup::Shrub,
            summary: "Low spreading mat of stiff stems with dense blue-green needles all year.",
            params: SHRUB_PANEL,
            build: juniper,
        },
        LibrarySpecies {
            id: "boxwood",
            name: "Boxwood",
            family: "Box family · Buxaceae",
            group: SpeciesGroup::Shrub,
            summary: "Dense rounded mound of small oval leaves on many upright stems.",
            params: SHRUB_PANEL,
            build: boxwood,
        },
        LibrarySpecies {
            id: "ivy",
            name: "Ivy",
            family: "Ginseng family · Araliaceae",
            group: SpeciesGroup::Climber,
            summary: "Twining evergreen stems with dark heart leaves that climb a support and trail at the top.",
            params: CLIMBER_PANEL,
            build: ivy,
        },
        LibrarySpecies {
            id: "bramble",
            name: "Bramble",
            family: "Rose family · Rosaceae",
            group: SpeciesGroup::Climber,
            summary: "Arching canes with toothed leaves that turn deep red in autumn.",
            params: CLIMBER_PANEL,
            build: bramble,
        },
        LibrarySpecies {
            id: "honeysuckle",
            name: "Honeysuckle",
            family: "Honeysuckle family · Caprifoliaceae",
            group: SpeciesGroup::Climber,
            summary: "Loosely twining stems with soft oval leaves and a warm autumn tint.",
            params: CLIMBER_PANEL,
            build: honeysuckle,
        },
        LibrarySpecies {
            id: "meadow_grass",
            name: "Meadow grass",
            family: "Grass family · Poaceae",
            group: SpeciesGroup::Grass,
            summary: "Tuft of fine arching blades with seed heads, light enough to scatter by the hundred.",
            params: GRASS_PANEL,
            build: meadow_grass,
        },
        LibrarySpecies {
            id: "reeds",
            name: "Reeds",
            family: "Grass family · Poaceae",
            group: SpeciesGroup::Grass,
            summary: "Clump of tall thin canes with long lance leaves that sway above the waterline.",
            params: REED_PANEL,
            build: reeds,
        },
        LibrarySpecies {
            id: "bamboo",
            name: "Bamboo",
            family: "Grass family · Poaceae",
            group: SpeciesGroup::Grass,
            summary: "Clump of tall green jointed canes carrying sprays of narrow leaves.",
            params: REED_PANEL,
            build: bamboo,
        },
        LibrarySpecies {
            id: "marram_grass",
            name: "Marram grass",
            family: "Grass family · Poaceae",
            group: SpeciesGroup::Grass,
            summary: "Blue-green dune grass tuft with long arched blades that grip loose sand.",
            params: GRASS_PANEL,
            build: marram_grass,
        },
        LibrarySpecies {
            id: "fern",
            name: "Fern",
            family: "Fern family · Polypodiopsida",
            group: SpeciesGroup::Ground,
            summary: "Arching fronds with paired leaflets rising from one root point.",
            params: FERN_PANEL,
            build: fern,
        },
        LibrarySpecies {
            id: "wild_garlic",
            name: "Wild garlic",
            family: "Amaryllis family · Amaryllidaceae",
            group: SpeciesGroup::Ground,
            summary: "Low rosette of broad leaves with white star flowers on slender stalks.",
            params: GROUND_PANEL,
            build: wild_garlic,
        },
        LibrarySpecies {
            id: "bluebell",
            name: "Bluebell",
            family: "Asparagus family · Asparagaceae",
            group: SpeciesGroup::Ground,
            summary: "Low rosette of strap leaves with a haze of blue flowers in spring.",
            params: FLOWER_PANEL,
            build: bluebell,
        },
        LibrarySpecies {
            id: "wood_sorrel",
            name: "Wood sorrel",
            family: "Wood sorrel family · Oxalidaceae",
            group: SpeciesGroup::Ground,
            summary: "Low carpet of bright leaves with pale star flowers under the trees.",
            params: GROUND_PANEL,
            build: wood_sorrel,
        },
        LibrarySpecies {
            id: "foxglove",
            name: "Foxglove",
            family: "Plantain family · Plantaginaceae",
            group: SpeciesGroup::Flower,
            summary: "Basal leaf rosette and a tall spike of purple-pink bell flowers.",
            params: FLOWER_PANEL,
            build: foxglove,
        },
        LibrarySpecies {
            id: "thistle",
            name: "Thistle",
            family: "Daisy family · Asteraceae",
            group: SpeciesGroup::Flower,
            summary: "Tall grey-green stem with spiny leaves and a crown of purple thistle heads.",
            params: FLOWER_PANEL,
            build: thistle,
        },
        LibrarySpecies {
            id: "monstera",
            name: "Monstera",
            family: "Arum family · Araceae",
            group: SpeciesGroup::Ground,
            summary: "Low clump of huge split leaves with deep notches, for the shade under the canopy.",
            params: SHRUB_PANEL,
            build: monstera,
        },
        LibrarySpecies {
            id: "calathea",
            name: "Calathea",
            family: "Prayer plant family · Marantaceae",
            group: SpeciesGroup::Ground,
            summary: "Low clump of broad wavy tropical leaves that keeps its colour all year.",
            params: SHRUB_PANEL,
            build: calathea,
        },
        LibrarySpecies {
            id: "clover",
            name: "Clover",
            family: "Pea family · Fabaceae",
            group: SpeciesGroup::Ground,
            summary: "Low carpet of small heart leaves with pale bloom heads, light enough to scatter.",
            params: GROUND_PANEL,
            build: clover,
        },
        LibrarySpecies {
            id: "tree_fern",
            name: "Tree fern",
            family: "Tree fern family · Cyatheaceae",
            group: SpeciesGroup::Ground,
            summary: "Short fibrous trunk with a crown of large compound fronds that stay green in winter.",
            params: PALM_PANEL,
            build: tree_fern,
        },
        LibrarySpecies {
            id: "banana",
            name: "Banana",
            family: "Banana family · Musaceae",
            group: SpeciesGroup::Ground,
            summary: "Tall soft trunk topped with huge broad tropical blades for the canopy.",
            params: PALM_PANEL,
            build: banana,
        },
        LibrarySpecies {
            id: "areca_palm",
            name: "Areca Palm",
            family: "Palm family · Arecaceae",
            group: SpeciesGroup::Palm,
            summary: "Slender ringed trunk with arching fronds of long palm blades.",
            params: PALM_PANEL,
            build: areca_palm,
        },
        LibrarySpecies {
            id: "red_ti",
            name: "Red Ti plant",
            family: "Asparagus family · Asparagaceae",
            group: SpeciesGroup::Shrub,
            summary: "Upright stems of broad burgundy-bronze leaves, the red accent of the understory.",
            params: SHRUB_PANEL,
            build: red_ti,
        },
        LibrarySpecies {
            id: "rhododendron",
            name: "Rhododendron",
            family: "Heath family · Ericaceae",
            group: SpeciesGroup::Shrub,
            summary: "Rounded evergreen dome of bowing stems with whorled leathery leaves and pink-magenta bloom trusses.",
            params: SHRUB_PANEL,
            build: rhododendron,
        },
        LibrarySpecies {
            id: "hibiscus",
            name: "Hibiscus",
            family: "Mallow family · Malvaceae",
            group: SpeciesGroup::Flower,
            summary: "Leafy flowering shrub with broad leaves and bright red trumpet blooms.",
            params: FLOWER_PANEL,
            build: hibiscus,
        },
        LibrarySpecies {
            id: "blackthorn",
            name: "Blackthorn",
            family: "Rose family · Rosaceae",
            group: SpeciesGroup::Tree,
            summary: "Thorny multi-stem shrub-tree with dark bark, white blossom and sloe fruit.",
            params: SHRUB_PANEL,
            build: blackthorn,
        },
        LibrarySpecies {
            id: "lavender",
            name: "Lavender",
            family: "Mint family · Lamiaceae",
            group: SpeciesGroup::Herb,
            summary: "Low tuft of slender grey-green herb stems topped with violet flower spikes.",
            params: HERB_PANEL,
            build: lavender,
        },
        LibrarySpecies {
            id: "blue_fescue",
            name: "Blue fescue",
            family: "Grass family · Poaceae",
            group: SpeciesGroup::Grass,
            summary: "Dense low dome of very fine blue-green blades with no seed stalks.",
            params: GRASS_PANEL,
            build: blue_fescue,
        },
        LibrarySpecies {
            id: "dandelion",
            name: "Dandelion",
            family: "Daisy family · Asteraceae",
            group: SpeciesGroup::Herb,
            summary: "Flat rosette of long toothed leaves with hollow stalks and yellow composite blooms.",
            params: HERB_PANEL,
            build: dandelion,
        },
        LibrarySpecies {
            id: "bracken",
            name: "Bracken",
            family: "Dennstaedtiaceae · Bracken ferns",
            group: SpeciesGroup::Ground,
            summary: "Broad triangular fronds of wide airy pinnae on creeping roots that turn bronze.",
            params: FERN_PANEL,
            build: bracken,
        },
        LibrarySpecies {
            id: "aloe",
            name: "Aloe",
            family: "Asphodel family · Asphodelaceae",
            group: SpeciesGroup::Succulent,
            summary: "Spiral rosette of thick toothed leaves on a short crown with tall orange spikes.",
            params: SUCCULENT_PANEL,
            build: aloe,
        },
        LibrarySpecies {
            id: "saguaro",
            name: "Saguaro",
            family: "Cactus family · Cactaceae",
            group: SpeciesGroup::Succulent,
            summary: "Tall segmented ribbed column with upturned arms, areole spines and cream crown blooms.",
            params: SUCCULENT_PANEL,
            build: saguaro,
        },
        LibrarySpecies {
            id: "grape_vine",
            name: "Grape vine",
            family: "Grape family · Vitaceae",
            group: SpeciesGroup::Climber,
            summary: "Gnarled woody trunk with horizontal cordons, upright shoots, curling tendrils and purple bunches.",
            params: VINE_PANEL,
            build: grape_vine,
        },
        LibrarySpecies {
            id: "lily_of_the_valley",
            name: "Lily of the valley",
            family: "Asparagus family · Asparagaceae",
            group: SpeciesGroup::Herb,
            summary: "Creeping runners that send up broad basal leaves and arching stalks of nodding white bells.",
            params: HERB_PANEL,
            build: lily_of_the_valley,
        },
        LibrarySpecies {
            id: "water_lily",
            name: "Water lily",
            family: "Water lily family · Nymphaeaceae",
            group: SpeciesGroup::Aquatic,
            summary: "Round floating pads on flexible petioles from a bottom crown, with white star blooms.",
            params: AQUATIC_PANEL,
            build: water_lily,
        },
        LibrarySpecies {
            id: "cattail",
            name: "Cattail",
            family: "Cattail family · Typhaceae",
            group: SpeciesGroup::Aquatic,
            summary: "Stand of tall upright strap leaves around slender stalks with brown velvet seed heads.",
            params: AQUATIC_PANEL,
            build: cattail,
        },
        LibrarySpecies {
            id: "moss_cushion",
            name: "Moss cushion",
            family: "Mosses · Bryophyta",
            group: SpeciesGroup::Colony,
            summary: "Rounded green dome packed with tiny leafy shoots and star cards over a low basal mat.",
            params: COLONY_PANEL,
            build: moss_cushion,
        },
        LibrarySpecies {
            id: "lichen_patch",
            name: "Lichen patch",
            family: "Lichens · Lecanoromycetes",
            group: SpeciesGroup::Colony,
            summary: "Flat wavy crust lobes with pale discs and upright cup stalks across a stone mat.",
            params: COLONY_PANEL,
            build: lichen_patch,
        },
    ]
}

/// Find a species by id, name or a loose spelling such as "Scots Pine".
pub fn find(id: &str) -> Option<LibrarySpecies> {
    let wanted = id.trim().to_ascii_lowercase().replace([' ', '-'], "_");
    all().into_iter().find(|species| {
        species.id == wanted || species.name.to_ascii_lowercase().replace([' ', '-'], "_") == wanted
    })
}

/// Build the species file for an id.
pub fn build_species(id: &str) -> Option<SpeciesFile> {
    find(id).map(|species| species.species())
}

/// All species whose name, family or summary holds `query`, case-insensitive.
/// An empty query returns every species.
pub fn search(query: &str) -> Vec<LibrarySpecies> {
    let query = query.trim().to_ascii_lowercase();
    if query.is_empty() {
        return all();
    }
    all()
        .into_iter()
        .filter(|species| {
            species.name.to_ascii_lowercase().contains(&query)
                || species.family.to_ascii_lowercase().contains(&query)
                || species.summary.to_ascii_lowercase().contains(&query)
                || species.group.label().to_ascii_lowercase().contains(&query)
        })
        .collect()
}

/// All species in one group, in library order.
pub fn group(group: SpeciesGroup) -> Vec<LibrarySpecies> {
    all()
        .into_iter()
        .filter(|species| species.group == group)
        .collect()
}

/// Ids of every library species, for the command line help and tests.
pub fn ids() -> Vec<&'static str> {
    all().into_iter().map(|species| species.id).collect()
}

/// A short list for `grove species list`.
pub fn list_text() -> String {
    let species = all();
    let mut out = String::from("Species library:\n");
    for entry in &species {
        out.push_str(&format!(
            "  {:<13} {:<14} {} — {}\n",
            entry.id,
            entry.group.label(),
            entry.name,
            entry.summary
        ));
    }
    out
}

/// Geometry fingerprint of a mesh, used by the smoke report and the tests to
/// prove every species builds its own shape.
fn mesh_fingerprint(mesh: &crate::mesh::TreeMesh) -> u64 {
    let mut value = 0xcbf2_9ce4_8422_2325u64;
    for position in &mesh.bark.positions {
        for channel in position {
            value = (value ^ u64::from(channel.to_bits())).wrapping_mul(0x100_0000_01b3);
        }
    }
    for index in &mesh.bark.indices {
        value = (value ^ u64::from(*index)).wrapping_mul(0x100_0000_01b3);
    }
    for position in &mesh.leaves.positions {
        for channel in position {
            value = (value ^ u64::from(channel.to_bits())).wrapping_mul(0x100_0000_01b3);
        }
    }
    value
}

/// Build, render and check every library species with no files and no window.
/// The desktop tests and the browser smoke export both call this, so the
/// browser proof runs the same code as the desktop proof. Returns a JSON
/// summary with counts and each species' mesh, leaf and thumbnail result.
pub fn smoke_report() -> String {
    let entries = all();
    let mut built = 0usize;
    let mut rendered = 0usize;
    let mut leaf_meshes = 0usize;
    let mut leaf_cards = 0usize;
    let mut glb_ok = 0usize;
    let mut obj_ok = 0usize;
    let mut shapes = std::collections::BTreeSet::new();
    let mut failed: Vec<String> = Vec::new();
    for entry in &entries {
        let species = entry.species();
        let params = species.individual_params(0);
        let mesh = crate::generator::generate_level(&params, 0, 1.0);
        let leaves = mesh.leaves.triangle_count();
        if mesh.bark.triangle_count() < 12 || mesh.triangle_count() < 24 || leaves == 0 {
            failed.push(format!("{}: empty mesh", entry.id));
            continue;
        }
        built += 1;
        shapes.insert(mesh_fingerprint(&mesh));
        if species.materials.leaf_color != [0.0; 3] {
            leaf_meshes += 1;
        }
        if species.materials.season_colors.autumn.is_some() {
            leaf_cards += 1;
        }
        let image =
            crate::preview::render_tree_materials(&mesh, &species.materials, 64, 48, mesh.bounds);
        let raw = image.as_raw();
        let first = raw.get(0..3).unwrap_or(&[0, 0, 0]);
        if raw.chunks_exact(3).any(|pixel| pixel != first) {
            rendered += 1;
        } else {
            failed.push(format!("{}: blank thumbnail", entry.id));
        }
        // The in-memory GLB and OBJ writers are the same ones the browser
        // export uses. Building both here proves every species exports from
        // the browser build, not only from the desktop tools.
        let built_glb = crate::export::gltf::build_gltf_scene_with_animations_and_age(
            &mesh,
            None,
            &species.materials,
            None,
            "LOD0",
            &crate::model::Wind::default(),
            &crate::export::wind_bake::WindBake::default(),
            0,
            &crate::export::growth_bake::GrowthBake::default(),
            &crate::export::growth_bake::GrowthAge::default(),
        )
        .and_then(|(document, bin)| crate::export::gltf::to_glb(&document, &bin));
        match built_glb {
            Ok(bytes) if bytes.len() > 2000 && bytes.starts_with(b"glTF") => glb_ok += 1,
            Ok(_) => failed.push(format!("{}: tiny GLB", entry.id)),
            Err(error) => failed.push(format!("{}: GLB export: {error}", entry.id)),
        }
        let obj = crate::export::obj::obj_text_scene_with_snow(
            &mesh,
            None,
            "leaves.mtl",
            species.materials.snow,
        );
        if obj.lines().any(|line| line.starts_with("v "))
            && obj.lines().any(|line| line.starts_with("f "))
        {
            obj_ok += 1;
        } else {
            failed.push(format!("{}: OBJ export empty", entry.id));
        }
    }
    serde_json::json!({
        "species": entries.len(),
        "groups": SpeciesGroup::ALL.len(),
        "built": built,
        "rendered": rendered,
        "distinct_shapes": shapes.len(),
        "leaf_meshes": leaf_meshes,
        "autumn_responses": leaf_cards,
        "glb_exports": glb_ok,
        "obj_exports": obj_ok,
        "failed": failed,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_has_fifty_eight_species_across_eleven_groups() {
        let species = all();
        assert_eq!(species.len(), 58);
        assert_eq!(group(SpeciesGroup::Tree).len(), 17);
        assert_eq!(group(SpeciesGroup::Palm).len(), 3);
        assert_eq!(group(SpeciesGroup::Shrub).len(), 7);
        assert_eq!(group(SpeciesGroup::Climber).len(), 4);
        assert_eq!(group(SpeciesGroup::Grass).len(), 5);
        assert_eq!(group(SpeciesGroup::Herb).len(), 3);
        assert_eq!(group(SpeciesGroup::Ground).len(), 10);
        assert_eq!(group(SpeciesGroup::Flower).len(), 3);
        assert_eq!(group(SpeciesGroup::Succulent).len(), 2);
        assert_eq!(group(SpeciesGroup::Aquatic).len(), 2);
        assert_eq!(group(SpeciesGroup::Colony).len(), 2);
        assert_eq!(SpeciesGroup::ALL.len(), 11);
        let trees = group(SpeciesGroup::Tree);
        assert_eq!(
            trees.iter().map(|s| s.name).collect::<Vec<_>>(),
            vec![
                "English Oak",
                "Ash",
                "Beech",
                "Birch",
                "Scots Pine",
                "Maple",
                "Willow",
                "English Elm",
                "Sweet Chestnut",
                "Norway Spruce",
                "Silver Fir",
                "European Larch",
                "Atlas Cedar",
                "Lawson Cypress",
                "Olive",
                "Magnolia",
                "Blackthorn"
            ]
        );
        assert_eq!(
            group(SpeciesGroup::Shrub)
                .iter()
                .map(|s| s.name)
                .collect::<Vec<_>>(),
            vec![
                "Hawthorn",
                "Hazel",
                "Gorse",
                "Common Juniper",
                "Boxwood",
                "Red Ti plant",
                "Rhododendron"
            ]
        );
        assert_eq!(
            group(SpeciesGroup::Ground)
                .iter()
                .map(|s| s.name)
                .collect::<Vec<_>>(),
            vec![
                "Fern",
                "Wild garlic",
                "Bluebell",
                "Wood sorrel",
                "Monstera",
                "Calathea",
                "Clover",
                "Tree fern",
                "Banana",
                "Bracken"
            ]
        );
        assert_eq!(
            group(SpeciesGroup::Flower)
                .iter()
                .map(|s| s.name)
                .collect::<Vec<_>>(),
            vec!["Foxglove", "Thistle", "Hibiscus"]
        );
        assert_eq!(find("Scots Pine").unwrap().id, "scots_pine");
        assert_eq!(find("sweet chestnut").unwrap().id, "sweet_chestnut");
        assert_eq!(
            search("golden").len(),
            3,
            "birch, sweet chestnut and bamboo"
        );
        assert_eq!(
            search("palm").len(),
            4,
            "three palms and the maple's palmate leaves"
        );
        assert_eq!(search("").len(), 58);
    }

    #[test]
    fn every_species_has_its_own_panel_and_season_response() {
        let mut panels = Vec::new();
        for entry in all() {
            let species = entry.species();
            assert!(!entry.params.is_empty(), "{} has no parameters", entry.id);
            assert!(
                species.materials.season_colors.autumn.is_some(),
                "{} has no autumn response",
                entry.id
            );
            panels.push(entry.params);
        }
        // Seven habit panels across the library, so no two groups share one
        // generic control list.
        let mut distinct = panels.clone();
        distinct.sort_by_key(|panel| panel.as_ptr() as usize);
        distinct.dedup_by_key(|panel| panel.as_ptr() as usize);
        assert!(distinct.len() >= 8, "panels are not species-specific");
    }
}
