//! Ecosystems and natural distribution for Forest mode.
//!
//! An [`Ecosystem`] sits on [`ForestParams`] (so it saves in scenes and forest
//! files and is written to `forest.json`). When it is on, the scatter combines
//! five things into one density map:
//!
//! - an **elevation band** (`elevation_min` to `elevation_max`, in metres),
//! - a **slope limit** in degrees,
//! - a **moisture map**: an image file, or a smooth seeded field when the path
//!   is empty,
//! - **exclusion areas**: circles and axis-aligned rectangles, and
//! - a **distribution mask** image: white allows trees, black removes them.
//!
//! Each species entry carries its own preferences (`elevation_range`,
//! `slope_range`, `moisture_range`). When prefs are active a mixed forest sorts
//! species onto the ground: a candidate place picks, by share, among the
//! species that fit there, and a place where no species fits stays empty.
//!
//! **Competition.** When `spacing` is above zero, trees closer than that floor
//! to a tree already kept thin out: the earlier tree in scatter order stays.
//!
//! **Canopy layers.** Every tree gets a layer from its height: Ground,
//! Understory, Canopy or Emergent. The Ground cover window draws the density
//! map and the layers.
//!
//! The defaults are neutral: `on: false`, a full elevation band, a 90 degree
//! slope limit, full moisture range, empty maps and exclusions, zero spacing
//! and neutral species preferences. A forest that was built before ecosystems
//! existed therefore scatters exactly as it did.

use crate::tree::environment::{ScalarMap, TerrainField};
use crate::tree::forest::ForestParams;
use serde::{Deserialize, Serialize};

/// One place where trees never land.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum Exclusion {
    /// A circle on the ground plane: `center` `[x, z]` and `radius` in metres.
    Circle { center: [f32; 2], radius: f32 },
    /// An axis-aligned rectangle: `center` `[x, z]` and `size` `[width, depth]`.
    Rect { center: [f32; 2], size: [f32; 2] },
}

impl Exclusion {
    pub fn clamped(&self) -> Self {
        let finite = |value: f32, fallback: f32| {
            if value.is_finite() { value } else { fallback }
        };
        match *self {
            Exclusion::Circle { center, radius } => Exclusion::Circle {
                center: [
                    finite(center[0], 0.0).clamp(-500.0, 500.0),
                    finite(center[1], 0.0).clamp(-500.0, 500.0),
                ],
                radius: finite(radius, 2.0).clamp(0.05, 500.0),
            },
            Exclusion::Rect { center, size } => Exclusion::Rect {
                center: [
                    finite(center[0], 0.0).clamp(-500.0, 500.0),
                    finite(center[1], 0.0).clamp(-500.0, 500.0),
                ],
                size: [
                    finite(size[0], 4.0).clamp(0.05, 1000.0),
                    finite(size[1], 4.0).clamp(0.05, 1000.0),
                ],
            },
        }
    }

    /// True when the point `x`, `z` lies inside the area.
    pub fn contains(&self, x: f32, z: f32) -> bool {
        match *self {
            Exclusion::Circle { center, radius } => {
                let dx = x - center[0];
                let dz = z - center[1];
                dx * dx + dz * dz <= radius * radius
            }
            Exclusion::Rect { center, size } => {
                (x - center[0]).abs() <= size[0] * 0.5 && (z - center[1]).abs() <= size[1] * 0.5
            }
        }
    }

    pub fn label(&self) -> String {
        match *self {
            Exclusion::Circle { center, radius } => {
                format!(
                    "Circle x {:.1} z {:.1} r {:.1} m",
                    center[0], center[1], radius
                )
            }
            Exclusion::Rect { center, size } => format!(
                "Rect x {:.1} z {:.1} {} x {} m",
                center[0], center[1], size[0], size[1]
            ),
        }
    }
}

