//! Forest mode: one generated tree, scattered across a ground area as many.
//!
//! The instances come from the scatter seed alone, so the same seed gives the
//! same forest on every run. Each instance gets a scale, a Y rotation and a
//! seed offset, and the generator builds that instance from the same parameters
//! as the single tree. A change to the tree therefore changes the whole forest.
//!
//! Every tree is posed in the wind from the same time value. One tree costs one
//! pass over its own vertices, so a forest frame is linear in the tree count and
//! never grows with its square.

use crate::billboard::Billboard;
use crate::generator;
use crate::lod::{LOD_COUNT, billboard_screen_size};
use crate::mesh::{Bounds, MeshData, TreeMesh};
use crate::model::{TreeParams, Wind};
use crate::species::{SeedMode, Variation};
use crate::time::Instant;
use crate::tree::terrain::{self, GroundKind, Heightfield};
use crate::wind::PoseCache;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Fewest trees a forest can hold.
pub const MIN_COUNT: u32 = 2;
/// Most trees a forest can hold.
pub const MAX_COUNT: u32 = 5000;
/// The level a tree reaches when the billboard takes over.
pub const BILLBOARD_LEVEL: usize = 4;

/// The two ways one scene can grow its trees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SceneMode {
    /// One tree, as every scene before Forest mode.
    #[default]
    SingleTree,
    /// One tree scattered across a ground area.
    Forest,
}

impl SceneMode {
    pub const ALL: [SceneMode; 2] = [SceneMode::SingleTree, SceneMode::Forest];

    pub fn label(self) -> &'static str {
        match self {
            SceneMode::SingleTree => "Single tree",
            SceneMode::Forest => "Forest",
        }
    }

    pub fn is_forest(self) -> bool {
        self == SceneMode::Forest
    }
}

/// How the scatter decides how many trees to place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScatterMode {
    /// Use the tree count directly.
    #[default]
    Count,
    /// Derive the count from trees per 100 square meters and the area.
    Density,
}

impl ScatterMode {
    pub const ALL: [ScatterMode; 2] = [ScatterMode::Count, ScatterMode::Density];

    pub fn label(self) -> &'static str {
        match self {
            ScatterMode::Count => "Count",
            ScatterMode::Density => "Density",
        }
    }
}

/// Everything Forest mode scatters, saved in the scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ForestParams {
    /// Trees to place, 2 to 5000.
    pub count: u32,
    /// Width of the ground area, in meters.
    pub width: f32,
    /// Depth of the ground area, in meters.
    pub depth: f32,
    /// The scatter seed. It places, turns, scales and offsets every tree.
    pub seed: u64,
    /// How far a tree may move from its cell centre, 0 to 1 of half a cell.
    pub jitter: f32,
    /// Smallest scale of an instance.
    pub scale_min: f32,
    /// Largest scale of an instance.
    pub scale_max: f32,
    /// How far an instance may turn about Y, in degrees.
    pub rotation_degrees: f32,
    /// The seed step between two neighbouring trees, 1 to 10000.
    pub seed_offset: u32,
    /// Flat rectangle ground or heightfield ground.
    pub ground: GroundKind,
    /// Height of the hills, in meters.
    pub hill_height: f32,
    /// Distance between two hill crests, in meters.
    pub hill_scale: f32,
    /// Count directly or derive the count from density.
    pub placement: ScatterMode,
    /// Trees per 100 square meters when placement is Density.
    pub density: f32,
    /// Smallest ground slope a tree may stand on, in degrees.
    pub slope_min: f32,
    /// Largest ground slope a tree may stand on, in degrees.
    pub slope_max: f32,
    /// Smallest distance between two tree bases, in meters. 0 turns it off.
    pub spacing: f32,
}

impl Default for ForestParams {
    fn default() -> Self {
        Self {
            count: 50,
            width: 60.0,
            depth: 60.0,
            seed: 2026,
            jitter: 0.6,
            scale_min: 0.8,
            scale_max: 1.25,
            rotation_degrees: 360.0,
            seed_offset: 97,
            ground: GroundKind::Flat,
            hill_height: 6.0,
            hill_scale: 45.0,
            placement: ScatterMode::Count,
            density: 1.4,
            slope_min: 0.0,
            slope_max: 90.0,
            spacing: 1.0,
        }
    }
}

