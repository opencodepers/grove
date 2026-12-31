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
/// Most clover patches one scene scatters among the grass.
pub const MAX_CLOVER: u32 = 160;
/// Most broadleaf rosettes one scene scatters among the grass.
pub const MAX_ROSETTES: u32 = 60;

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
            GrassSpecies::Meadow => 16,
            GrassSpecies::Fescue => 12,
            GrassSpecies::Bent => 22,
            GrassSpecies::Sedge => 11,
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
            GrassSpecies::Meadow => 0.050,
            GrassSpecies::Fescue => 0.060,
            GrassSpecies::Bent => 0.030,
            GrassSpecies::Sedge => 0.046,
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
    /// sRGB colour of the soil the ground grows from: the blade bases, the
    /// clover stems and the mossy feet of the rocks lean toward it.
    #[serde(default = "default_ground_color")]
    pub ground_color: [f32; 3],
    /// Grass density multiplier, 0 to 1, on the tufts and the small plants.
    /// 0 leaves the ground bare of grass.
    #[serde(default = "default_density")]
    pub grass_density: f32,
    /// Rock scatter multiplier, 0 to 1, on the stones. 0 leaves no rocks.
    #[serde(default = "default_density")]
    pub rock_scatter: f32,
    /// Clover patches among the grass.
    #[serde(default = "default_clover")]
    pub clover_count: u32,
    /// Broadleaf rosettes among the grass.
    #[serde(default = "default_rosettes")]
    pub rosette_count: u32,
}

fn default_ground_color() -> [f32; 3] {
    [0.20, 0.15, 0.10]
}

fn default_density() -> f32 {
    1.0
}

fn default_clover() -> u32 {
    30
}

fn default_rosettes() -> u32 {
    10
}

fn clamp_colour(colour: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    if colour.iter().all(|c| c.is_finite()) {
        colour.map(|c| c.clamp(0.0, 1.0))
    } else {
        fallback
    }
}

impl Default for GroundProps {
    fn default() -> Self {
        Self {
            on: true,
            seed: 7,
            grass: GrassSpecies::Meadow,
            grass_count: 260,
            grass_radius: 5.6,
            grass_height: 0.42,
            rock: RockSpecies::Limestone,
            rock_count: 18,
            rock_radius: 5.8,
            rock_size: 0.62,
            ground_color: default_ground_color(),
            grass_density: default_density(),
            rock_scatter: default_density(),
            clover_count: default_clover(),
            rosette_count: default_rosettes(),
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
            ground_color: clamp_colour(self.ground_color, default_ground_color()),
            grass_density: if self.grass_density.is_finite() {
                self.grass_density.clamp(0.0, 1.0)
            } else {
                1.0
            },
            rock_scatter: if self.rock_scatter.is_finite() {
                self.rock_scatter.clamp(0.0, 1.0)
            } else {
                1.0
            },
            clover_count: self.clover_count.min(MAX_CLOVER),
            rosette_count: self.rosette_count.min(MAX_ROSETTES),
        }
    }

    /// True when every value is at its default.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Grass tufts the density setting builds.
    pub fn tuft_count(&self) -> u32 {
        let clamped = self.clamped();
        (clamped.grass_count as f32 * clamped.grass_density).round() as u32
    }

    /// Rocks the scatter setting places.
    pub fn placed_rock_count(&self) -> u32 {
        let clamped = self.clamped();
        (clamped.rock_count as f32 * clamped.rock_scatter).round() as u32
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
    let count = props.placed_rock_count();
    if count == 0 {
        return (mesh, Vec::new());
    }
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
        append_rock(
            &mut mesh,
            props.rock,
            rock,
            rng,
            tree_bounds,
            props.ground_color,
        );
    }
    (mesh, placed)
}

/// One vertex of a rock before it is placed on the ground.
struct RockVertex {
    dir: Vec3,
    local: Vec3,
    /// 0 on a ridge, 1 in a crease: the stone is darker in its creases.
    crease: f32,
}

