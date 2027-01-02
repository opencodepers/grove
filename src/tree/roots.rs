//! Procedural root systems: a tap root, lateral roots and branching children.
//!
//! Roots grow down and outward from the trunk base. They follow the ground
//! surface: deep near the centre and shallow near the rim, and they fade to a
//! thin tip at the end of their spread. Every root uses the same curve
//! sampling as the trunk zones (`curve_at`), so the generator, the tests and
//! the docs read the same numbers.
//!
//! The system has top-level controls (`Roots::levels`, `spread`, `depth`,
//! `spread_angle`, `length_ratio`, `ground_depth` and `obstacles`) plus the
//! three generators (`tap`, `lateral`, `fine`). Each form has its own rule:
//! trees and bushes grow the full system, grass tufts and ferns grow a small
//! fibrous mat, and the palm grows a shallow spread. Obstacles bend a root
//! away from their centre and shorten its step; the ground plane at
//! `-ground_depth` stops it.

use crate::model::{PlantForm, RootGen, RootObstacle, Roots, TreeParams, curve_at};
use glam::{FloatExt, Vec3};
use std::f32::consts::{PI, TAU};

/// A root tube before tessellation.
#[derive(Clone, Debug, PartialEq)]
pub struct RootTube {
    pub spine: Vec<Vec3>,
    pub radii: Vec<f32>,
    pub sides: u32,
    pub uv_scale: f32,
    pub sway_start: f32,
    pub sway_end: f32,
    pub phase: f32,
}

/// Depth below the trunk base along the root, 0 at the trunk, deepest near the
/// centre and shallow again at the rim. This is the curve that follows the
/// ground surface.
const DEPTH_CURVE: [[f32; 2]; 5] = [
    [0.0, 0.0],
    [0.28, 1.0],
    [0.55, 0.9],
    [0.82, 0.42],
    [1.0, 0.12],
];
/// Radius along the root, 1 at the base and the generator taper at the tip.
const TAPER_CURVE: [[f32; 2]; 3] = [[0.0, 1.0], [0.4, 0.68], [1.0, 0.0]];
/// Horizontal reach along the root. A root reaches most of its spread early,
/// then follows the ground outward.
const SPREAD_CURVE: [[f32; 2]; 3] = [[0.0, 0.0], [0.45, 0.62], [1.0, 1.0]];
/// The default lateral spread, in metres. The top-level `spread` scales every
/// generator against this number, so the default leaves the generators alone.
const SPREAD_BASE: f32 = 2.6;
/// The default depth scale, in metres, for the top-level `depth`.
const DEPTH_BASE: f32 = 2.4;
/// The default spread angle, in degrees.
const ANGLE_BASE: f32 = 12.0;
/// The default child length ratio.
const LENGTH_BASE: f32 = 0.55;
/// The shortest distance a root keeps from an obstacle surface, in metres.
const OBSTACLE_MARGIN: f32 = 0.04;

/// One deterministic random stream for the root shape. The tree seed makes
/// the roots reproducible.
struct RootRng(u64);

impl RootRng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        self.0 = x;
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^ (x >> 31)
    }

    fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

/// The depth curve value at `t`, 0 to 1. Public so a test can check the
/// surface-following shape without building a mesh.
pub fn depth_profile(t: f32) -> f32 {
    curve_at(&DEPTH_CURVE, t.clamp(0.0, 1.0))
}

/// The spread curve value at `t`, 0 to 1.
pub fn spread_profile(t: f32) -> f32 {
    curve_at(&SPREAD_CURVE, t.clamp(0.0, 1.0))
}

/// The radius fade at `t`, from 1 at the base toward the generator taper.
/// The last part narrows quickly, so every root fades to a thin tip.
pub fn taper_profile(t: f32, taper: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let shape = curve_at(&TAPER_CURVE, t);
    let fade = 1.0 - 0.92 * t * t;
    ((shape * (1.0 - 0.35 * t) + taper.clamp(0.05, 0.95) * t) * fade).clamp(0.0, 1.0)
}