impl ForestParams {
    /// The range the count slider allows.
    pub const COUNT: std::ops::RangeInclusive<u32> = MIN_COUNT..=MAX_COUNT;
    /// The range an area side allows, in meters.
    pub const AREA: std::ops::RangeInclusive<f32> = 2.0..=200.0;
    /// The range a jitter allows.
    pub const JITTER: std::ops::RangeInclusive<f32> = 0.0..=1.0;
    /// The range an instance scale allows.
    pub const SCALE: std::ops::RangeInclusive<f32> = 0.4..=2.0;
    /// The range a Y rotation allows, in degrees.
    pub const ROTATION: std::ops::RangeInclusive<f32> = 0.0..=360.0;
    /// The range of the seed step.
    pub const SEED_STEP: std::ops::RangeInclusive<u32> = 1..=10_000;
    /// The range of the hill height, in meters.
    pub const HILL_HEIGHT: std::ops::RangeInclusive<f32> = 0.0..=30.0;
    /// The range of the hill wavelength, in meters.
    pub const HILL_SCALE: std::ops::RangeInclusive<f32> = 5.0..=250.0;
    /// The range of the density, in trees per 100 square meters.
    pub const DENSITY: std::ops::RangeInclusive<f32> = 0.1..=100.0;
    /// The range of a ground slope limit, in degrees.
    pub const SLOPE: std::ops::RangeInclusive<f32> = 0.0..=90.0;
    /// The range of the minimum spacing, in meters.
    pub const SPACING: std::ops::RangeInclusive<f32> = 0.0..=20.0;

    /// Keep every value inside the ranges the controls allow.
    pub fn clamped(&self) -> Self {
        let scale_min = self
            .scale_min
            .clamp(*Self::SCALE.start(), *Self::SCALE.end());
        let scale_max = self
            .scale_max
            .clamp(*Self::SCALE.start(), *Self::SCALE.end())
            .max(scale_min);
        let slope_min = self
            .slope_min
            .clamp(*Self::SLOPE.start(), *Self::SLOPE.end());
        let slope_max = self
            .slope_max
            .clamp(*Self::SLOPE.start(), *Self::SLOPE.end())
            .max(slope_min);
        Self {
            count: self.count.clamp(MIN_COUNT, MAX_COUNT),
            width: self.width.clamp(*Self::AREA.start(), *Self::AREA.end()),
            depth: self.depth.clamp(*Self::AREA.start(), *Self::AREA.end()),
            seed: self.seed,
            jitter: self
                .jitter
                .clamp(*Self::JITTER.start(), *Self::JITTER.end()),
            scale_min,
            scale_max,
            rotation_degrees: self
                .rotation_degrees
                .clamp(*Self::ROTATION.start(), *Self::ROTATION.end()),
            seed_offset: self
                .seed_offset
                .clamp(*Self::SEED_STEP.start(), *Self::SEED_STEP.end()),
            ground: self.ground,
            hill_height: self
                .hill_height
                .clamp(*Self::HILL_HEIGHT.start(), *Self::HILL_HEIGHT.end()),
            hill_scale: self
                .hill_scale
                .clamp(*Self::HILL_SCALE.start(), *Self::HILL_SCALE.end()),
            placement: self.placement,
            density: self
                .density
                .clamp(*Self::DENSITY.start(), *Self::DENSITY.end()),
            slope_min,
            slope_max,
            spacing: self
                .spacing
                .clamp(*Self::SPACING.start(), *Self::SPACING.end()),
        }
    }

    /// The number of trees after Count or Density is applied.
    pub fn resolved_count(&self) -> u32 {
        let value = self.clamped();
        match value.placement {
            ScatterMode::Count => value.count,
            ScatterMode::Density => {
                let trees = value.density * value.width * value.depth / 100.0;
                trees.round().clamp(MIN_COUNT as f32, MAX_COUNT as f32) as u32
            }
        }
    }

    /// The ground heightfield these values describe.
    pub fn heightfield(&self) -> Heightfield {
        let value = self.clamped();
        Heightfield::new(
            value.ground,
            value.hill_height,
            value.hill_scale,
            value.seed,
        )
    }

    /// Ground height at `x`, `z`, in meters.
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        self.heightfield().height(x, z)
    }

    /// Ground slope at `x`, `z`, in degrees.
    pub fn slope_at(&self, x: f32, z: f32) -> f32 {
        self.heightfield().slope_degrees(x, z)
    }

    /// The heightfield wire grid for the viewport. Empty on flat ground.
    pub fn terrain_wire_lines(&self) -> Vec<[f32; 3]> {
        let value = self.clamped();
        if !value.ground.is_heightfield() {
            return Vec::new();
        }
        let field = value.heightfield();
        let columns = (value.width / 2.4).round().clamp(8.0, 64.0) as usize;
        let rows = (value.depth / 2.4).round().clamp(8.0, 64.0) as usize;
        terrain::wire_lines(&field, value.width * 0.5, value.depth * 0.5, columns, rows)
    }
}

