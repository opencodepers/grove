//! Growth stages: a tree's age, from Seedling to Old.
//!
//! Each stage carries scales that change the real generator inputs: trunk
//! height and girth, branch count and length, branch levels, split angles,
//! taper, leaf card size and count, crown spread and the root flare. A blend
//! amount from 0 to 1 mixes the chosen stage with the next one. Mature is the
//! unchanged reference look, so a tree with no stage set builds exactly as it
//! did before growth stages existed.
//!
//! A forest can also set a stage spread. A deterministic hash of the forest
//! seed and the tree index moves each tree along the age range, so the same
//! seed always gives the same forest.
//!
//! Real age in years sits on top of the stages. A species has a lifespan in
//! years and a growth rate; an age from 0 to the lifespan maps continuously
//! onto the stage bands with the age curve in this module: fast while young,
//! slow while old. The bands widen with age (Seedling 0 to 6 percent of a
//! life, Sapling 6 to 16, Young 16 to 38, Mature 38 to 65, Old 65 to 100) and
//! the blend inside each band eases out, so a tree changes quickly at first
//! and settles gently into each older stage.

use crate::model::TreeParams;
use crate::tree::zones::ZoneKind;
use serde::{Deserialize, Serialize};

/// The five ages a plant can be. Mature is the default and matches the
/// generator output before stages existed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GrowthStage {
    #[serde(alias = "seedling")]
    Seedling,
    #[serde(alias = "sapling")]
    Sapling,
    #[serde(alias = "young")]
    Young,
    #[default]
    #[serde(alias = "mature")]
    Mature,
    #[serde(alias = "old")]
    Old,
}

/// The default blend between a stage and the next one.
pub fn default_blend() -> f32 {
    0.0
}

/// The scales one growth stage applies to the generator settings.
///
/// The first seven fields are the stage's public look: trunk height and
/// girth, branch count and length, leaf size, crown spread and leaf density.
/// The remaining fields tune the generator directly: branch levels, split
/// angle, trunk taper, crown taper and the root flare.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrowthLook {
    /// Trunk height multiplier.
    pub trunk_height_scale: f32,
    /// Trunk base radius multiplier.
    pub trunk_girth_scale: f32,
    /// Primary branch count and per-level child count multiplier.
    pub branch_count_scale: f32,
    /// Branch length multiplier, applied to `length_ratio` and level lengths.
    pub branch_length_scale: f32,
    /// Leaf card and leaf mesh size multiplier.
    pub leaf_size_scale: f32,
    /// Sideways crown spread multiplier.
    pub crown_spread_scale: f32,
    /// Leaf density multiplier, which changes the leaf count on branches.
    pub leaf_density_factor: f32,
    /// Branch levels added to the base tree count.
    pub level_offset: i32,
    /// Split angle multiplier, in degrees around the base angle.
    pub angle_scale: f32,
    /// Trunk taper multiplier.
    pub taper_scale: f32,
    /// Crown taper multiplier, applied per branch level.
    pub crown_taper_scale: f32,
    /// Root flare multiplier at the base of the trunk.
    pub root_flare_scale: f32,
}

impl GrowthLook {
    /// True when the look leaves every generator setting unchanged.
    pub fn is_neutral(&self) -> bool {
        self.trunk_height_scale == 1.0
            && self.trunk_girth_scale == 1.0
            && self.branch_count_scale == 1.0
            && self.branch_length_scale == 1.0
            && self.leaf_size_scale == 1.0
            && self.crown_spread_scale == 1.0
            && self.leaf_density_factor == 1.0
            && self.level_offset == 0
            && self.angle_scale == 1.0
            && self.taper_scale == 1.0
            && self.crown_taper_scale == 1.0
            && self.root_flare_scale == 1.0
    }