fn radial(azimuth: f32) -> Vec3 {
    Vec3::new(azimuth.cos(), 0.0, azimuth.sin())
}

fn root_azimuth(spine: &[Vec3], fallback: f32) -> f32 {
    let start = spine.first().copied().unwrap_or(Vec3::ZERO);
    let end = spine.last().copied().unwrap_or(start);
    let dx = end.x - start.x;
    let dz = end.z - start.z;
    if dx * dx + dz * dz < 1e-8 {
        fallback
    } else {
        dz.atan2(dx)
    }
}

/// The shaping values shared by every root of one system.
struct Shaping<'a> {
    /// Multiplier on every generator's spread, from the top-level `spread`.
    spread_scale: f32,
    /// Multiplier on every generator's depth, from the top-level `depth`.
    depth_scale: f32,
    /// Extra wander from the top-level `spread_angle`.
    angle_scale: f32,
    /// The ground plane depth, in metres.
    ground_depth: f32,
    /// Ground obstacles to bend around.
    obstacles: &'a [RootObstacle],
    /// The terrain under the plant: roots follow its surface when it is on.
    env: &'a crate::tree::environment::GrowthEnv,
}

impl Shaping<'_> {
    /// The local terrain height at a point beside the trunk, 0 on flat ground
    /// or when the environment is off.
    fn surface(&self, x: f32, z: f32) -> f32 {
        self.env.surface_offset(x, z)
    }

    /// The first obstacle that holds `point` with a tube of `radius`, when
    /// the point sits above the obstacle's bottom depth.
    fn collision(&self, point: Vec3, radius: f32) -> Option<RootObstacle> {
        for obstacle in self.obstacles {
            // The obstacle runs from the ground down to its height. A root
            // deeper than that passes under it.
            if point.y - self.surface(point.x, point.z) <= -obstacle.height {
                continue;
            }
            let dx = point.x - obstacle.center[0];
            let dz = point.z - obstacle.center[1];
            let limit = obstacle.radius + radius + OBSTACLE_MARGIN;
            if dx * dx + dz * dz < limit * limit {
                return Some(*obstacle);
            }
        }
        None
    }
}

/// Stop a root point at the ground surface: no root goes above the surface
/// or deeper than `ground_depth` below it. `surface` is the local terrain
/// height at the point.
fn settle(point: Vec3, ground_depth: f32, surface: f32) -> Vec3 {
    let y = point
        .y
        .clamp(surface - ground_depth.max(0.05), surface - 0.02);
    Vec3::new(point.x, y, point.z)
}