/// Nearest elevation band edge or infinite when inside.
pub const ELEVATION_RANGE: std::ops::RangeInclusive<f32> = -1000.0..=1000.0;
/// Default ecosystem settings: off, so old forests scatter unchanged.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ecosystem {
    /// Master switch. Off keeps the plain scatter exactly as before.
    pub on: bool,
    /// Lowest ground elevation a tree may stand on, in metres.
    pub elevation_min: f32,
    /// Highest ground elevation a tree may stand on, in metres.
    pub elevation_max: f32,
    /// Steepest ground slope a tree may stand on, in degrees.
    pub slope_limit: f32,
    /// Lowest ground moisture (0 to 1) a tree may stand on.
    pub moisture_min: f32,
    /// Highest ground moisture (0 to 1) a tree may stand on.
    pub moisture_max: f32,
    /// Moisture map image path. Empty uses the seeded moisture field.
    pub moisture_map: String,
    /// Distribution mask image path. White allows trees, black removes them.
    pub mask: String,
    /// Areas where no tree lands.
    pub exclusions: Vec<Exclusion>,
    /// Competition spacing floor in metres: trees closer than this thin out.
    /// 0 turns competition off.
    pub spacing: f32,
    /// Lowest site light (0 to 1) a tree may stand in.
    pub light_min: f32,
    /// Highest site light (0 to 1) a tree may stand in.
    pub light_max: f32,
}

impl Default for Ecosystem {
    fn default() -> Self {
        Self {
            on: false,
            elevation_min: *ELEVATION_RANGE.start(),
            elevation_max: *ELEVATION_RANGE.end(),
            slope_limit: 90.0,
            moisture_min: 0.0,
            moisture_max: 1.0,
            moisture_map: String::new(),
            mask: String::new(),
            exclusions: Vec::new(),
            spacing: 0.0,
            light_min: 0.0,
            light_max: 1.0,
        }
    }
}

impl Ecosystem {
    /// The range of the competition spacing floor, in metres.
    pub const SPACING: std::ops::RangeInclusive<f32> = 0.0..=20.0;

    /// Keep every value inside the ranges the controls allow.
    pub fn clamped(&self) -> Self {
        let finite = |value: f32, fallback: f32| {
            if value.is_finite() { value } else { fallback }
        };
        let mut elevation_min =
            finite(self.elevation_min, *ELEVATION_RANGE.start()).clamp(-1000.0, 1000.0);
        let mut elevation_max =
            finite(self.elevation_max, *ELEVATION_RANGE.end()).clamp(-1000.0, 1000.0);
        if elevation_max < elevation_min {
            std::mem::swap(&mut elevation_min, &mut elevation_max);
        }
        let mut moisture_min = finite(self.moisture_min, 0.0).clamp(0.0, 1.0);
        let mut moisture_max = finite(self.moisture_max, 1.0).clamp(0.0, 1.0);
        if moisture_max < moisture_min {
            std::mem::swap(&mut moisture_min, &mut moisture_max);
        }
        let mut light_min = finite(self.light_min, 0.0).clamp(0.0, 1.0);
        let mut light_max = finite(self.light_max, 1.0).clamp(0.0, 1.0);
        if light_max < light_min {
            std::mem::swap(&mut light_min, &mut light_max);
        }
        Self {
            on: self.on,
            elevation_min,
            elevation_max,
            slope_limit: finite(self.slope_limit, 90.0).clamp(0.0, 90.0),
            moisture_min,
            moisture_max,
            moisture_map: self.moisture_map.trim().to_owned(),
            mask: self.mask.trim().to_owned(),
            exclusions: self
                .exclusions
                .iter()
                .take(32)
                .map(Exclusion::clamped)
                .collect(),
            spacing: finite(self.spacing, 0.0).clamp(*Self::SPACING.start(), *Self::SPACING.end()),
            light_min,
            light_max,
        }
    }

    /// True when the settings alone change nothing (ignoring species prefs).
    pub fn is_neutral(&self) -> bool {
        let value = self.clamped();
        !value.on
            || (value.elevation_min <= *ELEVATION_RANGE.start()
                && value.elevation_max >= *ELEVATION_RANGE.end()
                && value.slope_limit >= 90.0
                && value.moisture_min <= 0.0
                && value.moisture_max >= 1.0
                && value.moisture_map.is_empty()
                && value.mask.is_empty()
                && value.exclusions.is_empty()
                && value.spacing <= 0.0
                && value.light_min <= 0.0
                && value.light_max >= 1.0)
    }
}

