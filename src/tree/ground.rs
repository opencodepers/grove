//! The ground layer under a forest: grasses, flowers, moss, ferns and bushes
//! grown from one seed and a small list of species settings.
//!
//! Everything here is deterministic. The same forest seed, ground seed,
//! density, height, colour variation, patches, clearings and species list give
//! the same plants at the same places with the same shapes and colours. The
//! viewport, the software preview and the forest GLB all read this module.

use crate::mesh::MeshData;
use crate::tree::forest::ForestParams;
use serde::{Deserialize, Serialize};

/// The five plants of the ground layer.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum GroundPlant {
    #[default]
    Grass,
    Flowers,
    Moss,
    Ferns,
    Bushes,
}

impl GroundPlant {
    pub const ALL: [GroundPlant; 5] = [
        GroundPlant::Grass,
        GroundPlant::Flowers,
        GroundPlant::Moss,
        GroundPlant::Ferns,
        GroundPlant::Bushes,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GroundPlant::Grass => "Grasses",
            GroundPlant::Flowers => "Flowers",
            GroundPlant::Moss => "Moss",
            GroundPlant::Ferns => "Ferns",
            GroundPlant::Bushes => "Bushes",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            GroundPlant::Grass => "Grasses",
            GroundPlant::Flowers => "Flowers",
            GroundPlant::Moss => "Moss",
            GroundPlant::Ferns => "Ferns",
            GroundPlant::Bushes => "Bushes",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            GroundPlant::Grass => "grass",
            GroundPlant::Flowers => "flowers",
            GroundPlant::Moss => "moss",
            GroundPlant::Ferns => "ferns",
            GroundPlant::Bushes => "bushes",
        }
    }

    pub fn parse(text: &str) -> Option<GroundPlant> {
        match text.trim().to_ascii_lowercase().as_str() {
            "grass" | "grasses" => Some(GroundPlant::Grass),
            "flower" | "flowers" => Some(GroundPlant::Flowers),
            "moss" => Some(GroundPlant::Moss),
            "fern" | "ferns" => Some(GroundPlant::Ferns),
            "bush" | "bushes" | "shrub" | "shrubs" => Some(GroundPlant::Bushes),
            _ => None,
        }
    }

    /// The base colour of the kind, in sRGB.
    pub fn base_color(self) -> [f32; 3] {
        match self {
            GroundPlant::Grass => [0.36, 0.56, 0.20],
            GroundPlant::Flowers => [0.74, 0.46, 0.58],
            GroundPlant::Moss => [0.23, 0.44, 0.17],
            GroundPlant::Ferns => [0.18, 0.47, 0.24],
            GroundPlant::Bushes => [0.26, 0.46, 0.20],
        }
    }

    /// The default share of each kind in the ground mix.
    pub fn base_share(self) -> f32 {
        match self {
            GroundPlant::Grass => 0.40,
            GroundPlant::Flowers => 0.14,
            GroundPlant::Moss => 0.20,
            GroundPlant::Ferns => 0.14,
            GroundPlant::Bushes => 0.12,
        }
    }

    /// The seed step of each kind from the ground seed.
    pub fn base_seed(self) -> u64 {
        match self {
            GroundPlant::Grass => 11,
            GroundPlant::Flowers => 29,
            GroundPlant::Moss => 47,
            GroundPlant::Ferns => 71,
            GroundPlant::Bushes => 97,
        }
    }
}

/// The settings of one ground plant kind: share of the mix, its own seed, a
/// size multiplier and its base colour.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GroundSpecies {
    pub kind: GroundPlant,
    /// Relative share of the ground mix, 0 to 1. 0 turns the kind off.
    #[serde(default = "one")]
    pub share: f32,
    /// The seed of this kind. The same seed and ground seed give the same
    /// plants.
    #[serde(default)]
    pub seed: u64,
    /// Size multiplier of this kind, 0.3 to 2.5.
    #[serde(default = "one")]
    pub size: f32,
    /// Base colour of this kind, sRGB.
    #[serde(default)]
    pub color: [f32; 3],
}

