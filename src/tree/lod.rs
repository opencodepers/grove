//! Level of detail settings shared by the app, the exporter and the tools.

use crate::model::TreeParams;

/// Most LODs a tree can have.
pub const LOD_COUNT: u32 = 4;

/// How one LOD is built from the full tree structure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LodSettings {
    /// Most sides a tube may have at this level.
    pub sides: u32,
    /// Branches above this level are not built.
    pub max_level: u32,
    /// Fraction of leaf cards to keep on branches that still exist.
    pub leaf_keep: f32,
    /// Fraction of the normal keep rate for cards on dropped branches.
    pub orphan_leaf_keep: f32,
    /// Card size multiplier, to fill the gaps left by fewer cards.
    pub card_scale: f32,
}

impl LodSettings {
    /// The full tree.
    pub fn full(params: &TreeParams) -> Self {
        Self {
            sides: params.radial_segments.clamp(3, 12),
            max_level: params.levels.clamp(1, 4),
            leaf_keep: 1.0,
            orphan_leaf_keep: 1.0,
            card_scale: 1.0,
        }
    }

    /// Settings for LOD `level` (0 is the full tree).
    pub fn for_level(level: usize, params: &TreeParams) -> Self {
        let full = Self::full(params);
        let levels = full.max_level;
        let drop = match level {
            0 | 1 => 0,
            2 => 1,
            _ => 2,
        };
        let sides = match level {
            0 => full.sides,
            1 => (full.sides * 3 / 4).max(4).min(full.sides),
            2 => (full.sides / 2).max(3),
            _ => 3,
        };
        let (leaf_keep, card_scale) = match level {
            0 => (1.0, 1.0),
            1 => (0.7, 1.05),
            2 => (0.48, 1.1),
            _ => (0.3, 1.15),
        };
        Self {
            sides,
            // Keep the trunk and the first branch level on every LOD, so no
            // level ever loses its trunk or its crown.
            max_level: levels.saturating_sub(drop).max(1),
            leaf_keep,
            orphan_leaf_keep: 0.45,
            card_scale,
        }
    }
}

/// Screen height fraction where each LOD takes over, from LOD0 down.
///
/// Each value is the size at which that level becomes active, so LOD0 starts
/// at 1.0 and every level after it halves: for four levels 1.0, 0.6, 0.3 and
/// 0.15. These are the same numbers Unity puts in a LOD level box and Unreal
/// puts in the Screen Size field of a LOD.
pub fn screen_sizes(count: u32) -> Vec<f32> {
    let count = count.clamp(1, LOD_COUNT) as usize;
    (0..count)
        .map(|level| {
            if level == 0 {
                1.0
            } else {
                0.6 * 0.5f32.powi(level as i32 - 1)
            }
        })
        .collect()
}

/// Screen size where the billboard takes over, after `count` mesh levels.
///
/// It is the next halving step below the last LOD: 0.075 after four LODs. The
/// billboard needs its own value, because an engine switches to it at that size.
pub fn billboard_screen_size(count: u32) -> f32 {
    let count = count.clamp(1, LOD_COUNT);
    0.6 * 0.5f32.powi(count as i32 - 1)
}
