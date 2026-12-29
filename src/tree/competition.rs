//! Competition over time for Forest mode.
//!
//! A [`Competition`] sits on [`ForestParams`](crate::tree::forest::ForestParams)
//! and is off by default. When it is on, [`simulate`] grows the stand from year
//! 0 to the trees' target ages in one-year steps from the forest seed and the
//! existing tree ages. Each year trees whose crowns are close and in the same
//! canopy layer shade each other: the smaller tree grows slower, and a tree
//! whose shade passes its die-out threshold (raised by its species tolerance)
//! dies and leaves more room and light to the survivors. The same seed and
//! settings always give the same stand.
//!
//! The simulation only returns records per tree: survival, the shade value it
//! got, the number of years it lived, its canopy layer and a competition
//! growth factor. `ForestScene::refresh` reuses the existing 8 m tile rebuild
//! to rebuild only the trees whose age, stage or survival changed.

use crate::tree::ecosystem::CanopyLayer;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Competition settings for a forest. Off by default, so old forests look the
/// same and scatter on the earlier path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Competition {
    /// Master switch. Off keeps every tree alive with shade 0 and speed 1.
    pub on: bool,
    /// How strongly shade slows the smaller tree, 0 to 1.
    pub strength: f32,
    /// How strongly close neighbours in the same layer shade each other, 0 to 1.
    pub shading: f32,
    /// Shade a tree can take before it dies, 0 to 1. 1 turns die-out off.
    pub die_out: f32,
    /// Default shade tolerance for species without their own value, 0
    /// (shade-intolerant) to 1 (tolerant). 0.5 is neutral.
    pub tolerance: f32,
}

impl Default for Competition {
    fn default() -> Self {
        Self {
            on: false,
            strength: 0.6,
            shading: 0.6,
            die_out: 0.55,
            tolerance: 0.5,
        }
    }
}

impl Competition {
    /// True when the settings are the neutral default.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// True when competition alone can change the stand.
    pub fn is_active(&self) -> bool {
        self.on
    }

    /// Keep every value inside the ranges the controls allow.
    pub fn clamped(&self) -> Self {
        let finite = |value: f32, fallback: f32| {
            if value.is_finite() { value } else { fallback }
        };
        Self {
            on: self.on,
            strength: finite(self.strength, 0.6).clamp(0.0, 1.0),
            shading: finite(self.shading, 0.6).clamp(0.0, 1.0),
            die_out: finite(self.die_out, 0.55).clamp(0.0, 1.0),
            tolerance: finite(self.tolerance, 0.5).clamp(0.0, 1.0),
        }
    }
}

/// One tree entering the stand simulation.
#[derive(Clone, Copy, Debug)]
pub struct StandTree {
    /// Stable tree key (scatter index).
    pub index: u32,
    /// Ground position `[x, z]` in metres.
    pub position: [f32; 2],
    /// Target age in years at the end of the run.
    pub age: f32,
    /// Species lifespan in years.
    pub lifespan: f32,
    /// Species growth rate.
    pub growth_rate: f32,
    /// Species shade tolerance, 0 to 1.
    pub tolerance: f32,
    /// Maximum height of the species in metres at full age.
    pub max_height: f32,
    /// Species scale multiplier of the instance.
    pub scale: f32,
    /// Explicit canopy layer, when the species entry sets one.
    pub layer: Option<CanopyLayer>,
}

/// What the stand simulation gives one tree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompetitionRecord {
    /// Shade the tree ended with, 0 (full sun) to 1 (deep shade).
    pub shade: f32,
    /// 1 while the tree survives to its target age, 0 when it dies out.
    pub survival: f32,
    /// Competition growth factor at the end, 0.1 to 1.
    pub growth_speed: f32,
    /// The year the tree died, when it died.
    pub died_year: Option<f32>,
    /// Canopy layer at the end of the run.
    pub layer: CanopyLayer,
    /// Height in metres at the end of the run.
    pub height: f32,
}

impl CompetitionRecord {
    pub fn neutral(layer: CanopyLayer, height: f32) -> Self {
        Self {
            shade: 0.0,
            survival: 1.0,
            growth_speed: 1.0,
            died_year: None,
            layer,
            height,
        }
    }
}

