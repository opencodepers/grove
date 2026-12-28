//! Generation zones, forces, pruning and knots.
//!
//! The tree is split into zones: one trunk zone, one zone for each branch
//! level and one leaves zone. Each zone owns the numbers and the curves of its
//! part, and the generator reads them, so an edit here changes the tree. The
//! flat `TreeParams` numbers are kept in step, because the camera, the LOD
//! switch, the exports and the engine files all read them.

use crate::model::{LevelParams, TreeParams};
use serde::{Deserialize, Serialize};

/// What a zone shapes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoneKind {
    #[default]
    Trunk,
    Branches,
    Leaves,
}

impl ZoneKind {
    pub const ALL: [ZoneKind; 3] = [ZoneKind::Trunk, ZoneKind::Branches, ZoneKind::Leaves];

    pub fn label(self) -> &'static str {
        match self {
            ZoneKind::Trunk => "Trunk",
            ZoneKind::Branches => "Branches",
            ZoneKind::Leaves => "Leaves",
        }
    }
}

/// The curves a zone can have. Each one is a multiplier along the parent: a
/// curve at 0.5 leaves the number as it is, 0 removes it and 1 doubles it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneCurve {
    Radius,
    Length,
    Angle,
    Count,
    Spacing,
    Taper,
}

impl ZoneCurve {
    pub const ALL: [ZoneCurve; 6] = [
        ZoneCurve::Radius,
        ZoneCurve::Length,
        ZoneCurve::Angle,
        ZoneCurve::Count,
        ZoneCurve::Spacing,
        ZoneCurve::Taper,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ZoneCurve::Radius => "Radius",
            ZoneCurve::Length => "Length",
            ZoneCurve::Angle => "Angle",
            ZoneCurve::Count => "Count",
            ZoneCurve::Spacing => "Spacing",
            ZoneCurve::Taper => "Taper",
        }
    }

    /// The curves a zone of `kind` uses. Leaves have no curves: their numbers
    /// are the whole control, so no curve is drawn for them.
    pub fn for_kind(kind: ZoneKind) -> &'static [ZoneCurve] {
        match kind {
            ZoneKind::Trunk => &[ZoneCurve::Radius, ZoneCurve::Taper],
            ZoneKind::Branches => &ZoneCurve::ALL,
            ZoneKind::Leaves => &[],
        }
    }
}

/// A flat curve: the value the number already has, at every `t`.
pub fn flat_curve(value: f32) -> Vec<[f32; 2]> {
    vec![[0.0, value], [1.0, value]]
}

/// One curve per property of a zone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZoneCurves {
    pub radius: Vec<[f32; 2]>,
    pub length: Vec<[f32; 2]>,
    pub angle: Vec<[f32; 2]>,
    pub count: Vec<[f32; 2]>,
    pub spacing: Vec<[f32; 2]>,
    pub taper: Vec<[f32; 2]>,
}

impl Default for ZoneCurves {
    fn default() -> Self {
        Self {
            radius: flat_curve(0.5),
            length: flat_curve(0.5),
            angle: flat_curve(0.5),
            count: flat_curve(0.5),
            spacing: flat_curve(0.5),
            taper: flat_curve(0.5),
        }
    }
}

impl ZoneCurves {
    pub fn get(&self, which: ZoneCurve) -> &Vec<[f32; 2]> {
        match which {
            ZoneCurve::Radius => &self.radius,
            ZoneCurve::Length => &self.length,
            ZoneCurve::Angle => &self.angle,
            ZoneCurve::Count => &self.count,
            ZoneCurve::Spacing => &self.spacing,
            ZoneCurve::Taper => &self.taper,
        }
    }

    pub fn get_mut(&mut self, which: ZoneCurve) -> &mut Vec<[f32; 2]> {
        match which {
            ZoneCurve::Radius => &mut self.radius,
            ZoneCurve::Length => &mut self.length,
            ZoneCurve::Angle => &mut self.angle,
            ZoneCurve::Count => &mut self.count,
            ZoneCurve::Spacing => &mut self.spacing,
            ZoneCurve::Taper => &mut self.taper,
        }
    }
}