/// One placed tree on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeInstance {
    /// Place in the list, from 0.
    pub index: u32,
    /// Ground position, `[x, z]` in meters.
    pub position: [f32; 2],
    /// Ground height at this position, in meters.
    pub ground_height: f32,
    /// Turn about Y, in degrees.
    pub rotation_degrees: f32,
    /// Uniform scale of this tree.
    pub scale: f32,
    /// The seed step this tree adds. No two trees share one.
    pub seed_offset: u64,
}

impl TreeInstance {
    /// The seed this tree is built from. `base` is the seed of the single tree
    /// and `scatter` the forest seed, so both shape the forest.
    pub fn tree_seed(&self, base: u64, scatter: u64) -> u64 {
        seed_for(base, scatter, self.seed_offset)
    }

    /// The world position of the tree's base.
    pub fn origin(&self) -> Vec3 {
        Vec3::new(self.position[0], self.ground_height, self.position[1])
    }
}

/// The seed one instance is built from. A different offset always gives a
/// different seed, so no two trees share a trunk.
pub fn seed_for(base: u64, scatter: u64, offset: u64) -> u64 {
    base ^ mix64(scatter.wrapping_add(mix64(offset)))
}

/// How a forest turns species variation into per-tree differences.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ForestVariation {
    /// The species variation ranges and whole-plant seed.
    pub variation: Variation,
    /// Fixed keeps the base seed for every tree. Random gives each tree its
    /// own seed derived from the forest seed and the tree key.
    pub seed_mode: SeedMode,
    /// Added to every tree key, so an individual offset can select another
    /// forest while the scatter seed stays the same.
    pub individual_offset: u64,
}

impl ForestVariation {
    /// The settings for one tree of the forest.
    pub fn params_for(
        &self,
        params: &TreeParams,
        scatter: u64,
        instance: &TreeInstance,
    ) -> TreeParams {
        let key = instance.tree_seed(self.individual_offset, scatter);
        self.variation.apply_individual(params, self.seed_mode, key)
    }
}

/// Build one instance from species variation instead of the old per-tree seed
/// jitter. The shape differs through the variation ranges, and in Random mode
/// each tree also gets its own seed. The forest seed decides the layout and
/// the key, so the same seed gives the same forest.
fn build_one_varied(
    params: &TreeParams,
    scatter: u64,
    variation: &ForestVariation,
    instance: &TreeInstance,
    level: usize,
    growth: f32,
) -> TreeMesh {
    let seed_params = variation.params_for(params, scatter, instance);
    generator::generate_level(&seed_params, level, growth)
}

/// A small deterministic random stream. No clock, no global state.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(mix64(seed) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix64(self.0)
    }

    /// A value in 0..1.
    fn unit(&mut self) -> f32 {
        ((self.next() >> 40) as f32) / ((1u64 << 24) as f32)
    }

    /// A value in -1..1.
    fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