fn one() -> f32 {
    1.0
}

impl GroundSpecies {
    pub fn of(kind: GroundPlant) -> Self {
        Self {
            kind,
            share: kind.base_share(),
            seed: kind.base_seed(),
            size: 1.0,
            color: kind.base_color(),
        }
    }

    pub fn clamped(self) -> Self {
        let color = [
            self.color[0].clamp(0.0, 1.0),
            self.color[1].clamp(0.0, 1.0),
            self.color[2].clamp(0.0, 1.0),
        ];
        Self {
            kind: self.kind,
            share: if self.share.is_finite() {
                self.share.clamp(0.0, 1.0)
            } else {
                0.0
            },
            seed: self.seed,
            size: if self.size.is_finite() {
                self.size.clamp(0.3, 2.5)
            } else {
                1.0
            },
            color,
        }
    }
}

/// The ground layer settings saved with a forest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GroundParams {
    /// Grow the ground layer. Off keeps the forest exactly as before.
    #[serde(default)]
    pub on: bool,
    /// The layer seed. It places every plant, picks its kind and shapes it.
    #[serde(default = "default_ground_seed")]
    pub seed: u64,
    /// Ground cover density, 0 to 1.
    #[serde(default = "default_density")]
    pub density: f32,
    /// Overall height multiplier, 0.2 to 2.5.
    #[serde(default = "one")]
    pub height: f32,
    /// Per-plant colour variation, 0 to 1.
    #[serde(default = "default_color_variation")]
    pub color_variation: f32,
    /// How strongly plants gather into patches, 0 to 1. Kinds follow the
    /// patches too, so one bed holds more of the same plant.
    #[serde(default = "default_patches")]
    pub patches: f32,
    /// How much of the ground is left bare as clearings, 0 to 1.
    #[serde(default = "default_clearings")]
    pub clearings: f32,
    /// The ground species settings. Empty uses the five default kinds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub species: Vec<GroundSpecies>,
}

fn default_ground_seed() -> u64 {
    2718
}

fn default_density() -> f32 {
    0.6
}

fn default_color_variation() -> f32 {
    0.35
}

fn default_patches() -> f32 {
    0.5
}

fn default_clearings() -> f32 {
    0.25
}

impl Default for GroundParams {
    fn default() -> Self {
        Self {
            on: false,
            seed: default_ground_seed(),
            density: default_density(),
            height: 1.0,
            color_variation: default_color_variation(),
            patches: default_patches(),
            clearings: default_clearings(),
            species: Vec::new(),
        }
    }
}

impl GroundParams {
    pub const DENSITY: std::ops::RangeInclusive<f32> = 0.0..=1.0;
    pub const HEIGHT: std::ops::RangeInclusive<f32> = 0.2..=2.5;
    pub const COLOR_VARIATION: std::ops::RangeInclusive<f32> = 0.0..=1.0;
    pub const PATCHES: std::ops::RangeInclusive<f32> = 0.0..=1.0;
    pub const CLEARINGS: std::ops::RangeInclusive<f32> = 0.0..=1.0;

