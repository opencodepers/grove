//! Ecosystem timeline: run a whole stand through years with growth, spread,
//! seed fall and die-off, and scrub it like the growth timeline.
//!
//! Everything here is deterministic from the forest seed and settings: the
//! same seed and the same year give the same stand again. The simulation is
//! plain yearly data (no geometry): every living tree ages, mature trees drop
//! seed around them, old and crowded trees die out, and each year is kept as
//! one frame so the scrub position can show any year at once.

use crate::tree::forest::{ForestParams, TreeInstance, tree_age_override};
use crate::tree::growth;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

/// The live ecosystem timeline settings and scrub year. Off by default, so
/// old forests look the same.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EcosystemTimeline {
    /// Run the stand through years.
    pub on: bool,
    /// Years the scrub covers, 1 to 120.
    pub years: f32,
    /// Scrub position in years, 0 to `years`.
    pub year: f32,
    /// How many offspring a mature tree seeds each year, 0 to 1.
    pub seed_fall: f32,
    /// How far seed falls from the parent, in meters, 2 to 40.
    pub spread: f32,
    /// How strongly old and crowded trees die out, 0 to 1.
    pub die_off: f32,
}

impl Default for EcosystemTimeline {
    fn default() -> Self {
        Self {
            on: false,
            years: 50.0,
            year: 0.0,
            seed_fall: 0.5,
            spread: 12.0,
            die_off: 0.35,
        }
    }
}

impl EcosystemTimeline {
    pub const YEARS_RANGE: std::ops::RangeInclusive<f32> = 1.0..=120.0;
    pub const SPREAD_RANGE: std::ops::RangeInclusive<f32> = 2.0..=40.0;

    /// Keep every value inside the ranges the controls allow, with the scrub
    /// year inside the run.
    pub fn clamped(&self) -> Self {
        let years = if self.years.is_finite() {
            self.years
                .clamp(*Self::YEARS_RANGE.start(), *Self::YEARS_RANGE.end())
        } else {
            50.0
        };
        Self {
            on: self.on,
            years,
            year: if self.year.is_finite() {
                self.year.clamp(0.0, years)
            } else {
                0.0
            },
            seed_fall: if self.seed_fall.is_finite() {
                self.seed_fall.clamp(0.0, 1.0)
            } else {
                0.5
            },
            spread: if self.spread.is_finite() {
                self.spread
                    .clamp(*Self::SPREAD_RANGE.start(), *Self::SPREAD_RANGE.end())
            } else {
                12.0
            },
            die_off: if self.die_off.is_finite() {
                self.die_off.clamp(0.0, 1.0)
            } else {
                0.35
            },
        }
    }

    /// True when every value is the default, so the field is skipped in
    /// saved files.
    pub fn is_default(&self) -> bool {
        self.clamped() == Self::default()
    }

    /// The whole year the scrub position lands on.
    pub fn whole_year(&self) -> u32 {
        self.year.round().clamp(0.0, self.years) as u32
    }
}

/// Painted children start at this index, above the scatter and paint ranges.
pub const TIMELINE_INDEX_BASE: u32 = 2_000_000;
/// Painted children start at this seed step, above the scatter and paint
/// ranges.
pub const TIMELINE_SEED_BASE: u64 = 2_000_000_000;
/// Most trees the simulated stand holds at once.
pub const MAX_TIMELINE_TREES: usize = 1200;
/// A tree must be this old before it drops seed, in years.
pub const MATURE_AGE: f32 = 12.0;

/// One simulated year: the living stand and what changed in that year.
#[derive(Clone, Debug, PartialEq)]
pub struct TimelineYear {
    pub year: u32,
    /// Every living tree, with `age` set to its age in years at this year.
    pub trees: Vec<TreeInstance>,
    /// Children that took root this year.
    pub born: usize,
    /// Trees that died this year.
    pub died: usize,
    /// Trees alive at the end of this year.
    pub living: usize,
}

