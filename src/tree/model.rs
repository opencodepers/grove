//! Parameters and materials for a Grove tree.

use serde::{Deserialize, Serialize};

/// Version written into every `.grove.json` scene file.
pub const SCENE_VERSION: u32 = 2;

/// Most branch levels above the trunk: limb, branch, bough, twig and fine
/// twig. A mature oak uses all five levels.
pub const MAX_BRANCH_LEVELS: u32 = 5;

/// How the leaves are built.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LeafKind {
    /// One flat card per leaf.
    #[default]
    Cards,
    /// Two cards at right angles, so the leaf has bulk from any side.
    Crossed,
    /// A small folded card: three segments with a bend.
    Mesh,
}

impl LeafKind {
    pub const ALL: [LeafKind; 3] = [LeafKind::Cards, LeafKind::Crossed, LeafKind::Mesh];

    pub fn label(self) -> &'static str {
        match self {
            LeafKind::Cards => "Cards",
            LeafKind::Crossed => "Crossed",
            LeafKind::Mesh => "Mesh",
        }
    }

    /// What the mesh looks like, in plain words. The Meshes page shows this.
    pub fn hint(self) -> &'static str {
        match self {
            LeafKind::Cards => "one flat card per leaf",
            LeafKind::Crossed => "two planes at right angles",
            LeafKind::Mesh => "a folded card with three segments",
        }
    }
}

/// The silhouette of a real leaf mesh.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LeafShapeKind {
    #[default]
    Oval,
    Heart,
    Maple,
    Needle,
    Fan,
    /// A rounded, lobed oak blade: fewer outline points, so a crown of oak
    /// leaves stays light at high leaf counts.
    Oak,
    /// A long pointed blade, widest below the middle. Olive, willow and
    /// bamboo carry it.
    Lance,
    /// A broad blade with a toothed edge, for elm and bramble.
    Sawtooth,
    /// A broad tropical blade with a drawn-out tip and a wavy edge: banana,
    /// elephant ear and calathea leaves use it.
    Broad,
    /// A split tropical blade: deep side notches cut toward the midrib, as on
    /// a monstera leaf.
    Split,
    /// A compound fern frond: a midrib with paired pinnae leaflets, built as
    /// its own mesh rather than one outline.
    Frond,
    /// A long palm blade with a strong midrib and split tips: areca and
    /// coconut palms use it.
    Palm,
}

impl LeafShapeKind {
    pub const ALL: [LeafShapeKind; 12] = [
        LeafShapeKind::Oval,
        LeafShapeKind::Heart,
        LeafShapeKind::Maple,
        LeafShapeKind::Needle,
        LeafShapeKind::Fan,
        LeafShapeKind::Oak,
        LeafShapeKind::Lance,
        LeafShapeKind::Sawtooth,
        LeafShapeKind::Broad,
        LeafShapeKind::Split,
        LeafShapeKind::Frond,
        LeafShapeKind::Palm,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LeafShapeKind::Oval => "Oval",
            LeafShapeKind::Heart => "Heart",
            LeafShapeKind::Maple => "Maple",
            LeafShapeKind::Needle => "Needle",
            LeafShapeKind::Fan => "Fan",
            LeafShapeKind::Oak => "Oak",
            LeafShapeKind::Lance => "Lance",
            LeafShapeKind::Sawtooth => "Sawtooth",
            LeafShapeKind::Broad => "Broad",
            LeafShapeKind::Split => "Split",
            LeafShapeKind::Frond => "Frond",
            LeafShapeKind::Palm => "Palm",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            LeafShapeKind::Oval => "oval",
            LeafShapeKind::Heart => "heart",
            LeafShapeKind::Maple => "maple",
            LeafShapeKind::Needle => "needle",
            LeafShapeKind::Fan => "fan",
            LeafShapeKind::Oak => "oak",
            LeafShapeKind::Lance => "lance",
            LeafShapeKind::Sawtooth => "sawtooth",
            LeafShapeKind::Broad => "broad",
            LeafShapeKind::Split => "split",
            LeafShapeKind::Frond => "frond",
            LeafShapeKind::Palm => "palm",
        }
    }

    /// Find a leaf shape by its id or label, ignoring case. `toothed` is a
    /// synonym for `sawtooth`.
    pub fn parse(name: &str) -> Option<Self> {
        let name = name.trim();
        if name.eq_ignore_ascii_case("toothed") {
            return Some(LeafShapeKind::Sawtooth);
        }
        Self::ALL.into_iter().find(|kind| {
            kind.id().eq_ignore_ascii_case(name) || kind.label().eq_ignore_ascii_case(name)
        })
    }

    pub fn hint(self) -> &'static str {
        match self {
            LeafShapeKind::Oval => "a smooth oval blade",
            LeafShapeKind::Heart => "a heart-shaped blade",
            LeafShapeKind::Maple => "a lobed maple blade",
            LeafShapeKind::Needle => "a long narrow needle",
            LeafShapeKind::Fan => "a broad fan blade",
            LeafShapeKind::Oak => "a rounded lobed oak blade",
            LeafShapeKind::Lance => "a long pointed lance blade",
            LeafShapeKind::Sawtooth => "a broad blade with a toothed edge",
            LeafShapeKind::Broad => "a broad tropical blade with a wavy edge",
            LeafShapeKind::Split => "a split monstera blade with deep notches",
            LeafShapeKind::Frond => "a compound fern frond with paired leaflets",
            LeafShapeKind::Palm => "a long palm blade with a split tip",
        }
    }
}

/// Whether a leaf is flat or folded along its midrib.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LeafForm {
    Flat,
    #[default]
    Folded,
}

impl LeafForm {
    pub const ALL: [LeafForm; 2] = [LeafForm::Flat, LeafForm::Folded];

    pub fn label(self) -> &'static str {
        match self {
            LeafForm::Flat => "Flat",
            LeafForm::Folded => "Folded",
        }
    }
}

/// What one leaf in the crown is built from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LeafPlacement {
    Card,
    Mesh,
    #[default]
    Mixed,
}

impl LeafPlacement {
    pub const ALL: [LeafPlacement; 3] = [
        LeafPlacement::Card,
        LeafPlacement::Mesh,
        LeafPlacement::Mixed,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LeafPlacement::Card => "Card",
            LeafPlacement::Mesh => "Mesh",
            LeafPlacement::Mixed => "Mixed",
        }
    }
}

/// Add a point on the curve at height `t`. The first point stays at height 0
/// and the last at height 1. Returns the index of the new point.
pub fn insert_point(curve: &mut Vec<[f32; 2]>, t: f32) -> Option<usize> {
    if curve.len() < 2 {
        return None;
    }
    let t = t.clamp(0.0, 1.0);
    // A point too close to an end would crowd it, so it is not added.
    if t <= curve[0][0] + 0.04 || t >= curve[curve.len() - 1][0] - 0.04 {
        return None;
    }
    let index = curve.iter().position(|point| point[0] > t)?;
    if index == 0 || index >= curve.len() {
        return None;
    }
    let value = curve_at(curve, t);
    curve.insert(index, [t, value]);
    Some(index)
}

/// Remove a middle point. The two ends stay, and a curve keeps at least two
/// points.
pub fn remove_point(curve: &mut Vec<[f32; 2]>, index: usize) -> bool {
    if curve.len() <= 2 || index == 0 || index + 1 >= curve.len() {
        return false;
    }
    curve.remove(index);
    true
}

/// Move one control point up or down and keep it inside the graph. Returns
/// true when the value moved.
pub fn nudge_point(curve: &mut [[f32; 2]], index: usize, delta: f32) -> bool {
    let Some(point) = curve.get_mut(index) else {
        return false;
    };
    let before = point[1];
    point[1] = (point[1] + delta).clamp(0.0, 1.0);
    (point[1] - before).abs() > f32::EPSILON
}

/// The text a control point shows on hover.
pub fn point_text(point: [f32; 2]) -> String {
    format!("height {:.2} · value {:.2}", point[0], point[1])
}

/// Read a curve of any length at `t`, clamped to 0..1.
pub fn curve_at(curve: &[[f32; 2]], t: f32) -> f32 {
    let Some(first) = curve.first() else {
        return 0.0;
    };
    let t = t.clamp(0.0, 1.0);
    for pair in curve.windows(2) {
        let [x0, y0] = pair[0];
        let [x1, y1] = pair[1];
        if t <= x1 || x1 <= x0 {
            let span = (x1 - x0).max(1e-4);
            let f = ((t - x0) / span).clamp(0.0, 1.0);
            return y0 + (y1 - y0) * f;
        }
    }
    curve.last().map_or(first[1], |point| point[1])
}