/// The species preferences of the default entry: anything goes.
pub const NEUTRAL_ELEVATION: [f32; 2] = [-1000.0, 1000.0];
pub const NEUTRAL_SLOPE: [f32; 2] = [0.0, 90.0];
pub const NEUTRAL_MOISTURE: [f32; 2] = [0.0, 1.0];
pub const NEUTRAL_LIGHT: [f32; 2] = [0.0, 1.0];

/// True when a light preference range is the neutral full range.
pub fn light_pref_active(light: [f32; 2]) -> bool {
    light[0] > NEUTRAL_LIGHT[0] + 1e-4 || light[1] < NEUTRAL_LIGHT[1] - 1e-4
}

/// True when a species preference range is the neutral full range.
pub fn prefs_are_neutral(elevation: [f32; 2], slope: [f32; 2], moisture: [f32; 2]) -> bool {
    elevation[0] <= NEUTRAL_ELEVATION[0]
        && elevation[1] >= NEUTRAL_ELEVATION[1]
        && slope[0] <= NEUTRAL_SLOPE[0]
        && slope[1] >= NEUTRAL_SLOPE[1]
        && moisture[0] <= NEUTRAL_MOISTURE[0]
        && moisture[1] >= NEUTRAL_MOISTURE[1]
}

/// A canopy layer, chosen from the tree height in metres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CanopyLayer {
    /// Tall trees above the main canopy, 12 m and up.
    Emergent,
    /// The main canopy, 4 m to 12 m.
    Canopy,
    /// Small trees and large shrubs, 1.2 m to 4 m.
    Understory,
    /// Ground cover and seedlings below 1.2 m.
    Ground,
}

impl CanopyLayer {
    pub const ALL: [CanopyLayer; 4] = [
        CanopyLayer::Emergent,
        CanopyLayer::Canopy,
        CanopyLayer::Understory,
        CanopyLayer::Ground,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CanopyLayer::Emergent => "Emergent",
            CanopyLayer::Canopy => "Canopy",
            CanopyLayer::Understory => "Understory",
            CanopyLayer::Ground => "Ground",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            CanopyLayer::Emergent => "emergent",
            CanopyLayer::Canopy => "canopy",
            CanopyLayer::Understory => "understory",
            CanopyLayer::Ground => "ground",
        }
    }

    /// Display colour of the layer in the Ground cover window.
    pub fn colour(self) -> [u8; 3] {
        match self {
            CanopyLayer::Emergent => [232, 198, 84],
            CanopyLayer::Canopy => [96, 176, 88],
            CanopyLayer::Understory => [86, 150, 190],
            CanopyLayer::Ground => [182, 148, 110],
        }
    }

    /// The layer of a tree `height` metres tall.
    pub fn for_height(height: f32) -> CanopyLayer {
        if height >= 12.0 {
            CanopyLayer::Emergent
        } else if height >= 4.0 {
            CanopyLayer::Canopy
        } else if height >= 1.2 {
            CanopyLayer::Understory
        } else {
            CanopyLayer::Ground
        }
    }
}

/// The lowest and highest height of each layer, in metres, for the window and
/// the docs.
pub fn layer_height_bounds(layer: CanopyLayer) -> (f32, f32) {
    match layer {
        CanopyLayer::Emergent => (12.0, f32::INFINITY),
        CanopyLayer::Canopy => (4.0, 12.0),
        CanopyLayer::Understory => (1.2, 4.0),
        CanopyLayer::Ground => (0.0, 1.2),
    }
}

/// The terrain, moisture and maps an ecosystem reads for one forest.
pub struct EcosystemField {
    pub settings: Ecosystem,
    terrain: TerrainField,
    moisture_map: Option<ScalarMap>,
    mask: Option<ScalarMap>,
    map_size: f32,
    seed: u64,
    sun: glam::Vec3,
    /// True when any species carries a preference narrower than neutral.
    species_prefs: bool,
}