/// The splitmix64 finalizer: a fast, well mixed 64 bit hash.
fn mix64(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

/// Place trees on a jittered grid across the area, with density, ground
/// height, slope limits and a minimum spacing rule.
///
/// Only the scatter seed and the index of a tree set its scale, its turn and its
/// seed offset, so a smaller count keeps the trees that both counts share. The
/// grid itself follows the resolved count and the area, because the trees spread
/// over the whole ground. A tree that breaks a slope limit or the spacing rule
/// tries another spot before it is left out.
pub fn instances(forest: &ForestParams) -> Vec<TreeInstance> {
    let forest = forest.clamped();
    let count = forest.resolved_count();
    let aspect = forest.width / forest.depth.max(0.001);
    let columns = ((count as f32 * aspect).sqrt().round() as u32).clamp(1, count.max(1));
    let rows = count.div_ceil(columns);
    let cell_width = forest.width / columns as f32;
    let cell_depth = forest.depth / rows as f32;
    let step = forest.seed_offset as u64;
    let field = forest.heightfield();
    let spacing = forest.spacing.max(0.0);
    let spacing_sq = spacing * spacing;
    let grid_size = spacing.max(0.001);
    let mut occupied: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    let mut placed: Vec<TreeInstance> = Vec::with_capacity(count as usize);

    for index in 0..count {
        let mut base = Rng::new(forest.seed ^ mix64(index as u64 + 1));
        let offset_x = base.signed();
        let offset_z = base.signed();
        let scale_t = base.unit();
        let turn = base.unit();
        let scale = forest.scale_min + (forest.scale_max - forest.scale_min) * scale_t;
        let rotation_degrees = turn * forest.rotation_degrees;
        let seed_offset = index as u64 * step;

        let mut accepted = None;
        for attempt in 0..64u64 {
            let mut rng = Rng::new(
                forest.seed
                    ^ mix64(index as u64 + 1)
                    ^ mix64(attempt.wrapping_mul(0x9E37_79B9_7F4A_7C15) + 17),
            );
            let (mut x, mut z) = if attempt == 0 {
                let column = index % columns;
                let row = index / columns;
                (
                    -forest.width * 0.5
                        + (column as f32 + 0.5) * cell_width
                        + offset_x * cell_width * 0.5 * forest.jitter,
                    -forest.depth * 0.5
                        + (row as f32 + 0.5) * cell_depth
                        + offset_z * cell_depth * 0.5 * forest.jitter,
                )
            } else {
                (
                    -forest.width * 0.5 + rng.unit() * forest.width,
                    -forest.depth * 0.5 + rng.unit() * forest.depth,
                )
            };
            x = x.clamp(-forest.width * 0.5, forest.width * 0.5);
            z = z.clamp(-forest.depth * 0.5, forest.depth * 0.5);
            let slope = field.slope_degrees(x, z);
            if slope < forest.slope_min - 1e-3 || slope > forest.slope_max + 1e-3 {
                continue;
            }
            if spacing > 0.0 {
                let cx = (x / grid_size).floor() as i32;
                let cz = (z / grid_size).floor() as i32;
                let mut clear = true;
                'cells: for dx in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(bucket) = occupied.get(&(cx + dx, cz + dz)) {
                            for &other in bucket {
                                let point = placed[other].position;
                                let ddx = x - point[0];
                                let ddz = z - point[1];
                                if ddx * ddx + ddz * ddz < spacing_sq - 1e-6 {
                                    clear = false;
                                    break 'cells;
                                }
                            }
                        }
                    }
                }
                if !clear {
                    continue;
                }
            }
            accepted = Some(TreeInstance {
                index: placed.len() as u32,
                position: [x, z],
                ground_height: field.height(x, z),
                rotation_degrees,
                scale,
                seed_offset,
            });
            break;
        }
        if let Some(tree) = accepted {
            if spacing > 0.0 {
                let cx = (tree.position[0] / grid_size).floor() as i32;
                let cz = (tree.position[1] / grid_size).floor() as i32;
                occupied.entry((cx, cz)).or_default().push(placed.len());
            }
            placed.push(tree);
        }
    }
    placed
}

/// The camera a forest picks its levels from. The eye is in meters, the field
/// of view in degrees and the billboard size a screen height fraction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForestCamera {
    pub eye: Vec3,
    pub fov_degrees: f32,
    /// Screen height fraction where each LOD takes over.
    pub lod_switch: [f32; 3],
    /// Screen height fraction where the billboard takes over.
    pub billboard_size: f32,
}

impl ForestCamera {
    /// The camera of the app or a render, from the tree settings.
    pub fn new(eye: Vec3, fov_degrees: f32, params: &TreeParams, lod_count: u32) -> Self {
        Self {
            eye,
            fov_degrees,
            lod_switch: params.lod_switch,
            billboard_size: billboard_screen_size(lod_count),
        }
    }

    /// How much of the frame a tree of `height` fills at `distance`.
    pub fn screen_fraction(&self, distance: f32, height: f32) -> f32 {
        let half = (self.fov_degrees.clamp(10.0, 100.0) * 0.5).to_radians();
        let span = 2.0 * distance.max(0.05) * half.tan();
        (height / span.max(1e-4)).clamp(0.0, 1.0)
    }

    /// The level a tree at `distance` with `height` uses. `BILLBOARD_LEVEL` is
    /// the crossed-card billboard.
    pub fn level_for(&self, distance: f32, height: f32) -> usize {
        let fraction = self.screen_fraction(distance, height);
        if fraction < self.billboard_size {
            return BILLBOARD_LEVEL;
        }
        let mut level = 0;
        for (index, threshold) in self.lod_switch.iter().enumerate() {
            if fraction < *threshold {
                level = index + 1;
            }
        }
        level.min(LOD_COUNT as usize - 1)
    }

    /// The distance from the eye to the middle of one tree.
    pub fn distance_to(&self, instance: &TreeInstance, height: f32) -> f32 {
        let centre = instance.origin() + Vec3::new(0.0, height * instance.scale * 0.5, 0.0);
        (centre - self.eye).length()
    }
}

/// How many trees of each level a forest holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LodCounts {
    /// Trees at LOD0, LOD1, LOD2 and LOD3.
    pub levels: [usize; LOD_COUNT as usize],
    /// Trees that dropped to a billboard.
    pub billboards: usize,
}

impl LodCounts {
    pub fn level(&self, level: usize) -> usize {
        if level >= LOD_COUNT as usize {
            self.billboards
        } else {
            self.levels[level]
        }
    }

    pub fn total(&self) -> usize {
        self.levels.iter().sum::<usize>() + self.billboards
    }
}