/// What kind of plant the generator builds. A tree uses the branch builder;
/// the other forms use their own builders in `forms.rs`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlantForm {
    /// The classic branching tree.
    #[default]
    Tree,
    /// A tuft of thin curved grass blades from one point.
    Grass,
    /// Arching fronds with small leaflets from a root point.
    Fern,
    /// A low multi-stem shrub with clustered foliage.
    Bush,
    /// A bare ringed trunk with long drooping fronds at the top.
    Palm,
    /// A woody multi-stem shrub with branching twigs and clustered leaves.
    Shrub,
    /// A low rosette of broad leaves and flower heads close to the ground.
    Ground,
    /// A flowering plant: a flower spike above basal leaves.
    Flower,
    /// A twining climber: leafy stems that wind up a support and trail out
    /// at the top.
    Climber,
    /// An herbaceous tuft: several slender stems with leaves and flower
    /// spikes, built by the tuft engine.
    Herb,
    /// A rosette: rings of leaves radiating from one crown, built by the
    /// rosette engine.
    Rosette,
    /// A segmented succulent or cactus with a fleshy ribbed body, built by
    /// the succulent engine.
    Succulent,
    /// A tendril vine with a twisting stem and hanging clusters, built by
    /// the vine engine.
    Vine,
    /// A rhizome or stolon spreader with a horizontal runner and spaced
    /// shoots, built by the rhizome engine.
    Rhizome,
    /// An aquatic or wetland plant with floating pads or emergent stalks,
    /// built by the aquatic engine.
    Aquatic,
    /// A colony of mosses or lichens: many small shoots or lobes across a
    /// low mound, built by the colony engine.
    Colony,
}

impl PlantForm {
    pub const ALL: [PlantForm; 16] = [
        PlantForm::Tree,
        PlantForm::Grass,
        PlantForm::Fern,
        PlantForm::Bush,
        PlantForm::Palm,
        PlantForm::Shrub,
        PlantForm::Ground,
        PlantForm::Flower,
        PlantForm::Climber,
        PlantForm::Herb,
        PlantForm::Rosette,
        PlantForm::Succulent,
        PlantForm::Vine,
        PlantForm::Rhizome,
        PlantForm::Aquatic,
        PlantForm::Colony,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PlantForm::Tree => "Tree",
            PlantForm::Grass => "Grass tuft",
            PlantForm::Fern => "Fern",
            PlantForm::Bush => "Bush",
            PlantForm::Palm => "Palm",
            PlantForm::Shrub => "Shrub",
            PlantForm::Ground => "Ground plant",
            PlantForm::Flower => "Flower",
            PlantForm::Climber => "Climber",
            PlantForm::Herb => "Herb tuft",
            PlantForm::Rosette => "Rosette",
            PlantForm::Succulent => "Succulent or cactus",
            PlantForm::Vine => "Vine",
            PlantForm::Rhizome => "Rhizome spreader",
            PlantForm::Aquatic => "Aquatic plant",
            PlantForm::Colony => "Moss or lichen colony",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            PlantForm::Tree => "tree",
            PlantForm::Grass => "grass",
            PlantForm::Fern => "fern",
            PlantForm::Bush => "bush",
            PlantForm::Palm => "palm",
            PlantForm::Shrub => "shrub",
            PlantForm::Ground => "ground",
            PlantForm::Flower => "flower",
            PlantForm::Climber => "climber",
            PlantForm::Herb => "herb",
            PlantForm::Rosette => "rosette",
            PlantForm::Succulent => "succulent",
            PlantForm::Vine => "vine",
            PlantForm::Rhizome => "rhizome",
            PlantForm::Aquatic => "aquatic",
            PlantForm::Colony => "colony",
        }
    }

    /// Parse a form id or label, for review URLs, CLI flags and tests.
    pub fn parse(value: &str) -> Option<Self> {
        let wanted = value.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        Self::ALL.into_iter().find(|form| {
            form.id() == wanted
                || form.label().to_ascii_lowercase().replace([' ', '-'], "_") == wanted
        })
    }

    pub fn hint(self) -> &'static str {
        match self {
            PlantForm::Tree => "Branches, leaves and zones from the tree builder.",
            PlantForm::Grass => {
                "Many thin curved blades from one point. Zones, pruning and knots do not apply."
            }
            PlantForm::Fern => {
                "Arching fronds with small leaflets from one root. Zones, pruning and knots do not apply."
            }
            PlantForm::Bush => {
                "A low clump of stems with clustered leaves and no single trunk. Tree branches and knots do not apply."
            }
            PlantForm::Palm => {
                "A bare ringed trunk with a crown of long drooping fronds. Tree branches and knots do not apply."
            }
            PlantForm::Shrub => {
                "Several woody stems with side twigs and clustered leaves. Tree zones, pruning and knots do not apply."
            }
            PlantForm::Ground => {
                "A low rosette of broad leaves with flower heads close to the ground. Tree branches and knots do not apply."
            }
            PlantForm::Flower => {
                "A flower spike above basal leaves, built from stems, ribbons and petal cards. Tree branches do not apply."
            }
            PlantForm::Climber => {
                "Leafy twining stems that wind up a support and trail out at the top, with side shoots and real leaf meshes."
            }
            PlantForm::Herb => {
                "Slender herbaceous stems with narrow leaves and flower spikes, built by the tuft engine."
            }
            PlantForm::Rosette => {
                "Rings of leaves radiating from one low crown with central flower stalks, built by the rosette engine."
            }
            PlantForm::Succulent => {
                "A fleshy ribbed body with arms or thick leaves and spines, built by the succulent engine."
            }
            PlantForm::Vine => {
                "A twisting vine stem with tendrils and hanging clusters, built by the vine engine."
            }
            PlantForm::Rhizome => {
                "A horizontal rhizome runner with spaced upright shoots and leaves, built by the rhizome engine."
            }
            PlantForm::Aquatic => {
                "Floating pads or upright wetland stalks with emergent leaves and flowers, built by the aquatic engine."
            }
            PlantForm::Colony => {
                "A low mound covered in many small shoots or crust lobes, built by the colony engine."
            }
        }
    }

    pub fn is_tree(self) -> bool {
        self == PlantForm::Tree
    }

    /// True for the forms built by the classic branch generator.
    pub fn is_branching_tree(self) -> bool {
        self == PlantForm::Tree
    }

    /// True for shrubs and trees, which carry woody stems and bark.
    pub fn is_woody(self) -> bool {
        matches!(
            self,
            PlantForm::Tree
                | PlantForm::Shrub
                | PlantForm::Bush
                | PlantForm::Palm
                | PlantForm::Climber
        )
    }
}

/// One root generator: how many roots it makes, the angle away from the
/// surface, the tip taper, the spread radius and the depth.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RootGen {
    /// Number of roots this generator makes. For fine roots it is the number
    /// of fine roots on each tap or lateral root.
    pub count: u32,
    /// Angle away from the root's start direction, in degrees. 0 is straight
    /// down for the tap root and horizontal for the lateral roots.
    pub angle: f32,
    /// Tip radius as a fraction of the base radius, 0.05 to 0.95.
    pub taper: f32,
    /// Reach of the root away from the trunk, in meters.
    pub spread: f32,
    /// How deep the root reaches below the trunk base, in meters.
    pub depth: f32,
}

impl Default for RootGen {
    fn default() -> Self {
        Self {
            count: 1,
            angle: 45.0,
            taper: 0.4,
            spread: 1.0,
            depth: 1.0,
        }
    }
}

impl RootGen {
    pub fn clamped(&self) -> Self {
        let count = self.count.min(16);
        Self {
            count,
            angle: if self.angle.is_finite() {
                self.angle.clamp(0.0, 90.0)
            } else {
                45.0
            },
            taper: if self.taper.is_finite() {
                self.taper.clamp(0.05, 0.95)
            } else {
                0.4
            },
            spread: if self.spread.is_finite() {
                self.spread.clamp(0.05, 12.0)
            } else {
                1.0
            },
            depth: if self.depth.is_finite() {
                self.depth.clamp(0.05, 8.0)
            } else {
                1.0
            },
        }
    }
}

/// A ground obstacle the roots bend around. The cylinder stands at `center`
/// on the ground, has `radius` across and reaches `height` metres below the
/// ground. A deeper obstacle turns more roots away; a shallow one lets the
/// deepest roots pass under it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RootObstacle {
    /// Centre on the ground plane, `[x, z]` in metres.
    pub center: [f32; 2],
    /// Radius in metres.
    pub radius: f32,
    /// Height in metres below the ground.
    pub height: f32,
}

impl Default for RootObstacle {
    fn default() -> Self {
        Self {
            center: [0.0, 0.0],
            radius: 0.5,
            height: 1.0,
        }
    }
}