    /// Blend from this look at 0 to `other` at 1. The endpoints are exact.
    pub fn lerp(self, other: GrowthLook, amount: f32) -> GrowthLook {
        if amount <= 0.0 {
            return self;
        }
        if amount >= 1.0 {
            return other;
        }
        let t = amount;
        let mix = |a: f32, b: f32| a + (b - a) * t;
        GrowthLook {
            trunk_height_scale: mix(self.trunk_height_scale, other.trunk_height_scale),
            trunk_girth_scale: mix(self.trunk_girth_scale, other.trunk_girth_scale),
            branch_count_scale: mix(self.branch_count_scale, other.branch_count_scale),
            branch_length_scale: mix(self.branch_length_scale, other.branch_length_scale),
            leaf_size_scale: mix(self.leaf_size_scale, other.leaf_size_scale),
            crown_spread_scale: mix(self.crown_spread_scale, other.crown_spread_scale),
            leaf_density_factor: mix(self.leaf_density_factor, other.leaf_density_factor),
            level_offset: (self.level_offset as f32
                + (other.level_offset - self.level_offset) as f32 * t)
                .round() as i32,
            angle_scale: mix(self.angle_scale, other.angle_scale),
            taper_scale: mix(self.taper_scale, other.taper_scale),
            crown_taper_scale: mix(self.crown_taper_scale, other.crown_taper_scale),
            root_flare_scale: mix(self.root_flare_scale, other.root_flare_scale),
        }
    }
}

impl GrowthStage {
    /// Every stage from youngest to oldest.
    pub const ALL: [GrowthStage; 5] = [
        GrowthStage::Seedling,
        GrowthStage::Sapling,
        GrowthStage::Young,
        GrowthStage::Mature,
        GrowthStage::Old,
    ];