/// Area of ground used to find neighbours without an all-pairs scan.
struct Grid {
    cell: f32,
    buckets: HashMap<(i32, i32), Vec<usize>>,
}

impl Grid {
    fn new(cell: f32) -> Self {
        Self {
            cell: cell.max(1.0),
            buckets: HashMap::new(),
        }
    }

    fn key(&self, point: [f32; 2]) -> (i32, i32) {
        (
            (point[0] / self.cell).floor() as i32,
            (point[1] / self.cell).floor() as i32,
        )
    }

    fn insert(&mut self, slot: usize, point: [f32; 2]) {
        let key = self.key(point);
        self.buckets.entry(key).or_default().push(slot);
    }

    fn neighbours(&self, point: [f32; 2], reach: f32) -> Vec<usize> {
        let (cx, cz) = self.key(point);
        let span = (reach / self.cell).ceil() as i32 + 1;
        let mut out = Vec::new();
        for dz in -span..=span {
            for dx in -span..=span {
                if let Some(bucket) = self.buckets.get(&(cx + dx, cz + dz)) {
                    out.extend_from_slice(bucket);
                }
            }
        }
        out
    }
}

fn mix64(mut value: u64) -> u64 {
    value ^= value >> 30;
    value = value.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^= value >> 27;
    value = value.wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

/// A small deterministic offset per tree so equal ages do not grow in lockstep
/// at the very first year. The result is still fixed for the forest seed.
pub fn seed_variation(seed: u64, index: u32) -> f32 {
    let unit = ((mix64(seed ^ (index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)) >> 40)
        as f32)
        / ((1u64 << 24) as f32);
    0.96 + 0.08 * unit
}

/// Grow the stand from year 0 to the largest target age and return one record
/// per tree in input order. Deterministic for the same inputs and `seed`.
pub fn simulate(settings: &Competition, seed: u64, trees: &[StandTree]) -> Vec<CompetitionRecord> {
    let settings = settings.clamped();
    let count = trees.len();
    let initial: Vec<CompetitionRecord> = trees
        .iter()
        .map(|tree| {
            let progress = if tree.lifespan > 0.0 {
                (tree.age / tree.lifespan).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let height = estimated_height(tree, progress);
            let layer = tree
                .layer
                .unwrap_or_else(|| CanopyLayer::for_height(height));
            CompetitionRecord::neutral(layer, height)
        })
        .collect();
    if !settings.on || count < 2 {
        return initial;
    }
    let max_age = trees
        .iter()
        .map(|tree| tree.age.max(0.0))
        .fold(0.0f32, f32::max);
    let step = 1.0f32;
    let steps = (max_age / step).ceil().clamp(1.0, 400.0) as usize;
    let jitter: Vec<f32> = trees
        .iter()
        .map(|tree| seed_variation(seed, tree.index))
        .collect();
    // Each live tree carries its current effective age (years of growth, slowed
    // by shade) and whether it is still standing. Published target ages decide
    // when a tree would naturally reach its final size.
    let mut effective_age: Vec<f32> = trees
        .iter()
        .enumerate()
        .map(|(_slot, tree)| {
            let target = tree.age.max(0.0);
            let phase = ((seed as u32).wrapping_add(tree.index) % 7) as f32 * 0.05;
            (target * (0.35 + phase)).min(target)
        })
        .collect();
    let mut alive = vec![true; count];
    let mut died_year: Vec<Option<f32>> = vec![None; count];
    let mut shade = vec![0.0f32; count];
    let mut speed = vec![1.0f32; count];
    let mut height: Vec<f32> = initial.iter().map(|record| record.height).collect();
    let mut layer: Vec<CanopyLayer> = initial.iter().map(|record| record.layer).collect();
    let mut year = 0.0f32;
    for _ in 0..steps {
        year += step;
        // 1. Update height, layer and shade at this year.
        let mut stand_grid = Grid::new(8.0);
        for slot in 0..count {
            if !alive[slot] {
                continue;
            }
            let tree = &trees[slot];
            let progress = if tree.lifespan > 0.0 {
                (effective_age[slot] / tree.lifespan).clamp(0.0, 1.0)
            } else {
                0.0
            };
            height[slot] = estimated_height(tree, progress);
            layer[slot] = tree
                .layer
                .unwrap_or_else(|| CanopyLayer::for_height(height[slot]));
            stand_grid.insert(slot, tree.position);
        }
        let mut next_shade = vec![0.0f32; count];
        let mut pressure = vec![0.0f32; count];
        for slot in 0..count {
            if !alive[slot] {
                continue;
            }
            let tree = &trees[slot];
            let h = height[slot].max(0.2);
            let reach = (3.0 + 0.42 * (height[slot] + h)).clamp(3.0, 18.0);
            let mut sum = 0.0f32;
            for &other in &stand_grid.neighbours(tree.position, reach) {
                if other == slot || !alive[other] {
                    continue;
                }
                let dx = trees[other].position[0] - tree.position[0];
                let dz = trees[other].position[1] - tree.position[1];
                let d2 = dx * dx + dz * dz;
                if d2 < 1e-6 {
                    continue;
                }
                let distance = d2.sqrt();
                let local_reach = (3.0 + 0.42 * (height[other] + h)).clamp(3.0, 18.0);
                if distance >= local_reach {
                    continue;
                }
                let falloff = 1.0 - distance / local_reach;
                let layer_delta = layer[other] as i32 - layer[slot] as i32;
                let layer_weight = if layer_delta == 0 {
                    1.0
                } else if layer_delta > 0 {
                    0.45
                } else {
                    0.2
                };
                let taller = height[other] > h + 0.05;
                let size_ratio = (height[other] / (height[other] + h)).clamp(0.0, 1.0);
                let cast = falloff * layer_weight * (0.35 + 0.65 * size_ratio);
                if taller {
                    sum += cast;
                } else {
                    // Two neighbours of nearly the same height still crowd each
                    // other, with a small share of the shade.
                    sum += cast * 0.35;
                }
            }
            // Same-layer neighbours within reach dominate; normalise by 3
            // full-strength neighbours so a dense thicket reaches 1.
            next_shade[slot] = (sum * settings.shading * 0.42).clamp(0.0, 1.0);
            pressure[slot] = next_shade[slot];
        }
        // 2. Growth and die-out for this year.
        for slot in 0..count {
            if !alive[slot] {
                continue;
            }
            let tree = &trees[slot];
            shade[slot] = next_shade[slot];
            let target = tree.age.max(0.0);
            if year > target + 0.001 {
                // The tree reached its own target age; it stays in the stand
                // and keeps shading smaller neighbours.
            }
            let growth = 1.0 - settings.strength * 0.72 * pressure[slot];
            speed[slot] = growth.clamp(0.1, 1.0);
            if year <= target {
                effective_age[slot] =
                    (effective_age[slot] + step * jitter[slot] * speed[slot]).min(target);
            }
            // Die-out: a tree dies when its shade stays above its threshold.
            // 1 on the die-out slider turns death off. Species tolerance
            // raises the threshold, so a tolerant tree stands more shade.
            let tolerance = if tree.tolerance.is_finite() {
                tree.tolerance.clamp(0.0, 1.0)
            } else {
                settings.tolerance
            };
            let mut tolerance = tolerance;
            // A zero tolerance field falls back to the forest default.
            if tolerance <= 0.0 {
                tolerance = settings.tolerance;
            }
            let threshold = if settings.die_out >= 0.999 {
                1.01
            } else {
                (settings.die_out * (0.55 + 0.9 * tolerance)).clamp(0.03, 1.0)
            };
            if pressure[slot] >= threshold && threshold <= 1.0 {
                alive[slot] = false;
                died_year[slot] = Some(year);
            }
        }
    }
    // Final year pass: record the shade and layer of the survivors at the end
    // of the run, after dead trees stopped shading them.
    let mut final_grid = Grid::new(8.0);
    for slot in 0..count {
        if alive[slot] {
            final_grid.insert(slot, trees[slot].position);
        }
    }
    let mut records = Vec::with_capacity(count);
    for slot in 0..count {
        let tree = &trees[slot];
        let final_shade;
        if alive[slot] {
            let h = height[slot].max(0.2);
            let reach = (3.0 + 0.42 * (height[slot] + h)).clamp(3.0, 18.0);
            let mut sum = 0.0f32;
            for &other in &final_grid.neighbours(tree.position, reach) {
                if other == slot {
                    continue;
                }
                let dx = trees[other].position[0] - tree.position[0];
                let dz = trees[other].position[1] - tree.position[1];
                let d2 = dx * dx + dz * dz;
                if d2 < 1e-6 {
                    continue;
                }
                let distance = d2.sqrt();
                let local_reach = (3.0 + 0.42 * (height[other] + h)).clamp(3.0, 18.0);
                if distance >= local_reach {
                    continue;
                }
                let falloff = 1.0 - distance / local_reach;
                let layer_weight = if layer[other] == layer[slot] {
                    1.0
                } else if layer[other] as i32 > layer[slot] as i32 {
                    0.45
                } else {
                    0.2
                };
                let size_ratio = (height[other] / (height[other] + h)).clamp(0.0, 1.0);
                let cast = falloff * layer_weight * (0.35 + 0.65 * size_ratio);
                if height[other] > h + 0.05 {
                    sum += cast;
                } else {
                    sum += cast * 0.35;
                }
            }
            final_shade = (sum * settings.shading * 0.42).clamp(0.0, 1.0);
        } else {
            final_shade = shade[slot];
        }
        let progress = if tree.lifespan > 0.0 {
            (effective_age[slot] / tree.lifespan).clamp(0.0, 1.0)
        } else {
            0.0
        };
        records.push(CompetitionRecord {
            shade: final_shade,
            survival: if alive[slot] { 1.0 } else { 0.0 },
            growth_speed: speed[slot],
            died_year: died_year[slot],
            layer: layer[slot],
            height: if alive[slot] {
                estimated_height(tree, progress)
            } else {
                height[slot]
            },
        });
    }
    records
}

fn estimated_height(tree: &StandTree, progress: f32) -> f32 {
    let base = if tree.max_height.is_finite() && tree.max_height > 0.1 {
        tree.max_height
    } else {
        16.0
    };
    let scale = if tree.scale.is_finite() && tree.scale > 0.05 {
        tree.scale
    } else {
        1.0
    };
    let p = progress.clamp(0.0, 1.0);
    let curve = 0.10 + 0.90 * (p * (1.6 - 0.6 * p));
    (base * scale * curve).clamp(0.2, 80.0)
}

/// A compact browser smoke report: deterministic thinning, survivor space,
/// JSON round trip, software render difference, GLB difference and 8 m tile
/// reuse when one tree changes. Called from `tests/browser_competition_smoke.mjs`.
pub fn smoke_report() -> String {
    use crate::model::Materials;
    use crate::tree::forest::{ForestParams, ForestScene, instances};

    let mut failures: Vec<String> = Vec::new();
    let params = crate::presets::find_builtin("oak")
        .map(|preset| preset.params.clone())
        .unwrap_or_default();
    let materials = Materials::default();
    let mut forest = ForestParams {
        count: 36,
        width: 36.0,
        depth: 36.0,
        seed: 41,
        spacing: 0.8,
        jitter: 0.8,
        age: Some(40.0),
        lifespan: 80.0,
        growth_rate: 1.0,
        ..ForestParams::default()
    };
    forest.competition = Competition {
        on: true,
        strength: 0.8,
        shading: 0.85,
        die_out: 0.3,
        ..Competition::default()
    };
    let forest = forest.clamped();
    let list_a = instances(&forest);
    let list_b = instances(&forest);
    let deterministic = list_a == list_b;
    if !deterministic {
        failures.push("same seed and settings gave a different stand".to_owned());
    }
    let dead = list_a.iter().filter(|tree| tree.survival < 0.5).count();
    let survivors = list_a.len() - dead;
    if dead == 0 || survivors == 0 {
        failures.push(format!(
            "expected a thinned stand, got {survivors} alive and {dead} dead"
        ));
    }
    let mut off = forest.clone();
    off.competition.on = false;
    let off_list = instances(&off);
    if off_list
        .iter()
        .any(|tree| tree.survival < 1.0 || tree.shade != 0.0)
    {
        failures.push("competition off changed survival or shade".to_owned());
    }
    let scene = ForestScene::build_export(&params, &forest, 1.0);
    if scene.len() != survivors {
        failures.push(format!(
            "scene has {} trees, expected {survivors}",
            scene.len()
        ));
    }
    let off_scene = ForestScene::build_export(&params, &off, 1.0);
    let (doc_a, bin_a) = crate::export::forest::build_forest_gltf(&scene.trees, &materials)
        .unwrap_or((serde_json::Value::Null, Vec::new()));
    let (doc_b, bin_b) = crate::export::forest::build_forest_gltf(&off_scene.trees, &materials)
        .unwrap_or((serde_json::Value::Null, Vec::new()));
    let glb_differs = doc_a != doc_b || bin_a != bin_b;
    if !glb_differs {
        failures.push("forest GLB did not change with competition".to_owned());
    }
    let json =
        crate::export::forest::forest_json_text_with(&forest, &scene.trees).unwrap_or_default();
    let json_roundtrip = serde_json::from_str::<serde_json::Value>(&json)
        .map(|value| {
            value["trees"]
                .as_array()
                .map(|trees| {
                    trees.len() == list_a.len()
                        && trees
                            .iter()
                            .any(|tree| tree["survival"] == serde_json::json!(false))
                        && trees.iter().all(|tree| tree.get("shade").is_some())
                })
                .unwrap_or(false)
        })
        .unwrap_or(false);
    if !json_roundtrip {
        failures.push("forest.json is missing per-tree survival or shade".to_owned());
    }
    let mut still_a = crate::tree::mesh::TreeMesh::default();
    scene.compose_still(&mut still_a);
    let mut still_b = crate::tree::mesh::TreeMesh::default();
    off_scene.compose_still(&mut still_b);
    let image_a =
        crate::preview::render_tree_materials(&still_a, &materials, 192, 144, still_a.bounds);
    let image_b =
        crate::preview::render_tree_materials(&still_b, &materials, 192, 144, still_b.bounds);
    let render_pixels = image_a
        .as_raw()
        .chunks_exact(3)
        .zip(image_b.as_raw().chunks_exact(3))
        .filter(|(a, b)| a != b)
        .count();
    if render_pixels == 0 {
        failures.push("software preview did not change".to_owned());
    }
    // Incremental: change one tree's age action and refresh.
    let mut changed = forest.clone();
    changed.tree_actions.push(crate::tree::forest::TreeAction {
        tree: 0,
        kind: crate::tree::forest::TreeActionKind::Age { age: Some(55.0) },
    });
    let camera =
        crate::tree::forest::ForestCamera::new(glam::Vec3::new(0.0, 20.0, 34.0), 50.0, &params, 3);
    // The app viewport builds with no variation; refresh against that scene so
    // the age action can reuse the 8 m tiles.
    let mut live = ForestScene::build(&params, &forest, 1.0, &camera, None);
    let rebuild = live.refresh(&params, &materials, &changed, None, 1.0, &camera);
    let tile_reuse = !rebuild.full_pass && rebuild.trees_rebuilt < survivors;
    if !tile_reuse {
        failures.push(format!(
            "one age change rebuilt {} of {survivors} trees (full pass {})",
            rebuild.trees_rebuilt, rebuild.full_pass
        ));
    }
    serde_json::json!({
        "ok": failures.is_empty(),
        "failed": failures,
        "deterministic": deterministic,
        "trees": list_a.len(),
        "survivors": survivors,
        "dead": dead,
        "shade_mean": list_a.iter().map(|tree| tree.shade).sum::<f32>() / list_a.len().max(1) as f32,
        "render_pixels": render_pixels,
        "glb_differs": glb_differs,
        "glb_bytes": bin_a.len(),
        "json_roundtrip": json_roundtrip,
        "tile_rebuild": { "trees_rebuilt": rebuild.trees_rebuilt, "tiles": rebuild.tiles, "full_pass": rebuild.full_pass },
    })
    .to_string()
}