impl RootObstacle {
    pub fn clamped(&self) -> Self {
        let finite = |value: f32, fallback: f32| {
            if value.is_finite() { value } else { fallback }
        };
        Self {
            center: [
                finite(self.center[0], 0.0).clamp(-100.0, 100.0),
                finite(self.center[1], 0.0).clamp(-100.0, 100.0),
            ],
            radius: finite(self.radius, 0.5).clamp(0.05, 20.0),
            height: finite(self.height, 1.0).clamp(0.0, 12.0),
        }
    }
}

/// Procedural roots: a tap root, lateral roots and fine roots. Off by default,
/// so a tree without roots is exactly the classic tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Roots {
    pub on: bool,
    /// Branching levels beyond the tap and lateral roots. 0 grows no fine
    /// roots, 1 adds fine roots, and each further level adds a finer
    /// generation with the next child's length ratio.
    pub levels: u32,
    /// Reach of the root system around the trunk, in metres. Every
    /// generator's spread is scaled around the default 2.6 m.
    pub spread: f32,
    /// Depth of the root system, in metres. Every generator's depth is
    /// scaled around the default 2.4 m.
    pub depth: f32,
    /// Spread angle of the root tips and the lateral root ring, in degrees.
    /// 0 keeps every root on its own line; larger values fan the roots out.
    pub spread_angle: f32,
    /// Length of a child root as a fraction of its parent.
    pub length_ratio: f32,
    /// Ground plane depth: no root goes deeper than this below the trunk
    /// base, in metres.
    pub ground_depth: f32,
    /// Ground obstacles the roots bend around.
    pub obstacles: Vec<RootObstacle>,
    pub tap: RootGen,
    pub lateral: RootGen,
    pub fine: RootGen,
}

impl Default for Roots {
    fn default() -> Self {
        Self {
            on: false,
            levels: 1,
            spread: 2.6,
            depth: 2.4,
            spread_angle: 12.0,
            length_ratio: 0.55,
            ground_depth: 4.0,
            obstacles: Vec::new(),
            tap: RootGen {
                count: 1,
                angle: 82.0,
                taper: 0.35,
                spread: 0.18,
                depth: 2.4,
            },
            lateral: RootGen {
                count: 6,
                angle: 68.0,
                taper: 0.3,
                spread: 2.6,
                depth: 1.0,
            },
            fine: RootGen {
                count: 3,
                angle: 38.0,
                taper: 0.55,
                spread: 0.9,
                depth: 0.45,
            },
        }
    }
}

impl Roots {
    pub fn clamped(&self) -> Self {
        let finite = |value: f32, fallback: f32| {
            if value.is_finite() { value } else { fallback }
        };
        Self {
            on: self.on,
            levels: self.levels.min(3),
            spread: finite(self.spread, 2.6).clamp(0.05, 12.0),
            depth: finite(self.depth, 2.4).clamp(0.05, 8.0),
            spread_angle: finite(self.spread_angle, 12.0).clamp(0.0, 90.0),
            length_ratio: finite(self.length_ratio, 0.55).clamp(0.15, 0.95),
            ground_depth: finite(self.ground_depth, 4.0).clamp(0.1, 12.0),
            obstacles: self
                .obstacles
                .iter()
                .take(32)
                .map(RootObstacle::clamped)
                .collect(),
            tap: RootGen {
                count: self.tap.count.min(2),
                ..self.tap.clamped()
            },
            lateral: RootGen {
                count: self.lateral.count.min(16),
                ..self.lateral.clamped()
            },
            fine: RootGen {
                count: self.fine.count.min(6),
                ..self.fine.clamped()
            },
        }
    }

    /// True when at least one generator can write a root.
    pub fn is_active(&self) -> bool {
        self.on && (self.tap.count > 0 || self.lateral.count > 0)
    }
}