impl EcosystemField {
    /// Build the field from a forest's ecosystem, environment and terrain.
    pub fn from_forest(forest: &ForestParams) -> Self {
        let forest = forest.clamped();
        let env = forest.environment.clamped();
        let heightfield = forest.heightfield();
        let terrain = if env.terrain == crate::tree::environment::TerrainSource::Flat
            && heightfield.kind.is_heightfield()
        {
            TerrainField::procedural(
                &env,
                heightfield.amplitude,
                heightfield.wavelength,
                heightfield.seed,
            )
        } else {
            TerrainField::from_environment(&env, forest.seed)
        };
        Self {
            settings: forest.ecosystem.clone(),
            terrain,
            moisture_map: ScalarMap::load(&forest.ecosystem.moisture_map),
            mask: ScalarMap::load(&forest.ecosystem.mask),
            map_size: env.map_size.max(2.0),
            seed: forest.seed,
            sun: env.sun_direction(),
            species_prefs: forest.species.iter().any(|entry| {
                !prefs_are_neutral(
                    entry.elevation_range,
                    entry.slope_range,
                    entry.moisture_range,
                ) || light_pref_active(entry.light_range)
            }),
        }
    }

    /// True when the ecosystem (settings or species prefs) can change the
    /// scatter. False keeps the plain, earlier scatter on its exact path.
    pub fn is_active(&self) -> bool {
        !self.settings.is_neutral() || self.species_prefs
    }

    /// The terrain under the forest.
    pub fn terrain(&self) -> &TerrainField {
        &self.terrain
    }

    /// Ground elevation at `x`, `z`, in metres.
    pub fn elevation(&self, x: f32, z: f32) -> f32 {
        self.terrain.height(x, z)
    }

    /// Ground slope at `x`, `z`, in degrees.
    pub fn slope(&self, x: f32, z: f32) -> f32 {
        self.terrain.slope_degrees(x, z)
    }

    /// Site light at `x`, `z`, 0 (shaded) to 1 (full sun): the sun exposure of
    /// the terrain surface along the environment sun direction.
    pub fn light(&self, x: f32, z: f32) -> f32 {
        self.terrain.sun_exposure(x, z, self.sun).clamp(0.0, 1.0)
    }

    /// Ground slope at a point in degrees.
    pub fn moisture(&self, x: f32, z: f32) -> f32 {
        if let Some(map) = &self.moisture_map {
            let (u, v) = self.terrain.map_uv_with(x, z, self.map_size);
            return map.sample(u, v);
        }
        let s = 30.0f32.max(self.map_size * 0.5);
        let phase = (self.seed % 1000) as f32 * 0.013;
        let a = (x / s * 1.7 + phase).sin();
        let b = (z / s * 1.3 - phase * 1.3).cos();
        let c = ((x + z) / s * 2.9 + phase).sin();
        (0.5 + 0.35 * a * b + 0.15 * c).clamp(0.0, 1.0)
    }