/// A full timeline run: one frame for every year from 0 to the end.
#[derive(Clone, Debug, PartialEq)]
pub struct TimelineRun {
    pub years: Vec<TimelineYear>,
    pub base_trees: usize,
    pub peak_living: usize,
}

/// The year-0 age of one tree, from the same rules the forest uses: a saved
/// per-tree age action, then Age spread, then the forest age, then the stage
/// and blend.
pub fn base_age(forest: &ForestParams, tree: &TreeInstance) -> f32 {
    let lifespan = growth::clamp_lifespan(forest.lifespan);
    let growth_rate = growth::clamp_growth_rate(forest.growth_rate);
    let entry = forest.species.get(tree.species as usize);
    let stage = entry.and_then(|entry| entry.stage).unwrap_or(forest.stage);
    let blend = entry
        .and_then(|entry| entry.stage_blend)
        .unwrap_or(forest.stage_blend)
        .clamp(0.0, 1.0);
    if let Some(age) = tree_age_override(forest, tree.index).flatten() {
        growth::clamp_age(age, lifespan)
    } else if let Some(range) = forest.age_spread {
        growth::spread_age(range, lifespan, forest.seed, tree.index)
    } else if let Some(age) = forest.age {
        growth::clamp_age(age, lifespan)
    } else {
        growth::stage_to_age(stage, blend, lifespan, growth_rate)
    }
}