/// Everything the generator needs. Distances are in meters, angles in degrees.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TreeParams {
    /// The plant form this generator builds. Defaults to a tree.
    #[serde(default)]
    pub form: PlantForm,
    /// A named plant builder that replaces the generic form: `monstera`,
    /// `calathea`, `banana`, `areca_palm`, `tree_fern`, `red_ti`, `hibiscus`
    /// or `clover`. Empty keeps the form's own builder.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub species_builder: String,
    /// Seed for the random shape variation. The same seed makes the same tree.
    pub seed: u64,
    /// Height of the trunk, in meters.
    pub trunk_height: f32,
    /// Radius of the trunk at the ground, in meters.
    pub base_radius: f32,
    /// Radius at the top of the trunk, as a fraction of `base_radius`.
    pub taper: f32,
    /// Root flare multiplier at the base of the trunk. 1 keeps the classic
    /// flare; older trees carry more, seedlings less. Growth stages set it.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub root_flare: f32,
    /// Sideways bend of the trunk. -1 bends one way, 1 the other.
    pub curve: f32,
    /// Tilt of the whole trunk away from vertical, in degrees.
    pub lean_degrees: f32,
    /// Number of trunks that grow from the ground. More than one makes a clump.
    pub stems: u32,
    /// How many branches grow from each trunk.
    pub branch_count: u32,
    /// Height fraction of the trunk where branching starts.
    pub branch_start: f32,
    /// Angle between a parent and its child branches, in degrees.
    pub split_angle: f32,
    /// How far branches spread sideways and how irregular they are. 0 is regular.
    pub spread: f32,
    /// How many children each branch splits into.
    pub children_per_split: u32,
    /// Length of a child branch as a fraction of its parent.
    pub length_ratio: f32,
    /// Number of branch levels above the trunk. Level 1 are the main limbs;
    /// the last level are the twigs that carry the leaves.
    pub levels: u32,
    /// Shorten branches near the top of the crown. 0 keeps all lengths equal.
    pub crown_taper: f32,
    /// Bend branches down as they grow out. 0 is straight, 1 is a deep arch.
    pub branch_droop: f32,
    /// Extra twists and kinks in the trunk and branches. 0 is smooth.
    pub gnarl: f32,
    /// Number of leaf cards on the outer branches. 0 makes a bare tree.
    pub leaf_density: f32,
    /// Length of one leaf card, in meters.
    pub leaf_size: f32,
    /// Width of a leaf card as a fraction of its length. 1 is square.
    pub leaf_aspect: f32,
    /// How the leaf cards are built.
    #[serde(default)]
    pub leaf_kind: LeafKind,
    /// Cards written for each leaf mesh, for the Cards kind. 1 to 4.
    #[serde(default = "default_leaf_cards")]
    pub leaf_cards: u32,
    /// The fold along the middle of a leaf card, in degrees. 0 is flat.
    #[serde(default)]
    pub leaf_fold_degrees: f32,
    /// Card width and height, as a fraction of `leaf_size`.
    #[serde(default = "one")]
    pub leaf_card_width: f32,
    #[serde(default = "one")]
    pub leaf_card_height: f32,
    /// The gap between the front and the back face of a leaf card, in metres.
    /// 0 writes one face.
    #[serde(default)]
    pub leaf_back_spacing: f32,
    /// The silhouette of a real leaf mesh.
    #[serde(default)]
    pub leaf_shape_kind: LeafShapeKind,
    /// Flat or folded along the midrib.
    #[serde(default)]
    pub leaf_form: LeafForm,
    /// Front-to-back thickness of a real leaf mesh, in metres. 0 is flat.
    #[serde(default)]
    pub leaf_thickness: f32,
    /// Stem length as a fraction of the leaf length. 0 writes no stem.
    #[serde(default = "default_leaf_stem")]
    pub leaf_stem: f32,
    /// Roll variation half-range, in degrees.
    #[serde(default = "default_leaf_roll")]
    pub leaf_roll_degrees: f32,
    /// Pitch variation half-range, in degrees.
    #[serde(default = "default_leaf_pitch")]
    pub leaf_pitch_degrees: f32,
    /// Scale variation half-range. 0.2 gives 0.8..1.2.
    #[serde(default = "default_leaf_scale")]
    pub leaf_scale_variation: f32,
    /// Colour tint variation half-range. 0.15 gives 0.85..1.15.
    #[serde(default = "default_leaf_tint")]
    pub leaf_tint_amount: f32,
    /// What one leaf in the crown is built from.
    #[serde(default)]
    pub leaf_placement: LeafPlacement,
    /// Leaves per metre of the last branch segments.
    #[serde(default = "default_leaf_count")]
    pub leaf_count_per_meter: f32,
    /// Extra distance from the branch axis, in metres.
    #[serde(default)]
    pub leaf_offset: f32,
    /// How far the leaves spread out from the branch and open to the sky.
    /// 0 keeps them close to the branch; 1 spreads them widest.
    #[serde(default)]
    pub leaf_spread: f32,
    /// Fraction of leaves left out inside a cluster so branches and twigs show
    /// through the gaps. 0 keeps every leaf, as before.
    #[serde(default)]
    pub leaf_gap: f32,
    /// Leaf curl along the midrib, 0 to 1. 0 is a straight blade.
    #[serde(default = "default_leaf_curl")]
    pub leaf_curl: f32,
    /// Leaf cup across the blade, 0 to 1. 0 is a flat cross-section.
    #[serde(default = "default_leaf_cup")]
    pub leaf_cup: f32,
    /// Per-leaf twist half-range about the midrib, in degrees.
    #[serde(default = "default_leaf_twist")]
    pub leaf_twist_degrees: f32,
    /// Plant fill, 0 to 1: more twig branching and smaller, denser leaves so
    /// shrubs close their bare twig gaps.
    #[serde(default = "default_leaf_fill")]
    pub leaf_fill: f32,
    /// Crown variance, 0 to 1: crown shape, leaf clumping and branch spread
    /// differ with the seed, so two plants of one species do not match.
    #[serde(default = "default_crown_variance")]
    pub crown_variance: f32,
    /// Real vein geometry on every leaf card at LOD 0 and LOD 1, in metres:
    /// the raised midrib ridge and secondary vein strips stand this far above
    /// the blade. 0 turns the geometry off; LOD 2 and above always omit it.
    #[serde(default = "default_leaf_vein_relief")]
    pub leaf_vein_relief: f32,
    /// Bark relief height in metres: trunk and branch tubes move their skin
    /// along the normal from the bark depth pattern by up to this height.
    /// 0 keeps smooth tubes; the shader grain still draws on top.
    #[serde(default = "default_bark_relief_height")]
    pub bark_relief_height: f32,
    /// Bark subdivision amount, 1 to 4: extra vertices around and along the
    /// trunk and branches so the bark relief has vertices to move.
    #[serde(default = "default_bark_relief_subdiv")]
    pub bark_relief_subdiv: u32,
    /// Evergreen plants keep their leaves and needle colour through winter
    /// and hold snow on top instead of dropping bare.
    #[serde(default)]
    pub evergreen: bool,
    /// Colour multiplier for the petal cards of ground plants and flowers.
    /// The leaf material times this tint gives the blossom colour: white
    /// wild garlic, violet bluebell, pink foxglove or purple thistle.
    #[serde(default = "default_flower_tint")]
    pub flower_tint: [f32; 3],
    /// Displacements baked into the mesh, in the order they were baked. The
    /// generator moves the vertices by them after it builds the tree.
    #[serde(default)]
    pub displacement_bakes: Vec<DisplacementBake>,
    /// Bend along the trunk: control points (height 0..1, bend 0..1). Any
    /// number of points from two up. An older three-point curve loads as it is.
    /// `None` follows `curve` with the classic square bend.
    #[serde(default)]
    pub bend_curve: Option<Vec<[f32; 2]>>,
    /// Trunk taper: control points (height 0..1, radius fraction 0..1).
    /// `None` follows `taper`.
    #[serde(default)]
    pub taper_curve: Option<Vec<[f32; 2]>>,
    /// A taper curve for each branch level, from the base of the branch to its
    /// tip. Index 0 is level 1. An empty or `None` entry keeps the classic
    /// narrowing.
    #[serde(default)]
    pub level_curves: Vec<Option<Vec<[f32; 2]>>>,
    /// A bend curve for each branch level, from the base of the branch to its
    /// tip. Index 0 is level 1. `None` keeps the branch straight as before.
    #[serde(default)]
    pub level_bend_curves: Vec<Option<Vec<[f32; 2]>>>,
    /// Sides of the bark tubes.
    pub radial_segments: u32,
    /// Segments along each branch.
    pub segments_per_branch: u32,
    /// Per-level branch settings. `None` means that level uses the shared
    /// values above, so older scenes and the presets keep their shape.
    #[serde(default)]
    pub level_overrides: Vec<Option<LevelParams>>,
    /// Build the leaf triangles. Off leaves the branches bare.
    #[serde(default = "default_leaf_mesh")]
    pub leaf_mesh: bool,
    /// How the bark tubes are closed at their ends.
    #[serde(default)]
    pub cap: CapStyle,
    /// Screen height fractions where LOD 1, 2 and 3 take over.
    #[serde(default = "default_lod_switch")]
    pub lod_switch: [f32; 3],
    /// Number of billboard planes, 1 to 3.
    #[serde(default = "default_planes")]
    pub billboard_planes: u32,
    /// Whether the tree casts a shadow in the engine.
    #[serde(default = "default_true")]
    pub cast_shadow: bool,
    /// The generation zones: the trunk, each branch level and the leaves.
    #[serde(default)]
    pub zones: Vec<crate::tree::zones::Zone>,
    /// Bend, twist and gravity, applied to the whole tree in the build.
    #[serde(default)]
    pub forces: crate::tree::zones::Forces,
    /// Pruning removes growth below a height or under a radius.
    #[serde(default)]
    pub prune: crate::tree::zones::Prune,
    /// Knots add a stub where a branch was pruned.
    #[serde(default)]
    pub knots: crate::tree::zones::Knots,
    /// Procedural habit controls: gravity droop, wind-swept lean and the
    /// clipped form (pollard, hedge, ball, cone or cube). Default keeps the
    /// plant unchanged.
    #[serde(default, skip_serializing_if = "crate::tree::habit::Habit::is_default")]
    pub habit: crate::tree::habit::Habit,
    /// Hand-placed branch and leaf-cluster overrides. Empty for a plant with
    /// no hand edits, and skipped in saved files then.
    #[serde(
        default,
        skip_serializing_if = "crate::tree::overrides::BranchOverrides::is_empty"
    )]
    pub overrides: crate::tree::overrides::BranchOverrides,
    /// A drawn leaf outline from the leaf-mesh editor. When set and usable,
    /// every real leaf mesh of this plant is built from it instead of the
    /// built-in shape. Saved in scenes, species and presets; skipped when
    /// unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_leaf: Option<crate::tree::leaf_shape::CustomLeafShape>,
    /// Procedural roots under the trunk. Off leaves the tree unchanged.
    #[serde(default)]
    pub roots: Roots,
    /// Sculpt strokes on the bark mesh: brush dabs in world space, applied in
    /// order after the plant is built. Empty keeps the generated shape.
    #[serde(default, skip_serializing_if = "crate::tree::sculpt::Sculpt::is_empty")]
    pub sculpt: crate::tree::sculpt::Sculpt,
    /// Environment-aware growth: terrain, light and branch obstacles. Off by
    /// default, so every older scene builds exactly as before.
    #[serde(default)]
    pub environment: crate::tree::environment::Environment,
    /// Where the plant stands on the ground plane, `[x, z]` in metres, for
    /// the forest and other callers that build a tree at a world position.
    /// Runtime only: it is not saved and the single tree stands at the origin.
    #[serde(skip)]
    pub place: [f32; 2],
    /// Snow load: bends branches and leaf cards down from the season's snow
    /// amount under weight. Off by default.
    #[serde(
        default,
        skip_serializing_if = "crate::tree::snow::SnowLoad::is_default"
    )]
    pub snow: crate::tree::snow::SnowLoad,
    /// Effective snow weight of the current season, 0 in summer and 0 when the
    /// load is off. Runtime only, filled by the season step.
    #[serde(skip)]
    pub snow_weight: f32,
    /// Extra organ modules from the composable organ library. Each module
    /// attaches to compatible graph axes and adds its own real geometry.
    /// Empty keeps every plant unchanged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub organs: Vec<crate::tree::organs::OrganModule>,
}

fn default_lod_switch() -> [f32; 3] {
    [0.6, 0.3, 0.12]
}

fn default_planes() -> u32 {
    2
}

fn default_true() -> bool {
    true
}

/// How a bark tube ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CapStyle {
    /// Open tube, no cap.
    None,
    /// A flat disc at each end.
    #[default]
    Flat,
    /// A short dome over the flat cap.
    Rounded,
}

impl CapStyle {
    pub const ALL: [CapStyle; 3] = [CapStyle::None, CapStyle::Flat, CapStyle::Rounded];

    pub fn label(self) -> &'static str {
        match self {
            CapStyle::None => "None",
            CapStyle::Flat => "Flat",
            CapStyle::Rounded => "Rounded",
        }
    }
}

/// The settings that belong to one branch level.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelParams {
    /// Children each branch of this level splits into.
    pub count: u32,
    /// Angle between a parent and its children, in degrees.
    pub angle: f32,
    /// Length of a child as a fraction of its parent.
    pub length: f32,
    /// Shorten branches near the top of the crown.
    pub taper: f32,
}

