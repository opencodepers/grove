//! Vegetation painting: brush settings, saved strokes and tile updates.
//!
//! The scatter is split into square tiles. A brush stroke only reads and
//! writes the tiles under the brush, so painting does not resample the whole
//! forest. Strokes are plain data: saved in the scene, forest files and
//! `forest.json`, then replayed on load to give the same trees.

use super::forest::{ForestParams, TreeInstance};
use super::ground::{GroundPlant, GroundPlantInstance};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Width and depth of one paint tile, in meters.
pub const TILE_SIZE: f32 = 8.0;
/// Painted trees use index and seed offsets above the scatter range, so they
/// never collide with a scattered tree.
const PAINTED_OFFSET_BASE: u64 = 100_000_000;
const PAINTED_INDEX_BASE: u32 = 1_000_000;

/// Add places trees; Erase removes trees with a soft edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaintMode {
    /// Place trees of the chosen species inside the brush.
    #[default]
    Add,
    /// Remove trees inside the brush.
    Erase,
}

impl PaintMode {
    pub const ALL: [PaintMode; 2] = [PaintMode::Add, PaintMode::Erase];

    pub fn label(self) -> &'static str {
        match self {
            PaintMode::Add => "Add",
            PaintMode::Erase => "Erase",
        }
    }
}

/// What the paint brush edits: trees or ground cover. The same brush,
/// falloff, undo stack and saved strokes serve both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaintTarget {
    /// Place and erase forest trees.
    #[default]
    Trees,
    /// Place and erase ground cover: grass, flowers, ferns and the other
    /// ground species.
    Ground,
}

impl PaintTarget {
    pub const ALL: [PaintTarget; 2] = [PaintTarget::Trees, PaintTarget::Ground];

    pub fn label(self) -> &'static str {
        match self {
            PaintTarget::Trees => "Trees",
            PaintTarget::Ground => "Ground",
        }
    }
}

/// One ground-cover brush stroke: the same brush settings as a tree stroke,
/// the ground species it places, and the ground points it touched. One drag
/// is one stroke and one undo step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GroundPaintStroke {
    pub mode: PaintMode,
    pub radius: f32,
    pub density: f32,
    pub scale: f32,
    pub rotation: f32,
    /// The ground plant kind the Add brush places.
    pub species: GroundPlant,
    /// Seed that decides the jitter and which edge plants pass the falloff.
    pub seed: u64,
    /// Ground points `[x, z]` along the stroke, in meters.
    pub points: Vec<[f32; 2]>,
}

impl Default for GroundPaintStroke {
    fn default() -> Self {
        Self {
            mode: PaintMode::Add,
            radius: 7.0,
            density: 0.5,
            scale: 1.0,
            rotation: 0.0,
            species: GroundPlant::Grass,
            seed: 1,
            points: Vec::new(),
        }
    }
}

impl GroundPaintStroke {
    /// Build a ground stroke from the tree brush, a ground species and the
    /// ground points. The brush radius, density, scale, rotation and mode are
    /// the same as for trees.
    pub fn new(brush: &PaintBrush, species: GroundPlant, seed: u64, points: Vec<[f32; 2]>) -> Self {
        let brush = brush.clamped();
        Self {
            mode: brush.mode,
            radius: brush.radius,
            density: brush.density,
            scale: brush.scale,
            rotation: brush.rotation,
            species,
            seed,
            points,
        }
        .clamped()
    }

    /// Keep values in range and points finite.
    pub fn clamped(&self) -> Self {
        let brush = PaintBrush {
            mode: self.mode,
            radius: self.radius,
            density: self.density,
            scale: self.scale,
            rotation: self.rotation,
            species: 0,
        }
        .clamped();
        Self {
            mode: brush.mode,
            radius: brush.radius,
            density: brush.density,
            scale: brush.scale,
            rotation: brush.rotation,
            species: self.species,
            seed: self.seed,
            points: self
                .points
                .iter()
                .filter(|point| point[0].is_finite() && point[1].is_finite())
                .map(|point| [point[0], point[1]])
                .collect(),
        }
    }
}