/// One built tree of the forest, in its own local space.
#[derive(Clone, Debug, PartialEq)]
pub struct ForestTree {
    pub instance: TreeInstance,
    /// The level this tree is built at, `BILLBOARD_LEVEL` for a billboard.
    pub level: usize,
    /// The tree at its level, around the origin and with Y from the ground.
    pub mesh: TreeMesh,
}

impl ForestTree {
    pub fn is_billboard(&self) -> bool {
        self.level >= BILLBOARD_LEVEL
    }
}

/// A whole forest: the instances, their meshes and their level counts.
pub struct ForestScene {
    pub forest: ForestParams,
    pub trees: Vec<ForestTree>,
    pub counts: LodCounts,
    /// Triangles of every tree at the level it is built at.
    pub triangles: usize,
    /// Milliseconds the build took.
    pub build_ms: f64,
    /// The tree parameters every instance is built from.
    params: TreeParams,
    growth: f32,
    /// The meshes already built for a tree, by level. A camera move builds
    /// only the levels that tree now needs, so a zoom is cheap.
    cache: Vec<[Option<TreeMesh>; LOD_COUNT as usize]>,
    /// The billboard every far tree shares, when one was baked.
    billboard: Option<Billboard>,
    /// The posed copy of each tree. Wind writes these; the meshes stay still.
    posed: Vec<TreeMesh>,
    caches: Vec<PoseCache>,
    /// The species variation used to build the trees, when one was given.
    variation: Option<ForestVariation>,
}

impl ForestScene {
    /// Build every tree at the level its distance asks for.
    ///
    /// `billboard` is the baked billboard of the single tree. It is shared by
    /// every tree that dropped to a billboard, which is how a forest atlas
    /// works; the instance still turns and scales it.
    pub fn build(
        params: &TreeParams,
        forest: &ForestParams,
        growth: f32,
        camera: &ForestCamera,
        billboard: Option<&Billboard>,
    ) -> Self {
        let started = Instant::now();
        let forest = forest.clamped();
        let instances = instances(&forest);
        let height = generator::generate_level(params, 0, growth)
            .bounds
            .size()
            .y
            .max(0.5);
        let billboard = billboard.cloned();
        let mut trees = Vec::with_capacity(instances.len());
        for instance in instances {
            let distance = camera.distance_to(&instance, height);
            let level = camera.level_for(distance, height * instance.scale);
            let mesh = if let Some(billboard) = &billboard {
                if level >= BILLBOARD_LEVEL {
                    let view = billboard
                        .view_index_for_azimuth(camera_local_azimuth(&instance, camera.eye));
                    billboard.view_mesh(view)
                } else {
                    build_one(params, forest.seed, &instance, level, growth)
                }
            } else {
                // With no baked billboard a far tree keeps the coarsest mesh.
                build_one(
                    params,
                    forest.seed,
                    &instance,
                    level.min(LOD_COUNT as usize - 1),
                    growth,
                )
            };
            trees.push(ForestTree {
                instance,
                level,
                mesh,
            });
        }
        Self::from_trees(
            params.clone(),
            forest,
            growth,
            trees,
            billboard,
            started.elapsed().as_secs_f64() * 1000.0,
            None,
        )
    }

    /// Build every tree from the species variation ranges and seed mode.
    /// The old per-tree seed jitter is replaced by the variation draw, so a
    /// forest from one species looks natural and stays reproducible from the
    /// forest seed.
    pub fn build_with_variation(
        params: &TreeParams,
        forest: &ForestParams,
        variation: &ForestVariation,
        growth: f32,
        camera: &ForestCamera,
        billboard: Option<&Billboard>,
    ) -> Self {
        let started = Instant::now();
        let forest = forest.clamped();
        let instances = instances(&forest);
        let height = generator::generate_level(params, 0, growth)
            .bounds
            .size()
            .y
            .max(0.5);
        let billboard = billboard.cloned();
        let mut trees = Vec::with_capacity(instances.len());
        for instance in instances {
            let distance = camera.distance_to(&instance, height);
            let level = camera.level_for(distance, height * instance.scale);
            let mesh = if let Some(billboard) = &billboard {
                if level >= BILLBOARD_LEVEL {
                    let view = billboard
                        .view_index_for_azimuth(camera_local_azimuth(&instance, camera.eye));
                    billboard.view_mesh(view)
                } else {
                    build_one_varied(params, forest.seed, variation, &instance, level, growth)
                }
            } else {
                build_one_varied(
                    params,
                    forest.seed,
                    variation,
                    &instance,
                    level.min(LOD_COUNT as usize - 1),
                    growth,
                )
            };
            trees.push(ForestTree {
                instance,
                level,
                mesh,
            });
        }
        Self::from_trees(
            params.clone(),
            forest,
            growth,
            trees,
            billboard,
            started.elapsed().as_secs_f64() * 1000.0,
            Some(*variation),
        )
    }

