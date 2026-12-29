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
    Shrub,
    Ground,
    Flower,
}

impl SpeciesGroup {
    pub const ALL: [SpeciesGroup; 4] = [
        SpeciesGroup::Tree,
        SpeciesGroup::Shrub,
        SpeciesGroup::Ground,
        SpeciesGroup::Flower,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SpeciesGroup::Tree => "Trees",
            SpeciesGroup::Shrub => "Shrubs",
            SpeciesGroup::Ground => "Grasses and ground",
            SpeciesGroup::Flower => "Flowers",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            SpeciesGroup::Tree => "tree",
            SpeciesGroup::Shrub => "shrub",
            SpeciesGroup::Ground => "ground",
            SpeciesGroup::Flower => "flower",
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
                PlantForm::Flower => (0.3, 3.0),
                PlantForm::Ground => (0.15, 1.2),
                PlantForm::Bush => (0.5, 4.0),
                PlantForm::Palm => (2.0, 16.0),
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
        ..Materials::default()
    }
}

fn file(
    name: &'static str,
    form: PlantForm,
    params: TreeParams,
    materials: Materials,
    lifespan: f32,
    growth_rate: f32,
    variation: Variation,
) -> SpeciesFile {
    let mut generator = params.clamped();
    generator.form = form;
    generator.seed = generator.seed.max(1);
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

/// Every library species, in family order: trees, shrubs, grasses and ground
/// plants, then flowers.
pub fn all() -> Vec<LibrarySpecies> {
    vec![
        LibrarySpecies {
            id: "oak",
            name: "English Oak",
            family: "Oak family · Fagaceae",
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
            id: "meadow_grass",
            name: "Meadow grass",
            family: "Grass family · Poaceae",
            group: SpeciesGroup::Ground,
            summary: "Tuft of fine arching blades with seed heads, light enough to scatter by the hundred.",
            params: GRASS_PANEL,
            build: meadow_grass,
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
            id: "foxglove",
            name: "Foxglove",
            family: "Plantain family · Plantaginaceae",
            group: SpeciesGroup::Flower,
            summary: "Basal leaf rosette and a tall spike of purple-pink bell flowers.",
            params: FLOWER_PANEL,
            build: foxglove,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_has_fourteen_species_across_four_groups() {
        let species = all();
        assert_eq!(species.len(), 14);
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
                "Willow"
            ]
        );
        assert_eq!(
            group(SpeciesGroup::Shrub)
                .iter()
                .map(|s| s.name)
                .collect::<Vec<_>>(),
            vec!["Hawthorn", "Hazel", "Gorse"]
        );
        assert_eq!(
            group(SpeciesGroup::Ground)
                .iter()
                .map(|s| s.name)
                .collect::<Vec<_>>(),
            vec!["Meadow grass", "Fern", "Wild garlic"]
        );
        assert_eq!(
            group(SpeciesGroup::Flower)
                .iter()
                .map(|s| s.name)
                .collect::<Vec<_>>(),
            vec!["Foxglove"]
        );
        assert_eq!(find("Scots Pine").unwrap().id, "scots_pine");
        assert_eq!(search("golden").len(), 2);
        assert_eq!(search("").len(), 14);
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
        // Not one shared generic panel: at least four distinct panels exist.
        let mut distinct = panels.clone();
        distinct.sort_by_key(|panel| panel.as_ptr() as usize);
        distinct.dedup_by_key(|panel| panel.as_ptr() as usize);
        assert!(distinct.len() >= 4, "panels are not species-specific");
    }
}