/// The live brush settings. They also save with the forest, so the last
/// brush is ready when the file opens again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaintBrush {
    /// Add or Erase.
    pub mode: PaintMode,
    /// Brush radius on the ground, in meters.
    pub radius: f32,
    /// How densely trees fill the brush, 0.05 to 1.
    pub density: f32,
    /// Scale of every tree the brush places, 0.4 to 2.
    pub scale: f32,
    /// Heading of every tree the brush places, in degrees, 0 to 360.
    pub rotation: f32,
    /// Species entry the brush places. 0 is the current tree when the species
    /// list is empty.
    pub species: usize,
}

impl Default for PaintBrush {
    fn default() -> Self {
        Self {
            mode: PaintMode::Add,
            radius: 7.0,
            density: 0.5,
            scale: 1.0,
            rotation: 0.0,
            species: 0,
        }
    }
}

impl PaintBrush {
    pub const RADIUS: std::ops::RangeInclusive<f32> = 1.0..=30.0;
    pub const DENSITY: std::ops::RangeInclusive<f32> = 0.05..=1.0;
    pub const SCALE: std::ops::RangeInclusive<f32> = 0.4..=2.0;
    pub const ROTATION: std::ops::RangeInclusive<f32> = 0.0..=360.0;

    /// Keep every value inside the ranges the controls allow.
    pub fn clamped(&self) -> Self {
        Self {
            mode: self.mode,
            radius: finite_or(self.radius, 7.0).clamp(*Self::RADIUS.start(), *Self::RADIUS.end()),
            density: finite_or(self.density, 0.5)
                .clamp(*Self::DENSITY.start(), *Self::DENSITY.end()),
            scale: finite_or(self.scale, 1.0).clamp(*Self::SCALE.start(), *Self::SCALE.end()),
            rotation: finite_or(self.rotation, 0.0)
                .clamp(*Self::ROTATION.start(), *Self::ROTATION.end()),
            species: self.species.min(usize::MAX / 2),
        }
    }
}

fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

/// One complete brush stroke: the settings it used and the ground points it
/// touched. One drag is one stroke and one undo step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaintStroke {
    pub mode: PaintMode,
    pub radius: f32,
    pub density: f32,
    pub scale: f32,
    pub rotation: f32,
    pub species: usize,
    /// Seed that decides the jitter and which edge trees pass the falloff.
    pub seed: u64,
    /// Ground points `[x, z]` along the stroke, in meters.
    pub points: Vec<[f32; 2]>,
}

impl Default for PaintStroke {
    fn default() -> Self {
        Self {
            mode: PaintMode::Add,
            radius: 7.0,
            density: 0.5,
            scale: 1.0,
            rotation: 0.0,
            species: 0,
            seed: 1,
            points: Vec::new(),
        }
    }
}

impl PaintStroke {
    /// Build a stroke from the brush and a list of ground points.
    pub fn new(brush: &PaintBrush, seed: u64, points: Vec<[f32; 2]>) -> Self {
        let brush = brush.clamped();
        Self {
            mode: brush.mode,
            radius: brush.radius,
            density: brush.density,
            scale: brush.scale,
            rotation: brush.rotation,
            species: brush.species,
            seed,
            points,
        }
        .clamped()
    }

    /// Keep values in range and points finite.
    pub fn clamped(&self) -> Self {
        let brush = PaintBrush {
            mode: self.mode,
            radius: self.radius,
            density: self.density,
            scale: self.scale,
            rotation: self.rotation,
            species: self.species,
        }
        .clamped();
        Self {
            mode: brush.mode,
            radius: brush.radius,
            density: brush.density,
            scale: brush.scale,
            rotation: brush.rotation,
            species: brush.species,
            seed: self.seed,
            points: self
                .points
                .iter()
                .filter(|point| point[0].is_finite() && point[1].is_finite())
                .map(|point| [point[0], point[1]])
                .collect(),
        }
    }
}

/// The soft edge of the brush: 1 at the centre, 0 at the rim.
pub fn falloff(t: f32) -> f32 {
    if !t.is_finite() || t >= 1.0 {
        0.0
    } else {
        (1.0 - t * t).clamp(0.0, 1.0)
    }
}