impl Default for LevelParams {
    fn default() -> Self {
        Self {
            count: 2,
            angle: 42.0,
            length: 0.62,
            taper: 0.2,
        }
    }
}

fn default_leaf_mesh() -> bool {
    true
}

fn default_leaf_cards() -> u32 {
    1
}

fn default_leaf_stem() -> f32 {
    0.15
}

fn default_leaf_roll() -> f32 {
    25.0
}

fn default_leaf_pitch() -> f32 {
    15.0
}

fn default_leaf_scale() -> f32 {
    0.2
}

fn default_leaf_tint() -> f32 {
    0.15
}

fn default_flower_tint() -> [f32; 3] {
    [1.75, 0.58, 2.25]
}

fn default_leaf_count() -> f32 {
    56.0
}

fn default_leaf_curl() -> f32 {
    0.5
}

fn default_leaf_cup() -> f32 {
    0.35
}

fn default_leaf_twist() -> f32 {
    16.0
}

fn default_leaf_fill() -> f32 {
    0.35
}

fn default_crown_variance() -> f32 {
    0.55
}

fn default_leaf_vein_relief() -> f32 {
    0.002
}

fn default_bark_relief_height() -> f32 {
    0.02
}

fn default_bark_relief_subdiv() -> u32 {
    2
}

/// One displacement baked into a mesh: a direction, a strength and what it
/// moves. The bake is a second pass, so it keeps the tree shape as it was when
/// the button was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DisplacementBake {
    pub target: crate::tree::studio::DisplacementTarget,
    pub direction: [f32; 3],
    pub strength: f32,
}

impl Default for TreeParams {
    fn default() -> Self {
        Self {
            form: PlantForm::Tree,
            species_builder: String::new(),
            leaf_kind: LeafKind::Cards,
            leaf_cards: 1,
            leaf_fold_degrees: 0.0,
            leaf_card_width: 1.0,
            leaf_card_height: 1.0,
            leaf_back_spacing: 0.0,
            leaf_shape_kind: LeafShapeKind::Oval,
            leaf_form: LeafForm::Folded,
            leaf_thickness: 0.0,
            leaf_stem: 0.15,
            leaf_roll_degrees: 25.0,
            leaf_pitch_degrees: 15.0,
            leaf_scale_variation: 0.2,
            leaf_tint_amount: 0.15,
            leaf_placement: LeafPlacement::Mixed,
            leaf_count_per_meter: 56.0,
            leaf_offset: 0.0,
            leaf_spread: 0.0,
            leaf_gap: 0.0,
            leaf_curl: 0.5,
            leaf_cup: 0.35,
            leaf_twist_degrees: 16.0,
            leaf_fill: 0.35,
            crown_variance: 0.55,
            leaf_vein_relief: 0.002,
            bark_relief_height: 0.02,
            bark_relief_subdiv: 2,
            evergreen: false,
            flower_tint: default_flower_tint(),
            displacement_bakes: Vec::new(),
            bend_curve: None,
            taper_curve: None,
            level_curves: Vec::new(),
            level_bend_curves: Vec::new(),
            seed: 2026,
            trunk_height: 8.0,
            base_radius: 0.35,
            taper: 0.18,
            root_flare: 1.0,
            curve: 0.15,
            lean_degrees: 2.0,
            stems: 1,
            branch_count: 12,
            branch_start: 0.26,
            split_angle: 42.0,
            spread: 0.45,
            children_per_split: 2,
            length_ratio: 0.62,
            levels: 4,
            crown_taper: 0.2,
            branch_droop: 0.2,
            gnarl: 0.25,
            leaf_density: 0.8,
            leaf_size: 0.16,
            leaf_aspect: 0.85,
            radial_segments: 7,
            segments_per_branch: 5,
            level_overrides: Vec::new(),
            leaf_mesh: true,
            cap: CapStyle::Flat,
            lod_switch: [0.6, 0.3, 0.12],
            billboard_planes: 2,
            cast_shadow: true,
            zones: Vec::new(),
            forces: crate::tree::zones::Forces::default(),
            prune: crate::tree::zones::Prune::default(),
            knots: crate::tree::zones::Knots::default(),
            habit: crate::tree::habit::Habit::default(),
            overrides: crate::tree::overrides::BranchOverrides::default(),
            custom_leaf: None,
            roots: Roots::default(),
            sculpt: crate::tree::sculpt::Sculpt::default(),
            environment: crate::tree::environment::Environment::default(),
            place: [0.0, 0.0],
            snow: crate::tree::snow::SnowLoad::default(),
            snow_weight: 0.0,
            organs: Vec::new(),
        }
    }
}