/// The numbers one zone owns. Only the fields its kind uses are drawn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZoneProperties {
    // Trunk.
    pub height: f32,
    pub radius: f32,
    pub taper: f32,
    pub curve: f32,
    pub lean: f32,
    // Branches.
    pub count: u32,
    pub angle: f32,
    pub length: f32,
    pub branch_taper: f32,
    /// How far along the parent the children start: 1 is the classic spread.
    pub spacing: f32,
    // Leaves.
    pub density: f32,
    pub leaf_size: f32,
    pub aspect: f32,
    // Quality.
    pub sides: u32,
    pub segments: u32,
    /// How many LOD levels keep this zone. 0 drops it from every LOD.
    pub lods: u32,
    // Wind response.
    /// Sway multiplier of this zone, 0 to 1. 0 keeps the zone still.
    pub wind_sway: f32,
    /// Flutter multiplier of this zone, 0 to 1. 0 stops its flutter.
    pub wind_flutter: f32,
    /// Phase offset of this zone, in degrees from -180 to 180.
    pub wind_phase: f32,
}

impl Default for ZoneProperties {
    fn default() -> Self {
        Self {
            height: 8.0,
            radius: 0.35,
            taper: 0.18,
            curve: 0.15,
            lean: 2.0,
            count: 2,
            angle: 42.0,
            length: 0.62,
            branch_taper: 0.2,
            spacing: 1.0,
            density: 0.8,
            leaf_size: 0.19,
            aspect: 0.85,
            sides: 7,
            segments: 5,
            lods: 4,
            wind_sway: 1.0,
            wind_flutter: 1.0,
            wind_phase: 0.0,
        }
    }
}

/// One generation zone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Zone {
    pub name: String,
    pub kind: ZoneKind,
    /// The branch level a Branches zone shapes. 0 for the other kinds.
    pub level: u32,
    pub properties: ZoneProperties,
    pub curves: ZoneCurves,
}

impl Default for Zone {
    fn default() -> Self {
        Self {
            name: "Zone".to_owned(),
            kind: ZoneKind::Trunk,
            level: 0,
            properties: ZoneProperties::default(),
            curves: ZoneCurves::default(),
        }
    }
}

impl Zone {
    /// The value one curve gives at `t`, as a multiplier. 0.5 is 1.0.
    pub fn multiplier(&self, which: ZoneCurve, t: f32) -> f32 {
        2.0 * crate::model::curve_at(self.curves.get(which), t)
    }

    /// The segments this zone allows. A trunk is swept with many more
    /// segments than a twig.
    pub fn segment_range(&self) -> std::ops::RangeInclusive<u32> {
        match self.kind {
            ZoneKind::Trunk => 4..=30,
            _ => 2..=8,
        }
    }
}

/// One force: a strength, a direction in degrees and a curve by height.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Force {
    pub on: bool,
    pub strength: f32,
    /// The direction on the ground plane, in degrees.
    pub direction: f32,
    /// The strength by tree height, from 0 at the ground to 1 at the top.
    pub curve: Vec<[f32; 2]>,
}

impl Default for Force {
    fn default() -> Self {
        Self {
            on: false,
            strength: 0.5,
            direction: 0.0,
            curve: vec![[0.0, 0.0], [1.0, 1.0]],
        }
    }
}

impl Force {
    /// The strength of the force at `height`, 0 at the ground and 1 at the top.
    pub fn at(&self, height: f32) -> f32 {
        if !self.on {
            return 0.0;
        }
        self.strength * crate::model::curve_at(&self.curve, height.clamp(0.0, 1.0))
    }

    /// The direction on the ground plane as a unit vector. `fallback` keeps a
    /// zero direction from making a NaN.
    pub fn axis(&self) -> glam::Vec3 {
        let radians = self.direction.to_radians();
        glam::Vec3::new(radians.cos(), 0.0, radians.sin())
    }
}

/// The three forces the build applies to the whole tree.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Forces {
    /// Bend leans the tree toward the direction, more with height.
    pub bend: Force,
    /// Twist turns the tree about its axis, more with height.
    pub twist: Force,
    /// Gravity pulls the wood down, most at the crown.
    pub gravity: Force,
}