/// Build one root from `start` in the horizontal direction `azimuth`.
#[allow(clippy::too_many_arguments)]
fn make_root(
    start: Vec3,
    azimuth: f32,
    spec: &RootGen,
    start_radius: f32,
    segments: usize,
    sides: u32,
    sway_end: f32,
    rng: &mut RootRng,
    phase: f32,
    shaping: &Shaping<'_>,
) -> RootTube {
    let segments = segments.max(3);
    // More samples around obstacles so the tube bends smoothly around them.
    let segments = if shaping.obstacles.is_empty() {
        segments
    } else {
        segments.max(14)
    };
    let steep = spec.angle.to_radians().sin().clamp(0.0, 1.0);
    let depth_scale = 0.55 + 0.45 * steep;
    let spread = (spec.spread * shaping.spread_scale).max(0.02);
    let depth = (spec.depth * shaping.depth_scale).max(0.02);
    let wander_amp = rng.range(-0.32, 0.32) * shaping.angle_scale;
    let wander_phase = rng.range(0.0, TAU);
    let wobble = rng.range(0.02, 0.12);
    let mut spine = Vec::with_capacity(segments + 1);
    let mut radii = Vec::with_capacity(segments + 1);
    // Each obstacle strike shortens the step, so the root bends around the
    // obstacle instead of walking straight through it.
    let mut reach_budget = spread;
    let step = (spread / segments as f32).max(0.12);
    for index in 0..=segments {
        let t = index as f32 / segments as f32;
        let radius = (start_radius * taper_profile(t, spec.taper)).max(0.0025);
        let turn = azimuth + wander_amp * (t * 2.2 + wander_phase).sin() * t;
        let bob = wobble * (t * 5.0 + wander_phase).sin() * t * (1.0 - t);
        let out = radial(turn);
        let depth_here = -0.02 - depth * depth_profile(t) * depth_scale - bob;
        let px = start.x + out.x * reach_budget * spread_profile(t);
        let pz = start.z + out.z * reach_budget * spread_profile(t);
        // Roots follow the ground surface: the terrain height at the root's
        // own place is added to the depth curve.
        let surface = shaping.surface(px, pz);
        let mut point = Vec3::new(px, start.y + depth_here + surface, pz);
        point = settle(point, shaping.ground_depth, surface);
        // Obstacle avoidance: push the direction away from the obstacle,
        // slide along its side, and shorten the step.
        let mut strikes = 0;
        while let Some(obstacle) = shaping.collision(point, radius) {
            let dx = point.x - obstacle.center[0];
            let dz = point.z - obstacle.center[1];
            let distance = (dx * dx + dz * dz).sqrt();
            let limit = obstacle.radius + radius + OBSTACLE_MARGIN;
            // Outward normal from the obstacle centre to the root.
            let (nx, nz) = if distance > 1e-4 {
                (dx / distance, dz / distance)
            } else {
                (-out.x, -out.z)
            };
            // Slide along the side that agrees with where the root is going.
            let mut tx = -nz;
            let mut tz = nx;
            if tx * out.x + tz * out.z < 0.0 {
                tx = -tx;
                tz = -tz;
            }
            let slide = step * 0.85;
            point.x = obstacle.center[0] + nx * limit + tx * slide;
            point.z = obstacle.center[1] + nz * limit + tz * slide;
            let floor = shaping.surface(point.x, point.z);
            point.y = point
                .y
                .clamp(floor - shaping.ground_depth.max(0.05), floor - 0.02);
            reach_budget = (reach_budget * 0.9).max(spread * 0.08);
            strikes += 1;
            if strikes >= 10 {
                break;
            }
        }
        spine.push(point);
        radii.push(radius);
    }
    // The trunk end sits on the trunk base, and the first point carries the
    // full root radius. Keep the first spine point at the given start height
    // unless an obstacle pushes it out of its centre.
    if let Some(first) = spine.first_mut() {
        if shaping.collision(start, start_radius).is_none() {
            *first = start;
        }
    }
    RootTube {
        spine,
        radii,
        sides,
        uv_scale: 1.0,
        sway_start: 0.0,
        sway_end,
        phase,
    }
}

/// Build every root tube for `params`. Which system a plant grows follows its
/// form: trees and bushes grow the full tap, lateral and branching system;
/// grass tufts and ferns grow a small fibrous mat; the palm grows a shallow
/// spread. Roots off, or an inactive tree system, returns an empty list.
pub fn build(params: &TreeParams) -> Vec<RootTube> {
    if !params.roots.on {
        return Vec::new();
    }
    let roots = params.roots.clamped();
    match params.form {
        // Tufts, rosettes, fronds, runners, aquatic crowns, colonies and
        // succulents all grow a fibrous mat; succulent roots are a little
        // thicker and shallower but share the mat builder.
        PlantForm::Grass
        | PlantForm::Herb
        | PlantForm::Rosette
        | PlantForm::Fern
        | PlantForm::Succulent
        | PlantForm::Rhizome
        | PlantForm::Aquatic
        | PlantForm::Colony
        | PlantForm::Ground
        | PlantForm::Flower => build_fibrous_mat(params, &roots),
        PlantForm::Palm => build_full(params, &roots, true),
        PlantForm::Tree
        | PlantForm::Bush
        | PlantForm::Shrub
        | PlantForm::Climber
        | PlantForm::Vine => build_full(params, &roots, false),
    }
}

