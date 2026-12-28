//! Ground props under a single tree: grass tufts around the base and rocks and
//! stones scattered on the ground. The scatter is seeded and the geometry is a
//! pure function of the settings, so the viewport, the browser, the headless
//! render and the exports show the same ground.
//!
//! Both meshes carry their colour in the vertex colours, so they draw with a
//! plain white material: grass through the leaf shader, rocks through the
//! bark shader with its stone detail.

use crate::mesh::{Bounds, MeshData, TreeMesh};
use crate::model::TreeParams;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Most grass tufts one scene builds.
pub const MAX_GRASS_TUFTS: u32 = 400;
/// Most rocks and stones one scene scatters.
pub const MAX_ROCKS: u32 = 60;

/// The grass species of the ground tufts. Each species has its own colour,
/// blade count and height, so the same scatter seed reads as a different
/// meadow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum GrassSpecies {
    /// Soft meadow grass: the default.
    #[default]
    Meadow,
    /// Tall fescue with dry, upright blades.
    Fescue,
    /// Fine bent grass with many short blades.
    Bent,
    /// Wood sedge with dark, arching blades.
    Sedge,
}

impl GrassSpecies {
    pub const ALL: [GrassSpecies; 4] = [
        GrassSpecies::Meadow,
        GrassSpecies::Fescue,
        GrassSpecies::Bent,
        GrassSpecies::Sedge,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GrassSpecies::Meadow => "Meadow grass",
            GrassSpecies::Fescue => "Tall fescue",
            GrassSpecies::Bent => "Bent grass",
            GrassSpecies::Sedge => "Wood sedge",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            GrassSpecies::Meadow => "meadow",
            GrassSpecies::Fescue => "fescue",
            GrassSpecies::Bent => "bent",
            GrassSpecies::Sedge => "sedge",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|species| species.id() == text || species.label().eq_ignore_ascii_case(&text))
    }

    /// sRGB colour of the blades at the tip.
    pub fn colour(self) -> [f32; 3] {
        match self {
            GrassSpecies::Meadow => [0.37, 0.53, 0.19],
            GrassSpecies::Fescue => [0.49, 0.56, 0.26],
            GrassSpecies::Bent => [0.32, 0.50, 0.18],
            GrassSpecies::Sedge => [0.27, 0.46, 0.20],
        }
    }

    /// Blade height multiplier against the scene height.
    pub fn height(self) -> f32 {
        match self {
            GrassSpecies::Meadow => 1.0,
            GrassSpecies::Fescue => 1.2,
            GrassSpecies::Bent => 0.78,
            GrassSpecies::Sedge => 0.92,
        }
    }

    /// Blades in one tuft.
    pub fn blades(self) -> u32 {
        match self {
            GrassSpecies::Meadow => 9,
            GrassSpecies::Fescue => 8,
            GrassSpecies::Bent => 12,
            GrassSpecies::Sedge => 7,
        }
    }

    /// How far the blades arch away from upright, 0 to 1.
    pub fn arch(self) -> f32 {
        match self {
            GrassSpecies::Meadow => 0.55,
            GrassSpecies::Fescue => 0.35,
            GrassSpecies::Bent => 0.7,
            GrassSpecies::Sedge => 0.85,
        }
    }

    /// Blade width in metres at the base of one tuft.
    pub fn blade_width(self) -> f32 {
        match self {
            GrassSpecies::Meadow => 0.040,
            GrassSpecies::Fescue => 0.050,
            GrassSpecies::Bent => 0.024,
            GrassSpecies::Sedge => 0.036,
        }
    }
}

/// The rock species of the ground props: the stone colour and how flat a
/// boulder of it sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RockSpecies {
    /// Pale grey limestone: the default.
    #[default]
    Limestone,
    /// Warm layered sandstone.
    Sandstone,
    /// Speckled grey granite.
    Granite,
    /// Dark, flat slate plates.
    Slate,
}