    /// True for a ground layer turned off with every other value at its
    /// default. Such a layer is left out of a forest file.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn clamped(&self) -> Self {
        let finite = |value: f32, fallback: f32, range: std::ops::RangeInclusive<f32>| {
            if value.is_finite() {
                value.clamp(*range.start(), *range.end())
            } else {
                fallback
            }
        };
        let density = finite(self.density, default_density(), Self::DENSITY);
        let height = finite(self.height, 1.0, Self::HEIGHT);
        let color_variation = finite(
            self.color_variation,
            default_color_variation(),
            Self::COLOR_VARIATION,
        );
        let patches = finite(self.patches, default_patches(), Self::PATCHES);
        let clearings = finite(self.clearings, default_clearings(), Self::CLEARINGS);
        let untouched = !self.on
            && self.seed == default_ground_seed()
            && density == default_density()
            && height == 1.0
            && color_variation == default_color_variation()
            && patches == default_patches()
            && clearings == default_clearings()
            && self.species.is_empty();
        let ordered = if untouched {
            // Keep a forest that never had ground at its old shape.
            Vec::new()
        } else {
            let mut species: Vec<GroundSpecies> =
                self.species.iter().map(|entry| entry.clamped()).collect();
            if species.is_empty() {
                species = GroundPlant::ALL
                    .into_iter()
                    .map(GroundSpecies::of)
                    .collect();
            }
            // One entry per kind, in the fixed order of the five kinds, so a
            // saved file with a shuffled list still grows the same ground.
            let mut ordered = Vec::with_capacity(GroundPlant::ALL.len());
            for kind in GroundPlant::ALL {
                if let Some(entry) = species.iter().find(|entry| entry.kind == kind) {
                    ordered.push(*entry);
                } else {
                    ordered.push(GroundSpecies {
                        kind,
                        share: 0.0,
                        ..GroundSpecies::of(kind)
                    });
                }
            }
            ordered
        };
        Self {
            on: self.on,
            seed: self.seed,
            density,
            height,
            color_variation,
            patches,
            clearings,
            species: ordered,
        }
    }

    /// One kind entry by plant kind.
    pub fn species_for(&self, kind: GroundPlant) -> GroundSpecies {
        self.clamped()
            .species
            .into_iter()
            .find(|entry| entry.kind == kind)
            .unwrap_or_else(|| GroundSpecies::of(kind))
    }
}

/// One ground plant, grown and placed in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundPlantInstance {
    pub kind: GroundPlant,
    /// Ground position: x and z, in meters.
    pub position: [f32; 2],
    /// Ground height at that point, in meters.
    pub ground_height: f32,
    /// Height multiplier of this plant, in meters.
    pub scale: f32,
    pub rotation_degrees: f32,
    /// Per-channel multiplier around white, from the colour variation. The
    /// renderer and the GLB carry it as a vertex colour.
    pub color: [f32; 3],
    /// The seed of this plant, for a stable identity.
    pub seed: u64,
}

/// One ground kind with all of its plants baked into one mesh.
#[derive(Clone, Debug)]
pub struct GroundKindMesh {
    pub kind: GroundPlant,
    pub color: [f32; 3],
    pub mesh: MeshData,
}

/// The whole ground layer: its plants and one mesh per kind that has plants.
#[derive(Clone, Debug, Default)]
pub struct GroundLayer {
    pub plants: Vec<GroundPlantInstance>,
    pub kinds: Vec<GroundKindMesh>,
}

impl GroundLayer {
    pub fn len(&self) -> usize {
        self.plants.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plants.is_empty()
    }

    pub fn triangle_count(&self) -> usize {
        self.kinds
            .iter()
            .map(|kind| kind.mesh.triangle_count())
            .sum()
    }
}

fn mix64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