    /// The stage name shown in the UI and docs.
    pub fn label(self) -> &'static str {
        match self {
            GrowthStage::Seedling => "Seedling",
            GrowthStage::Sapling => "Sapling",
            GrowthStage::Young => "Young",
            GrowthStage::Mature => "Mature",
            GrowthStage::Old => "Old",
        }
    }

    /// The lowercase name used in JSON, CLI and MCP.
    pub fn id(self) -> &'static str {
        match self {
            GrowthStage::Seedling => "seedling",
            GrowthStage::Sapling => "sapling",
            GrowthStage::Young => "young",
            GrowthStage::Mature => "mature",
            GrowthStage::Old => "old",
        }
    }

    /// Position in the age list, 0 for Seedling and 4 for Old.
    pub fn index(self) -> usize {
        match self {
            GrowthStage::Seedling => 0,
            GrowthStage::Sapling => 1,
            GrowthStage::Young => 2,
            GrowthStage::Mature => 3,
            GrowthStage::Old => 4,
        }
    }

    /// The stage at a position in the age list.
    pub fn from_index(index: usize) -> GrowthStage {
        match index {
            0 => GrowthStage::Seedling,
            1 => GrowthStage::Sapling,
            2 => GrowthStage::Young,
            3 => GrowthStage::Mature,
            _ => GrowthStage::Old,
        }
    }

    /// Read a stage name, accepting any letter case.
    pub fn parse(text: &str) -> Option<GrowthStage> {
        match text.trim().to_ascii_lowercase().as_str() {
            "seedling" => Some(GrowthStage::Seedling),
            "sapling" => Some(GrowthStage::Sapling),
            "young" => Some(GrowthStage::Young),
            "mature" => Some(GrowthStage::Mature),
            "old" => Some(GrowthStage::Old),
            _ => None,
        }
    }

    /// The next older stage. Old stays Old.
    pub fn next(self) -> GrowthStage {
        match self {
            GrowthStage::Seedling => GrowthStage::Sapling,
            GrowthStage::Sapling => GrowthStage::Young,
            GrowthStage::Young => GrowthStage::Mature,
            GrowthStage::Mature => GrowthStage::Old,
            GrowthStage::Old => GrowthStage::Old,
        }
    }

    /// The next younger stage. Seedling stays Seedling.
    pub fn previous(self) -> GrowthStage {
        match self {
            GrowthStage::Seedling => GrowthStage::Seedling,
            GrowthStage::Sapling => GrowthStage::Seedling,
            GrowthStage::Young => GrowthStage::Sapling,
            GrowthStage::Mature => GrowthStage::Young,
            GrowthStage::Old => GrowthStage::Mature,
        }
    }

    /// The stage's full generator look.
    pub fn look(self) -> GrowthLook {
        match self {
            GrowthStage::Seedling => GrowthLook {
                trunk_height_scale: 0.14,
                trunk_girth_scale: 0.24,
                branch_count_scale: 0.15,
                branch_length_scale: 0.50,
                leaf_size_scale: 1.35,
                crown_spread_scale: 0.52,
                leaf_density_factor: 0.55,
                level_offset: -3,
                angle_scale: 0.72,
                taper_scale: 1.20,
                crown_taper_scale: 0.60,
                root_flare_scale: 0.20,
            },
            GrowthStage::Sapling => GrowthLook {
                trunk_height_scale: 0.34,
                trunk_girth_scale: 0.44,
                branch_count_scale: 0.35,
                branch_length_scale: 0.56,
                leaf_size_scale: 1.22,
                crown_spread_scale: 0.70,
                leaf_density_factor: 0.78,
                level_offset: -2,
                angle_scale: 0.84,
                taper_scale: 1.10,
                crown_taper_scale: 0.80,
                root_flare_scale: 0.50,
            },
            GrowthStage::Young => GrowthLook {
                trunk_height_scale: 0.64,
                trunk_girth_scale: 0.72,
                branch_count_scale: 0.68,
                branch_length_scale: 0.84,
                leaf_size_scale: 1.10,
                crown_spread_scale: 0.88,
                leaf_density_factor: 0.94,
                level_offset: -1,
                angle_scale: 0.94,
                taper_scale: 1.04,
                crown_taper_scale: 0.92,
                root_flare_scale: 0.80,
            },
            GrowthStage::Mature => GrowthLook {
                trunk_height_scale: 1.0,
                trunk_girth_scale: 1.0,
                branch_count_scale: 1.0,
                branch_length_scale: 1.0,
                leaf_size_scale: 1.0,
                crown_spread_scale: 1.0,
                leaf_density_factor: 1.0,
                level_offset: 0,
                angle_scale: 1.0,
                taper_scale: 1.0,
                crown_taper_scale: 1.0,
                root_flare_scale: 1.0,
            },
            GrowthStage::Old => GrowthLook {
                trunk_height_scale: 1.18,
                trunk_girth_scale: 1.45,
                branch_count_scale: 0.58,
                branch_length_scale: 1.32,
                leaf_size_scale: 1.30,
                crown_spread_scale: 1.14,
                leaf_density_factor: 0.42,
                level_offset: -1,
                angle_scale: 1.08,
                taper_scale: 0.86,
                crown_taper_scale: 1.12,
                root_flare_scale: 2.00,
            },
        }
    }

    /// The look at a blend amount from 0 (this stage) to 1 (the next stage).
    /// Old is the last stage, so its blend stays Old at every amount.
    pub fn look_at(self, amount: f32) -> GrowthLook {
        let amount = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if self == GrowthStage::Old || amount <= 0.0 {
            return self.look();
        }
        if amount >= 1.0 {
            return self.next().look();
        }
        self.look().lerp(self.next().look(), amount)
    }
}

impl Default for GrowthLook {
    fn default() -> Self {
        GrowthStage::Mature.look()
    }
}

/// Scale a whole count such as branch count or children per split. Zero stays
/// zero, and any positive count stays at least one branch.
fn scale_count(count: u32, scale: f32) -> u32 {
    if count == 0 {
        return 0;
    }
    ((count as f32 * scale).round() as i32).max(1) as u32
}

