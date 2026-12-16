//! Ground shape for Forest mode: a flat rectangle or a smooth heightfield.
//!
//! The heightfield is a pure function of the scatter seed, so every run and
//! every export places the trees on the same hills. No mesh or texture is
//! stored: only two numbers and a seed.

use serde::{Deserialize, Serialize};

/// The kind of ground the forest stands on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroundKind {
    /// A flat rectangle, as every scene before heightfield ground.
    #[default]
    Flat,
    /// A smooth heightfield across the same rectangle.
    Heightfield,
}

impl GroundKind {
    pub const ALL: [GroundKind; 2] = [GroundKind::Flat, GroundKind::Heightfield];

    pub fn label(self) -> &'static str {
        match self {
            GroundKind::Flat => "Flat",
            GroundKind::Heightfield => "Heightfield",
        }
    }

    pub fn is_heightfield(self) -> bool {
        self == GroundKind::Heightfield
    }
}

/// A smooth, deterministic heightfield over the forest area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heightfield {
    pub kind: GroundKind,
    pub amplitude: f32,
    pub wavelength: f32,
    pub seed: u64,
}

impl Heightfield {
    pub fn new(kind: GroundKind, amplitude: f32, wavelength: f32, seed: u64) -> Self {
        Self {
            kind,
            amplitude: amplitude.max(0.0),
            wavelength: wavelength.max(0.1),
            seed,
        }
    }

    /// The ground height at `x`, `z`, in meters.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        if !self.kind.is_heightfield() || self.amplitude <= 0.0 {
            return 0.0;
        }
        let s = self.wavelength;
        let phase = (self.seed % 100_000) as f32 * 0.0017;
        let u = x / s;
        let v = z / s;
        let h = (u * 1.3 + v * 0.4 + phase).sin() * 0.55
            + (u * 0.6 - v * 1.1 + phase * 1.7 + 1.2).sin() * 0.28
            + (u * 2.3 + v * 1.9 + phase * 0.7 + 2.4).sin() * 0.17;
        self.amplitude * h
    }

    /// The slope at `x`, `z`, in degrees from horizontal. The flat ground has
    /// a slope of zero.
    pub fn slope_degrees(&self, x: f32, z: f32) -> f32 {
        if !self.kind.is_heightfield() || self.amplitude <= 0.0 {
            return 0.0;
        }
        let eps = (self.wavelength * 0.01).clamp(0.02, 0.5);
        let dx = (self.height(x + eps, z) - self.height(x - eps, z)) / (2.0 * eps);
        let dz = (self.height(x, z + eps) - self.height(x, z - eps)) / (2.0 * eps);
        dx.hypot(dz).atan().to_degrees()
    }

    /// A unit normal of the ground at `x`, `z`.
    pub fn normal(&self, x: f32, z: f32) -> [f32; 3] {
        let eps = (self.wavelength * 0.01).clamp(0.02, 0.5);
        let dx = (self.height(x + eps, z) - self.height(x - eps, z)) / (2.0 * eps);
        let dz = (self.height(x, z + eps) - self.height(x, z - eps)) / (2.0 * eps);
        let normal = glam::Vec3::new(-dx, 1.0, -dz).normalize_or_zero();
        normal.to_array()
    }
}

/// The heightfield wire grid for the viewport, in world space. Empty on flat
/// ground, so the ordinary viewport grid still shows.
pub fn wire_lines(
    field: &Heightfield,
    half_width: f32,
    half_depth: f32,
    columns: usize,
    rows: usize,
) -> Vec<[f32; 3]> {
    if !field.kind.is_heightfield() || field.amplitude <= 0.0 {
        return Vec::new();
    }
    let columns = columns.max(1);
    let rows = rows.max(1);
    let mut out = Vec::with_capacity((columns + rows + 2) * rows.max(columns) * 4);
    // Lines that run along Z.
    for column in 0..=columns {
        let x = -half_width + half_width * 2.0 * column as f32 / columns as f32;
        let mut z = -half_depth;
        let mut last = [x, field.height(x, z), z];
        for row in 1..=rows {
            let next_z = -half_depth + half_depth * 2.0 * row as f32 / rows as f32;
            let next = [x, field.height(x, next_z), next_z];
            out.push(last);
            out.push(next);
            last = next;
            z = next_z;
        }
        let _ = z;
    }
    // Lines that run along X.
    for row in 0..=rows {
        let z = -half_depth + half_depth * 2.0 * row as f32 / rows as f32;
        let mut last = [-half_width, field.height(-half_width, z), z];
        for column in 1..=columns {
            let next_x = -half_width + half_width * 2.0 * column as f32 / columns as f32;
            let next = [next_x, field.height(next_x, z), z];
            out.push(last);
            out.push(next);
            last = next;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heightfield_is_deterministic_and_bounded() {
        let field = Heightfield::new(GroundKind::Heightfield, 6.0, 40.0, 9);
        let same = Heightfield::new(GroundKind::Heightfield, 6.0, 40.0, 9);
        for (x, z) in [(0.0, 0.0), (12.0, -7.0), (-31.0, 22.0)] {
            assert_eq!(field.height(x, z), same.height(x, z));
            assert!(field.height(x, z).abs() <= 6.0);
            assert!((0.0..=90.0).contains(&field.slope_degrees(x, z)));
        }
        let flat = Heightfield::new(GroundKind::Flat, 6.0, 40.0, 9);
        assert_eq!(flat.height(12.0, -7.0), 0.0);
        assert_eq!(flat.slope_degrees(12.0, -7.0), 0.0);
    }
}