/// Brush pressure at `point`: the strongest falloff over every point of the
/// stroke, 0 outside the brush.
pub fn stroke_pressure(stroke: &PaintStroke, point: [f32; 2]) -> f32 {
    let radius = stroke.radius.max(0.001);
    stroke
        .points
        .iter()
        .map(|center| {
            let dx = point[0] - center[0];
            let dz = point[1] - center[1];
            falloff((dx * dx + dz * dz).sqrt() / radius)
        })
        .fold(0.0, f32::max)
}

/// The tile a ground position belongs to.
pub fn tile_key(position: [f32; 2]) -> (i32, i32) {
    (
        (position[0] / TILE_SIZE).floor() as i32,
        (position[1] / TILE_SIZE).floor() as i32,
    )
}

/// Every tile whose square meets the brush at any point of the stroke.
/// Painting reads and writes only these tiles.
pub fn stroke_tiles(stroke: &PaintStroke, forest: &ForestParams) -> Vec<(i32, i32)> {
    if stroke.points.is_empty() {
        return Vec::new();
    }
    let half_width = forest.width * 0.5;
    let half_depth = forest.depth * 0.5;
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_z = f32::INFINITY;
    let mut max_z = f32::NEG_INFINITY;
    for point in &stroke.points {
        min_x = min_x.min(point[0] - stroke.radius);
        max_x = max_x.max(point[0] + stroke.radius);
        min_z = min_z.min(point[1] - stroke.radius);
        max_z = max_z.max(point[1] + stroke.radius);
    }
    min_x = min_x.max(-half_width);
    max_x = max_x.min(half_width);
    min_z = min_z.max(-half_depth);
    max_z = max_z.min(half_depth);
    if min_x > max_x || min_z > max_z {
        return Vec::new();
    }
    let (min_tx, min_tz) = tile_key([min_x, min_z]);
    let (max_tx, max_tz) = tile_key([max_x, max_z]);
    let mut keys = Vec::new();
    for tx in min_tx..=max_tx {
        for tz in min_tz..=max_tz {
            keys.push((tx, tz));
        }
    }
    keys
}

fn mix64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

fn cell_hash(seed: u64, cx: i32, cz: i32) -> u64 {
    let x = cx as i64 as u64;
    let z = cz as i64 as u64;
    mix64(seed ^ x.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ z.rotate_left(32))
}

fn unit(value: u64) -> f32 {
    ((value >> 40) as f32) / ((1u64 << 24) as f32)
}

/// The seed of a new stroke: depends on the forest seed and the stroke count
/// so the same forest paints the same stroke again.
pub fn next_stroke_seed(forest_seed: u64, stroke_index: usize) -> u64 {
    mix64(forest_seed ^ mix64(stroke_index as u64 + 1))
}