/// Apply a stage and its blend to a full copy of the generator settings. The
/// input settings are not changed. Mature with no blend returns an identical
/// copy, so existing plants do not move.
pub fn stage_params(params: &TreeParams, stage: GrowthStage, amount: f32) -> TreeParams {
    let look = if amount.is_finite() {
        stage.look_at(amount.clamp(0.0, 1.0))
    } else {
        stage.look()
    };
    if look.is_neutral() {
        return params.clone();
    }
    let mut p = params.clone();
    p.trunk_height = (p.trunk_height * look.trunk_height_scale).clamp(0.25, 60.0);
    p.base_radius = (p.base_radius * look.trunk_girth_scale).clamp(0.006, 4.0);
    p.taper = (p.taper * look.taper_scale).clamp(0.02, 1.0);
    p.branch_count = scale_count(p.branch_count, look.branch_count_scale).min(24);
    p.children_per_split = scale_count(p.children_per_split, look.branch_count_scale).min(3);
    p.split_angle = (p.split_angle * look.angle_scale).clamp(5.0, 85.0);
    p.spread = (p.spread * look.crown_spread_scale).clamp(0.0, 1.0);
    p.length_ratio = (p.length_ratio * look.branch_length_scale).clamp(0.08, 0.95);
    p.crown_taper = (p.crown_taper * look.crown_taper_scale).clamp(0.0, 1.0);
    let max_levels = crate::model::MAX_BRANCH_LEVELS;
    let original_levels = p.levels.clamp(0, max_levels);
    let minimum_levels = if original_levels > 0 { 1 } else { 0 };
    p.levels = ((original_levels as i32 + look.level_offset).max(minimum_levels as i32))
        .clamp(0, max_levels as i32) as u32 as u32;
    for level in p.level_overrides.iter_mut().flatten() {
        level.count = scale_count(level.count, look.branch_count_scale).min(3);
        level.angle = (level.angle * look.angle_scale).clamp(5.0, 85.0);
        level.length = (level.length * look.branch_length_scale).clamp(0.08, 0.95);
        level.taper = (level.taper * look.crown_taper_scale).clamp(0.0, 1.0);
    }
    // Keep per-level override slots in a shape the generator reads. Filling a
    // missing level is not needed: the shared values already carry the stage.
    if p.level_overrides.len() > p.levels as usize {
        p.level_overrides
            .truncate(p.levels.min(max_levels) as usize);
    }
    p.leaf_size = (p.leaf_size * look.leaf_size_scale).clamp(0.03, 3.0);
    p.leaf_density = (p.leaf_density * look.leaf_density_factor).clamp(0.0, 1.0);
    p.root_flare = (p.root_flare * look.root_flare_scale).clamp(0.0, 6.0);
    // Mirror the stage into zone properties so any later zone sync sees the
    // same values the generator just built with.
    for zone in p.zones.iter_mut() {
        match zone.kind {
            ZoneKind::Trunk => {
                zone.properties.height =
                    (zone.properties.height * look.trunk_height_scale).clamp(0.25, 60.0);
                zone.properties.radius =
                    (zone.properties.radius * look.trunk_girth_scale).clamp(0.006, 4.0);
                zone.properties.taper = (zone.properties.taper * look.taper_scale).clamp(0.02, 1.0);
            }
            ZoneKind::Branches => {
                zone.properties.count =
                    scale_count(zone.properties.count, look.branch_count_scale).min(3);
                zone.properties.angle = (zone.properties.angle * look.angle_scale).clamp(5.0, 85.0);
                zone.properties.length =
                    (zone.properties.length * look.branch_length_scale).clamp(0.08, 0.95);
                zone.properties.branch_taper =
                    (zone.properties.branch_taper * look.crown_taper_scale).clamp(0.0, 1.0);
            }
            ZoneKind::Leaves => {
                zone.properties.density =
                    (zone.properties.density * look.leaf_density_factor).clamp(0.0, 1.0);
                zone.properties.leaf_size =
                    (zone.properties.leaf_size * look.leaf_size_scale).clamp(0.03, 3.0);
            }
        }
    }
    // Curves shape branches rather than counts, so they stay as written.
    p
}