impl Forces {
    pub fn any_on(&self) -> bool {
        self.bend.on || self.twist.on || self.gravity.on
    }
}

/// Growth below a height or under a radius is removed. The trunk always stays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prune {
    pub on: bool,
    /// Remove branches that start below this height, in metres. 0 keeps all.
    pub height: f32,
    /// Remove branches that start on wood thinner than this, in metres.
    pub radius: f32,
}

impl Default for Prune {
    fn default() -> Self {
        Self {
            on: false,
            height: 0.0,
            radius: 0.0,
        }
    }
}

/// A stub at the end of every pruned branch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Knots {
    pub on: bool,
    /// The length of a stub, in metres.
    pub size: f32,
}

impl Default for Knots {
    fn default() -> Self {
        Self {
            on: true,
            size: 0.12,
        }
    }
}

impl TreeParams {
    /// Build the zones from the flat numbers. The tree does not change: every
    /// zone starts with the value the number already has and a flat curve.
    pub fn seed_zones(&mut self) {
        let mut zones = vec![Zone {
            name: "Trunk".to_owned(),
            kind: ZoneKind::Trunk,
            level: 0,
            properties: ZoneProperties {
                height: self.trunk_height,
                radius: self.base_radius,
                taper: self.taper,
                curve: self.curve,
                lean: self.lean_degrees,
                sides: self.radial_segments,
                segments: (self.trunk_height * 2.0).clamp(8.0, 28.0) as u32,
                lods: 4,
                ..ZoneProperties::default()
            },
            curves: ZoneCurves::default(),
        }];
        for level in 1..=self.levels.max(1) {
            zones.push(Zone {
                name: format!("Branches {level}"),
                kind: ZoneKind::Branches,
                level,
                properties: ZoneProperties {
                    count: self.level_count(level).max(1),
                    angle: self.level_angle(level),
                    length: self.level_length(level),
                    branch_taper: self.level_taper(level),
                    // Level 1 keeps the full sides; a twig keeps half.
                    sides: if level <= 1 {
                        self.radial_segments
                    } else {
                        (self.radial_segments / 2).max(3)
                    },
                    segments: self.segments_per_branch,
                    lods: 4,
                    ..ZoneProperties::default()
                },
                curves: ZoneCurves::default(),
            });
        }
        zones.push(Zone {
            name: "Leaves".to_owned(),
            kind: ZoneKind::Leaves,
            level: 0,
            properties: ZoneProperties {
                density: self.leaf_density,
                leaf_size: self.leaf_size,
                aspect: self.leaf_aspect,
                lods: 4,
                ..ZoneProperties::default()
            },
            curves: ZoneCurves::default(),
        });
        self.zones = zones;
    }

    /// Write one zone's numbers into the flat parameters the rest of the tool
    /// reads, and keep the branch level count in step with the zones.
    pub fn apply_zone(&mut self, index: usize) {
        let Some(zone) = self.zones.get(index).cloned() else {
            return;
        };
        let p = &zone.properties;
        match zone.kind {
            ZoneKind::Trunk => {
                self.trunk_height = p.height.clamp(1.0, 40.0);
                self.base_radius = p.radius.clamp(0.02, 2.0);
                self.taper = p.taper.clamp(0.02, 1.0);
                self.curve = p.curve.clamp(-1.0, 1.0);
                self.lean_degrees = p.lean.clamp(-45.0, 45.0);
                self.radial_segments = p.sides.clamp(3, 12);
            }
            ZoneKind::Branches => {
                let level = zone.level.max(1) as usize;
                if self.level_overrides.len() < level {
                    self.level_overrides.resize(level, None);
                }
                self.level_overrides[level - 1] = Some(LevelParams {
                    count: p.count.clamp(1, 3),
                    angle: p.angle.clamp(5.0, 85.0),
                    length: p.length.clamp(0.3, 0.9),
                    taper: p.branch_taper.clamp(0.0, 1.0),
                });
                if level == 1 {
                    self.branch_count = p.count.clamp(1, 3);
                }
            }
            ZoneKind::Leaves => {
                self.leaf_density = p.density.clamp(0.0, 1.0);
                self.leaf_size = p.leaf_size.clamp(0.05, 2.0);
                self.leaf_aspect = p.aspect.clamp(0.05, 1.0);
            }
        }
        // One zone per branch level: the highest one sets the level count.
        let levels = self
            .zones
            .iter()
            .filter(|zone| zone.kind == ZoneKind::Branches)
            .map(|zone| zone.level)
            .max()
            .unwrap_or(0);
        self.levels = levels.min(crate::model::MAX_BRANCH_LEVELS);
        self.level_overrides
            .truncate(crate::model::MAX_BRANCH_LEVELS as usize);
        self.level_curves
            .truncate(crate::model::MAX_BRANCH_LEVELS as usize);
        self.level_bend_curves
            .truncate(crate::model::MAX_BRANCH_LEVELS as usize);
    }