/// The trees a brush places. Only trees in tiles under the brush are made.
fn stroke_trees(
    forest: &ForestParams,
    stroke: &PaintStroke,
) -> BTreeMap<(i32, i32), Vec<TreeInstance>> {
    let mut out: BTreeMap<(i32, i32), Vec<TreeInstance>> = BTreeMap::new();
    if stroke.points.is_empty() {
        return out;
    }
    let radius = stroke.radius;
    let cell = (1.8 / stroke.density.max(0.01).sqrt()).clamp(1.0, 8.0);
    let field = forest.heightfield();
    let half_width = forest.width * 0.5;
    let half_depth = forest.depth * 0.5;
    let species_count = forest.species.len().max(1);
    let species = stroke.species.min(species_count - 1);
    let tint = super::forest::species_tint(forest, species as u32);
    let scale = stroke.scale;
    let rotation = stroke.rotation;

    // Candidate cells come from a world-aligned grid, so two strokes and a
    // reload all agree on where a tree cell sits.
    let mut candidates: BTreeMap<(i32, i32), [f32; 2]> = BTreeMap::new();
    for point in &stroke.points {
        let min_cx = ((point[0] - radius) / cell).floor() as i32 - 1;
        let max_cx = ((point[0] + radius) / cell).ceil() as i32 + 1;
        let min_cz = ((point[1] - radius) / cell).floor() as i32 - 1;
        let max_cz = ((point[1] + radius) / cell).ceil() as i32 + 1;
        for cx in min_cx..=max_cx {
            for cz in min_cz..=max_cz {
                candidates.entry((cx, cz)).or_insert_with(|| {
                    let jitter_x =
                        unit(cell_hash(stroke.seed ^ 0x1F12_3BB5_1167_9E1D, cx, cz)) - 0.5;
                    let jitter_z =
                        unit(cell_hash(stroke.seed ^ 0x7A3D_0C95_5B8E_2F41, cx, cz)) - 0.5;
                    [
                        (cx as f32 + 0.5) * cell + jitter_x * cell * 0.8,
                        (cz as f32 + 0.5) * cell + jitter_z * cell * 0.8,
                    ]
                });
            }
        }
    }

    for ((cx, cz), mut position) in candidates {
        position[0] = position[0].clamp(-half_width, half_width);
        position[1] = position[1].clamp(-half_depth, half_depth);
        let pressure = stroke_pressure(stroke, position);
        if pressure <= 0.0 {
            continue;
        }
        let accept = unit(cell_hash(stroke.seed ^ 0x5EED_0FA1_1A7E_5B21, cx, cz));
        if accept >= pressure {
            continue;
        }
        if forest.slope_min > 0.0 || forest.slope_max < 90.0 {
            let slope = field.slope_degrees(position[0], position[1]);
            if slope < forest.slope_min - 1e-3 || slope > forest.slope_max + 1e-3 {
                continue;
            }
        }
        let identity = cell_hash(stroke.seed ^ 0xC0FF_EE12_3456_789B, cx, cz);
        let seed_offset = PAINTED_OFFSET_BASE + identity % 900_000_000;
        let index = PAINTED_INDEX_BASE + ((identity.rotate_left(32)) % 900_000_000) as u32;
        let tree = TreeInstance {
            index,
            position,
            ground_height: field.height(position[0], position[1]),
            rotation_degrees: rotation,
            scale,
            seed_offset,
            species: species as u32,
            tint,
            tilt_degrees: [0.0, 0.0],
            shade: 0.0,
            survival: 1.0,
            competition_speed: 1.0,
            soil_height: 1.0,
            soil_leaf: 1.0,
            age: None,
        };
        out.entry(tile_key(position)).or_default().push(tree);
    }
    out
}

/// Apply one stroke to a tile map. Returns the tiles whose trees changed.
/// Tiles outside the brush are never read or written.
pub fn apply_stroke_to_tiles(
    tiles: &mut BTreeMap<(i32, i32), Vec<TreeInstance>>,
    forest: &ForestParams,
    stroke: &PaintStroke,
) -> Vec<(i32, i32)> {
    let mut changed = Vec::new();
    match stroke.mode {
        PaintMode::Add => {
            for (key, mut added) in stroke_trees(forest, stroke) {
                if added.is_empty() {
                    continue;
                }
                tiles.entry(key).or_default().append(&mut added);
                changed.push(key);
            }
        }
        PaintMode::Erase => {
            for key in stroke_tiles(stroke, forest) {
                let Some(trees) = tiles.get_mut(&key) else {
                    continue;
                };
                let before = trees.len();
                trees.retain(|tree| {
                    let pressure = stroke_pressure(stroke, tree.position);
                    if pressure <= 0.0 {
                        return true;
                    }
                    let hash = mix64(
                        stroke.seed
                            ^ 0xE4A5_E123_4567_89AB
                            ^ tree.seed_offset
                            ^ ((tree.index as u64) << 32),
                    );
                    unit(hash) >= pressure
                });
                if trees.len() != before {
                    changed.push(key);
                }
            }
            for key in &changed {
                if tiles.get(key).is_some_and(Vec::is_empty) {
                    tiles.remove(key);
                }
            }
        }
    }
    changed
}