/// A deterministic value in 0..1 from a forest seed and a tree index.
fn hash_unit(seed: u64, index: u32) -> f32 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15u64.wrapping_mul(index as u64 + 1));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    ((z >> 40) as f32) / ((1u32 << 24) as f32)
}

/// The stage and blend for one forest tree after the forest stage spread is
/// applied. A spread of 0 keeps the base stage and blend exactly. With spread
/// 1 the tree can land anywhere from Seedling to Old, whatever the base stage.
/// The same seed, index, base stage, blend and spread always give the same
/// result, so the same forest seed rebuilds the same forest every time.
pub fn spread_stage(
    base: GrowthStage,
    blend: f32,
    spread: f32,
    seed: u64,
    index: u32,
) -> (GrowthStage, f32) {
    let blend = if blend.is_finite() {
        blend.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if !spread.is_finite() || spread <= 0.0 {
        return (base, blend);
    }
    let spread = spread.clamp(0.0, 1.0);
    let base_position = base.index() as f32 + blend;
    let unit = hash_unit(seed, index);
    let offset = spread * (unit * 2.0 - 1.0) * 4.0;
    let position = (base_position + offset).clamp(0.0, 4.0);
    if position >= 4.0 {
        return (GrowthStage::Old, 0.0);
    }
    let stage = GrowthStage::from_index(position.floor() as usize);
    let amount = position - stage.index() as f32;
    (stage, amount.clamp(0.0, 1.0))
}

/// Stage band starts as a fraction of a normalised growth life from 0 to 1.
/// The bands widen with age, so the same number of years changes a young tree
/// more than an old one.
pub const STAGE_STARTS: [f32; 5] = [0.0, 0.06, 0.16, 0.38, 0.65];

/// Default lifespan of a plant in years: the age at which it reaches Old.
pub fn default_lifespan() -> f32 {
    400.0
}

/// Default growth rate: 1 is the standard age curve.
pub fn default_growth_rate() -> f32 {
    1.0
}

/// Smallest and largest lifespan the tools accept, in years.
pub const MIN_LIFESPAN: f32 = 1.0;
pub const MAX_LIFESPAN: f32 = 5000.0;
/// Smallest and largest growth rate the tools accept.
pub const MIN_GROWTH_RATE: f32 = 0.05;
pub const MAX_GROWTH_RATE: f32 = 10.0;

/// Clamp a lifespan to the accepted range. A non-finite value is the default.
pub fn clamp_lifespan(lifespan: f32) -> f32 {
    if lifespan.is_finite() {
        lifespan.clamp(MIN_LIFESPAN, MAX_LIFESPAN)
    } else {
        default_lifespan()
    }
}

/// Clamp a growth rate to the accepted range. A non-finite value is 1.
pub fn clamp_growth_rate(rate: f32) -> f32 {
    if rate.is_finite() {
        rate.clamp(MIN_GROWTH_RATE, MAX_GROWTH_RATE)
    } else {
        default_growth_rate()
    }
}

/// Clamp an age to 0 and the lifespan.
pub fn clamp_age(age: f32, lifespan: f32) -> f32 {
    let lifespan = clamp_lifespan(lifespan);
    if age.is_finite() {
        age.clamp(0.0, lifespan)
    } else {
        0.0
    }
}

/// The normalised life progress from 0 to 1 for an age in years.
///
/// The age first becomes a fraction of the lifespan, then the growth rate
/// bends that fraction: `1 - (1 - f)^rate`. A rate above 1 reaches every
/// stage earlier, a rate below 1 later; 0 years is always progress 0 and the
/// lifespan is always progress 1.
pub fn age_progress(age: f32, lifespan: f32, growth_rate: f32) -> f32 {
    let lifespan = clamp_lifespan(lifespan);
    let fraction = (clamp_age(age, lifespan) / lifespan).clamp(0.0, 1.0);
    let rate = clamp_growth_rate(growth_rate);
    (1.0 - (1.0 - fraction).powf(rate)).clamp(0.0, 1.0)
}

/// The age in years at a normalised life progress from 0 to 1. The inverse of
/// [`age_progress`].
pub fn progress_to_age(progress: f32, lifespan: f32, growth_rate: f32) -> f32 {
    let lifespan = clamp_lifespan(lifespan);
    let progress = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let rate = clamp_growth_rate(growth_rate);
    let fraction = 1.0 - (1.0 - progress).powf(1.0 / rate);
    (fraction * lifespan).clamp(0.0, lifespan)
}

/// The stage and blend at a normalised life progress from 0 to 1.
///
/// Each stage band is `[STAGE_STARTS[i], STAGE_STARTS[i + 1])`; inside a band
/// the blend from that stage to the next eases out (`1 - (1 - u)^2`), so the
/// change is fast at the start of the band and slow at its end. Progress 1 is
/// Old with blend 0. A non-finite progress behaves like 0.
pub fn progress_to_stage(progress: f32) -> (GrowthStage, f32) {
    let progress = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    for band in 0..4 {
        let start = STAGE_STARTS[band];
        let end = STAGE_STARTS[band + 1];
        if progress < end {
            let u = ((progress - start) / (end - start)).clamp(0.0, 1.0);
            let blend = 1.0 - (1.0 - u) * (1.0 - u);
            return (GrowthStage::from_index(band), blend);
        }
    }
    (GrowthStage::Old, 0.0)
}

/// The normalised life progress at a stage and blend: the inverse of
/// [`progress_to_stage`]. Old starts at its band start whatever the blend.
pub fn stage_progress(stage: GrowthStage, blend: f32) -> f32 {
    let index = stage.index();
    if index >= 4 {
        return STAGE_STARTS[4];
    }
    let blend = if blend.is_finite() {
        blend.clamp(0.0, 1.0)
    } else {
        0.0
    };
    // Invert the ease-out blend: u = 1 - sqrt(1 - blend).
    let u = 1.0 - (1.0 - blend).max(0.0).sqrt();
    let start = STAGE_STARTS[index];
    let end = STAGE_STARTS[index + 1];
    (start + u * (end - start)).clamp(0.0, 1.0)
}

/// The stage and blend for an age in years, along the age curve.
pub fn age_to_stage(age: f32, lifespan: f32, growth_rate: f32) -> (GrowthStage, f32) {
    progress_to_stage(age_progress(age, lifespan, growth_rate))
}

/// The age in years at a stage and blend. The inverse of [`age_to_stage`] for
/// every stage except Old, whose blend does not change its look.
pub fn stage_to_age(stage: GrowthStage, blend: f32, lifespan: f32, growth_rate: f32) -> f32 {
    progress_to_age(stage_progress(stage, blend), lifespan, growth_rate)
}

/// The age in years for one forest tree from the age spread range and the
/// forest seed. Each tree gets a deterministic age between `age_spread[0]`
/// and `age_spread[1]`, so a stand mixes saplings next to old trees. The same
/// seed and index always give the same age; another seed gives another mix.
pub fn spread_age(age_spread: [f32; 2], lifespan: f32, seed: u64, index: u32) -> f32 {
    let lifespan = clamp_lifespan(lifespan);
    let low = clamp_age(age_spread[0].min(age_spread[1]), lifespan);
    let high = clamp_age(age_spread[0].max(age_spread[1]), lifespan);
    let unit = hash_unit(seed, index);
    (low + (high - low) * unit).clamp(low, high)
}

/// The age band of one stage in years for a species: `[start, end]`. Old ends
/// at the lifespan.
pub fn stage_age_range(stage: GrowthStage, lifespan: f32, growth_rate: f32) -> (f32, f32) {
    let lifespan = clamp_lifespan(lifespan);
    let index = stage.index();
    let start = progress_to_age(STAGE_STARTS[index], lifespan, growth_rate);
    let end = if index >= 4 {
        lifespan
    } else {
        progress_to_age(STAGE_STARTS[index + 1], lifespan, growth_rate)
    };
    (start, end.max(start))
}

/// Site conditions that scale how fast a tree grows for its age. A tree on a
/// steep, dark slope with dry or wet soil and many neighbours grows slower,
/// so two trees of the same age can look different.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SiteClimate {
    /// Ground slope in degrees.
    pub slope_degrees: f32,
    /// Slope in degrees where growth is already less than half. 0 or less
    /// turns the slope test off.
    pub slope_limit: f32,
    /// Sun the site gets, 0 (deep shade, no sun) to 1 (flat ground in full sun).
    pub sun: f32,
    /// Canopy shade from larger neighbours, 0 to 1.
    pub shade: f32,
    /// Ground moisture, 0 (dry) to 1 (wet); 0.6 is best.
    pub moisture: f32,
    /// Competition from crowding neighbours, 0 to 1.
    pub crowding: f32,
    /// Air temperature at the site, in degrees Celsius. 15 C is neutral; cold
    /// and very hot sites slow growth.
    pub temperature: f32,
    /// Soil or ground type at the site. Soil is best, then sand, rock and
    /// snow.
    pub soil: crate::tree::environment::SurfaceKind,
    /// Site light level, 0 (deep shade) to 1 (full sun). 0.5 is neutral.
    pub light: f32,
    /// Site moisture slider level, 0 (dry) to 1 (wet). 0.5 is neutral.
    pub site_moisture: f32,
    /// Site nutrient level, 0 (poor) to 1 (rich). 0.5 is neutral.
    pub nutrients: f32,
}