impl RockSpecies {
    pub const ALL: [RockSpecies; 4] = [
        RockSpecies::Limestone,
        RockSpecies::Sandstone,
        RockSpecies::Granite,
        RockSpecies::Slate,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RockSpecies::Limestone => "Limestone",
            RockSpecies::Sandstone => "Sandstone",
            RockSpecies::Granite => "Granite",
            RockSpecies::Slate => "Slate",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            RockSpecies::Limestone => "limestone",
            RockSpecies::Sandstone => "sandstone",
            RockSpecies::Granite => "granite",
            RockSpecies::Slate => "slate",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|species| species.id() == text || species.label().eq_ignore_ascii_case(&text))
    }

    /// sRGB base colour of the stone.
    pub fn colour(self) -> [f32; 3] {
        match self {
            RockSpecies::Limestone => [0.55, 0.53, 0.47],
            RockSpecies::Sandstone => [0.56, 0.45, 0.33],
            RockSpecies::Granite => [0.46, 0.45, 0.44],
            RockSpecies::Slate => [0.32, 0.35, 0.38],
        }
    }

    /// Height against width: slate is flat, granite is a round boulder.
    pub fn flatness(self) -> f32 {
        match self {
            RockSpecies::Limestone => 0.74,
            RockSpecies::Sandstone => 0.80,
            RockSpecies::Granite => 0.92,
            RockSpecies::Slate => 0.50,
        }
    }
}

/// The ground scene under one tree: grass tufts around the base, plus rocks
/// and stones. It is saved in the scene file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GroundProps {
    /// Build the grass and the rocks. Off leaves the bare ground.
    pub on: bool,
    /// Scatter seed. The same seed makes the same ground.
    pub seed: u64,
    /// Grass species of the tufts.
    pub grass: GrassSpecies,
    /// Number of grass tufts.
    pub grass_count: u32,
    /// Radius of the grassy patch around the trunk, in metres.
    pub grass_radius: f32,
    /// Blade height of one tuft, in metres.
    pub grass_height: f32,
    /// Rock species of the stones.
    pub rock: RockSpecies,
    /// Number of rocks and stones.
    pub rock_count: u32,
    /// Radius of the rock scatter around the trunk, in metres.
    pub rock_radius: f32,
    /// Base size of a rock, in metres.
    pub rock_size: f32,
}

impl Default for GroundProps {
    fn default() -> Self {
        Self {
            on: true,
            seed: 7,
            grass: GrassSpecies::Meadow,
            grass_count: 260,
            grass_radius: 5.6,
            grass_height: 0.50,
            rock: RockSpecies::Limestone,
            rock_count: 18,
            rock_radius: 5.8,
            rock_size: 0.62,
        }
    }
}

impl GroundProps {
    /// Keep every value in the range the builder expects.
    pub fn clamped(&self) -> Self {
        Self {
            on: self.on,
            seed: self.seed,
            grass: self.grass,
            grass_count: self.grass_count.min(MAX_GRASS_TUFTS),
            grass_radius: self.grass_radius.clamp(0.5, 40.0),
            grass_height: self.grass_height.clamp(0.05, 2.0),
            rock: self.rock,
            rock_count: self.rock_count.min(MAX_ROCKS),
            rock_radius: self.rock_radius.clamp(0.5, 40.0),
            rock_size: self.rock_size.clamp(0.08, 2.5),
        }
    }

    /// True when every value is at its default.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The built ground props: grass blades and rocks as two meshes, each with its
/// colour in the vertex colours.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroundPropsMesh {
    pub grass: MeshData,
    pub rocks: MeshData,
}

impl GroundPropsMesh {
    pub fn triangle_count(&self) -> usize {
        self.grass.triangle_count() + self.rocks.triangle_count()
    }

    pub fn vertex_count(&self) -> usize {
        self.grass.vertex_count() + self.rocks.vertex_count()
    }

    pub fn is_empty(&self) -> bool {
        self.grass.is_empty() && self.rocks.is_empty()
    }

    /// The bounds of the grass and the rocks together.
    pub fn bounds(&self) -> Bounds {
        Bounds::from_meshes(&[&self.grass, &self.rocks])
    }
}

/// A small seeded random number source. The same seed and the same calls give
/// the same ground on every platform.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

/// The props of a single-tree scene, or `None` when they are off or empty.
/// The app, the CLI and the exporters all call this, so they show the same
/// ground.
pub fn scene_props(
    props: &GroundProps,
    params: &TreeParams,
    tree: &TreeMesh,
) -> Option<GroundPropsMesh> {
    let props = props.clamped();
    if !props.on {
        return None;
    }
    let built = build(&props, params, tree.bounds);
    (!built.is_empty()).then_some(built)
}