fn append_rock(
    mesh: &mut MeshData,
    species: RockSpecies,
    rock: &PlacedRock,
    rng: &mut Rng,
    tree_bounds: Bounds,
    ground_color: [f32; 3],
) {
    let seed = rng.next();
    let sectors = 14u32;
    let rings = 9u32;
    let size = rock.size.max(0.02);
    let sx = size * rng.range(0.85, 1.2);
    let sy = size * species.flatness() * rng.range(0.9, 1.15);
    let sz = size * rng.range(0.85, 1.2);
    let yaw = rng.range(0.0, TAU);
    let tilt = rng.range(-0.16, 0.16);
    let base = Vec3::new(rock.x, 0.0, rock.z);
    let rotation = glam::Mat3::from_rotation_y(yaw) * glam::Mat3::from_rotation_z(tilt);
    let colour = species.colour();
    let stride = sectors + 1;
    // First pass: the shape in the rock's own space. The boulder is a lumpy
    // ellipsoid carved by two noises: a broad swell that makes one side taller
    // and a ridged noise whose sharp creases read as fractured stone planes.
    let mut verts = Vec::with_capacity(((rings + 1) * stride) as usize);
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for row in 0..=rings {
        let phi = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * row as f32 / rings as f32;
        for column in 0..=sectors {
            let theta = TAU * column as f32 / sectors as f32;
            let dir = Vec3::new(phi.cos() * theta.cos(), phi.sin(), phi.cos() * theta.sin());
            let swell = (fbm(seed, dir * 1.5 + Vec3::splat(0.5)) - 0.5) * 2.0;
            let ridge = (fbm(seed ^ 0x9E37_79B9, dir * 2.7 + Vec3::splat(1.7)) - 0.5).abs() * 2.0;
            let fine = (noise3(seed ^ 0x2545_F491, dir * 5.3 + Vec3::splat(4.1)) - 0.5) * 2.0;
            let lump = 1.0 + 0.30 * swell - 0.20 * ridge + 0.06 * fine;
            let local = Vec3::new(dir.x * sx, dir.y * sy, dir.z * sz) * lump;
            let world_y = (rotation * local).y;
            min_y = min_y.min(world_y);
            max_y = max_y.max(world_y);
            verts.push(RockVertex {
                dir,
                local,
                crease: (ridge * 0.75 + 0.25 * (1.0 - (fine * 0.5 + 0.5))).clamp(0.0, 1.0),
            });
        }
    }
    // Ground the rock exactly: the lowest vertex sits a short way under the
    // ground plane, so no boulder floats and the buried part stays whole (no
    // clamp fold that would draw a dark band around the foot).
    let embed = (sy * 0.20).max(0.01);
    let lift = -embed - min_y;
    let shade =
        crate::generator::canopy_shade(base + Vec3::Y * (max_y + lift) * 0.6, &tree_bounds, 0.05);
    let soil = mul_colour(ground_color, 1.05);
    let start = mesh.positions.len() as u32;
    let mut index = 0usize;
    for row in 0..=rings {
        for column in 0..=sectors {
            let vertex = &verts[index];
            index += 1;
            let dir = vertex.dir;
            let point = base + rotation * vertex.local + Vec3::Y * lift;
            let normal =
                (rotation * Vec3::new(dir.x / sx, dir.y / sy, dir.z / sz)).normalize_or_zero();
            // Stone colour: mottled plates, sun-bleached tops, darker creases,
            // a mossy and soil-stained foot, and a few pale flecks.
            let mottle = 0.82 + 0.34 * fbm(seed ^ 0x5DEE_CE66, dir * 3.0 + Vec3::splat(2.3));
            let grain = 0.92 + 0.16 * noise3(seed ^ 0x1656_67B1, dir * 12.0);
            let speck = noise3(seed ^ 0x27D4_EB4F, dir * 17.0 + Vec3::splat(1.3));
            let top = normal.y.max(0.0);
            let height_above = (point.y / (max_y + lift).max(0.01)).clamp(0.0, 1.0);
            let foot = (1.0 - height_above * 1.6).clamp(0.0, 1.0);
            let moss =
                foot * foot * (0.35 + 0.65 * fbm(seed ^ 0x51ED_270B, dir * 2.4 + Vec3::splat(5.1)));
            let mut colour = mul_colour(colour, mottle * grain * (0.86 + 0.26 * top));
            colour = mul_colour(colour, 1.0 - 0.34 * (vertex.crease - 0.45).max(0.0));
            colour = lerp_colour(colour, mul_colour(soil, 0.82), foot * 0.35);
            colour = lerp_colour(colour, [0.30, 0.36, 0.18], moss * 0.5);
            if speck > 0.80 {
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
    let tufts = props.tuft_count();
    if tufts == 0 {
        return mesh;
    }
    let species = props.grass;
    let mut placed = 0u32;
    let mut guard = 0u32;
    while placed < tufts && guard < tufts * 12 {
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
    // Small plants among the grass: clover patches and low broadleaf rosettes.
    // They share the patch (and its gaps and stones) and follow the grass
    // density, so grass density 0 leaves the ground bare.
    let clover = (props.clover_count as f32 * props.grass_density).round() as u32;
    for _ in 0..clover {
        if let Some((x, z)) = scatter_spot(props, rng, rocks, trunk_radius) {
            append_clover(&mut mesh, props, x, z, rng, tree_bounds);
        }
    }
    let rosettes = (props.rosette_count as f32 * props.grass_density).round() as u32;
    for _ in 0..rosettes {
        if let Some((x, z)) = scatter_spot(props, rng, rocks, trunk_radius) {
            append_rosette(&mut mesh, props, x, z, rng, tree_bounds);
        }
    }
    mesh
}

/// One open spot inside the grassy patch, off the stones and the trunk.
fn scatter_spot(
    props: &GroundProps,
    rng: &mut Rng,
    rocks: &[PlacedRock],
    trunk_radius: f32,
) -> Option<(f32, f32)> {
    let inner = trunk_radius + 0.22;
    for _ in 0..12 {
        let radius = inner + (props.grass_radius * 0.94 - inner).max(0.1) * rng.unit().sqrt();
        let angle = rng.range(0.0, TAU);
        let x = angle.cos() * radius;
        let z = angle.sin() * radius;
        let patch = fbm(props.seed ^ 0x7F4A_7C15, Vec3::new(x * 0.55, 0.0, z * 0.55));
        if patch < 0.32 {
            continue;
        }
        if rocks
            .iter()
            .any(|rock| (rock.x - x).hypot(rock.z - z) < rock.size * 0.85)
        {
            continue;
        }
        return Some((x, z));
    }
    None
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
    let blades = species.blades() + if rng.unit() > 0.55 { 1 } else { 0 };
    let colour = species.colour();
    let soil = props.ground_color;
    // A small palette of blade tones: fresh light green, deep green, a warm
    // yellow-green and dry straw accents, so a tuft is not one flat colour.
    let deep = mul_colour(colour, 0.70);
    let light = [
        (colour[0] * 1.16 + 0.05).min(1.0),
        (colour[1] * 1.12 + 0.04).min(1.0),
        (colour[2] * 0.92).min(1.0),
    ];
    let yellow = [
        (colour[0] * 1.32 + 0.04).min(1.0),
        (colour[1] * 1.14).min(1.0),
        (colour[2] * 0.55).min(1.0),
    ];
    let straw = [0.70, 0.62, 0.34];
    let root_colour = lerp_colour(mul_colour(colour, 0.46), mul_colour(soil, 1.1), 0.40);
    for _ in 0..blades {
        let angle = rng.range(0.0, TAU);
        let outward = Vec3::new(angle.cos(), 0.0, angle.sin());
        let side = Vec3::new(-outward.z, 0.0, outward.x);
        let lean = rng.range(0.14, 0.52) * species.arch();
        let height = height * rng.range(0.55, 1.18);
        let arch = species.arch() * height * rng.range(0.32, 0.74);
        let width = species.blade_width() * tuft_scale * rng.range(0.72, 1.2);
        let twist = rng.range(-0.75, 0.75);
        let tone = rng.unit();
        let blade_tip = if tone < 0.18 {
            deep
        } else if tone < 0.48 {
            light
        } else if tone < 0.60 {
            yellow
        } else {
            mul_colour(colour, rng.range(0.94, 1.12))
        };
        let dry = rng.unit() > 0.86;
        let tip = if dry {
            mul_colour(straw, rng.range(0.88, 1.05))
        } else {
            mul_colour(blade_tip, rng.range(0.86, 1.12))
        };
        let blade_root = lerp_colour(root_colour, mul_colour(colour, 0.52), 0.45);
        let phase = rng.range(0.0, TAU);
        let rows = 5u32;
        let start = mesh.positions.len() as u32;
        for row in 0..rows {
            let t = row as f32 / (rows - 1) as f32;
            // A smooth bend along the blade: it leaves the ground at `lean`
            // and arches over toward the tip, then droops a little under its
            // own weight.
            let bend = t * t * (3.0 - 2.0 * t);
            let bend_rate = 6.0 * t * (1.0 - t);
            let horizontal = height * lean.sin() * t + arch * bend;
            let vertical = height * lean.cos() * t - arch * 0.55 * bend * t;
            let centre = base + outward * horizontal + Vec3::Y * vertical.max(0.02);
            let half = width * (1.0 - 0.94 * t).max(0.03) * 0.5;
            // The blade turns around its own length as it rises, so its face
            // catches the light differently at each height.
            let tw = twist * t;
            let edge = (side * tw.cos() + Vec3::Y * tw.sin()).normalize_or_zero();
            let tangent = (outward * (lean.sin() + arch / height * bend_rate)
                + Vec3::Y * (lean.cos() - arch * 0.55 / height * (bend + t * bend_rate)))
                .normalize_or_zero();
            let mut normal = edge.cross(tangent).normalize_or_zero();
            if normal.y < 0.0 {
                normal = -normal;
            }
            let colour = lerp_colour(blade_root, tip, t.powf(0.85));
            for offset in [-half, half] {
                let point = centre + edge * offset;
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

/// Push one two-sided ribbon vertex pair for a thin stem.
#[allow(clippy::too_many_arguments)]
fn push_stem(
    mesh: &mut MeshData,
    base: Vec3,
    top: Vec3,
    side: Vec3,
    colour_base: [f32; 3],
    colour_top: [f32; 3],
    shade: f32,
    phase: f32,
) {
    let start = mesh.positions.len() as u32;
    let rows = 3u32;
    let normal = side.cross(top - base).normalize_or_zero();
    for row in 0..rows {
        let t = row as f32 / (rows - 1) as f32;
        let centre = base.lerp(top, t) + Vec3::Y * (0.04 * (1.0 - t) * (1.0 - t));
        let colour = lerp_colour(colour_base, colour_top, t);
        for offset in [-1.0f32, 1.0] {
            mesh.positions.push((centre + side * offset).to_array());
            mesh.normals.push(normal.to_array());
            mesh.uvs.push([if offset < 0.0 { 0.0 } else { 1.0 }, t]);
            mesh.colors.push(colour);
            mesh.shade.push(shade);
            mesh.sway.push(0.1 + 0.35 * t);
            mesh.phase.push(phase);
            mesh.pivots.push(base.to_array());
            mesh.trunk.push(0.0);
        }
    }
    for row in 0..rows - 1 {
        let left = start + row * 2;
        let right = left + 1;
        mesh.indices
            .extend_from_slice(&[left, right, right + 2, left, right + 2, left + 2]);
    }
}

/// A three-leaflet clover head at `top`, lying nearly flat.
#[allow(clippy::too_many_arguments)]
fn push_leaflet(
    mesh: &mut MeshData,
    top: Vec3,
    dir: Vec3,
    across: Vec3,
    radius: f32,
    colour: [f32; 3],
    shade: f32,
    phase: f32,
) {
    let lift = 0.22 * radius;
    let heart = top + dir * radius * 0.42 + Vec3::Y * lift;
    let shoulder_l = top + dir * radius * 0.16 + across * radius * 0.52 + Vec3::Y * lift * 0.5;
    let shoulder_r = top + dir * radius * 0.16 - across * radius * 0.52 + Vec3::Y * lift * 0.5;
    let tip = top + dir * radius * 0.95 + Vec3::Y * (lift * 0.4);
    let root = top - dir * radius * 0.06;
    let points = [
        root, shoulder_l, tip, root, tip, shoulder_r, root, shoulder_r, heart, root, heart,
        shoulder_l,
    ];
    let normal = (across.cross(dir) + Vec3::Y * 0.6).normalize_or_zero();
    let start = mesh.positions.len() as u32;
    let darker = mul_colour(colour, 0.82);
    let lighter = [
        (colour[0] * 1.14).min(1.0),
        (colour[1] * 1.10).min(1.0),
        (colour[2] * 1.05).min(1.0),
    ];
    for (index, point) in points.iter().enumerate() {
        mesh.positions.push(point.to_array());
        mesh.normals.push(normal.to_array());
        mesh.uvs.push([0.5, if index % 3 == 2 { 1.0 } else { 0.0 }]);
        mesh.colors
            .push(if index % 3 == 0 { darker } else { lighter });
        mesh.shade.push(shade);
        mesh.sway.push(0.22);
        mesh.phase.push(phase);
        mesh.pivots.push(top.to_array());
        mesh.trunk.push(0.0);
    }
    for triangle in 0..4 {
        let a = start + triangle * 3;
        mesh.indices.extend_from_slice(&[a, a + 1, a + 2]);
    }
}

/// One clover patch: several thin stems, each with a three-leaflet head.
fn append_clover(
    mesh: &mut MeshData,
    props: &GroundProps,
    x: f32,
    z: f32,
    rng: &mut Rng,
    tree_bounds: Bounds,
) {
    let base = Vec3::new(x, 0.0, z);
    let shade = crate::generator::canopy_shade(base, &tree_bounds, rng.range(-0.05, 0.05));
    let soil = props.ground_color;
    let stems = 3 + (rng.next() % 4) as u32;
    let size = (props.grass_height / 0.50).clamp(0.6, 1.6);
    let green = [0.38, 0.60, 0.25];
    for _ in 0..stems {
        let angle = rng.range(0.0, TAU);
        let dist = rng.range(0.0, 0.17);
        let root = base + Vec3::new(angle.cos() * dist, 0.0, angle.sin() * dist);
        let height = props.grass_height * rng.range(0.16, 0.30);
        let lean = rng.range(-0.35, 0.35);
        let side_angle = rng.range(0.0, TAU);
        let side = Vec3::new(side_angle.cos(), 0.0, side_angle.sin()) * 0.0055;
        let top = root
            + Vec3::new(angle.cos() * lean, 0.0, angle.sin() * lean) * height
            + Vec3::Y * height;
        let patch_green = mul_colour(green, rng.range(0.86, 1.12));
        let c_root = lerp_colour(mul_colour(patch_green, 0.42), mul_colour(soil, 1.1), 0.35);
        let phase = rng.range(0.0, TAU);
        push_stem(mesh, root, top, side, c_root, patch_green, shade, phase);
        let head_yaw = rng.range(0.0, TAU);
        for leaf in 0..3 {
            let la = head_yaw + leaf as f32 * TAU / 3.0 + rng.range(-0.28, 0.28);
            let dir = Vec3::new(la.cos(), 0.0, la.sin());
            let across = Vec3::new(-la.sin(), 0.0, la.cos());
            let radius = rng.range(0.030, 0.050) * size;
            push_leaflet(
                mesh,
                top + Vec3::Y * 0.006,
                dir,
                across,
                radius,
                mul_colour(patch_green, rng.range(0.9, 1.12)),
                shade,
                phase,
            );
        }
    }
}

/// One low broadleaf rosette: pointed leaves radiating from the ground, each
/// with a curved midrib and a soft twist.
fn append_rosette(
    mesh: &mut MeshData,
    props: &GroundProps,
    x: f32,
    z: f32,
    rng: &mut Rng,
    tree_bounds: Bounds,
) {
    let base = Vec3::new(x, 0.0, z);
    let shade = crate::generator::canopy_shade(base, &tree_bounds, rng.range(-0.05, 0.05));
    let soil = props.ground_color;
    let leaves = 6 + (rng.next() % 4) as u32;
    let size = (props.grass_height / 0.50).clamp(0.6, 1.6);
    let deep = [0.20, 0.42, 0.17];
    let light = [0.42, 0.64, 0.26];
    let start_angle = rng.range(0.0, TAU);
    for leaf in 0..leaves {
        let angle = start_angle + leaf as f32 * TAU / leaves as f32 + rng.range(-0.22, 0.22);
        let outward = Vec3::new(angle.cos(), 0.0, angle.sin());
        let side = Vec3::new(-outward.z, 0.0, outward.x);
        let length = rng.range(0.17, 0.30) * size;
        let width = length * rng.range(0.34, 0.46);
        let lift = rng.range(0.35, 0.85);
        let twist = rng.range(-0.35, 0.35);
        let blade = lerp_colour(deep, light, rng.unit());
        let tip_colour = mul_colour(
            lerp_colour(blade, [0.50, 0.66, 0.28], 0.45),
            rng.range(0.92, 1.08),
        );
        let root_colour = lerp_colour(mul_colour(blade, 0.55), mul_colour(soil, 1.1), 0.30);
        let phase = rng.range(0.0, TAU);
        let rows = 6u32;
        let start = mesh.positions.len() as u32;
        for row in 0..rows {
            let t = row as f32 / (rows - 1) as f32;
            // The leaf rises from the crown and arches out and down to a tip.
            let reach = length * (0.20 * t + 0.80 * (0.5 - 0.5 * (1.0 - t).powi(2)));
            let rise =
                length * lift * (std::f32::consts::PI * t * 0.78).sin() - 0.02 * length * t * t;
            let centre = base + outward * reach + Vec3::Y * (0.012 + rise.max(0.0));
            let profile = (std::f32::consts::PI * t.clamp(0.0, 1.0).powf(0.72))
                .sin()
                .max(0.05);
            let half = width * 0.5 * profile;
            let tw = twist * t;
            let edge = (side * tw.cos() + Vec3::Y * tw.sin()).normalize_or_zero();
            let mut normal = edge.cross(outward).normalize_or_zero();
            if normal.y < 0.0 {
                normal = -normal;
            }
            let colour = lerp_colour(root_colour, tip_colour, t.powf(0.9));
            for offset in [-half, half] {
                let point = centre + edge * offset;
                mesh.positions.push(point.to_array());
                mesh.normals.push(normal.to_array());
                mesh.uvs.push([if offset < 0.0 { 0.0 } else { 1.0 }, t]);
                mesh.colors.push(colour);
                mesh.shade.push((shade + 0.06 * t).min(1.0));
                mesh.sway.push(0.10 + 0.4 * t);
                mesh.phase.push(phase);
                mesh.pivots.push(base.to_array());
                mesh.trunk.push(0.0);
            }
        }
        for row in 0..rows - 1 {
            let left = start + row * 2;
            let right = left + 1;
            mesh.indices
                .extend_from_slice(&[left, right, right + 2, left, right + 2, left + 2]);
        }
    }
}