impl Default for SiteClimate {
    fn default() -> Self {
        Self {
            slope_degrees: 0.0,
            slope_limit: 38.0,
            sun: 1.0,
            shade: 0.0,
            moisture: 0.6,
            crowding: 0.0,
            temperature: 15.0,
            soil: crate::tree::environment::SurfaceKind::Soil,
            light: 0.5,
            site_moisture: 0.5,
            nutrients: 0.5,
        }
    }
}

impl SiteClimate {
    /// True when the site leaves growth speed at 1.
    pub fn is_neutral(&self) -> bool {
        self.slope_degrees <= 0.0
            && self.sun >= 1.0
            && self.shade <= 0.0
            && (self.moisture - 0.6).abs() < 1e-6
            && self.crowding <= 0.0
            && (self.temperature - 15.0).abs() < 1e-6
            && self.soil == crate::tree::environment::SurfaceKind::Soil
    }
}

/// The growth speed of a site, from 0.1 to 1.5: steep slopes, shade, dry
/// or wet soil, weak sun, crowding, cold or hot air and poor soil each slow
/// growth. A flat sunny site at 15 C with good soil moisture and room to grow
/// is 1. Never faster than 1.
pub fn site_growth_speed(site: &SiteClimate) -> f32 {
    let finite = |value: f32, fallback: f32| {
        if value.is_finite() { value } else { fallback }
    };
    let slope = finite(site.slope_degrees, 0.0).max(0.0);
    let limit = finite(site.slope_limit, 38.0);
    let slope_factor = if limit > 0.0 {
        let ratio = slope / limit;
        (1.0 - 0.55 * ratio * ratio).max(0.15)
    } else {
        1.0
    };
    let sun = finite(site.sun, 1.0).clamp(0.0, 1.0);
    let sun_factor = 0.65 + 0.35 * sun;
    let shade = finite(site.shade, 0.0).clamp(0.0, 1.0);
    let shade_factor = 1.0 - 0.45 * shade;
    let moisture = finite(site.moisture, 0.6).clamp(0.0, 1.0);
    let moisture_factor = 1.0 - 0.45 * ((moisture - 0.6).abs() / 0.6).min(1.0);
    let crowding = finite(site.crowding, 0.0).clamp(0.0, 1.0);
    let crowding_factor = 1.0 - 0.40 * crowding;
    // Temperature: 15 C is the best growing air. Cold slows faster than heat:
    // at 0 C growth is about two thirds, at -10 C about 40%, at 30 C about
    // three quarters and at 40 C about five eighths.
    let temperature = finite(site.temperature, 15.0);
    let temperature_factor = if temperature >= 15.0 {
        (1.0 - 0.015 * (temperature - 15.0)).max(0.55)
    } else {
        (1.0 - 0.024 * (15.0 - temperature)).max(0.25)
    };
    // Soil type: soil is the best ground, sand holds less water, rock is thin
    // and snow is frozen.
    let soil_factor = match site.soil {
        crate::tree::environment::SurfaceKind::Soil => 1.0,
        crate::tree::environment::SurfaceKind::Sand => 0.72,
        crate::tree::environment::SurfaceKind::Rock => 0.55,
        crate::tree::environment::SurfaceKind::Snow => 0.45,
    };
    // Site condition controls: the middle of each slider is neutral (1.0),
    // the poor end slows growth to about half and the rich end speeds it up.
    let level = |value: f32| (0.55 + 0.90 * finite(value, 0.5).clamp(0.0, 1.0)).clamp(0.45, 1.45);
    let light_factor = level(site.light);
    let moisture_level_factor = level(site.site_moisture);
    let nutrient_factor = level(site.nutrients);
    (slope_factor
        * sun_factor
        * shade_factor
        * moisture_factor
        * crowding_factor
        * temperature_factor
        * soil_factor
        * light_factor
        * moisture_level_factor
        * nutrient_factor)
        .clamp(0.10, 1.5)
}