    /// Build every tree at LOD0 from species variation, with no billboard.
    pub fn build_export_with_variation(
        params: &TreeParams,
        forest: &ForestParams,
        variation: &ForestVariation,
        growth: f32,
        level: usize,
    ) -> Self {
        Self::build_export_at_with_variation(params, forest, variation, growth, level)
    }

    /// Build every tree at one LOD from species variation, with no billboard.
    pub fn build_export_at_with_variation(
        params: &TreeParams,
        forest: &ForestParams,
        variation: &ForestVariation,
        growth: f32,
        level: usize,
    ) -> Self {
        let started = Instant::now();
        let level = level.min(LOD_COUNT as usize - 1);
        let forest = forest.clamped();
        let trees = instances(&forest)
            .into_iter()
            .map(|instance| {
                let seed_params = variation.params_for(params, forest.seed, &instance);
                ForestTree {
                    instance,
                    level,
                    mesh: generator::generate_level(&seed_params, level, growth),
                }
            })
            .collect();
        Self::from_trees(
            params.clone(),
            forest,
            growth,
            trees,
            None,
            started.elapsed().as_secs_f64() * 1000.0,
            Some(*variation),
        )
    }

    /// Build every tree at LOD0, with no billboard. This is what an export
    /// writes, so the file does not depend on the camera.
    pub fn build_export(params: &TreeParams, forest: &ForestParams, growth: f32) -> Self {
        Self::build_export_at(params, forest, growth, 0)
    }

    /// Build every tree at the level an export asks for, with no billboard.
    /// Every tree carries the same level, so the file is one LOD set.
    pub fn build_export_at(
        params: &TreeParams,
        forest: &ForestParams,
        growth: f32,
        level: usize,
    ) -> Self {
        let started = Instant::now();
        let level = level.min(LOD_COUNT as usize - 1);
        let forest = forest.clamped();
        let trees = instances(&forest)
            .into_iter()
            .map(|instance| {
                let mut seed_params = params.clone();
                seed_params.seed = instance.tree_seed(params.seed, forest.seed);
                ForestTree {
                    instance,
                    level,
                    mesh: generator::generate_level(&seed_params, level, growth),
                }
            })
            .collect();
        Self::from_trees(
            params.clone(),
            forest,
            growth,
            trees,
            None,
            started.elapsed().as_secs_f64() * 1000.0,
            None,
        )
    }

    fn from_trees(
        params: TreeParams,
        forest: ForestParams,
        growth: f32,
        trees: Vec<ForestTree>,
        billboard: Option<Billboard>,
        build_ms: f64,
        variation: Option<ForestVariation>,
    ) -> Self {
        let mut cache: Vec<[Option<TreeMesh>; LOD_COUNT as usize]> = trees
            .iter()
            .map(|_| std::array::from_fn(|_| None))
            .collect();
        for (slot, tree) in cache.iter_mut().zip(&trees) {
            if !tree.is_billboard() {
                slot[tree.level.min(LOD_COUNT as usize - 1)] = Some(tree.mesh.clone());
            }
        }
        let posed = trees.iter().map(|tree| tree.mesh.clone()).collect();
        let caches = trees.iter().map(|_| PoseCache::default()).collect();
        let mut scene = Self {
            forest,
            trees,
            counts: LodCounts::default(),
            triangles: 0,
            build_ms,
            params,
            growth,
            cache,
            billboard,
            posed,
            caches,
            variation,
        };
        scene.count_levels();
        scene
    }