impl TreeParams {
    /// Keep every value inside the ranges the sliders allow.
    ///
    /// This protects the generator from hand-edited scene files as well as from
    /// values that arrive from a loaded file with a different version.
    pub fn clamped(&self) -> Self {
        let mut p = self.clone();
        p.trunk_height = p.trunk_height.clamp(1.0, 40.0);
        p.base_radius = p.base_radius.clamp(0.02, 2.0);
        p.taper = p.taper.clamp(0.02, 1.0);
        p.root_flare = if p.root_flare.is_finite() {
            p.root_flare.clamp(0.0, 6.0)
        } else {
            1.0
        };
        p.curve = p.curve.clamp(-1.0, 1.0);
        p.lean_degrees = p.lean_degrees.clamp(-45.0, 45.0);
        p.stems = p.stems.clamp(1, 5);
        p.branch_count = p.branch_count.min(24);
        p.branch_start = p.branch_start.clamp(0.05, 0.95);
        p.split_angle = p.split_angle.clamp(5.0, 85.0);
        p.spread = p.spread.clamp(0.0, 1.0);
        p.children_per_split = p.children_per_split.min(3);
        p.length_ratio = p.length_ratio.clamp(0.3, 0.9);
        p.levels = p.levels.clamp(0, MAX_BRANCH_LEVELS);
        p.crown_taper = p.crown_taper.clamp(0.0, 1.0);
        p.branch_droop = p.branch_droop.clamp(0.0, 1.0);
        p.gnarl = p.gnarl.clamp(0.0, 1.0);
        p.leaf_density = p.leaf_density.clamp(0.0, 1.0);
        if p.flower_tint.iter().any(|c| !c.is_finite() || *c < 0.0) {
            p.flower_tint = default_flower_tint();
        }
        p.flower_tint = p.flower_tint.map(|c| c.clamp(0.0, 4.0));
        p.leaf_size = p.leaf_size.clamp(0.05, 2.0);
        p.leaf_aspect = p.leaf_aspect.clamp(0.05, 1.0);
        p.leaf_curl = if p.leaf_curl.is_finite() {
            p.leaf_curl.clamp(0.0, 1.0)
        } else {
            default_leaf_curl()
        };
        p.leaf_cup = if p.leaf_cup.is_finite() {
            p.leaf_cup.clamp(0.0, 1.0)
        } else {
            default_leaf_cup()
        };
        p.leaf_twist_degrees = if p.leaf_twist_degrees.is_finite() {
            p.leaf_twist_degrees.clamp(0.0, 90.0)
        } else {
            default_leaf_twist()
        };
        p.leaf_fill = if p.leaf_fill.is_finite() {
            p.leaf_fill.clamp(0.0, 1.0)
        } else {
            default_leaf_fill()
        };
        p.crown_variance = if p.crown_variance.is_finite() {
            p.crown_variance.clamp(0.0, 1.0)
        } else {
            default_crown_variance()
        };
        p.leaf_vein_relief = if p.leaf_vein_relief.is_finite() {
            p.leaf_vein_relief.clamp(0.0, 0.01)
        } else {
            default_leaf_vein_relief()
        };
        p.bark_relief_height = if p.bark_relief_height.is_finite() {
            p.bark_relief_height.clamp(0.0, 0.08)
        } else {
            default_bark_relief_height()
        };
        p.bark_relief_subdiv = p.bark_relief_subdiv.clamp(1, 4);
        p.forces.bend.strength = p.forces.bend.strength.clamp(-4.0, 4.0);
        p.forces.twist.strength = p.forces.twist.strength.clamp(-90.0, 90.0);
        p.forces.gravity.strength = p.forces.gravity.strength.clamp(0.0, 2.0);
        p.prune.height = p.prune.height.clamp(0.0, 30.0);
        p.prune.radius = p.prune.radius.clamp(0.0, 1.0);
        p.knots.size = p.knots.size.clamp(0.02, 0.6);
        p.habit = std::mem::take(&mut p.habit).clamped();
        for entry in &mut p.overrides.entries {
            let taken = std::mem::take(entry);
            *entry = taken.sanitized();
        }
        p.overrides.prune_inactive();
        p.roots = p.roots.clamped();
        for zone in p.zones.iter_mut() {
            zone.properties.height = zone.properties.height.clamp(1.0, 40.0);
            zone.properties.radius = zone.properties.radius.clamp(0.02, 2.0);
            zone.properties.taper = zone.properties.taper.clamp(0.02, 1.0);
            zone.properties.curve = zone.properties.curve.clamp(-1.0, 1.0);
            zone.properties.lean = zone.properties.lean.clamp(-45.0, 45.0);
            zone.properties.count = zone.properties.count.clamp(1, 3);
            zone.properties.angle = zone.properties.angle.clamp(5.0, 85.0);
            zone.properties.length = zone.properties.length.clamp(0.3, 0.9);
            zone.properties.branch_taper = zone.properties.branch_taper.clamp(0.0, 1.0);
            zone.properties.spacing = zone.properties.spacing.clamp(0.0, 2.0);
            zone.properties.density = zone.properties.density.clamp(0.0, 1.0);
            zone.properties.leaf_size = zone.properties.leaf_size.clamp(0.05, 2.0);
            zone.properties.aspect = zone.properties.aspect.clamp(0.05, 1.0);
            zone.properties.sides = zone.properties.sides.clamp(3, 12);
            let segments = zone.segment_range();
            zone.properties.segments = zone
                .properties
                .segments
                .clamp(*segments.start(), *segments.end());
            zone.properties.lods = zone.properties.lods.min(4);
            zone.properties.wind_sway = if zone.properties.wind_sway.is_finite() {
                zone.properties.wind_sway.clamp(0.0, 1.0)
            } else {
                1.0
            };
            zone.properties.wind_flutter = if zone.properties.wind_flutter.is_finite() {
                zone.properties.wind_flutter.clamp(0.0, 1.0)
            } else {
                1.0
            };
            zone.properties.wind_phase = if zone.properties.wind_phase.is_finite() {
                zone.properties.wind_phase.clamp(-180.0, 180.0)
            } else {
                0.0
            };
        }
        p.leaf_cards = p.leaf_cards.clamp(1, 4);
        p.leaf_fold_degrees = p.leaf_fold_degrees.clamp(-90.0, 90.0);
        p.leaf_card_width = p.leaf_card_width.clamp(0.1, 4.0);
        p.leaf_card_height = p.leaf_card_height.clamp(0.1, 4.0);
        p.leaf_back_spacing = p.leaf_back_spacing.clamp(0.0, 0.2);
        p.leaf_thickness = p.leaf_thickness.clamp(0.0, 0.02);
        p.leaf_stem = p.leaf_stem.clamp(0.0, 1.0);
        p.leaf_roll_degrees = p.leaf_roll_degrees.clamp(0.0, 90.0);
        p.leaf_pitch_degrees = p.leaf_pitch_degrees.clamp(0.0, 90.0);
        p.leaf_scale_variation = p.leaf_scale_variation.clamp(0.0, 0.8);
        p.leaf_tint_amount = p.leaf_tint_amount.clamp(0.0, 0.6);
        p.leaf_count_per_meter = p.leaf_count_per_meter.clamp(0.0, 120.0);
        p.leaf_offset = p.leaf_offset.clamp(0.0, 0.5);
        p.leaf_spread = p.leaf_spread.clamp(0.0, 1.0);
        p.leaf_gap = if p.leaf_gap.is_finite() {
            p.leaf_gap.clamp(0.0, 0.6)
        } else {
            0.0
        };
        p.radial_segments = p.radial_segments.clamp(3, 12);
        p.segments_per_branch = p.segments_per_branch.clamp(2, 8);
        p.level_overrides.truncate(MAX_BRANCH_LEVELS as usize);
        p.level_bend_curves.truncate(MAX_BRANCH_LEVELS as usize);
        p.level_curves.truncate(MAX_BRANCH_LEVELS as usize);
        for level in p.level_overrides.iter_mut().flatten() {
            level.count = level.count.min(3);
            level.angle = level.angle.clamp(5.0, 85.0);
            level.length = level.length.clamp(0.3, 0.9);
            level.taper = level.taper.clamp(0.0, 1.0);
        }
        p.custom_leaf = p.custom_leaf.take().and_then(|shape| {
            let shape = shape.clamped();
            shape.is_usable().then_some(shape)
        });
        p.roots = p.roots.clamped();
        p.sculpt = p.sculpt.clamped();
        p.environment = p.environment.clamped();
        p.organs.truncate(64);
        for (index, module) in p.organs.iter_mut().enumerate() {
            let _ = module.clamped(index);
        }
        p
    }

    /// How the leaf meshes are built, from the parameters the Meshes page sets.
    pub fn leaf_shape(&self) -> crate::mesh::LeafShape {
        crate::mesh::LeafShape {
            kind: self.leaf_kind,
            cards: self.leaf_cards,
            fold_degrees: self.leaf_fold_degrees,
            width: self.leaf_card_width,
            height: self.leaf_card_height,
            back_spacing: self.leaf_back_spacing,
        }
    }

    /// The real leaf mesh this tree builds, from the Leaf page.
    pub fn leaf_spec(&self) -> crate::tree::leaf::LeafSpec {
        crate::tree::leaf::LeafSpec {
            kind: self.leaf_shape_kind,
            form: self.leaf_form,
            length: self.leaf_size,
            width: self.leaf_size * self.leaf_aspect,
            fold_degrees: self.leaf_fold_degrees,
            thickness: self.leaf_thickness,
            stem: self.leaf_stem,
            custom: self
                .custom_leaf
                .clone()
                .map(|shape| shape.clamped())
                .filter(|shape| shape.is_usable())
                .map(std::sync::Arc::new),
        }
    }

    /// Triangles one leaf mesh of this tree writes. The Meshes page and the
    /// polygon box both read this, so they agree with the mesh.
    pub fn leaf_mesh_triangles(&self) -> usize {
        self.leaf_spec().triangles()
    }

    /// Children per split at `level`, from the level's own settings or the
    /// shared ones.
    pub fn level_count(&self, level: u32) -> u32 {
        self.level_overrides
            .get(level.saturating_sub(1) as usize)
            .and_then(|level| level.as_ref())
            .map(|level| level.count)
            .unwrap_or(self.children_per_split)
    }

    /// Split angle at `level`, in degrees.
    pub fn level_angle(&self, level: u32) -> f32 {
        self.level_overrides
            .get(level.saturating_sub(1) as usize)
            .and_then(|level| level.as_ref())
            .map(|level| level.angle)
            .unwrap_or(self.split_angle)
    }

    /// Child length ratio at `level`.
    pub fn level_length(&self, level: u32) -> f32 {
        self.level_overrides
            .get(level.saturating_sub(1) as usize)
            .and_then(|level| level.as_ref())
            .map(|level| level.length)
            .unwrap_or(self.length_ratio)
    }

    /// The bend curve of `level`, when that level has one.
    pub fn level_bend_curve(&self, level: u32) -> Option<&[[f32; 2]]> {
        self.level_bend_curves
            .get(level.saturating_sub(1) as usize)
            .and_then(|curve| curve.as_deref())
    }

    /// Crown taper at `level`.
    pub fn level_taper(&self, level: u32) -> f32 {
        self.level_overrides
            .get(level.saturating_sub(1) as usize)
            .and_then(|level| level.as_ref())
            .map(|level| level.taper)
            .unwrap_or(self.crown_taper)
    }

    /// Change only the seed. `entropy` usually comes from the clock.
    pub fn randomize_seed(&mut self, entropy: u64) {
        let candidate = self.seed ^ entropy.rotate_left(17) ^ 0x9E37_79B9_7F4A_7C15;
        self.seed = if candidate == self.seed {
            self.seed.wrapping_add(1)
        } else {
            candidate
        };
    }
}

/// Wind settings. They do not change the tree shape, only the motion.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wind {
    /// How far the tree moves. 0 leaves it still.
    pub strength: f32,
    /// How fast the sway moves.
    pub speed: f32,
    /// Direction of the wind on the ground plane, in degrees.
    pub direction_degrees: f32,
    /// How much the wind pulses over time. 0 is a steady push.
    pub gust_amount: f32,
    /// How quickly the gusts come and go.
    pub gust_scale: f32,
    /// How far the trunk leans the whole tree. 1 is the default lean, 0
    /// leaves the trunk straight and only the branches move.
    #[serde(default = "one")]
    pub trunk: f32,
    /// How much the leaf cards flutter on their own. 0 holds them stiff.
    #[serde(default = "one")]
    pub flutter: f32,
    /// How far a travelling gust bends the tree above the steady wind, 0 to 1.
    /// 0 turns the travelling gust off and keeps the plain pulse.
    pub gust_strength: f32,
    /// Length of one travelling gust along the wind, in metres.
    pub gust_length: f32,
    /// How fast a travelling gust moves over the ground, in metres per second.
    pub gust_speed: f32,
}