/// Split a flat instance list into tiles, keeping the order inside each tile.
pub fn tiles_from_instances(
    instances: impl IntoIterator<Item = TreeInstance>,
) -> BTreeMap<(i32, i32), Vec<TreeInstance>> {
    let mut tiles: BTreeMap<(i32, i32), Vec<TreeInstance>> = BTreeMap::new();
    for tree in instances {
        tiles.entry(tile_key(tree.position)).or_default().push(tree);
    }
    tiles
}

/// Flatten tiles into one list in a fixed order: tile by tile, then the order
/// inside each tile.
pub fn flatten_tiles(tiles: &BTreeMap<(i32, i32), Vec<TreeInstance>>) -> Vec<TreeInstance> {
    tiles.values().flatten().copied().collect()
}

/// Every tree of the forest with all saved strokes applied.
pub fn apply_strokes(forest: &ForestParams, base: Vec<TreeInstance>) -> Vec<TreeInstance> {
    let mut tiles = tiles_from_instances(base);
    for stroke in &forest.paint_strokes {
        apply_stroke_to_tiles(&mut tiles, forest, stroke);
    }
    flatten_tiles(&tiles)
}

/// The tiles of a forest: the scatter plus every saved stroke.
pub fn tiles(forest: &ForestParams) -> BTreeMap<(i32, i32), Vec<TreeInstance>> {
    let forest = forest.clamped();
    let mut tiles = tiles_from_instances(super::forest::scatter_instances(&forest));
    for stroke in &forest.paint_strokes {
        apply_stroke_to_tiles(&mut tiles, &forest, stroke);
    }
    tiles
}

/// Ground-cover brush pressure at `point`: the strongest falloff over every
/// point of the stroke, 0 outside the brush. The same `1 - t²` edge as a tree
/// stroke.
pub fn ground_stroke_pressure(stroke: &GroundPaintStroke, point: [f32; 2]) -> f32 {
    let radius = stroke.radius.max(0.001);
    stroke
        .points
        .iter()
        .map(|center| {
            let dx = point[0] - center[0];
            let dz = point[1] - center[1];
            falloff((dx * dx + dz * dz).sqrt() / radius)
        })
        .fold(0.0, f32::max)
}

/// The seed of a new ground-cover stroke: depends on the forest seed and the
/// ground stroke count, so the same forest paints the same ground again.
pub fn next_ground_stroke_seed(forest_seed: u64, stroke_index: usize) -> u64 {
    mix64(forest_seed ^ 0x9A0D_5EED_11CE_0001 ^ mix64(stroke_index as u64 + 9))
}

