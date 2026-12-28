//! Bake a growth animation into a glTF clip on the tree skeleton.
//!
//! The mesh already has one bone per bark tube in its
//! [`crate::mesh::Skeleton`]. Each bone starts small and grows to its full
//! size between its birth time and the end of the clip. The birth order
//! follows the branch order (trunk first, then each deeper branch), shifted by
//! the seed so a forest does not grow in lockstep, and bones that carry leaves
//! open a little after their branch. Only scale channels are written, so the
//! clip can sit next to the `wind` clip on the same joints.

use crate::mesh::TreeMesh;
use crate::tree::growth::{
    age_progress, clamp_age, clamp_growth_rate, clamp_lifespan, default_growth_rate,
    default_lifespan,
};

/// Name of the glTF animation clip.
pub const ANIMATION_NAME: &str = "growth";
/// Longest clip Grove writes, in seconds.
pub const MAX_SECONDS: f32 = 10.0;
/// Shortest clip Grove writes, in seconds.
pub const MIN_SECONDS: f32 = 0.5;
/// Key rate of the growth clip, in frames per second.
pub const FPS: u32 = 30;
/// Default clip length, in seconds.
pub const DEFAULT_SECONDS: f32 = 3.0;
/// Slowest pace Grove bakes, in years of life per second of clip time.
pub const MIN_YEARS_PER_SECOND: f32 = 0.05;
/// Fastest pace Grove bakes, in years of life per second of clip time.
pub const MAX_YEARS_PER_SECOND: f32 = 5000.0;

/// Settings for the growth bake. The default is off, so the static export
/// stays the default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrowthBake {
    pub enabled: bool,
    pub seconds: f32,
    /// Years of life each second of clip time covers. None spreads `end_age`
    /// (by default the whole life) over `seconds`, so the clip covers the
    /// whole life.
    pub years_per_second: Option<f32>,
}

impl Default for GrowthBake {
    fn default() -> Self {
        Self {
            enabled: false,
            seconds: DEFAULT_SECONDS,
            years_per_second: None,
        }
    }
}

impl GrowthBake {
    /// Clamp the values to the range the exporter accepts.
    pub fn clamped(&self) -> Self {
        Self {
            enabled: self.enabled,
            seconds: if self.seconds.is_finite() {
                self.seconds.clamp(MIN_SECONDS, MAX_SECONDS)
            } else {
                DEFAULT_SECONDS
            },
            years_per_second: self
                .years_per_second
                .filter(|rate| rate.is_finite() && *rate > 0.0)
                .map(|rate| rate.clamp(MIN_YEARS_PER_SECOND, MAX_YEARS_PER_SECOND)),
        }
    }

    /// Length of the clip in seconds.
    pub fn duration(&self) -> f32 {
        self.clamped().seconds
    }

    /// Number of keys, including the final full-grown key.
    pub fn key_count(&self) -> usize {
        let bake = self.clamped();
        let frames = ((bake.seconds * FPS as f32).round() as usize).max(1);
        frames + 1
    }

    /// Times of the keys from zero to the duration, with the last key at the
    /// exact duration.
    pub fn times(&self) -> Vec<f32> {
        let bake = self.clamped();
        let frames = self.key_count() - 1;
        (0..=frames)
            .map(|index| bake.seconds * index as f32 / frames as f32)
            .collect()
    }
}

/// The age settings of a growth clip: the lifespan and growth rate of the
/// species, the age in years the clip ends at, and an optional fixed pace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrowthAge {
    /// Species lifespan in years: the age at which the plant reaches Old.
    pub lifespan: f32,
    /// Species growth rate: 1 is the standard age curve.
    pub growth_rate: f32,
    /// Age in years the clip ends at. None is the whole life (the lifespan).
    pub end_age: Option<f32>,
    /// Years of life each second of clip time covers. None spreads `end_age`
    /// over the clip seconds, so the clip covers the whole life by default.
    pub years_per_second: Option<f32>,
}

impl Default for GrowthAge {
    fn default() -> Self {
        Self {
            lifespan: default_lifespan(),
            growth_rate: default_growth_rate(),
            end_age: None,
            years_per_second: None,
        }
    }
}

impl GrowthAge {
    /// Clamp the values to the ranges the exporter accepts.
    pub fn clamped(&self) -> Self {
        let lifespan = clamp_lifespan(self.lifespan);
        Self {
            lifespan,
            growth_rate: clamp_growth_rate(self.growth_rate),
            end_age: Some(clamp_age(self.end_age.unwrap_or(lifespan), lifespan)),
            years_per_second: self
                .years_per_second
                .filter(|rate| rate.is_finite() && *rate > 0.0)
                .map(|rate| rate.clamp(MIN_YEARS_PER_SECOND, MAX_YEARS_PER_SECOND)),
        }
    }

    /// Age in years at clip time `t` for a clip of `seconds`. The clip starts
    /// at birth (0 years) and stops at `end_age`; a fixed pace of N years per
    /// second reaches N * t years, up to `end_age`.
    pub fn age_at(&self, t: f32, seconds: f32) -> f32 {
        let value = self.clamped();
        let end = value.end_age.unwrap_or(value.lifespan);
        let seconds = seconds.max(0.001);
        let age = match value.years_per_second {
            Some(rate) => t.max(0.0) * rate,
            None => end * (t.max(0.0) / seconds),
        };
        age.clamp(0.0, end)
    }
}