impl Default for Wind {
    fn default() -> Self {
        Self {
            strength: 0.35,
            speed: 1.0,
            direction_degrees: 45.0,
            gust_amount: 0.35,
            gust_scale: 1.0,
            trunk: 1.0,
            flutter: 1.0,
            gust_strength: 0.35,
            gust_length: 12.0,
            gust_speed: 6.0,
        }
    }
}

impl Wind {
    pub fn clamped(&self) -> Self {
        Self {
            strength: self.strength.clamp(0.0, 1.0),
            speed: self.speed.clamp(0.05, 3.0),
            direction_degrees: self.direction_degrees.rem_euclid(360.0),
            gust_amount: self.gust_amount.clamp(0.0, 1.0),
            gust_scale: self.gust_scale.clamp(0.1, 3.0),
            trunk: self.trunk.clamp(0.0, 2.0),
            flutter: self.flutter.clamp(0.0, 2.0),
            gust_strength: if self.gust_strength.is_finite() {
                self.gust_strength.clamp(0.0, 1.0)
            } else {
                0.0
            },
            gust_length: if self.gust_length.is_finite() {
                self.gust_length.clamp(2.0, 120.0)
            } else {
                12.0
            },
            gust_speed: if self.gust_speed.is_finite() {
                self.gust_speed.clamp(0.0, 60.0)
            } else {
                6.0
            },
        }
    }

    /// True when the tree moves at all. A still tree costs no pose work.
    pub fn is_moving(&self) -> bool {
        self.strength.is_finite() && self.strength > 0.0
    }

    /// Unit direction on the ground plane that the wind pushes toward.
    pub fn direction(&self) -> glam::Vec3 {
        let radians = self.direction_degrees.to_radians();
        glam::Vec3::new(radians.cos(), 0.0, radians.sin())
    }
}

/// The plate pattern of the bark shader: each type has its own relief.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BarkType {
    /// Blocky plates between deep fissures in both directions.
    #[default]
    Plated,
    /// Long vertical fissures with ridges running up the trunk.
    Fissured,
    /// Horizontal rings and bands wrapping around the trunk.
    Ringed,
}

impl BarkType {
    pub const ALL: [BarkType; 3] = [BarkType::Plated, BarkType::Fissured, BarkType::Ringed];

    pub fn label(self) -> &'static str {
        match self {
            BarkType::Plated => "Plates",
            BarkType::Fissured => "Vertical fissures",
            BarkType::Ringed => "Horizontal rings",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            BarkType::Plated => "plated",
            BarkType::Fissured => "fissured",
            BarkType::Ringed => "ringed",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        let name = name.trim();
        Self::ALL.into_iter().find(|kind| {
            kind.id().eq_ignore_ascii_case(name) || kind.label().eq_ignore_ascii_case(name)
        })
    }

    /// The value the shader reads: 0 plates, 1 vertical fissures, 2 rings.
    pub fn code(self) -> f32 {
        match self {
            BarkType::Plated => 0.0,
            BarkType::Fissured => 1.0,
            BarkType::Ringed => 2.0,
        }
    }
}

/// Appearance of the two materials. Colors are in sRGB display space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Materials {
    pub bark_color: [f32; 3],
    pub leaf_color: [f32; 3],
    /// Optional PNG or JPEG for the bark tubes. Empty means no texture.
    pub bark_texture: String,
    /// Optional PNG or JPEG for the leaf cards. Alpha is copied, so a leaf
    /// sprite with transparency gives a leaf-shaped card.
    pub leaf_texture: String,
    /// How many times the bark texture repeats across the bark.
    #[serde(default = "one")]
    pub bark_tiling: f32,
    /// How many times the leaf texture repeats across a card.
    #[serde(default = "one")]
    pub leaf_tiling: f32,
    /// Which cell of the 4x4 leaf atlas the cards use. `None` is the whole
    /// image, which is what a single leaf sprite wants.
    #[serde(default)]
    pub atlas_cell: Option<u32>,
    /// The leaf cutout threshold. The Opacity map slot and the leaf mask feed
    /// it, and the leaf shader reads it.
    #[serde(default = "default_cutout")]
    pub cutout: f32,
    /// The bark gloss. The Gloss map slot feeds it, and the bark shader reads
    /// it as a small lift on the lit side.
    #[serde(default = "default_gloss")]
    pub gloss: f32,
    /// The Subsurface map slot. The leaf shader adds this much back light, so
    /// the shaded side of a leaf is not black.
    #[serde(default = "default_subsurface")]
    pub subsurface: f32,
    /// The Height map slot. The bark shader reads it as a light vertical lift.
    #[serde(default = "one")]
    pub height: f32,
    /// The Two-sided tick of the Main group. Off darkens the back face of a
    /// leaf card, so the tick reaches the renderer.
    #[serde(default = "default_two_sided")]
    pub two_sided: bool,
    /// The Back material of the Materials page: the colour of the back face of
    /// a leaf card.
    #[serde(default = "default_back_color")]
    pub back_color: [f32; 3],
    /// True when the back face uses `back_color`, not the leaf colour.
    #[serde(default)]
    pub back_own: bool,
    /// The gap between the front and the back face of a leaf card, in metres.
    #[serde(default)]
    pub back_spacing: f32,
    /// A free rectangle of the leaf atlas the shader samples, [u0, v0, u1, v1].
    /// `None` uses the whole image or the atlas cell.
    #[serde(default)]
    pub uv_rect: Option<[f32; 4]>,
    /// How strongly the Lit leaf shader uses the leaf normal map. 0 is flat.
    #[serde(default = "one")]
    pub leaf_normal: f32,
    /// How strongly the Lit leaf shader uses the leaf roughness map. 0 is off.
    #[serde(default = "one")]
    pub leaf_roughness: f32,
    /// Per-season colour overrides. Empty keeps the tinted base colours.
    #[serde(
        default,
        skip_serializing_if = "crate::tree::season::SeasonPalette::is_default"
    )]
    pub season_colors: crate::tree::season::SeasonPalette,
    /// Snow or frost cover on upward-facing surfaces, 0 to 1. The renderer,
    /// the OBJ and glTF writers and the previews all read this value. It is
    /// filled from the season, so the base materials keep it at 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub snow: f32,
    /// Snow load weight used on the geometry for this export, 0 when no snow
    /// load applies. Runtime only; exporters write it to glTF extras and OBJ
    /// comments.
    #[serde(skip)]
    pub snow_weight: f32,
    /// How much light passes through the leaves, 0 to 1.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub leaf_translucency: f32,
    /// Bark relief strength, 0 to 1.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bark_bump: f32,
    /// Wet sheen on the bark, 0 to 1.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bark_wetness: f32,
    /// Small per-plant colour shift, 0 to 1.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub material_variation: f32,
    /// Seed of the per-plant colour shift.
    #[serde(
        default = "default_material_seed",
        skip_serializing_if = "is_default_material_seed"
    )]
    pub material_seed: u64,
    /// Seeded hue variance across the leaves, 0 to 1.
    #[serde(default = "default_leaf_hue_variance")]
    pub leaf_hue_variance: f32,
    /// Procedural midrib and vein relief on the leaf blade, 0 to 1.
    #[serde(default = "default_leaf_vein_depth")]
    pub leaf_vein_depth: f32,
    /// The plate pattern of the bark.
    #[serde(default)]
    pub bark_type: BarkType,
    /// Bark relief depth, 0 to 1: crack depth, knot swirl and normal relief.
    #[serde(default = "default_bark_depth")]
    pub bark_depth: f32,
    /// Node shader graphs for the bark, leaf and snow materials. Empty keeps
    /// the plain material settings and writes nothing to older files.
    #[serde(
        default,
        skip_serializing_if = "crate::tree::shader::ShaderSet::is_empty"
    )]
    pub shaders: crate::tree::shader::ShaderSet,
    /// The Bakes group: per-vertex AO and tangent-space normal maps.
    #[serde(
        default,
        skip_serializing_if = "crate::tree::bake::BakeSettings::is_default"
    )]
    pub bakes: crate::tree::bake::BakeSettings,
    /// Per-LOD material overrides. Empty keeps one material for every level.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lod_materials: Vec<crate::tree::lod_materials::LodMaterial>,
}

fn default_material_seed() -> u64 {
    1
}

fn default_leaf_hue_variance() -> f32 {
    0.24
}

fn default_leaf_vein_depth() -> f32 {
    0.55
}

fn default_bark_depth() -> f32 {
    0.55
}