/// Apply every saved ground-cover stroke to the base ground plants. Add
/// places plants of the stroke's species on a world-aligned jittered grid
/// inside the brush with the same `1 - t²` soft edge as trees; Erase removes
/// plants under the brush with the same seeded thinning rule. Unpainted
/// plants keep their exact order and values.
pub fn apply_ground_strokes(
    forest: &ForestParams,
    base: Vec<GroundPlantInstance>,
) -> Vec<GroundPlantInstance> {
    let forest = forest.clamped();
    if forest.ground_paint_strokes.is_empty() {
        return base;
    }
    let ground = forest.ground_layer.clamped();
    let half_width = forest.width * 0.5;
    let half_depth = forest.depth * 0.5;
    let field = forest.heightfield();
    let variation = ground.color_variation.clamp(0.0, 1.0);
    let mut plants = base;
    for stroke in &forest.ground_paint_strokes {
        let stroke = stroke.clamped();
        if stroke.points.is_empty() {
            continue;
        }
        match stroke.mode {
            PaintMode::Add => {
                let entry = ground.species_for(stroke.species);
                let cell = (0.95 / stroke.density.max(0.01).sqrt()).clamp(0.35, 4.0);
                let mut candidates: BTreeMap<(i32, i32), [f32; 2]> = BTreeMap::new();
                for point in &stroke.points {
                    let min_cx = ((point[0] - stroke.radius) / cell).floor() as i32 - 1;
                    let max_cx = ((point[0] + stroke.radius) / cell).ceil() as i32 + 1;
                    let min_cz = ((point[1] - stroke.radius) / cell).floor() as i32 - 1;
                    let max_cz = ((point[1] + stroke.radius) / cell).ceil() as i32 + 1;
                    for cx in min_cx..=max_cx {
                        for cz in min_cz..=max_cz {
                            candidates.entry((cx, cz)).or_insert_with(|| {
                                let jx =
                                    unit(cell_hash(stroke.seed ^ 0x120D_7A11_1167_9E1D, cx, cz))
                                        - 0.5;
                                let jz =
                                    unit(cell_hash(stroke.seed ^ 0x720D_0C95_5B8E_2F41, cx, cz))
                                        - 0.5;
                                [
                                    (cx as f32 + 0.5) * cell + jx * cell * 0.8,
                                    (cz as f32 + 0.5) * cell + jz * cell * 0.8,
                                ]
                            });
                        }
                    }
                }
                for ((cx, cz), mut position) in candidates {
                    position[0] = position[0].clamp(-half_width, half_width);
                    position[1] = position[1].clamp(-half_depth, half_depth);
                    let pressure = ground_stroke_pressure(&stroke, position);
                    if pressure <= 0.0 {
                        continue;
                    }
                    let accept = unit(cell_hash(stroke.seed ^ 0x6A0D_0FA1_1A7E_5B21, cx, cz));
                    if accept >= pressure {
                        continue;
                    }
                    let identity = cell_hash(stroke.seed ^ 0xBEEF_0A11_2233_4455, cx, cz);
                    let height_variation =
                        0.65 + 0.5 * unit(cell_hash(stroke.seed ^ 0x4444_0A11_2233_4455, cx, cz));
                    let scale = (ground.height.max(0.05)
                        * entry.size.max(0.05)
                        * height_variation
                        * stroke.scale)
                        .clamp(0.04, 6.0);
                    let mut color = [1.0f32; 3];
                    for (channel, salt) in [0x9001u64, 0x9002, 0x9003].into_iter().enumerate() {
                        let random = unit(cell_hash(stroke.seed ^ salt, cx, cz));
                        color[channel] =
                            (1.0 - variation * (0.12 + 0.42 * random)).clamp(0.35, 1.0);
                    }
                    plants.push(GroundPlantInstance {
                        kind: stroke.species,
                        position,
                        ground_height: field.height(position[0], position[1]),
                        scale,
                        rotation_degrees: stroke.rotation,
                        color,
                        seed: mix64(identity),
                    });
                }
            }
            PaintMode::Erase => {
                plants.retain(|plant| {
                    let pressure = ground_stroke_pressure(&stroke, plant.position);
                    if pressure <= 0.0 {
                        return true;
                    }
                    let hash = mix64(
                        stroke.seed
                            ^ 0xE4A5_E123_4567_89AB
                            ^ plant.seed
                            ^ ((plant.kind as u64) << 56)
                            ^ (plant.position[0].to_bits() as u64).rotate_left(17)
                            ^ plant.position[1].to_bits() as u64,
                    );
                    unit(hash) >= pressure
                });
            }
        }
    }
    plants
}