    /// Give every tree the level its distance asks for now. Only a tree whose
    /// level changed is built again, and a level it used before comes from the
    /// cache, so a camera move does not rebuild the forest.
    ///
    /// Returns true when any tree changed level.
    pub fn relevel(&mut self, camera: &ForestCamera) -> bool {
        let height = self.tallest().max(0.5);
        let mut changed = false;
        for index in 0..self.trees.len() {
            let instance = self.trees[index].instance;
            let distance = camera.distance_to(&instance, height);
            let level = camera.level_for(distance, height);
            let same_level = level == self.trees[index].level;
            if same_level && level < BILLBOARD_LEVEL {
                continue;
            }
            let mesh = if level >= BILLBOARD_LEVEL {
                if let Some(billboard) = &self.billboard {
                    let view = billboard
                        .view_index_for_azimuth(camera_local_azimuth(&instance, camera.eye));
                    billboard.view_mesh(view)
                } else if let Some(variation) = &self.variation {
                    build_one_varied(
                        &self.params,
                        self.forest.seed,
                        variation,
                        &instance,
                        LOD_COUNT as usize - 1,
                        self.growth,
                    )
                } else {
                    build_one(
                        &self.params,
                        self.forest.seed,
                        &instance,
                        LOD_COUNT as usize - 1,
                        self.growth,
                    )
                }
            } else {
                let slot = &mut self.cache[index];
                match &slot[level] {
                    Some(mesh) => mesh.clone(),
                    None => {
                        let mesh = if let Some(variation) = &self.variation {
                            build_one_varied(
                                &self.params,
                                self.forest.seed,
                                variation,
                                &instance,
                                level,
                                self.growth,
                            )
                        } else {
                            build_one(
                                &self.params,
                                self.forest.seed,
                                &instance,
                                level,
                                self.growth,
                            )
                        };
                        slot[level] = Some(mesh.clone());
                        mesh
                    }
                }
            };
            if same_level && self.trees[index].mesh.leaves.uvs == mesh.leaves.uvs {
                self.trees[index].level = level;
                continue;
            }
            self.trees[index].level = level;
            self.trees[index].mesh = mesh;
            changed = true;
        }
        if changed {
            self.posed = self.trees.iter().map(|tree| tree.mesh.clone()).collect();
            self.caches = self.trees.iter().map(|_| PoseCache::default()).collect();
            self.count_levels();
        }
        changed
    }

    fn count_levels(&mut self) {
        let mut counts = LodCounts::default();
        let mut triangles = 0;
        for tree in &self.trees {
            triangles += tree.mesh.triangle_count();
            if tree.is_billboard() {
                counts.billboards += 1;
            } else {
                counts.levels[tree.level.min(LOD_COUNT as usize - 1)] += 1;
            }
        }
        self.counts = counts;
        self.triangles = triangles;
    }

    /// The number of trees.
    pub fn len(&self) -> usize {
        self.trees.len()
    }

    pub fn is_empty(&self) -> bool {
        self.trees.is_empty()
    }

    /// Pose every tree in the wind at one time. Each tree costs one pass over
    /// its own vertices, so a frame is linear in the tree count.
    pub fn pose(&mut self, wind: &Wind, time: f32) {
        for (index, tree) in self.trees.iter().enumerate() {
            let Some(out) = self.posed.get_mut(index) else {
                continue;
            };
            let Some(cache) = self.caches.get_mut(index) else {
                continue;
            };
            tree.mesh.wind_into(out, cache, wind, time);
        }
    }

    /// Return every tree to its still mesh, with no wind pose.
    pub fn reset_pose(&mut self) {
        let still = Wind {
            strength: 0.0,
            ..Wind::default()
        };
        for (index, tree) in self.trees.iter().enumerate() {
            let Some(out) = self.posed.get_mut(index) else {
                continue;
            };
            let Some(cache) = self.caches.get_mut(index) else {
                continue;
            };
            tree.mesh.wind_into(out, cache, &still, 0.0);
        }
    }

    /// Copy every posed tree into `out`, in world space. The buffers of `out`
    /// are reused, so a frame after the first makes no allocation.
    pub fn compose_posed(&self, out: &mut TreeMesh) {
        compose(&self.trees, &self.posed, out);
    }

    /// The posed mesh of one tree, in its own local space. A render needs it
    /// to keep the billboard cards apart from the bark and the leaves.
    pub fn posed_tree(&self, index: usize) -> Option<&TreeMesh> {
        self.posed.get(index)
    }

    /// Copy only the billboard cards into `out`, in world space. The cards
    /// sample the baked image, so they are a mesh of their own.
    pub fn compose_cards(&self, out: &mut TreeMesh) {
        out.bark = MeshData::default();
        out.leaves.positions.clear();
        out.leaves.normals.clear();
        out.leaves.uvs.clear();
        out.leaves.indices.clear();
        out.leaves.sway.clear();
        out.leaves.phase.clear();
        out.leaves.pivots.clear();
        out.leaves.trunk.clear();
        for (tree, mesh) in self.trees.iter().zip(&self.posed) {
            if !tree.is_billboard() {
                continue;
            }
            append(&mut out.leaves, &mesh.leaves, &tree.instance);
        }
        out.bounds = Bounds::from_meshes(&[&out.leaves]);
    }

    /// The forest with no wind at all.
    pub fn compose_still(&self, out: &mut TreeMesh) {
        let still: Vec<TreeMesh> = self.trees.iter().map(|tree| tree.mesh.clone()).collect();
        compose(&self.trees, &still, out);
    }