fn is_default_material_seed(value: &u64) -> bool {
    *value == default_material_seed()
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

fn default_cutout() -> f32 {
    0.6
}

fn default_gloss() -> f32 {
    0.3
}

fn default_subsurface() -> f32 {
    0.4
}

fn default_two_sided() -> bool {
    true
}

fn default_back_color() -> [f32; 3] {
    [0.22, 0.40, 0.16]
}

fn one() -> f32 {
    1.0
}

fn is_one(value: &f32) -> bool {
    (*value - 1.0).abs() < 1e-6
}

impl Default for Materials {
    fn default() -> Self {
        Self {
            bark_color: [0.33, 0.25, 0.19],
            leaf_color: [0.31, 0.55, 0.22],
            bark_texture: String::new(),
            leaf_texture: String::new(),
            bark_tiling: 1.0,
            leaf_tiling: 1.0,
            atlas_cell: None,
            cutout: 0.6,
            gloss: 0.3,
            subsurface: default_subsurface(),
            height: 1.0,
            two_sided: true,
            back_color: default_back_color(),
            back_own: false,
            back_spacing: 0.0,
            uv_rect: None,
            leaf_normal: 1.0,
            leaf_roughness: 1.0,
            season_colors: crate::tree::season::SeasonPalette::default(),
            snow: 0.0,
            snow_weight: 0.0,
            leaf_translucency: 0.0,
            bark_bump: 0.0,
            bark_wetness: 0.0,
            material_variation: 0.0,
            material_seed: default_material_seed(),
            leaf_hue_variance: default_leaf_hue_variance(),
            leaf_vein_depth: default_leaf_vein_depth(),
            bark_type: BarkType::Plated,
            bark_depth: default_bark_depth(),
            shaders: crate::tree::shader::ShaderSet::default(),
            bakes: crate::tree::bake::BakeSettings::default(),
            lod_materials: Vec::new(),
        }
    }
}

impl Materials {
    pub fn linear_bark(&self) -> [f32; 3] {
        self.bark_color.map(srgb_to_linear)
    }

    pub fn linear_leaves(&self) -> [f32; 3] {
        self.leaf_color.map(srgb_to_linear)
    }

    /// The colour factor of the per-plant variation. The seed and the amount
    /// give a small repeatable shift, and zero variation gives plain white.
    pub fn variation_tint(&self) -> [f32; 3] {
        let amount = if self.material_variation.is_finite() {
            self.material_variation.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if amount <= 0.0 {
            return [1.0; 3];
        }
        let mut out = [1.0; 3];
        for (channel, slot) in out.iter_mut().enumerate() {
            let mut x = self
                .material_seed
                .wrapping_add(0x9E37_79B9_7F4A_7C15u64)
                .wrapping_mul((channel as u64 + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9));
            x ^= x >> 30;
            x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            x ^= x >> 27;
            x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
            x ^= x >> 31;
            let unit = (x >> 40) as f32 / (1u64 << 24) as f32;
            *slot = 1.0 - amount * (0.06 + 0.30 * unit);
        }
        out
    }

    /// Bark colour in sRGB after the per-plant variation.
    pub fn tinted_bark(&self) -> [f32; 3] {
        let tint = self.variation_tint();
        [
            (self.bark_color[0] * tint[0]).clamp(0.0, 1.0),
            (self.bark_color[1] * tint[1]).clamp(0.0, 1.0),
            (self.bark_color[2] * tint[2]).clamp(0.0, 1.0),
        ]
    }

    /// Leaf colour in sRGB after the per-plant variation.
    pub fn tinted_leaves(&self) -> [f32; 3] {
        let tint = self.variation_tint();
        [
            (self.leaf_color[0] * tint[0]).clamp(0.0, 1.0),
            (self.leaf_color[1] * tint[1]).clamp(0.0, 1.0),
            (self.leaf_color[2] * tint[2]).clamp(0.0, 1.0),
        ]
    }

    /// Linear bark colour after the per-plant variation.
    pub fn linear_bark_varied(&self) -> [f32; 3] {
        self.tinted_bark().map(srgb_to_linear)
    }

    /// Linear leaf colour after the per-plant variation.
    pub fn linear_leaves_varied(&self) -> [f32; 3] {
        self.tinted_leaves().map(srgb_to_linear)
    }

    /// True when any advanced surface control differs from its default.
    pub fn has_advanced_response(&self) -> bool {
        self.leaf_translucency.abs() > 1e-6
            || self.bark_bump.abs() > 1e-6
            || self.bark_wetness.abs() > 1e-6
            || self.material_variation.abs() > 1e-6
            || self.material_seed != default_material_seed()
            || (self.subsurface - default_subsurface()).abs() > 1e-6
            || (self.leaf_hue_variance - default_leaf_hue_variance()).abs() > 1e-6
            || (self.leaf_vein_depth - default_leaf_vein_depth()).abs() > 1e-6
            || self.bark_type != BarkType::Plated
            || (self.bark_depth - default_bark_depth()).abs() > 1e-6
    }

    /// True when the Bakes group asks for AO or normal maps.
    pub fn has_bakes(&self) -> bool {
        self.bakes.any_enabled()
    }

    /// True when any material has a node shader graph.
    pub fn has_shaders(&self) -> bool {
        !self.shaders.is_empty()
    }

    /// The compiled viewport look of the bark graph, when there is one.
    pub fn bark_shader_look(&self) -> Option<crate::tree::shader::ShaderLook> {
        self.shaders.bark.as_ref().map(|graph| {
            graph.look(&crate::tree::shader::ShadeContext {
                fallback: self.tinted_bark(),
                snow: self.effective_snow(),
                ..Default::default()
            })
        })
    }

    /// The compiled viewport look of the leaf graph, when there is one.
    pub fn leaf_shader_look(&self) -> Option<crate::tree::shader::ShaderLook> {
        self.shaders.leaf.as_ref().map(|graph| {
            graph.look(&crate::tree::shader::ShadeContext {
                fallback: self.tinted_leaves(),
                snow: self.effective_snow(),
                ..Default::default()
            })
        })
    }

    /// The compiled viewport look of the snow graph, when there is one.
    pub fn snow_shader_look(&self) -> Option<crate::tree::shader::ShaderLook> {
        self.shaders.snow.as_ref().map(|graph| {
            graph.look(&crate::tree::shader::ShadeContext {
                fallback: crate::tree::season::snow_color(),
                snow: 1.0,
                normal: [0.0, 1.0, 0.0],
                ..Default::default()
            })
        })
    }

    /// The snow colour: the snow graph's colour when there is one, else the
    /// season snow colour.
    pub fn snow_colour(&self) -> [f32; 3] {
        match self.snow_shader_look() {
            Some(look) => look.snow_color,
            None => crate::tree::season::snow_color(),
        }
    }

    /// The snow amount the renderers and exporters use. A snow graph with a
    /// positive amount sets the cover; without one the season amount is kept.
    pub fn effective_snow(&self) -> f32 {
        match self.snow_shader_look() {
            Some(look) if look.snow_amount > 1e-6 => look.snow_amount.clamp(0.0, 1.0),
            _ => self.snow,
        }
    }

    /// The export report of every shader graph, target by target.
    pub fn shader_export_reports(
        &self,
    ) -> Vec<(
        crate::tree::shader::ShaderTarget,
        crate::tree::shader::ShaderExportReport,
    )> {
        let mut out = Vec::new();
        for target in crate::tree::shader::ShaderTarget::ALL {
            let Some(graph) = self.shaders.get(target) else {
                continue;
            };
            let fallback = match target {
                crate::tree::shader::ShaderTarget::Bark => self.tinted_bark(),
                crate::tree::shader::ShaderTarget::Leaf => self.tinted_leaves(),
                crate::tree::shader::ShaderTarget::Snow => crate::tree::season::snow_color(),
            };
            out.push((target, graph.export_report(fallback, self.effective_snow())));
        }
        out
    }

    /// Every line of every shader export report, so a drop is never silent.
    pub fn shader_report_lines(&self) -> Vec<String> {
        self.shader_export_reports()
            .into_iter()
            .flat_map(|(_, report)| report.lines())
            .collect()
    }

    /// The export report of one target graph, if it exists.
    pub fn shader_report(
        &self,
        target: crate::tree::shader::ShaderTarget,
    ) -> Option<crate::tree::shader::ShaderExportReport> {
        let graph = self.shaders.get(target)?;
        let fallback = match target {
            crate::tree::shader::ShaderTarget::Bark => self.tinted_bark(),
            crate::tree::shader::ShaderTarget::Leaf => self.tinted_leaves(),
            crate::tree::shader::ShaderTarget::Snow => crate::tree::season::snow_color(),
        };
        Some(graph.export_report(fallback, self.effective_snow()))
    }
}

/// Convert one sRGB channel (0..1) to linear light.
pub fn srgb_to_linear(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}