/// Browser smoke check for ground-cover painting: the same brush adds and
/// erases ground species with falloff, and the strokes round-trip through
/// `forest.json`. Called by `grove_ground_paint_smoke_test()`.
pub fn ground_paint_smoke_report() -> String {
    use crate::tree::forest::{ForestParams, ForestScene};
    use crate::tree::ground::{self, GroundPlant};

    let mut failures: Vec<String> = Vec::new();
    let mut forest = ForestParams {
        count: 12,
        width: 30.0,
        depth: 30.0,
        seed: 41,
        spacing: 0.0,
        cluster_strength: 0.0,
        ..ForestParams::default()
    };
    forest.ground_layer.on = false;
    forest.paint = PaintBrush {
        mode: PaintMode::Add,
        radius: 6.0,
        density: 1.0,
        scale: 1.0,
        rotation: 0.0,
        species: 0,
    };
    forest.paint_target = PaintTarget::Ground;
    forest.ground_paint_species = GroundPlant::Flowers;
    let before = ground::instances(&forest).len();
    if before != 0 {
        failures.push(format!("bare ground already holds {before} plants"));
    }
    let add = GroundPaintStroke::new(
        &forest.paint,
        forest.ground_paint_species,
        101,
        vec![[0.0, 0.0]],
    );
    forest.ground_paint_strokes.push(add);
    let planted = ground::instances(&forest);
    let painted = planted.len();
    if painted == 0 {
        failures.push("the Add brush placed no ground plant".to_owned());
    }
    let distance = |plant: &crate::tree::ground::GroundPlantInstance| {
        (plant.position[0] * plant.position[0] + plant.position[1] * plant.position[1]).sqrt()
    };
    if planted
        .iter()
        .any(|plant| plant.kind != GroundPlant::Flowers)
    {
        failures.push("the ground brush placed the wrong species".to_owned());
    }
    if planted.iter().any(|plant| distance(plant) > 6.02) {
        failures.push("a painted plant sits outside the brush radius".to_owned());
    }
    let inner = planted
        .iter()
        .filter(|plant| distance(plant) <= 2.0)
        .count() as f32;
    let ring = planted.iter().filter(|plant| distance(plant) > 4.0).count() as f32;
    let inner_density = inner / (std::f32::consts::PI * 4.0);
    let ring_density = ring / (std::f32::consts::PI * (36.0 - 16.0));
    if inner_density <= ring_density * 1.5 {
        failures.push(format!(
            "falloff is missing: centre {inner_density:.2}/m2, rim {ring_density:.2}/m2"
        ));
    }
    // Erase uses the same brush and thins the plants under it.
    let mut erase_brush = forest.paint.clone();
    erase_brush.mode = PaintMode::Erase;
    erase_brush.radius = 3.0;
    let erase = GroundPaintStroke::new(&erase_brush, GroundPlant::Flowers, 202, vec![[0.0, 0.0]]);
    let mut erased_forest = forest.clone();
    erased_forest.ground_paint_strokes.push(erase);
    let erased = ground::instances(&erased_forest).len();
    if erased >= painted {
        failures.push(format!(
            "the Erase brush removed nothing: {painted} to {erased}"
        ));
    }
    // The ground layer and its instance groups carry the painted plants.
    let layer = ground::layer(&forest);
    let ground_groups =
        ForestScene::build_export(&crate::model::TreeParams::default(), &forest, 1.0)
            .instance_groups(glam::Vec3::new(0.0, 20.0, 40.0))
            .into_iter()
            .filter(|group| group.species == usize::MAX && !group.leaves.is_empty())
            .count();
    if ground_groups == 0 || layer.kinds.iter().all(|kind| kind.mesh.is_empty()) {
        failures.push("the painted ground layer has no mesh or group".to_owned());
    }
    // Round-trip through forest.json: the strokes and species load back.
    let json = crate::export::forest::forest_json_text_with(&forest, &[]).unwrap_or_default();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap_or(serde_json::Value::Null);
    let stroke_count = parsed["ground_paint_strokes"]
        .as_array()
        .map(|list| list.len())
        .unwrap_or(0);
    let loaded: Option<ForestParams> = serde_json::from_value(parsed["forest"].clone()).ok();
    let stroke_roundtrip = loaded.is_some_and(|loaded| {
        loaded.ground_paint_strokes.len() == forest.ground_paint_strokes.len()
            && loaded.ground_paint_species == GroundPlant::Flowers
            && loaded.paint_target == PaintTarget::Ground
            && loaded.ground_paint_strokes.first().is_some_and(|stroke| {
                stroke.species == GroundPlant::Flowers && stroke.points.len() == 1
            })
    });
    if !stroke_roundtrip || stroke_count != 1 {
        failures.push("ground paint strokes did not round-trip through forest.json".to_owned());
    }
    serde_json::json!({
        "ok": failures.is_empty(),
        "failed": failures,
        "before": before,
        "painted": painted,
        "erased": erased,
        "inner_density": inner_density,
        "ring_density": ring_density,
        "ground_groups": ground_groups,
        "stroke_roundtrip": stroke_roundtrip,
        "stroke_count": stroke_count,
    })
    .to_string()
}