    /// The world bounds of the still forest.
    pub fn bounds(&self) -> Bounds {
        let mut bounds = Bounds::default();
        for tree in &self.trees {
            if tree.mesh.bounds.is_valid() {
                let size = tree.mesh.bounds.size() * tree.instance.scale;
                let origin = tree.instance.origin();
                bounds.add(origin);
                bounds.add(origin + Vec3::new(size.x, size.y, size.z));
                bounds.add(origin - Vec3::new(size.x, 0.0, size.z));
            }
        }
        if bounds.is_valid() {
            bounds
        } else {
            Bounds {
                min: Vec3::ZERO,
                max: Vec3::ZERO,
            }
        }
    }

    /// The height of the tallest tree, in meters.
    pub fn tallest(&self) -> f32 {
        self.trees
            .iter()
            .map(|tree| tree.mesh.bounds.size().y * tree.instance.scale)
            .fold(0.0f32, f32::max)
    }
}

/// The camera azimuth in the billboard's local frame, from local +Z toward
/// +X. The instance turns its local +Z by `rotation_degrees`.
fn camera_local_azimuth(instance: &TreeInstance, eye: Vec3) -> f32 {
    let origin = instance.origin();
    let dx = eye.x - origin.x;
    let dz = eye.z - origin.z;
    if dx * dx + dz * dz < 1e-8 {
        return 0.0;
    }
    (dx.atan2(dz).to_degrees() - instance.rotation_degrees).rem_euclid(360.0)
}

/// Build one instance at one level, from the tree parameters. This is the
/// single tree generator, with the instance seed and the level it needs.
fn build_one(
    params: &TreeParams,
    scatter: u64,
    instance: &TreeInstance,
    level: usize,
    growth: f32,
) -> TreeMesh {
    let mut seed_params = params.clamped();
    seed_params.seed = instance.tree_seed(params.seed, scatter);
    generator::generate_level(&seed_params, level, growth)
}

/// Copy `meshes` into `out`, each one moved to its instance place.
///
/// The instance turns a tree about Y, scales it and stands it on its ground
/// point. Normals are turned only, because the scale is the same on every axis.
pub fn compose(trees: &[ForestTree], meshes: &[TreeMesh], out: &mut TreeMesh) {
    out.bark.positions.clear();
    out.bark.normals.clear();
    out.bark.uvs.clear();
    out.bark.indices.clear();
    out.bark.sway.clear();
    out.bark.phase.clear();
    out.bark.pivots.clear();
    out.bark.trunk.clear();
    out.leaves.positions.clear();
    out.leaves.normals.clear();
    out.leaves.uvs.clear();
    out.leaves.indices.clear();
    out.leaves.sway.clear();
    out.leaves.phase.clear();
    out.leaves.pivots.clear();
    out.leaves.trunk.clear();

    for (tree, mesh) in trees.iter().zip(meshes) {
        append(&mut out.bark, &mesh.bark, &tree.instance);
        append(&mut out.leaves, &mesh.leaves, &tree.instance);
    }
    out.bounds = Bounds::from_meshes(&[&out.bark, &out.leaves]);
}

fn append(target: &mut MeshData, source: &MeshData, instance: &TreeInstance) {
    if source.is_empty() {
        return;
    }
    let base = target.positions.len() as u32;
    let (sin, cos) = instance.rotation_degrees.to_radians().sin_cos();
    let scale = instance.scale;
    let origin = instance.origin();
    let turn = |v: Vec3| Vec3::new(v.x * cos + v.z * sin, v.y, -v.x * sin + v.z * cos);
    target.positions.reserve(source.positions.len());
    for position in &source.positions {
        let point = turn(Vec3::from_array(*position)) * scale + origin;
        target.positions.push(point.to_array());
    }
    for normal in &source.normals {
        target
            .normals
            .push(turn(Vec3::from_array(*normal)).to_array());
    }
    target.uvs.extend_from_slice(&source.uvs);
    target.sway.extend_from_slice(&source.sway);
    target.phase.extend_from_slice(&source.phase);
    for pivot in &source.pivots {
        let point = turn(Vec3::from_array(*pivot)) * scale + origin;
        target.pivots.push(point.to_array());
    }
    target.trunk.extend_from_slice(&source.trunk);
    target.indices.reserve(source.indices.len());
    for index in &source.indices {
        target.indices.push(index + base);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_forest_keeps_every_instance_inside_its_ranges() {
        let forest = ForestParams {
            count: 40,
            seed: 12,
            ..ForestParams::default()
        };
        let list = instances(&forest);
        assert_eq!(list.len(), 40);
        for tree in &list {
            assert!(tree.scale >= forest.scale_min && tree.scale <= forest.scale_max);
            assert!(tree.rotation_degrees >= 0.0 && tree.rotation_degrees <= 360.0);
            assert!(tree.position[0].abs() <= forest.width * 0.5);
            assert!(tree.position[1].abs() <= forest.depth * 0.5);
        }
    }
}