/// The full root system: tap roots, lateral roots and `levels` generations of
/// branching children. `palm` makes the system a shallow spread: wide lateral
/// roots near the surface and no deep tap root.
fn build_full(params: &TreeParams, roots: &Roots, palm: bool) -> Vec<RootTube> {
    if !roots.is_active() {
        return Vec::new();
    }
    let env = crate::tree::environment::GrowthEnv::new(params);
    let shaping = Shaping {
        spread_scale: (roots.spread / SPREAD_BASE).clamp(0.02, 8.0),
        depth_scale: (roots.depth / DEPTH_BASE).clamp(0.02, 8.0) * if palm { 0.35 } else { 1.0 },
        angle_scale: (roots.spread_angle / ANGLE_BASE).clamp(0.0, 6.0),
        ground_depth: roots.ground_depth,
        obstacles: &roots.obstacles,
        env: &env,
    };
    let mut rng = RootRng::new(params.seed ^ 0x524F_4F54_5359_5354);
    let flare = params.root_flare.clamp(0.0, 6.0).max(0.2);
    let trunk_radius = (params.base_radius.max(0.02) * (0.72 + 0.16 * flare)).max(0.02);
    let mut tubes: Vec<RootTube> = Vec::new();
    let mut generation: Vec<RootTube> = Vec::new();
    let angle_jitter = (roots.spread_angle * PI / 180.0).clamp(0.0, PI * 0.5);

    // Tap roots: steep, narrow spread, deep down the centre. The palm has no
    // deep tap root; its spread comes from the lateral roots.
    let tap = roots.tap;
    if !palm {
        for index in 0..tap.count {
            let azimuth = if index == 0 {
                rng.range(0.0, TAU)
            } else {
                rng.range(0.0, TAU) + PI
            };
            let start = Vec3::new(
                azimuth.cos() * params.base_radius * 0.08,
                -0.02,
                azimuth.sin() * params.base_radius * 0.08,
            );
            let radius = (trunk_radius * 0.42).max(0.025);
            let phase = rng.range(0.0, TAU);
            let tube = make_root(
                start, azimuth, &tap, radius, 9, 6, 0.07, &mut rng, phase, &shaping,
            );
            if tube.spine.len() >= 2 {
                generation.push(tube.clone());
            }
            tubes.push(tube);
        }
    }

    // Lateral roots: around the trunk, wider and shallower than the tap root.
    let lateral = roots.lateral;
    let count = if palm {
        lateral.count.clamp(4, 10)
    } else {
        lateral.count
    };
    let offset = rng.range(0.0, TAU);
    for index in 0..count {
        // The top-level spread angle fans the ring out around each root's
        // evenly spaced place.
        let fan = rng.range(-1.0, 1.0) * angle_jitter;
        let azimuth = offset + TAU * index as f32 / count as f32 + fan;
        let start = radial(azimuth) * (trunk_radius * 0.78) + Vec3::new(0.0, -0.02, 0.0);
        let radius = (trunk_radius * (0.34 + 0.08 * rng.unit())).max(0.018);
        let phase = rng.range(0.0, TAU);
        let tube = make_root(
            start, azimuth, &lateral, radius, 8, 6, 0.16, &mut rng, phase, &shaping,
        );
        if tube.spine.len() >= 2 {
            generation.push(tube.clone());
        }
        tubes.push(tube);
    }

    // Branching children: `levels` generations. Level 1 uses the fine
    // generator's settings; each further level shortens by `length_ratio`.
    let fine = roots.fine;
    let length_factor = (roots.length_ratio / LENGTH_BASE).clamp(0.05, 6.0);
    let mut ratio = length_factor;
    for level in 0..roots.levels {
        if fine.count == 0 || generation.is_empty() {
            break;
        }
        let mut children: Vec<RootTube> = Vec::new();
        for parent in &generation {
            let base_azimuth = root_azimuth(&parent.spine, 0.0);
            let last = parent.spine.len().saturating_sub(1).max(1);
            for child in 0..fine.count {
                let t = (0.22 + 0.58 * (child as f32 + 0.5) / fine.count as f32).clamp(0.0, 0.98);
                let at = t * last as f32;
                let low = at.floor() as usize;
                let high = (low + 1).min(last);
                let f = at - low as f32;
                let start = parent.spine[low].lerp(parent.spine[high], f);
                let parent_radius = parent.radii[low].lerp(parent.radii[high], f);
                let side = if child % 2 == 0 { 1.0 } else { -1.0 };
                let turn = fine.angle.to_radians().clamp(0.0, 1.35);
                let fan = rng.range(0.7, 1.3)
                    * (1.0 + 0.25 * (roots.spread_angle / ANGLE_BASE - 1.0).max(-1.0));
                let azimuth = base_azimuth + side * (0.5 + 0.5 * turn) * fan;
                let start_radius = (parent_radius * 0.55).max(0.006);
                let phase = rng.range(0.0, TAU);
                let mut spec = fine;
                spec.spread = (fine.spread * ratio).clamp(0.02, 12.0);
                spec.depth = (fine.depth * ratio).clamp(0.02, 8.0);
                let sides = if level == 0 { 4 } else { 3 };
                let segments = if level == 0 { 5 } else { 4 };
                let sway = if level == 0 { 0.22 } else { 0.28 };
                let tube = make_root(
                    start,
                    azimuth,
                    &spec,
                    start_radius,
                    segments,
                    sides,
                    sway,
                    &mut rng,
                    phase,
                    &shaping,
                );
                if tube.spine.len() >= 2 {
                    children.push(tube.clone());
                }
                tubes.push(tube);
            }
        }
        generation = children;
        ratio *= roots.length_ratio.clamp(0.15, 0.95);
    }

    tubes
}