    /// Distribution mask value at `x`, `z`: 1 when there is no mask image.
    pub fn mask_value(&self, x: f32, z: f32) -> f32 {
        match &self.mask {
            Some(map) => {
                let (u, v) = self.terrain.map_uv_with(x, z, self.map_size);
                if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
                    return 0.0;
                }
                map.sample(u, v)
            }
            None => 1.0,
        }
    }

    /// True when the point is inside an exclusion area.
    pub fn excluded(&self, x: f32, z: f32) -> bool {
        self.settings
            .exclusions
            .iter()
            .any(|area| area.contains(x, z))
    }

    /// True when the point passes the hard rules: elevation band, slope limit
    /// and exclusions. The mask and moisture are checked separately (the mask
    /// is a density and moisture is per species when prefs are active).
    pub fn ground_allows(&self, x: f32, z: f32) -> bool {
        if !self.settings.on {
            return true;
        }
        if self.excluded(x, z) {
            return false;
        }
        if self.slope(x, z) > self.settings.slope_limit + 1e-3 {
            return false;
        }
        let elevation = self.elevation(x, z);
        elevation >= self.settings.elevation_min - 1e-3
            && elevation <= self.settings.elevation_max + 1e-3
    }

    /// The combined density (0 to 1) at a point, for the Ground cover window:
    /// elevation band, slope limit, exclusions, the general moisture band and
    /// the distribution mask, all multiplied together.
    pub fn density_at(&self, x: f32, z: f32) -> f32 {
        if !self.settings.on {
            return 1.0;
        }
        if !self.ground_allows(x, z) {
            return 0.0;
        }
        let moisture = self.moisture(x, z);
        if moisture < self.settings.moisture_min - 1e-3
            || moisture > self.settings.moisture_max + 1e-3
        {
            return 0.0;
        }
        let light = self.light(x, z);
        if light < self.settings.light_min - 1e-3 || light > self.settings.light_max + 1e-3 {
            return 0.0;
        }
        self.mask_value(x, z).clamp(0.0, 1.0)
    }

    /// True when a species with these preferences fits at `x`, `z`. The
    /// general ecosystem settings (elevation band, slope limit, exclusions)
    /// are checked by the caller through [`EcosystemField::ground_allows`].
    pub fn fits(
        &self,
        elevation_range: [f32; 2],
        slope_range: [f32; 2],
        moisture_range: [f32; 2],
        x: f32,
        z: f32,
    ) -> bool {
        self.fits_with_light(
            elevation_range,
            slope_range,
            moisture_range,
            NEUTRAL_LIGHT,
            x,
            z,
        )
    }

    /// True when a species with these preferences, including its site light
    /// range, fits at `x`, `z`.
    pub fn fits_with_light(
        &self,
        elevation_range: [f32; 2],
        slope_range: [f32; 2],
        moisture_range: [f32; 2],
        light_range: [f32; 2],
        x: f32,
        z: f32,
    ) -> bool {
        let elevation = self.elevation(x, z);
        if elevation < elevation_range[0] - 1e-3 || elevation > elevation_range[1] + 1e-3 {
            return false;
        }
        let slope = self.slope(x, z);
        if slope < slope_range[0] - 1e-3 || slope > slope_range[1] + 1e-3 {
            return false;
        }
        let moisture = self.moisture(x, z);
        if moisture < moisture_range[0] - 1e-3 || moisture > moisture_range[1] + 1e-3 {
            return false;
        }
        let light = self.light(x, z);
        light >= light_range[0] - 1e-3 && light <= light_range[1] + 1e-3
    }
}

/// Thin out trees that stand closer than `spacing` metres. `placed` is in
/// scatter order; a tree that keeps its place blocks later trees inside the
/// floor. Returns the kept trees and how many were removed.
pub fn thin_competition<T: Copy>(
    placed: &[T],
    position: impl Fn(&T) -> [f32; 2],
    spacing: f32,
) -> (Vec<T>, usize) {
    let spacing = if spacing.is_finite() {
        spacing.max(0.0)
    } else {
        0.0
    };
    if spacing <= 0.0 {
        return (placed.to_vec(), 0);
    }
    let spacing_sq = spacing * spacing;
    let cell = spacing.max(0.001);
    let mut occupied: std::collections::HashMap<(i32, i32), Vec<usize>> =
        std::collections::HashMap::new();
    let mut kept: Vec<T> = Vec::with_capacity(placed.len());
    for tree in placed {
        let point = position(tree);
        let cx = (point[0] / cell).floor() as i32;
        let cz = (point[1] / cell).floor() as i32;
        let mut clear = true;
        'cells: for dx in -1..=1 {
            for dz in -1..=1 {
                if let Some(bucket) = occupied.get(&(cx + dx, cz + dz)) {
                    for &other in bucket {
                        let kept_point = position(&kept[other]);
                        let ddx = point[0] - kept_point[0];
                        let ddz = point[1] - kept_point[1];
                        if ddx * ddx + ddz * ddz < spacing_sq - 1e-6 {
                            clear = false;
                            break 'cells;
                        }
                    }
                }
            }
        }
        if clear {
            occupied.entry((cx, cz)).or_default().push(kept.len());
            kept.push(*tree);
        }
    }
    let removed = placed.len() - kept.len();
    (kept, removed)
}