    /// The zone that shapes a part, if it exists.
    pub fn zone(&self, kind: ZoneKind, level: u32) -> Option<&Zone> {
        self.zones
            .iter()
            .find(|zone| zone.kind == kind && (kind != ZoneKind::Branches || zone.level == level))
    }

    /// The index of the zone that shapes a part, if it exists.
    pub fn zone_index(&self, kind: ZoneKind, level: u32) -> Option<usize> {
        self.zones.iter().position(|zone| {
            zone.kind == kind && (kind != ZoneKind::Branches || zone.level == level)
        })
    }

    /// The multiplier a zone's curve gives at `t`, or 1 when the zone or the
    /// setting is missing. `t` runs along the parent, 0 at its base.
    pub fn zone_multiplier(&self, kind: ZoneKind, level: u32, curve: ZoneCurve, t: f32) -> f32 {
        match self.zone(kind, level) {
            Some(zone) => zone.multiplier(curve, t),
            None => 1.0,
        }
    }

    /// How many LOD levels keep a zone. A zone with no LOD count in this build
    /// keeps all of them.
    pub fn zone_lods(&self, kind: ZoneKind, level: u32) -> u32 {
        self.zone(kind, level)
            .map(|zone| zone.properties.lods.clamp(0, 4))
            .unwrap_or(4)
    }

    /// The wind response of one zone: (sway, flutter, phase offset in radians).
    /// A zone that does not exist gives the full response and no offset.
    pub fn zone_wind(&self, kind: ZoneKind, level: u32) -> (f32, f32, f32) {
        match self.zone(kind, level) {
            Some(zone) => {
                let p = &zone.properties;
                (
                    if p.wind_sway.is_finite() {
                        p.wind_sway.clamp(0.0, 1.0)
                    } else {
                        1.0
                    },
                    if p.wind_flutter.is_finite() {
                        p.wind_flutter.clamp(0.0, 1.0)
                    } else {
                        1.0
                    },
                    if p.wind_phase.is_finite() {
                        p.wind_phase.clamp(-180.0, 180.0).to_radians()
                    } else {
                        0.0
                    },
                )
            }
            None => (1.0, 1.0, 0.0),
        }
    }

    /// Set part of one zone's wind response. Builds the zone list from the
    /// flat numbers first when it is empty. Returns false when the zone does
    /// not exist.
    pub fn set_zone_wind(
        &mut self,
        kind: ZoneKind,
        level: u32,
        sway: Option<f32>,
        flutter: Option<f32>,
        phase_degrees: Option<f32>,
    ) -> bool {
        if self.zones.is_empty() {
            self.seed_zones();
        }
        let Some(index) = self.zone_index(kind, level) else {
            return false;
        };
        let p = &mut self.zones[index].properties;
        if let Some(value) = sway.filter(|value| value.is_finite()) {
            p.wind_sway = value.clamp(0.0, 1.0);
        }
        if let Some(value) = flutter.filter(|value| value.is_finite()) {
            p.wind_flutter = value.clamp(0.0, 1.0);
        }
        if let Some(value) = phase_degrees.filter(|value| value.is_finite()) {
            p.wind_phase = value.clamp(-180.0, 180.0);
        }
        true
    }
}