/// A small fibrous mat for grass tufts and ferns: many thin, short roots that
/// fan out from the base just under the ground, with no deep tap root.
fn build_fibrous_mat(params: &TreeParams, roots: &Roots) -> Vec<RootTube> {
    let env = crate::tree::environment::GrowthEnv::new(params);
    let shaping = Shaping {
        spread_scale: ((roots.spread / SPREAD_BASE) * 0.35).clamp(0.02, 3.0),
        depth_scale: (roots.depth / DEPTH_BASE).clamp(0.02, 4.0),
        angle_scale: (roots.spread_angle / ANGLE_BASE).clamp(0.0, 6.0),
        ground_depth: roots.ground_depth,
        obstacles: &roots.obstacles,
        env: &env,
    };
    let mut rng = RootRng::new(params.seed ^ 0x4D41_5452_4F4F_5453);
    let base = (params.base_radius.max(0.02) * 0.4).clamp(0.008, 0.08);
    let mut tubes = Vec::new();
    let count = 12;
    let offset = rng.range(0.0, TAU);
    for index in 0..count {
        let azimuth = offset + TAU * index as f32 / count as f32 + rng.range(-0.25, 0.25);
        let start = radial(azimuth) * base * 0.4 + Vec3::new(0.0, -0.02, 0.0);
        let radius = (base * rng.range(0.12, 0.24)).clamp(0.003, 0.03);
        let spec = RootGen {
            count: 1,
            angle: rng.range(58.0, 82.0),
            taper: 0.5,
            spread: rng.range(0.32, 0.62),
            depth: rng.range(0.16, 0.34),
        };
        let phase = rng.range(0.0, TAU);
        let tube = make_root(
            start, azimuth, &spec, radius, 4, 4, 0.12, &mut rng, phase, &shaping,
        );
        tubes.push(tube);
    }
    tubes
}