/// The sampled scales and years of one clip. `scales[bone][key]` is a scale
/// in glTF order `[x, y, z]`, relative to the rest pose.
#[derive(Clone, Debug, PartialEq)]
pub struct GrowthClip {
    pub times: Vec<f32>,
    pub scales: Vec<Vec<[f32; 3]>>,
    /// Age in years at each key, from 0 at birth.
    pub years: Vec<f32>,
    /// Age in years the clip ends at.
    pub end_age: f32,
    /// Years of life each second of clip time covers.
    pub years_per_second: f32,
}

/// A stable pseudo random value in `[0, 1)` from the seed, bone and salt.
fn unit(seed: u64, bone: usize, salt: u32) -> f32 {
    let mut x = (seed as u32)
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add(((seed >> 32) as u32).wrapping_mul(0x27D4_EB2D))
        .wrapping_add((bone as u32).wrapping_mul(0x85EB_CA6B))
        .wrapping_add(salt.wrapping_mul(0xC2B2_AE35));
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x >> 8) as f32 / 16_777_216.0
}

/// Parent-first depth of every bone. A missing or later parent counts as a
/// root, so a malformed skeleton cannot loop.
fn bone_depths(parents: &[Option<usize>]) -> Vec<usize> {
    fn depth(index: usize, parents: &[Option<usize>], memo: &mut [Option<usize>]) -> usize {
        if let Some(value) = memo[index] {
            return value;
        }
        memo[index] = Some(0);
        let value = match parents[index] {
            Some(parent) if parent < index => depth(parent, parents, memo) + 1,
            _ => 0,
        };
        memo[index] = Some(value);
        value
    }
    let mut memo = vec![None; parents.len()];
    (0..parents.len())
        .map(|index| depth(index, parents, &mut memo))
        .collect()
}

/// Sample the growth of every bone over one clip, covering the whole life
/// (0 years to the default lifespan) by default.
pub fn bake_clip(mesh: &TreeMesh, seed: u64, bake: &GrowthBake) -> Result<GrowthClip, String> {
    bake_clip_with_age(mesh, seed, bake, &GrowthAge::default())
}

/// Sample the growth of every bone over one clip along the age curve. At clip
/// time `t` the plant is `age.age_at(t, seconds)` years old; its bones follow
/// that age's progress along the curve, which is fast when young and slow
/// when old, instead of the raw clip time.
pub fn bake_clip_with_age(
    mesh: &TreeMesh,
    seed: u64,
    bake: &GrowthBake,
    age: &GrowthAge,
) -> Result<GrowthClip, String> {
    let bones = &mesh.skeleton.bones;
    if bones.is_empty() {
        return Err("This mesh has no skeleton, so it cannot bake growth.".to_owned());
    }
    let bake = bake.clamped();
    let age = age.clamped();
    let times = bake.times();
    // The age in years at every key, and how far the plant is along its age
    // curve at that age: fast when young, slow when old.
    let years: Vec<f32> = times
        .iter()
        .map(|time| age.age_at(*time, bake.seconds))
        .collect();
    let curve: Vec<f32> = years
        .iter()
        .map(|year| age_progress(*year, age.lifespan, age.growth_rate))
        .collect();
    let parents: Vec<Option<usize>> = bones.iter().map(|bone| bone.parent).collect();
    let depths = bone_depths(&parents);
    let max_depth = depths.iter().copied().max().unwrap_or(0).max(1);

    // Count the leaves each bone carries, so leafy bones open after their
    // branch. The leaf attachment is already the nearest branch bone.
    let mut leaves = vec![0usize; bones.len()];
    for &joint in &mesh.skeleton.leaves_joints {
        if let Some(count) = leaves.get_mut(joint as usize) {
            *count += 1;
        }
    }
    let max_leaves = leaves.iter().copied().max().unwrap_or(0).max(1);

    let mut scales = Vec::with_capacity(bones.len());
    for (index, _bone) in bones.iter().enumerate() {
        let order = depths[index] as f32 / max_depth as f32;
        let leafy = leaves[index] as f32 / max_leaves as f32;
        let jitter = unit(seed, index, 1);
        let span_jitter = unit(seed, index, 2);
        // Trunk first, deepest branches last, each a little earlier or later
        // by the seed, and leafy bones open after their own branch.
        let birth = (0.05 + 0.42 * order + 0.16 * leafy + 0.10 * jitter).clamp(0.02, 0.80);
        let span = (0.26 + 0.12 * span_jitter + 0.10 * leafy).clamp(0.12, 0.45);
        let end = (birth + span).clamp(birth + 0.05, 1.0);
        let mut keys = Vec::with_capacity(times.len());
        for &progress in &curve {
            let phase = (progress - birth) / (end - birth);
            let progress = phase.clamp(0.0, 1.0);
            // Fast start that settles gently into full size.
            let eased = 1.0 - (1.0 - progress).powi(3);
            let scale = if progress >= 1.0 {
                1.0
            } else {
                eased.max(0.004)
            };
            keys.push([scale, scale, scale]);
        }
        scales.push(keys);
    }
    let end_age = years.last().copied().unwrap_or(0.0);
    Ok(GrowthClip {
        times,
        scales,
        years,
        end_age,
        years_per_second: end_age / bake.seconds.max(0.001),
    })
}