/// The stage and blend at an age on a site with `speed`: the age is scaled by
/// the speed first, so a 150 year old tree on a poor slope looks like a
/// younger tree on a good one.
pub fn adaptive_age_to_stage(
    age: f32,
    lifespan: f32,
    growth_rate: f32,
    speed: f32,
) -> (GrowthStage, f32) {
    let speed = if speed.is_finite() {
        speed.clamp(0.05, 1.5)
    } else {
        1.0
    };
    age_to_stage(age * speed, lifespan, growth_rate)
}

/// The growth speed of a single tree at its place from its environment: slope,
/// sun exposure, air temperature and the soil type at the place scale it when
/// the environment is on. Off, flat sunny ground at 15 C on soil gives 1.
/// Shade, moisture and crowding need a forest.
pub fn single_site_growth_speed(
    env: &crate::tree::environment::Environment,
    seed: u64,
    place: [f32; 2],
) -> f32 {
    let env = env.clamped();
    if !env.on {
        return 1.0;
    }
    let terrain = crate::tree::environment::TerrainField::from_environment(&env, seed);
    let slope = terrain.slope_degrees(place[0], place[1]);
    let sun = if env.light_on && env.light_strength > 0.0 {
        let exposure = terrain.sun_exposure(place[0], place[1], env.sun_direction());
        1.0 - env.light_strength * (1.0 - exposure)
    } else {
        1.0
    };
    let site = SiteClimate {
        slope_degrees: slope,
        slope_limit: env.slope_limit,
        sun,
        temperature: env.temperature,
        soil: terrain.surface(place[0], place[1]),
        light: env.light,
        site_moisture: env.moisture,
        nutrients: env.nutrients,
        ..SiteClimate::default()
    };
    site_growth_speed(&site)
}