fn mix64(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

/// A seeded value in 0..1 from the forest seed and three words.
fn unit(seed: u64, a: u64, b: u64, c: u64) -> f32 {
    let mixed = mix64(
        seed ^ a.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ b.rotate_left(21).wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ c.rotate_left(42),
    );
    ((mixed >> 40) as f32) / ((1u64 << 24) as f32)
}

fn tree_key(tree: &TreeInstance) -> u64 {
    ((tree.index as u64) << 32) ^ tree.seed_offset.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// The tallest the species of a tree entries can grow, in meters. Used for
/// the crowding shade that slows growth and raises die-off.
fn species_max_height(forest: &ForestParams, species: u32) -> f32 {
    forest
        .species
        .get(species as usize)
        .and_then(|entry| entry.definition.as_ref())
        .map(|file| {
            let params = file.params();
            (params.trunk_height * (1.0 + params.spread.max(0.0))).clamp(1.0, 80.0)
        })
        .unwrap_or(16.0)
}

fn tree_height(max_height: f32, age: f32, lifespan: f32, scale: f32) -> f32 {
    let progress = (age / lifespan.max(1.0)).clamp(0.0, 1.0);
    (max_height * (0.35 + 0.65 * progress) * scale.max(0.1)).max(0.5)
}

/// A small uniform grid over the ground, rebuilt each year, so crowding,
/// seed spacing and neighbour checks stay fast in a large stand.
struct Grid {
    cell: f32,
    buckets: BTreeMap<(i32, i32), Vec<usize>>,
}

impl Grid {
    fn new(cell: f32) -> Self {
        Self {
            cell: cell.max(1.0),
            buckets: BTreeMap::new(),
        }
    }

    fn key(&self, position: [f32; 2]) -> (i32, i32) {
        (
            (position[0] / self.cell).floor() as i32,
            (position[1] / self.cell).floor() as i32,
        )
    }

    fn insert(&mut self, index: usize, position: [f32; 2]) {
        self.buckets
            .entry(self.key(position))
            .or_default()
            .push(index);
    }

    /// Every index in the cells around `position` within `radius` meters.
    fn around(&self, position: [f32; 2], radius: f32) -> Vec<usize> {
        let range = (radius / self.cell).ceil().max(0.0) as i32;
        let (cx, cz) = self.key(position);
        let mut out = Vec::new();
        for x in cx - range..=cx + range {
            for z in cz - range..=cz + range {
                if let Some(list) = self.buckets.get(&(x, z)) {
                    out.extend_from_slice(list);
                }
            }
        }
        out
    }
}

struct Living {
    instance: TreeInstance,
    age: f32,
}

fn frame(year: u32, living: &[Living], born: usize, died: usize) -> TimelineYear {
    let trees = living
        .iter()
        .map(|tree| {
            let mut instance = tree.instance;
            instance.age = Some(tree.age);
            instance.survival = 1.0;
            instance
        })
        .collect::<Vec<_>>();
    TimelineYear {
        year,
        living: trees.len(),
        trees,
        born,
        died,
    }
}

/// Run the whole ecosystem from year 0 to `timeline.years`. The base list is
/// the year-0 stand (`forest::base_instances`). Every frame ages the living
/// trees, lets mature trees drop seed around them, lets old and crowded trees
/// die out and keeps the surviving stand.
pub fn simulate(forest: &ForestParams, base: &[TreeInstance]) -> TimelineRun {
    let key = run_key(forest, base);
    if let Some(run) = RUN_CACHE.with(|cache| {
        cache
            .borrow()
            .as_ref()
            .filter(|(cached_key, _)| *cached_key == key)
            .map(|(_, run)| run.clone())
    }) {
        return run;
    }
    let run = run_uncached(forest, base);
    RUN_CACHE.with(|cache| {
        *cache.borrow_mut() = Some((key, run.clone()));
    });
    run
}

fn run_uncached(forest: &ForestParams, base: &[TreeInstance]) -> TimelineRun {
    let timeline = forest.timeline.clamped();
    let years = timeline.years.round() as u32;
    let lifespan = growth::clamp_lifespan(forest.lifespan);
    let seed = forest.seed;
    let half_width = forest.width * 0.5;
    let half_depth = forest.depth * 0.5;
    let field = forest.heightfield();
    let min_separation = (forest.spacing.max(0.5) * 0.8).max(0.25);
    let mut heights: HashMap<u32, f32> = HashMap::new();

    let mut living: Vec<Living> = base
        .iter()
        .map(|tree| {
            let age = base_age(forest, tree);
            let mut instance = *tree;
            instance.survival = 1.0;
            instance.shade = 0.0;
            instance.competition_speed = 1.0;
            instance.age = Some(age);
            Living { instance, age }
        })
        .collect();
    let base_trees = living.len();
    let mut peak_living = living.len();
    let mut frames = Vec::with_capacity(years as usize + 1);
    frames.push(frame(0, &living, 0, 0));
    let mut sequence: u32 = 0;

    for year in 1..=years {
        // The spatial grid of this year's stand. It grows as children take
        // root, so a child only checks the neighbours around its own place.
        let mut grid = Grid::new(24.0);
        for (index, tree) in living.iter().enumerate() {
            grid.insert(index, tree.instance.position);
        }
        // (a) Crowding shade: neighbours inside their crown reach shade each
        // other. The taller tree shades the shorter one more.
        let mut shade = vec![0.0f32; living.len()];
        let mut tree_heights = Vec::with_capacity(living.len());
        let mut tallest = 0.5f32;
        for tree in &living {
            let max_height = *heights
                .entry(tree.instance.species)
                .or_insert_with(|| species_max_height(forest, tree.instance.species));
            let height = tree_height(max_height, tree.age, lifespan, tree.instance.scale);
            tallest = tallest.max(height);
            tree_heights.push(height);
        }
        let max_reach = 0.42 * (tallest * 2.0) + 3.0;
        for (index, tree) in living.iter().enumerate() {
            let height = tree_heights[index];
            let mut sum = 0.0f32;
            for other in grid.around(tree.instance.position, max_reach) {
                if other == index {
                    continue;
                }
                let other_tree = &living[other];
                let dx = tree.instance.position[0] - other_tree.instance.position[0];
                let dz = tree.instance.position[1] - other_tree.instance.position[1];
                let distance = (dx * dx + dz * dz).sqrt();
                let reach = 0.42 * (height + tree_heights[other]) + 3.0;
                if distance < reach && distance > 1e-4 {
                    let weight = if tree_heights[other] >= height {
                        1.0
                    } else {
                        0.35
                    };
                    sum += weight * (1.0 - distance / reach);
                }
            }
            shade[index] = (sum * 0.9).clamp(0.0, 1.0);
        }
        // (b) Growth: shade slows the smaller tree.
        for (index, tree) in living.iter_mut().enumerate() {
            let speed = (1.0 - 0.55 * shade[index]).clamp(0.25, 1.0);
            tree.age = (tree.age + speed).min(lifespan * 1.2);
        }
        // (c) Seed fall: mature trees drop seed around themselves. A parent
        // with no free place within reach simply places nothing.
        let parent_count = living.len();
        let mut born = 0usize;
        let expected = timeline.seed_fall * 1.6;
        let whole = expected.floor() as u32;
        let fraction = expected - expected.floor();
        for parent_index in 0..parent_count {
            if living.len() >= MAX_TIMELINE_TREES {
                break;
            }
            let (parent_age, parent_instance) = {
                let parent = &living[parent_index];
                (parent.age, parent.instance)
            };
            if parent_age < MATURE_AGE {
                continue;
            }
            let parent_key = tree_key(&parent_instance);
            let wanted =
                whole + u32::from(unit(seed, year as u64, parent_key, 0x5EED_FA11) < fraction);
            if wanted == 0 {
                continue;
            }
            for ordinal in 0..wanted {
                if living.len() >= MAX_TIMELINE_TREES {
                    break;
                }
                let mut placed = None;
                for attempt in 0..40u64 {
                    let salt = 0xB1A7_0000
                        ^ (ordinal as u64).wrapping_mul(1009)
                        ^ attempt.wrapping_mul(7919);
                    let radius =
                        timeline.spread * unit(seed, year as u64, parent_key, salt ^ 0x11).sqrt();
                    let angle =
                        unit(seed, year as u64, parent_key, salt ^ 0x22) * std::f32::consts::TAU;
                    let x = (parent_instance.position[0] + radius * angle.cos())
                        .clamp(-half_width, half_width);
                    let z = (parent_instance.position[1] + radius * angle.sin())
                        .clamp(-half_depth, half_depth);
                    let candidate = [x, z];
                    let near = grid.around(candidate, min_separation);
                    let free = near.iter().all(|&other| {
                        let other_position = living[other].instance.position;
                        let dx = other_position[0] - x;
                        let dz = other_position[1] - z;
                        dx * dx + dz * dz >= min_separation * min_separation
                    });
                    if free {
                        placed = Some(candidate);
                        break;
                    }
                }
                let Some(position) = placed else {
                    continue;
                };
                let child_index = TIMELINE_INDEX_BASE
                    .checked_add(sequence)
                    .unwrap_or(TIMELINE_INDEX_BASE);
                let child_salt = mix64(
                    seed ^ (year as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                        ^ parent_key.rotate_left(17)
                        ^ (sequence as u64).rotate_left(37),
                );
                let seed_offset =
                    TIMELINE_SEED_BASE + (sequence as u64).wrapping_mul(1009) + (child_salt % 1009);
                let scale = (parent_instance.scale * (0.85 + 0.3 * unit(seed, child_salt, 1, 1)))
                    .clamp(0.4, 2.0);
                let rotation = unit(seed, child_salt, 2, 2) * 360.0;
                let child = TreeInstance {
                    index: child_index,
                    position,
                    ground_height: field.height(position[0], position[1]),
                    rotation_degrees: rotation,
                    scale,
                    seed_offset,
                    species: parent_instance.species,
                    tint: parent_instance.tint,
                    tilt_degrees: [0.0, 0.0],
                    shade: 0.0,
                    survival: 1.0,
                    competition_speed: 1.0,
                    soil_height: parent_instance.soil_height,
                    soil_leaf: parent_instance.soil_leaf,
                    age: Some(0.0),
                };
                let child_max = *heights
                    .entry(child.species)
                    .or_insert_with(|| species_max_height(forest, child.species));
                let child_height = tree_height(child_max, 0.0, lifespan, child.scale);
                let new_index = living.len();
                tree_heights.push(child_height);
                grid.insert(new_index, position);
                living.push(Living {
                    instance: child,
                    age: 0.0,
                });
                sequence = sequence.wrapping_add(1);
                born += 1;
            }
        }
        // (d) Die-off: old trees and crowded trees die; the roll is seeded
        // per tree and year, so a scrub back to this year gives the same
        // survivors.
        let mut died = 0usize;
        let mut kept = Vec::with_capacity(living.len());
        for (index, tree) in living.into_iter().enumerate() {
            let tree_shade = shade.get(index).copied().unwrap_or(0.0);
            let progress = (tree.age / lifespan.max(1.0)).clamp(0.0, 1.0);
            let hazard = timeline.die_off * (0.12 + 0.88 * progress) * (0.5 + 1.5 * tree_shade);
            let roll = unit(seed, year as u64, tree_key(&tree.instance), 0xD1E0_FF00);
            let too_old = tree.age > lifespan * 1.08;
            if too_old || roll < hazard {
                died += 1;
            } else {
                kept.push(tree);
            }
        }
        living = kept;
        peak_living = peak_living.max(living.len());
        frames.push(frame(year, &living, born, died));
    }

    TimelineRun {
        years: frames,
        base_trees,
        peak_living,
    }
}

/// The frame at one whole year, clamped to 0 and the end of the run. Gives
/// exactly the same stand as `simulate(...).years[year]`.
pub fn at_year(forest: &ForestParams, base: &[TreeInstance], year: u32) -> TimelineYear {
    let timeline = forest.timeline.clamped();
    let end = timeline.years.round() as u32;
    let year = year.min(end);
    let run = simulate(forest, base);
    run.years
        .get(year as usize)
        .cloned()
        .unwrap_or_else(|| frame(0, &[], 0, 0))
}

/// The simulated age in years of tree `index` at the forest's current scrub
/// year. None when the timeline is off or the tree is not in the stand at
/// that year.
pub fn age_at_year(forest: &ForestParams, index: u32) -> Option<f32> {
    if !forest.timeline.on {
        return None;
    }
    let timeline = forest.timeline.clamped();
    let year = timeline.whole_year();
    // The cheap forest hash is checked first. Only a changed forest pays for
    // the scatter again; the common path (one call per built tree) is a hash
    // and a map lookup.
    let forest_key = forest_hash(forest).finish();
    AGE_CACHE.with(|cache| {
        let mut slot = cache.borrow_mut();
        let stale = slot
            .as_ref()
            .is_none_or(|entry| entry.forest_key != forest_key || entry.year != year);
        if stale {
            let base = crate::tree::forest::base_instances(forest);
            let run = simulate(forest, &base);
            let ages: BTreeMap<u32, f32> = run
                .years
                .get(year as usize)
                .map(|frame| {
                    frame
                        .trees
                        .iter()
                        .map(|tree| (tree.index, tree.age.unwrap_or(0.0)))
                        .collect()
                })
                .unwrap_or_default();
            *slot = Some(AgeCache {
                forest_key,
                year,
                ages,
            });
        }
        slot.as_ref()
            .and_then(|entry| entry.ages.get(&index).copied())
    })
}

struct AgeCache {
    forest_key: u64,
    year: u32,
    ages: BTreeMap<u32, f32>,
}

thread_local! {
    static RUN_CACHE: RefCell<Option<(u64, TimelineRun)>> = const { RefCell::new(None) };
    static AGE_CACHE: RefCell<Option<AgeCache>> = const { RefCell::new(None) };
}

/// A fast, well mixed hash of every forest input that shapes the simulated
/// stand.
fn forest_hash(forest: &ForestParams) -> Hasher {
    let mut hash = Hasher::new();
    hash.f32(forest.width);
    hash.f32(forest.depth);
    hash.u64(forest.seed);
    hash.u32(forest.count);
    hash.u32(forest.seed_offset);
    hash.u32(forest.placement as u32);
    hash.f32(forest.density);
    hash.f32(forest.jitter);
    hash.f32(forest.scale_min);
    hash.f32(forest.scale_max);
    hash.f32(forest.spacing);
    hash.f32(forest.slope_min);
    hash.f32(forest.slope_max);
    hash.f32(forest.cluster_strength);
    hash.f32(forest.cluster_size);
    hash.u32(forest.ground as u32);
    hash.f32(forest.hill_height);
    hash.f32(forest.hill_scale);
    hash.f32(forest.rotation_degrees);
    hash.f32(forest.tilt_degrees);
    hash.u32(forest.lifespan.to_bits());
    hash.u32(forest.growth_rate.to_bits());
    hash.u32(forest.stage as u32);
    hash.f32(forest.stage_blend);
    hash.f32(forest.stage_spread);
    hash.bool(forest.age.is_some());
    hash.f32(forest.age.unwrap_or(0.0));
    hash.bool(forest.age_spread.is_some());
    if let Some(range) = forest.age_spread {
        hash.f32(range[0]);
        hash.f32(range[1]);
    }
    for entry in &forest.species {
        hash.str(&entry.species);
        hash.str(&entry.name);
        hash.f32(entry.share);
        hash.f32(entry.scale_min);
        hash.f32(entry.scale_max);
        hash.u32(entry.tint[0].to_bits());
        hash.u32(entry.tint[1].to_bits());
        hash.u32(entry.tint[2].to_bits());
        hash.u32(entry.stage.map_or(u32::MAX, |stage| stage as u32));
        hash.bool(entry.stage_blend.is_some());
        hash.f32(entry.stage_blend.unwrap_or(0.0));
        if let Some(file) = &entry.definition {
            hash.str(&file.name);
            let params = file.params();
            hash.u64(params.seed);
            hash.f32(params.trunk_height);
            hash.f32(params.spread);
            hash.u32(params.levels);
            hash.u32(params.branch_count);
        }
    }
    for stroke in &forest.paint_strokes {
        hash.u32(stroke.mode as u32);
        hash.f32(stroke.radius);
        hash.f32(stroke.density);
        hash.f32(stroke.scale);
        hash.f32(stroke.rotation);
        hash.usize(stroke.species);
        hash.u64(stroke.seed);
        hash.usize(stroke.points.len());
        for point in &stroke.points {
            hash.f32(point[0]);
            hash.f32(point[1]);
        }
    }
    for action in &forest.tree_actions {
        let text = serde_json::to_string(action).unwrap_or_default();
        hash.str(&text);
    }
    hash.str(&serde_json::to_string(&forest.ecosystem).unwrap_or_default());
    let timeline = forest.timeline.clamped();
    hash.f32(timeline.years);
    hash.f32(timeline.seed_fall);
    hash.f32(timeline.spread);
    hash.f32(timeline.die_off);
    hash.bool(forest.competition.on);
    hash.str(&serde_json::to_string(&forest.competition).unwrap_or_default());
    hash.str(&serde_json::to_string(&forest.soil).unwrap_or_default());
    hash
}

/// The hash of the forest and the base stand together: the same forest always
/// gives the same base, and the hash also separates a caller that passes
/// another stand.
fn run_key(forest: &ForestParams, base: &[TreeInstance]) -> u64 {
    let mut hash = forest_hash(forest);
    hash.usize(base.len());
    for tree in base {
        hash.u32(tree.index);
        hash.u64(tree.seed_offset);
        hash.u32(tree.position[0].to_bits());
        hash.u32(tree.position[1].to_bits());
        hash.u32(tree.scale.to_bits());
        hash.u32(tree.rotation_degrees.to_bits());
        hash.u32(tree.species);
        hash.u32(tree.tint[0].to_bits());
        hash.u32(tree.soil_height.to_bits());
        hash.u32(tree.soil_leaf.to_bits());
    }
    hash.finish()
}

struct Hasher(u64);

impl Hasher {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
    fn u64(&mut self, value: u64) {
        self.0 = (self.0 ^ value).wrapping_mul(0x100_0000_01b3);
    }
    fn u32(&mut self, value: u32) {
        self.u64(value as u64);
    }
    fn usize(&mut self, value: usize) {
        self.u64(value as u64);
    }
    fn bool(&mut self, value: bool) {
        self.u64(u64::from(value));
    }
    fn f32(&mut self, value: f32) {
        self.u32(value.to_bits());
    }
    fn str(&mut self, value: &str) {
        self.usize(value.len());
        for byte in value.bytes() {
            self.u64(byte as u64);
        }
    }
    fn finish(self) -> u64 {
        mix64(self.0)
    }
}

/// Browser smoke check for the ecosystem timeline: a 50-year scrub of a mixed
/// preset is deterministic, and growth, seed fall and die-off all change the
/// stand. Called by `grove_timeline_smoke_test()`.
pub fn smoke_report() -> String {
    use crate::tree::ecosystem_preset;
    use crate::tree::forest;

    let mut failures: Vec<String> = Vec::new();
    let mut preset = match ecosystem_preset::builtin("Oak woodland") {
        Some(preset) => preset,
        None => {
            return serde_json::json!({
                "ok": false,
                "failed": ["the Oak woodland preset is missing"],
            })
            .to_string();
        }
    };
    preset.name = "Timeline smoke".to_owned();
    preset.width = 28.0;
    preset.depth = 28.0;
    preset.density = 1.4;
    preset.spacing = 0.8;
    preset.hill_height = 2.5;
    preset.hill_scale = 22.0;
    preset.seed = 41;
    preset.mix.retain(|entry| {
        matches!(
            entry.species.as_str(),
            "oak" | "hawthorn" | "hazel" | "meadow_grass"
        )
    });
    let mut forest = match preset.build(Some(41)) {
        Ok(forest) => forest,
        Err(error) => {
            return serde_json::json!({
                "ok": false,
                "failed": [format!("preset build failed: {error}")],
            })
            .to_string();
        }
    };
    forest.timeline = EcosystemTimeline {
        on: true,
        years: 50.0,
        year: 0.0,
        seed_fall: 0.5,
        spread: 12.0,
        die_off: 0.35,
    };
    let base = forest::base_instances(&forest);
    if base.len() < 4 || base.iter().all(|tree| tree.species == base[0].species) {
        failures.push(format!("the stand is not mixed: {} trees", base.len()));
    }
    let first = simulate(&forest, &base);
    let second = simulate(&forest, &base);
    if first != second {
        failures.push("the same forest and seed gave two different runs".to_owned());
    }
    if first.years.len() != 51 {
        failures.push(format!(
            "the run has {} years, expected 51",
            first.years.len()
        ));
    }
    let year_25 = at_year(&forest, &base, 25);
    if year_25 != first.years[25] {
        failures.push("scrubbing to year 25 differs from the run".to_owned());
    }
    let born: usize = first.years.iter().map(|frame| frame.born).sum();
    let died: usize = first.years.iter().map(|frame| frame.died).sum();
    if born == 0 || died == 0 {
        failures.push(format!("seed fall {born} or die-off {died} did nothing"));
    }
    if first.years[0].trees.len() != base.len() {
        failures.push("year 0 does not match the base stand".to_owned());
    }
    if first.years[25].trees.iter().any(|tree| tree.age.is_none()) {
        failures.push("a timeline tree carries no age".to_owned());
    }
    serde_json::json!({
        "ok": failures.is_empty(),
        "failed": failures,
        "base": base.len(),
        "peak": first.peak_living,
        "year25_living": year_25.living,
        "year50_living": first.years[50].living,
        "born": born,
        "died": died,
        "deterministic": first == second,
    })
    .to_string()
}
