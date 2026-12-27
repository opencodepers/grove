//! Procedural root systems: a tap root, lateral roots and fine roots.
//!
//! Roots grow down and outward from the trunk base. They follow the ground
//! surface: deep near the centre and shallow near the rim, and they fade to a
//! thin tip at the end of their spread. Every root uses the same curve
//! sampling as the trunk zones (`curve_at`), so the generator, the tests and
//! the docs read the same numbers.

use crate::model::{RootGen, TreeParams, curve_at};
use glam::{FloatExt, Vec3};
use std::f32::consts::TAU;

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
) -> RootTube {
    let segments = segments.max(3);
    let steep = spec.angle.to_radians().sin().clamp(0.0, 1.0);
    let depth_scale = 0.55 + 0.45 * steep;
    let spread = spec.spread.max(0.02);
    let depth = spec.depth.max(0.02);
    let wander_amp = rng.range(-0.32, 0.32);
    let wander_phase = rng.range(0.0, TAU);
    let wobble = rng.range(0.02, 0.12);
    let mut spine = Vec::with_capacity(segments + 1);
    let mut radii = Vec::with_capacity(segments + 1);
    for index in 0..=segments {
        let t = index as f32 / segments as f32;
        let reach = spread * spread_profile(t);
        let turn = azimuth + wander_amp * (t * 2.2 + wander_phase).sin() * t;
        let bob = wobble * (t * 5.0 + wander_phase).sin() * t * (1.0 - t);
        let out = radial(turn) * reach;
        let mut y = -0.02 - depth * depth_profile(t) * depth_scale - bob;
        // The rim of the root comes back up toward the ground surface. Never
        // cross above the ground: roots stay at or below y = -0.02.
        y = y.min(-0.02);
        spine.push(start + Vec3::new(out.x, y, out.z));
        radii.push((start_radius * taper_profile(t, spec.taper)).max(0.0025));
    }
    // The trunk end sits on the trunk base, and the first point carries the
    // full root radius. Keep the first spine point at the given start height.
    if let Some(first) = spine.first_mut() {
        *first = start;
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

/// Build every root tube for `params`. An off root system or a non-tree form
/// returns an empty list, so the tree stays exactly as it was.
pub fn build(params: &TreeParams) -> Vec<RootTube> {
    if !params.form.is_tree() || !params.roots.is_active() {
        return Vec::new();
    }
    let roots = params.roots.clamped();
    let mut rng = RootRng::new(params.seed ^ 0x524F_4F54_5359_5354);
    let flare = params.root_flare.clamp(0.0, 6.0).max(0.2);
    let trunk_radius = (params.base_radius.max(0.02) * (0.72 + 0.16 * flare)).max(0.02);
    let mut tubes: Vec<RootTube> = Vec::new();
    // Keep the parent spines so fine roots can branch from them.
    let mut parents: Vec<(Vec3, f32, f32)> = Vec::new();

    // Tap roots: steep, narrow spread, deep down the centre.
    let tap = roots.tap;
    for index in 0..tap.count {
        let azimuth = if index == 0 {
            rng.range(0.0, TAU)
        } else {
            rng.range(0.0, TAU) + std::f32::consts::PI
        };
        let start = Vec3::new(
            azimuth.cos() * params.base_radius * 0.08,
            -0.02,
            azimuth.sin() * params.base_radius * 0.08,
        );
        let radius = (trunk_radius * 0.42).max(0.025);
        let phase = rng.range(0.0, TAU);
        let tube = make_root(start, azimuth, &tap, radius, 9, 6, 0.07, &mut rng, phase);
        if tube.spine.len() >= 2 {
            parents.push((tube.spine[0], root_azimuth(&tube.spine, azimuth), radius));
        }
        tubes.push(tube);
    }

    // Lateral roots: around the trunk, wider and shallower than the tap root.
    let lateral = roots.lateral;
    let count = lateral.count;
    let offset = rng.range(0.0, TAU);
    for index in 0..count {
        let azimuth = offset + TAU * index as f32 / count as f32 + rng.range(-0.18, 0.18);
        let start = radial(azimuth) * (trunk_radius * 0.78) + Vec3::new(0.0, -0.02, 0.0);
        let radius = (trunk_radius * (0.34 + 0.08 * rng.unit())).max(0.018);
        let phase = rng.range(0.0, TAU);
        let tube = make_root(
            start, azimuth, &lateral, radius, 8, 6, 0.16, &mut rng, phase,
        );
        if tube.spine.len() >= 2 {
            parents.push((tube.spine[0], root_azimuth(&tube.spine, azimuth), radius));
        }
        tubes.push(tube);
    }

    // Fine roots: short children from the tap and lateral roots. Each child
    // starts partway along its parent and grows outward and down.
    let fine = roots.fine;
    if fine.count > 0 && !tubes.is_empty() {
        let mut fine_tubes: Vec<RootTube> = Vec::new();
        for (parent_index, parent) in tubes.iter().enumerate() {
            let parent = parent.clone();
            let base_azimuth = parents
                .get(parent_index)
                .map(|entry| entry.1)
                .unwrap_or_else(|| root_azimuth(&parent.spine, 0.0));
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
                let azimuth = base_azimuth + side * (0.5 + 0.5 * turn) * rng.range(0.7, 1.3);
                let start_radius = (parent_radius * 0.55).max(0.006);
                let phase = rng.range(0.0, TAU);
                fine_tubes.push(make_root(
                    start,
                    azimuth,
                    &fine,
                    start_radius,
                    5,
                    4,
                    0.22,
                    &mut rng,
                    phase,
                ));
            }
        }
        tubes.extend(fine_tubes);
    }

    tubes
}