/// A smooth value noise in 3D from the seed. Used for rock lumps and colour
/// mottling, so no texture is needed for the ground.
fn hash(seed: u64, x: i32, y: i32, z: i32) -> f32 {
    let mut value = seed
        ^ (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (y as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (z as i64 as u64).wrapping_mul(0x1656_67B1_9E37_79F9);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^= value >> 31;
    (value >> 40) as f32 / (1u64 << 24) as f32
}

fn noise3(seed: u64, point: Vec3) -> f32 {
    let floor = point.floor();
    let f = point - floor;
    let u = f * f * (3.0 - 2.0 * f);
    let (x, y, z) = (floor.x as i32, floor.y as i32, floor.z as i32);
    let corner = |dx: i32, dy: i32, dz: i32| hash(seed, x + dx, y + dy, z + dz);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let bottom = mix(
        mix(corner(0, 0, 0), corner(1, 0, 0), u.x),
        mix(corner(0, 1, 0), corner(1, 1, 0), u.x),
        u.y,
    );
    let top = mix(
        mix(corner(0, 0, 1), corner(1, 0, 1), u.x),
        mix(corner(0, 1, 1), corner(1, 1, 1), u.x),
        u.y,
    );
    mix(bottom, top, u.z)
}

fn fbm(seed: u64, point: Vec3) -> f32 {
    0.58 * noise3(seed, point)
        + 0.28
            * noise3(
                seed ^ 0x51ED_270B_9C4E_6A11,
                point * 2.07 + Vec3::splat(3.1),
            )
        + 0.14
            * noise3(
                seed ^ 0x2545_F491_4F6C_DD1D,
                point * 4.11 + Vec3::splat(7.7),
            )
}

fn lerp_colour(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn mul_colour(colour: [f32; 3], factor: f32) -> [f32; 3] {
    [
        (colour[0] * factor).clamp(0.0, 1.0),
        (colour[1] * factor).clamp(0.0, 1.0),
        (colour[2] * factor).clamp(0.0, 1.0),
    ]
}

/// Build the ground props for `tree`, with the crown of `tree_bounds` shading
/// the ground under it.
pub fn build(props: &GroundProps, tree: &TreeParams, tree_bounds: Bounds) -> GroundPropsMesh {
    let props = props.clamped();
    if !props.on {
        return GroundPropsMesh::default();
    }
    let mut rng = Rng::new(props.seed ^ tree.seed.rotate_left(13));
    let trunk_radius = (tree.base_radius * 1.15).max(0.1);
    let (rocks, placed) = scatter_rocks(&props, &mut rng, tree_bounds);
    let grass = scatter_grass(&props, &mut rng, &placed, trunk_radius, tree_bounds);
    GroundPropsMesh { grass, rocks }
}

/// One placed rock: where it sits, its size and its own seed.
struct PlacedRock {
    x: f32,
    z: f32,
    size: f32,
}

fn scatter_rocks(
    props: &GroundProps,
    rng: &mut Rng,
    tree_bounds: Bounds,
) -> (MeshData, Vec<PlacedRock>) {
    let mut mesh = MeshData::default();
    let count = props.rock_count;
    let boulders = (count / 4).max(1);
    let mut placed = Vec::with_capacity(count as usize);
    for index in 0..count {
        // The first few rocks are big boulders close to the trunk; the rest are
        // stones that step out toward the edge of the ground patch.
        let (size, radius) = if index < boulders {
            (
                props.rock_size * rng.range(0.95, 1.45),
                rng.range(1.0, props.rock_radius * 0.55),
            )
        } else {
            (
                props.rock_size * rng.range(0.26, 0.62),
                rng.range(props.rock_radius * 0.3, props.rock_radius),
            )
        };
        let angle = rng.range(0.0, TAU);
        let x = angle.cos() * radius;
        let z = angle.sin() * radius;
        placed.push(PlacedRock { x, z, size });
    }
    // Rocks are drawn with the stone detail of the bark shader, so each one
    // needs its own vertex colours and normals.
    for rock in &placed {
        append_rock(&mut mesh, props.rock, rock, rng, tree_bounds);
    }
    (mesh, placed)
}

fn append_rock(
    mesh: &mut MeshData,
    species: RockSpecies,
    rock: &PlacedRock,
    rng: &mut Rng,
    tree_bounds: Bounds,
) {
    let seed = rng.next();
    let sectors = 12u32;
    let rings = 8u32;
    let size = rock.size.max(0.02);
    let sx = size * rng.range(0.85, 1.2);
    let sy = size * species.flatness() * rng.range(0.9, 1.15);
    let sz = size * rng.range(0.85, 1.2);
    let yaw = rng.range(0.0, TAU);
    let tilt = rng.range(-0.16, 0.16);
    let base = Vec3::new(rock.x, 0.0, rock.z);
    // A rock sits a little under the ground, so its base reads as buried.
    // The buried part stays whole (no clamp), so the surface has no fold that
    // would draw a dark band around the foot.
    let sink = sy * 0.36;
    let shade = crate::generator::canopy_shade(base + Vec3::Y * sy * 0.6, &tree_bounds, 0.05);
    let colour = species.colour();
    let start = mesh.positions.len() as u32;
    let rotation = glam::Mat3::from_rotation_y(yaw) * glam::Mat3::from_rotation_z(tilt);
    for row in 0..=rings {
        let phi = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * row as f32 / rings as f32;
        for column in 0..=sectors {
            let theta = TAU * column as f32 / sectors as f32;
            let dir = Vec3::new(phi.cos() * theta.cos(), phi.sin(), phi.cos() * theta.sin());
            let lump = 1.0
                + 0.22 * (fbm(seed, dir * 1.7 + Vec3::splat(0.5)) - 0.5) * 2.0
                + 0.08 * (fbm(seed ^ 0x9E37_79B9, dir * 4.3 + Vec3::splat(1.7)) - 0.5) * 2.0;
            let local = Vec3::new(dir.x * sx, dir.y * sy, dir.z * sz) * lump;
            let point = base + rotation * local + Vec3::new(0.0, sy * 0.55 - sink, 0.0);
            let normal =
                (rotation * Vec3::new(dir.x / sx, dir.y / sy, dir.z / sz)).normalize_or_zero();
            // Stone colour: mottled plates, sun-bleached tops, a mossy foot.
            let mottle = 0.84 + 0.32 * fbm(seed ^ 0x5DEE_CE66, dir * 3.0 + Vec3::splat(2.3));
            let speck = noise3(seed ^ 0x1656_67B1, dir * 12.0);
            let top = normal.y.max(0.0);
            let foot = (1.0 - (point.y / (sy * 1.1).max(0.01))).clamp(0.0, 1.0);
            let moss =
                foot * foot * (0.4 + 0.6 * fbm(seed ^ 0x27D4_EB4F, dir * 2.4 + Vec3::splat(5.1)));
            let mut colour = mul_colour(colour, mottle * (0.9 + 0.22 * top));
            colour = lerp_colour(colour, [0.30, 0.36, 0.18], moss * 0.5);
            if speck > 0.78 {
                colour = lerp_colour(colour, [0.78, 0.78, 0.70], 0.22);
            }
            mesh.positions.push(point.to_array());
            mesh.normals.push(normal.to_array());
            mesh.uvs
                .push([column as f32 / sectors as f32, row as f32 / rings as f32]);
            mesh.colors.push(colour);
            mesh.shade.push(shade);
            mesh.sway.push(0.0);
            mesh.phase.push(0.0);
            mesh.pivots.push(base.to_array());
            mesh.trunk.push(0.0);
        }
    }
    let stride = sectors + 1;
    for row in 0..rings {
        for column in 0..sectors {
            let a = start + row * stride + column;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            mesh.indices.extend_from_slice(&[a, b, d, a, d, c]);
        }
    }
}

fn scatter_grass(
    props: &GroundProps,
    rng: &mut Rng,
    rocks: &[PlacedRock],
    trunk_radius: f32,
    tree_bounds: Bounds,
) -> MeshData {
    let mut mesh = MeshData::default();
    if props.grass_count == 0 {
        return mesh;
    }
    let species = props.grass;
    let mut placed = 0u32;
    let mut guard = 0u32;
    while placed < props.grass_count && guard < props.grass_count * 12 {
        guard += 1;
        // More tufts near the trunk than at the far edge of the patch.
        let radius = trunk_radius
            + (props.grass_radius - trunk_radius).max(0.1)
                * rng.unit().powf(0.72)
                * rng.range(0.85, 1.0);
        let angle = rng.range(0.0, TAU);
        let x = angle.cos() * radius;
        let z = angle.sin() * radius;
        // Natural gaps: thin the patch with a low-frequency noise.
        let patch = fbm(props.seed ^ 0x7F4A_7C15, Vec3::new(x * 0.55, 0.0, z * 0.55));
        if patch < 0.32 {
            continue;
        }
        // Keep the tufts off the stones.
        if rocks
            .iter()
            .any(|rock| (rock.x - x).hypot(rock.z - z) < rock.size * 0.85)
        {
            continue;
        }
        append_tuft(&mut mesh, species, props, x, z, rng, tree_bounds);
        placed += 1;
    }
    mesh
}

#[allow(clippy::too_many_arguments)]
fn append_tuft(
    mesh: &mut MeshData,
    species: GrassSpecies,
    props: &GroundProps,
    x: f32,
    z: f32,
    rng: &mut Rng,
    tree_bounds: Bounds,
) {
    let base = Vec3::new(x, 0.0, z);
    let shade = crate::generator::canopy_shade(base, &tree_bounds, rng.range(-0.06, 0.06));
    let tuft_scale = rng.range(0.8, 1.3);
    let height = props.grass_height * species.height() * tuft_scale;
    let blades = species.blades() + if rng.unit() > 0.6 { 1 } else { 0 };
    let colour = species.colour();
    let tip_colour = [
        (colour[0] * 1.12).min(1.0),
        (colour[1] * 1.06).min(1.0),
        (colour[2] * 0.74).min(1.0),
    ];
    let base_colour = mul_colour(colour, 0.5);
    for _ in 0..blades {
        let angle = rng.range(0.0, TAU);
        let outward = Vec3::new(angle.cos(), 0.0, angle.sin());
        let lean = rng.range(0.16, 0.5) * species.arch();
        let height = height * rng.range(0.6, 1.15);
        let arch = species.arch() * height * rng.range(0.25, 0.6);
        let width = species.blade_width() * tuft_scale * rng.range(0.8, 1.2);
        let side = Vec3::new(-outward.z, 0.0, outward.x);
        let dry = rng.unit() > 0.82;
        let tip = if dry {
            [
                (tip_colour[0] * 1.12).min(1.0),
                tip_colour[1] * 0.98,
                tip_colour[2] * 0.62,
            ]
        } else {
            tip_colour
        };
        let phase = rng.range(0.0, TAU);
        let rows = 4u32;
        let start = mesh.positions.len() as u32;
        for row in 0..rows {
            let t = row as f32 / (rows - 1) as f32;
            let horizontal = height * (lean.sin() * t + arch / height * t * t);
            let vertical = height * lean.cos() * t - arch * 0.5 * t * t;
            let centre = base + outward * horizontal + Vec3::Y * vertical.max(0.015);
            let half = width * (1.0 - 0.92 * t) * 0.5;
            let normal = {
                let tangent = outward * (lean.sin() + 2.0 * arch / height * t)
                    + Vec3::Y * (lean.cos() - arch / height * t);
                let normal = side.cross(tangent).normalize_or_zero();
                if normal.y < 0.0 { -normal } else { normal }
            };
            let colour = lerp_colour(base_colour, tip, t.powf(0.8));
            for offset in [-half, half] {
                let point = centre + side * offset;
                mesh.positions.push(point.to_array());
                mesh.normals.push(normal.to_array());
                mesh.uvs.push([if offset < 0.0 { 0.0 } else { 1.0 }, t]);
                mesh.colors.push(colour);
                mesh.shade.push((shade + 0.05 * t).min(1.0));
                mesh.sway.push(0.12 + 0.5 * t);
                mesh.phase.push(phase);
                mesh.pivots.push(base.to_array());
                mesh.trunk.push(0.0);
            }
        }
        for row in 0..rows - 1 {
            let left = start + row * 2;
            let right = left + 1;
            let next_left = left + 2;
            let next_right = left + 3;
            mesh.indices
                .extend_from_slice(&[left, right, next_right, left, next_right, next_left]);
        }
    }
}