fn lattice(seed: u64, x: i32, z: i32) -> f32 {
    let mixed = mix64(
        seed ^ (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (z as i64 as u64).rotate_left(31),
    );
    (mixed >> 40) as f32 / ((1u64 << 24) as f32)
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Smooth value noise in 0..1 with the given cell size in meters.
fn value_noise(seed: u64, x: f32, z: f32, cell: f32) -> f32 {
    let cell = cell.max(0.1);
    let gx = x / cell;
    let gz = z / cell;
    let x0 = gx.floor() as i32;
    let z0 = gz.floor() as i32;
    let tx = smooth(gx - x0 as f32);
    let tz = smooth(gz - z0 as f32);
    let a = lattice(seed, x0, z0);
    let b = lattice(seed, x0 + 1, z0);
    let c = lattice(seed, x0, z0 + 1);
    let d = lattice(seed, x0 + 1, z0 + 1);
    let top = a + (b - a) * tx;
    let bottom = c + (d - c) * tx;
    top + (bottom - top) * tz
}

fn cell_random(seed: u64, cx: i32, cz: i32, salt: u64) -> f32 {
    let mixed = mix64(
        seed ^ salt
            ^ (cx as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (cz as i64 as u64).rotate_left(29),
    );
    (mixed >> 40) as f32 / ((1u64 << 24) as f32)
}

/// The spacing of the candidate cells for one ground density and area.
pub fn ground_cell_size(forest: &ForestParams) -> f32 {
    let ground = forest.ground_layer.clamped();
    let area = (forest.width * forest.depth).max(1.0);
    let dense = 0.62 / ground.density.max(0.02).sqrt();
    // Keep the layer bounded in a very large forest, while the density still
    // changes how full each cell is.
    dense.max((area / 3400.0).sqrt()).clamp(0.45, 8.0)
}

/// Grow every ground plant of a forest, in a fixed order. Off or zero density
/// gives an empty list.
pub fn instances(forest: &ForestParams) -> Vec<GroundPlantInstance> {
    let ground = forest.ground_layer.clamped();
    let forest = forest.clamped();
    let mut plants = Vec::new();
    let grown = ground.on && ground.density > 0.0 && forest.width > 0.0 && forest.depth > 0.0;
    let cell = ground_cell_size(&forest);
    let half_width = forest.width * 0.5;
    let half_depth = forest.depth * 0.5;
    let columns = ((forest.width / cell).ceil() as i32).max(1);
    let rows = ((forest.depth / cell).ceil() as i32).max(1);
    let field = forest.heightfield();
    let patch_size = (forest.width.max(forest.depth) * 0.2).clamp(6.0, 24.0);
    let species = &ground.species;
    let total_share: f32 = species.iter().map(|entry| entry.share.max(0.0)).sum();
    if grown && total_share > 0.0 {
        for row in 0..rows {
            for column in 0..columns {
                let r0 = cell_random(ground.seed, column, row, 0x1001);
                let r1 = cell_random(ground.seed, column, row, 0x1002);
                let r2 = cell_random(ground.seed, column, row, 0x1003);
                let r3 = cell_random(ground.seed, column, row, 0x1004);
                let r4 = cell_random(ground.seed, column, row, 0x1005);
                let r5 = cell_random(ground.seed, column, row, 0x1006);
                let r6 = cell_random(ground.seed, column, row, 0x1007);
                let x = -half_width + (column as f32 + 0.5 + (r0 - 0.5) * 0.7) * cell;
                let z = -half_depth + (row as f32 + 0.5 + (r1 - 0.5) * 0.7) * cell;
                if x.abs() > half_width || z.abs() > half_depth {
                    continue;
                }
                // Clearings: a low frequency field leaves patches of bare ground.
                if ground.clearings > 0.0 {
                    let field_value =
                        value_noise(ground.seed ^ 0xC1EA_2001, x, z, patch_size * 1.3);
                    if field_value < ground.clearings * 0.55 {
                        continue;
                    }
                }
                // Patches: a low frequency field makes some beds full and others
                // thin. At 0 the density is even and no kind is favoured.
                let patch = value_noise(ground.seed ^ 0x9A7C_4001, x, z, patch_size);
                let gate = 1.0 - ground.patches * 0.72 * (1.0 - smooth(patch.clamp(0.0, 1.0)));
                let accept = (ground.density * gate).clamp(0.0, 1.0);
                if r2 > accept {
                    continue;
                }
                // Pick the kind by share. With patches on, each kind also follows
                // its own low frequency field, so beds of one plant form.
                let mut weights = [0.0f32; 5];
                let mut total = 0.0;
                for species_index in 0..5 {
                    let entry = &species[species_index];
                    if entry.share <= 0.0 {
                        continue;
                    }
                    let kind_noise = value_noise(
                        ground.seed ^ 0x51E0_0001 ^ entry.seed.rotate_left(17),
                        x,
                        z,
                        patch_size * 0.75,
                    );
                    let mix = 1.0 - ground.patches * 0.78 + ground.patches * 0.78 * kind_noise;
                    weights[species_index] = entry.share * mix;
                    total += weights[species_index];
                }
                if total <= 1e-6 {
                    continue;
                }
                let mut pick = r3 * total;
                let mut chosen = 0usize;
                for (species_index, weight) in weights.iter().enumerate() {
                    if pick <= *weight {
                        chosen = species_index;
                        break;
                    }
                    pick -= *weight;
                    chosen = species_index;
                }
                // A species with share 0 can never be picked: its weight is 0 and
                // the loop only lands on it when the random value overflows the
                // last positive weight, so step back to the last positive kind.
                if species[chosen].share <= 0.0 {
                    if let Some(last) = species.iter().rposition(|entry| entry.share > 0.0) {
                        chosen = last;
                    } else {
                        continue;
                    }
                }
                let entry = &species[chosen];
                let height_variation = 0.55 + 0.75 * r4;
                let scale = (ground.height * entry.size * height_variation).clamp(0.04, 6.0);
                let variation = ground.color_variation.clamp(0.0, 1.0);
                let mut color = [1.0f32; 3];
                let channel_randoms = [r5, r6, cell_random(ground.seed, column, row, 0x1008)];
                let _ = &mut color;
                for (channel, random) in channel_randoms.into_iter().enumerate() {
                    let factor = 1.0 - variation * (0.12 + 0.42 * random);
                    color[channel] = factor.clamp(0.35, 1.0);
                }
                let plant_seed = mix64(
                    ground.seed
                        ^ entry.seed
                        ^ (column as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                        ^ (row as i64 as u64).rotate_left(33),
                );
                plants.push(GroundPlantInstance {
                    kind: entry.kind,
                    position: [x, z],
                    ground_height: field.height(x, z),
                    scale,
                    rotation_degrees: cell_random(ground.seed, column, row, 0x1009) * 360.0,
                    color,
                    seed: plant_seed,
                });
            }
        }
    }
    if !forest.ground_paint_strokes.is_empty() {
        plants = crate::tree::paint::apply_ground_strokes(&forest, plants);
    }
    plants
}

fn local_to_world(center: [f32; 3], local: [f32; 3], cos: f32, sin: f32, scale: f32) -> [f32; 3] {
    let x = local[0] * scale;
    let y = local[1] * scale;
    let z = local[2] * scale;
    [
        center[0] + x * cos + z * sin,
        center[1] + y,
        center[2] - x * sin + z * cos,
    ]
}

fn push_vertex(
    data: &mut MeshData,
    position: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    color: [f32; 3],
) {
    data.positions.push(position);
    data.normals.push(normal);
    data.uvs.push(uv);
    data.colors.push(color);
}

/// Add one triangle, plus its back face so the low-poly ground reads from
/// every side.
fn push_triangle(
    data: &mut MeshData,
    a: ([f32; 3], [f32; 2]),
    b: ([f32; 3], [f32; 2]),
    c: ([f32; 3], [f32; 2]),
    color: [f32; 3],
) {
    let ab = glam::Vec3::from(b.0) - glam::Vec3::from(a.0);
    let ac = glam::Vec3::from(c.0) - glam::Vec3::from(a.0);
    let normal = ab.cross(ac).normalize_or_zero().to_array();
    let back = [-normal[0], -normal[1], -normal[2]];
    for (p, uv, n) in [(a, 0, normal), (b, 1, normal), (c, 2, normal)] {
        let _ = uv;
        push_vertex(data, p.0, n, p.1, color);
    }
    let base = data.positions.len() as u32;
    data.indices
        .extend_from_slice(&[base - 3, base - 2, base - 1]);
    for (p, uv) in [(a, 0), (c, 2), (b, 1)] {
        let _ = uv;
        push_vertex(data, p.0, back, p.1, color);
    }
    let base = data.positions.len() as u32;
    data.indices
        .extend_from_slice(&[base - 3, base - 2, base - 1]);
}

fn push_quad(data: &mut MeshData, corners: [[f32; 3]; 4], color: [f32; 3]) {
    let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let a = (corners[0], uvs[0]);
    let b = (corners[1], uvs[1]);
    let c = (corners[2], uvs[2]);
    let d = (corners[3], uvs[3]);
    push_triangle(data, a, b, c, color);
    push_triangle(data, a, c, d, color);
}

fn add_grass(data: &mut MeshData, plant: &GroundPlantInstance, cos: f32, sin: f32) {
    let center = [plant.position[0], plant.ground_height, plant.position[1]];
    let scale = plant.scale;
    let base_tone = plant.color;
    for blade in 0..7 {
        let angle = plant.rotation_degrees.to_radians() + blade as f32 * 2.399;
        let dir = [angle.cos(), angle.sin()];
        let side = [-dir[1], dir[0]];
        // Per-blade tone: deep green through fresh light green to a dry straw
        // accent, seeded from the plant so the tuft is never one flat colour.
        let tone = cell_random(plant.seed, blade, 0, 0x6A55_0001);
        let lighter = [
            (base_tone[0] * 1.20 + 0.03).min(1.0),
            (base_tone[1] * 1.14 + 0.02).min(1.0),
            (base_tone[2] * 0.94).min(1.0),
        ];
        let deeper = [
            base_tone[0] * 0.70,
            base_tone[1] * 0.78,
            base_tone[2] * 0.72,
        ];
        let mut colour = [
            deeper[0] + (lighter[0] - deeper[0]) * tone,
            deeper[1] + (lighter[1] - deeper[1]) * tone,
            deeper[2] + (lighter[2] - deeper[2]) * tone,
        ];
        if tone > 0.88 {
            let dry = (tone - 0.88) / 0.12 * 0.65;
            colour = [
                colour[0] + (0.70 - colour[0]) * dry,
                colour[1] + (0.62 - colour[1]) * dry,
                colour[2] + (0.34 - colour[2]) * dry,
            ];
        }
        let colour = colour.map(|c| c.clamp(0.0, 1.0));
        let base_radius = 0.11 * scale * (0.4 + 0.6 * ((blade * 37 % 11) as f32 / 11.0));
        let height = scale * (0.55 + 0.35 * ((blade * 53 % 13) as f32 / 13.0));
        let width = 0.065 * scale;
        // Each blade arches on its own line: a slight sideways bow, a bend
        // that grows toward the tip and a drooping end.
        let lean = 0.38 * scale * (0.72 + 0.56 * cell_random(plant.seed, blade, 1, 0x6A55_0002));
        let bow = cell_random(plant.seed, blade, 2, 0x6A55_0003) - 0.5;
        let droop = scale * 0.10 * (0.4 + 0.6 * cell_random(plant.seed, blade, 3, 0x6A55_0004));
        let base = [dir[0] * base_radius, 0.0, dir[1] * base_radius];
        let mid = [
            dir[0] * (base_radius + lean * 0.35) + side[0] * bow * 0.08 * scale,
            height * 0.55,
            dir[1] * (base_radius + lean * 0.35) + side[1] * bow * 0.08 * scale,
        ];
        let tip = [
            dir[0] * (base_radius + lean) + side[0] * bow * 0.22 * scale,
            height - droop,
            dir[1] * (base_radius + lean) + side[1] * bow * 0.22 * scale,
        ];
        let _ = bow;
        let p = |local: [f32; 3]| local_to_world(center, local, cos, sin, scale);
        let left = |point: [f32; 3], k: f32| -> [f32; 3] {
            [point[0] + side[0] * k, point[1], point[2] + side[1] * k]
        };
        let bl = p(left(base, -width));
        let br = p(left(base, width));
        let ml = p(left(mid, -width * 0.65));
        let mr = p(left(mid, width * 0.65));
        let top = p(tip);
        let root = [
            (colour[0] * 0.62).clamp(0.0, 1.0),
            (colour[1] * 0.66).clamp(0.0, 1.0),
            (colour[2] * 0.62).clamp(0.0, 1.0),
        ];
        push_triangle(
            data,
            (bl, [0.0, 0.0]),
            (br, [1.0, 0.0]),
            (mr, [1.0, 0.55]),
            root,
        );
        push_triangle(
            data,
            (bl, [0.0, 0.0]),
            (mr, [1.0, 0.55]),
            (ml, [0.0, 0.55]),
            root,
        );
        push_triangle(
            data,
            (ml, [0.0, 0.55]),
            (mr, [1.0, 0.55]),
            (top, [0.5, 1.0]),
            colour,
        );
    }
}

fn add_moss(data: &mut MeshData, plant: &GroundPlantInstance, cos: f32, sin: f32) {
    let center = [plant.position[0], plant.ground_height, plant.position[1]];
    let scale = plant.scale;
    let p = |local: [f32; 3]| local_to_world(center, local, cos, sin, scale);
    for card in 0..2 {
        let angle = plant.rotation_degrees.to_radians() + card as f32 * std::f32::consts::FRAC_PI_2;
        let dx = angle.cos() * 0.34;
        let dz = angle.sin() * 0.34;
        let h = 0.16;
        push_quad(
            data,
            [
                p([-dx, 0.01, -dz]),
                p([dx, 0.01, dz]),
                p([dx * 0.72, h, dz * 0.72]),
                p([-dx * 0.72, h, -dz * 0.72]),
            ],
            plant.color,
        );
    }
    // A low cap closes the cushion without needing a round mesh.
    let r = 0.26;
    let angle = plant.rotation_degrees.to_radians();
    let dx = angle.cos() * r;
    let dz = angle.sin() * r;
    push_quad(
        data,
        [
            p([-dx, 0.16, -dz]),
            p([dx, 0.16, dz]),
            p([-dz * 0.8, 0.19, dx * 0.8]),
            p([dz * 0.8, 0.19, -dx * 0.8]),
        ],
        plant.color,
    );
}

fn add_flowers(data: &mut MeshData, plant: &GroundPlantInstance, cos: f32, sin: f32) {
    let center = [plant.position[0], plant.ground_height, plant.position[1]];
    let scale = plant.scale;
    let p = |local: [f32; 3]| local_to_world(center, local, cos, sin, scale);
    let stem_h = 0.62;
    let stem_w = 0.022;
    for turn in 0..2 {
        let angle = plant.rotation_degrees.to_radians() + turn as f32 * std::f32::consts::FRAC_PI_2;
        let dx = angle.cos() * stem_w;
        let dz = angle.sin() * stem_w;
        push_quad(
            data,
            [
                p([-dx, 0.0, -dz]),
                p([dx, 0.0, dz]),
                p([dx, stem_h, dz]),
                p([-dx, stem_h, -dz]),
            ],
            plant.color,
        );
    }
    let head_angle = plant.rotation_degrees.to_radians();
    let petals = 5;
    for petal in 0..petals {
        let angle = head_angle + petal as f32 * std::f32::consts::TAU / petals as f32;
        let dir = [angle.cos(), angle.sin()];
        let side = [-dir[1], dir[0]];
        let inner = 0.03;
        let outer = 0.24;
        let half = 0.085;
        let base = [dir[0] * inner, stem_h, dir[1] * inner];
        let tip_l = [
            dir[0] * outer + side[0] * half,
            stem_h + 0.05,
            dir[1] * outer + side[1] * half,
        ];
        let tip_r = [
            dir[0] * outer - side[0] * half,
            stem_h + 0.05,
            dir[1] * outer - side[1] * half,
        ];
        let base_l = [base[0] + side[0] * 0.02, stem_h, base[2] + side[1] * 0.02];
        let base_r = [base[0] - side[0] * 0.02, stem_h, base[2] - side[1] * 0.02];
        push_quad(
            data,
            [p(base_l), p(tip_l), p(tip_r), p(base_r)],
            plant.color,
        );
    }
}

fn add_ferns(data: &mut MeshData, plant: &GroundPlantInstance, cos: f32, sin: f32) {
    let center = [plant.position[0], plant.ground_height, plant.position[1]];
    let scale = plant.scale;
    let p = |local: [f32; 3]| local_to_world(center, local, cos, sin, scale);
    let fronds = 5;
    for frond in 0..fronds {
        let angle = plant.rotation_degrees.to_radians()
            + frond as f32 * std::f32::consts::TAU / fronds as f32;
        let dir = [angle.cos(), angle.sin()];
        let side = [-dir[1], dir[0]];
        for segment in 0..3 {
            let t0 = segment as f32 * 0.26;
            let t1 = (segment + 1) as f32 * 0.26;
            let y0 = 0.12 + t0 * 0.52;
            let y1 = 0.12 + t1 * 0.52;
            let radius0 = t0 * 0.72;
            let radius1 = t1 * 0.72;
            let width0 = 0.16 - segment as f32 * 0.042;
            let width1 = 0.16 - (segment + 1) as f32 * 0.042;
            let a = [
                dir[0] * radius0 + side[0] * width0,
                y0,
                dir[1] * radius0 + side[1] * width0,
            ];
            let b = [
                dir[0] * radius0 - side[0] * width0,
                y0,
                dir[1] * radius0 - side[1] * width0,
            ];
            let c = [
                dir[0] * radius1 - side[0] * width1,
                y1,
                dir[1] * radius1 - side[1] * width1,
            ];
            let d = [
                dir[0] * radius1 + side[0] * width1,
                y1,
                dir[1] * radius1 + side[1] * width1,
            ];
            push_quad(data, [p(a), p(d), p(c), p(b)], plant.color);
        }
    }
}

fn add_bushes(data: &mut MeshData, plant: &GroundPlantInstance, cos: f32, sin: f32) {
    let center = [plant.position[0], plant.ground_height, plant.position[1]];
    let scale = plant.scale;
    let p = |local: [f32; 3]| local_to_world(center, local, cos, sin, scale);
    for card in 0..3 {
        let angle = plant.rotation_degrees.to_radians() + card as f32 * std::f32::consts::FRAC_PI_3;
        let dx = angle.cos() * 0.46;
        let dz = angle.sin() * 0.46;
        push_quad(
            data,
            [
                p([-dx, 0.02, -dz]),
                p([dx, 0.02, dz]),
                p([dx * 0.82, 0.82, dz * 0.82]),
                p([-dx * 0.82, 0.82, -dz * 0.82]),
            ],
            plant.color,
        );
    }
    let angle = plant.rotation_degrees.to_radians() + 0.5;
    let dx = angle.cos() * 0.42;
    let dz = angle.sin() * 0.42;
    push_quad(
        data,
        [
            p([-dx, 0.84, -dz]),
            p([dx, 0.84, dz]),
            p([-dz * 0.85, 0.78, dx * 0.85]),
            p([dz * 0.85, 0.78, -dx * 0.85]),
        ],
        plant.color,
    );
}

/// Build the ground layer mesh by mesh. Every kind with at least one plant
/// gets its own mesh and material, so the viewport and the GLB draw each kind
/// in its own colour.
pub fn layer(forest: &ForestParams) -> GroundLayer {
    let ground = forest.ground_layer.clamped();
    let plants = instances(forest);
    if plants.is_empty() {
        return GroundLayer::default();
    }
    let mut kinds = Vec::new();
    for kind in GroundPlant::ALL {
        let entry = ground.species_for(kind);
        let mut mesh = MeshData::default();
        for plant in plants.iter().filter(|plant| plant.kind == kind) {
            let cos = plant.rotation_degrees.to_radians().cos();
            let sin = plant.rotation_degrees.to_radians().sin();
            match kind {
                GroundPlant::Grass => add_grass(&mut mesh, plant, cos, sin),
                GroundPlant::Flowers => add_flowers(&mut mesh, plant, cos, sin),
                GroundPlant::Moss => add_moss(&mut mesh, plant, cos, sin),
                GroundPlant::Ferns => add_ferns(&mut mesh, plant, cos, sin),
                GroundPlant::Bushes => add_bushes(&mut mesh, plant, cos, sin),
            }
        }
        if !mesh.is_empty() {
            kinds.push(GroundKindMesh {
                kind,
                color: entry.color,
                mesh,
            });
        }
    }
    GroundLayer { plants, kinds }
}
