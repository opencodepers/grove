//! Environment-aware growth: terrain, light and obstacles.
//!
//! The [`Environment`] settings live on the plant (`TreeParams::environment`)
//! and on the forest (`ForestParams::environment`), so they save in species,
//! scenes, presets and forest files. The default has `on: false`, which is
//! neutral: every old scene loads and builds exactly as before.
//!
//! When `on` is true, the generator reads a [`TerrainField`] built from the
//! settings:
//!
//! - **Terrain.** A flat plane, a procedural heightfield or a heightmap image
//!   gives the elevation, the slope and the surface type (soil, rock, sand or
//!   snow). Steep slopes slow growth and stop it past `slope_limit`; roots
//!   follow the terrain surface; a snow surface shortens the season.
//! - **Light.** A sun direction and a simple sky visibility test against the
//!   plant's own tubes (spheres along the tubes the tree has grown so far)
//!   give the shade of every new branch. Shaded branches stretch longer, and
//!   low branches in deep shade die back, scaled by `light_strength`.
//! - **Obstacles.** The root obstacle cylinders also bend the trunk and every
//!   branch away: a point inside an obstacle is pushed out to its surface and
//!   the step is shortened, the same rule the roots use. For branches the
//!   obstacle height is metres above the ground; for roots it is metres below.
//!
//! [`TerrainField`] and [`ScalarMap`] are also used by ecosystems (item 2):
//! elevation bands, slope limits, moisture maps, exclusion areas and the
//! distribution mask all read the same terrain.

use crate::model::{RootObstacle, TreeParams};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

/// Surface kind of the ground at a point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceKind {
    #[default]
    Soil,
    Rock,
    Sand,
    Snow,
}

impl SurfaceKind {
    pub const ALL: [SurfaceKind; 4] = [
        SurfaceKind::Soil,
        SurfaceKind::Rock,
        SurfaceKind::Sand,
        SurfaceKind::Snow,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SurfaceKind::Soil => "Soil",
            SurfaceKind::Rock => "Rock",
            SurfaceKind::Sand => "Sand",
            SurfaceKind::Snow => "Snow",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            SurfaceKind::Soil => "soil",
            SurfaceKind::Rock => "rock",
            SurfaceKind::Sand => "sand",
            SurfaceKind::Snow => "snow",
        }
    }

    pub fn parse(text: &str) -> Option<SurfaceKind> {
        match text.trim().to_ascii_lowercase().as_str() {
            "soil" | "dirt" => Some(SurfaceKind::Soil),
            "rock" | "stone" => Some(SurfaceKind::Rock),
            "sand" => Some(SurfaceKind::Sand),
            "snow" | "ice" => Some(SurfaceKind::Snow),
            _ => None,
        }
    }
}

/// Where the terrain height comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerrainSource {
    #[default]
    Flat,
    Procedural,
    Image,
}

impl TerrainSource {
    pub const ALL: [TerrainSource; 3] = [
        TerrainSource::Flat,
        TerrainSource::Procedural,
        TerrainSource::Image,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TerrainSource::Flat => "Flat",
            TerrainSource::Procedural => "Procedural",
            TerrainSource::Image => "Image",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            TerrainSource::Flat => "flat",
            TerrainSource::Procedural => "procedural",
            TerrainSource::Image => "image",
        }
    }

    pub fn parse(text: &str) -> Option<TerrainSource> {
        match text.trim().to_ascii_lowercase().as_str() {
            "flat" | "none" | "off" => Some(TerrainSource::Flat),
            "procedural" | "hills" | "procedural_hills" => Some(TerrainSource::Procedural),
            "image" | "heightmap" | "map" => Some(TerrainSource::Image),
            _ => None,
        }
    }
}

/// Environment settings for growth. The default is off, which is neutral for
/// older scenes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Environment {
    /// Master switch. Off keeps every old tree and forest unchanged.
    pub on: bool,
    /// Terrain height source: flat, procedural hills or a heightmap image.
    pub terrain: TerrainSource,
    /// Heightmap image path for [`TerrainSource::Image`]. White is high.
    pub heightmap: String,
    /// Elevation range of the terrain, in metres either side of zero.
    pub height_scale: f32,
    /// World size an image map covers, in metres.
    pub map_size: f32,
    /// Wavelength of the procedural terrain, in metres.
    pub wavelength: f32,
    /// Plain surface type of the ground. Steep slopes turn to rock and high
    /// soil turns to snow; low soil can turn to sand.
    pub surface: SurfaceKind,
    /// Slope where the ground turns to rock, in degrees.
    pub rock_slope: f32,
    /// Height fraction (0..1) where soil turns to snow.
    pub snow_line: f32,
    /// Height fraction (0..1) below which soil turns to sand. 0 turns it off.
    pub sand_level: f32,
    /// Slope where growth stops, in degrees. Below it growth slows smoothly.
    pub slope_limit: f32,
    /// Air temperature at the site, in degrees Celsius. 15 is neutral; cold
    /// and very hot sites slow growth.
    pub temperature: f32,
    /// How much a snow surface shortens the season, 0 to 1.
    pub snow_shorten: f32,
    /// Light-aware growth on or off.
    pub light_on: bool,
    /// Light response strength, 0 to 1.
    pub light_strength: f32,
    /// Sun compass direction, in degrees: 0 is +X, 90 is +Z.
    pub sun_azimuth: f32,
    /// Sun height above the horizon, in degrees.
    pub sun_elevation: f32,
    /// Bend the trunk and branches around the root obstacle list.
    pub obstacle_bend: bool,
    /// Site light level, 0 (deep shade) to 1 (full sun). 0.5 is neutral.
    pub light: f32,
    /// Site ground moisture, 0 (dry) to 1 (wet). 0.5 is neutral.
    pub moisture: f32,
    /// Site nutrient level, 0 (poor) to 1 (rich). 0.5 is neutral.
    pub nutrients: f32,
}

impl Default for Environment {
    fn default() -> Self {
        Self {
            on: false,
            terrain: TerrainSource::Flat,
            heightmap: String::new(),
            height_scale: 6.0,
            map_size: 60.0,
            wavelength: 36.0,
            surface: SurfaceKind::Soil,
            rock_slope: 32.0,
            snow_line: 0.72,
            sand_level: 0.0,
            slope_limit: 38.0,
            temperature: 15.0,
            snow_shorten: 0.5,
            light_on: true,
            light_strength: 0.6,
            sun_azimuth: 120.0,
            sun_elevation: 45.0,
            obstacle_bend: true,
            light: 0.5,
            moisture: 0.5,
            nutrients: 0.5,
        }
    }
}

impl Environment {
    /// Keep every value inside the ranges the controls allow.
    pub fn clamped(&self) -> Self {
        let finite = |value: f32, fallback: f32| {
            if value.is_finite() { value } else { fallback }
        };
        Self {
            on: self.on,
            terrain: self.terrain,
            heightmap: self.heightmap.trim().to_owned(),
            height_scale: finite(self.height_scale, 6.0).clamp(0.0, 80.0),
            map_size: finite(self.map_size, 60.0).clamp(2.0, 400.0),
            wavelength: finite(self.wavelength, 36.0).clamp(2.0, 400.0),
            surface: self.surface,
            rock_slope: finite(self.rock_slope, 32.0).clamp(2.0, 90.0),
            snow_line: finite(self.snow_line, 0.72).clamp(0.0, 1.0),
            sand_level: finite(self.sand_level, 0.0).clamp(0.0, 1.0),
            slope_limit: finite(self.slope_limit, 38.0).clamp(2.0, 90.0),
            temperature: finite(self.temperature, 15.0).clamp(-30.0, 45.0),
            snow_shorten: finite(self.snow_shorten, 0.5).clamp(0.0, 1.0),
            light_on: self.light_on,
            light_strength: finite(self.light_strength, 0.6).clamp(0.0, 1.0),
            sun_azimuth: finite(self.sun_azimuth, 120.0).rem_euclid(360.0),
            sun_elevation: finite(self.sun_elevation, 45.0).clamp(-10.0, 90.0),
            obstacle_bend: self.obstacle_bend,
            light: finite(self.light, 0.5).clamp(0.0, 1.0),
            moisture: finite(self.moisture, 0.5).clamp(0.0, 1.0),
            nutrients: finite(self.nutrients, 0.5).clamp(0.0, 1.0),
        }
    }

    /// True when the environment leaves the tree unchanged.
    pub fn is_neutral(&self) -> bool {
        !self.on
    }

    /// Unit vector from the ground toward the sun.
    pub fn sun_direction(&self) -> Vec3 {
        let value = self.clamped();
        let azimuth = value.sun_azimuth.to_radians();
        let elevation = value.sun_elevation.to_radians();
        Vec3::new(
            azimuth.cos() * elevation.cos(),
            elevation.sin(),
            azimuth.sin() * elevation.cos(),
        )
        .normalize_or_zero()
    }

    /// The surface type at a height fraction and slope, without a map. Public
    /// so the panel and tests can read the same rule the field uses.
    pub fn surface_for(&self, slope: f32, height_fraction: f32) -> SurfaceKind {
        let value = self.clamped();
        if slope >= value.rock_slope {
            return SurfaceKind::Rock;
        }
        if value.surface == SurfaceKind::Soil {
            if height_fraction >= value.snow_line {
                return SurfaceKind::Snow;
            }
            if value.sand_level > 0.0 && height_fraction <= value.sand_level {
                return SurfaceKind::Sand;
            }
        }
        value.surface
    }
}

/// A greyscale image sampled as values from 0 to 1. Used for heightmaps,
/// moisture maps and distribution masks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScalarMap {
    pub width: usize,
    pub height: usize,
    /// Row-major values from 0 to 1.
    pub values: Vec<f32>,
}

impl ScalarMap {
    /// Decode an image file (PNG, JPEG or GIF) to a 0..1 scalar map.
    pub fn load(path: &str) -> Option<ScalarMap> {
        let path = path.trim();
        if path.is_empty() {
            return None;
        }
        let image = image::open(path).ok()?.to_luma8();
        let width = image.width() as usize;
        let height = image.height() as usize;
        if width == 0 || height == 0 {
            return None;
        }
        let values = image
            .pixels()
            .map(|pixel| pixel.0[0] as f32 / 255.0)
            .collect();
        Some(ScalarMap {
            width,
            height,
            values,
        })
    }

    /// Build a map from raw values, clamped to 0..1.
    pub fn from_values(width: usize, height: usize, values: Vec<f32>) -> ScalarMap {
        ScalarMap {
            width: width.max(1),
            height: height.max(1),
            values: values.into_iter().map(|v| v.clamp(0.0, 1.0)).collect(),
        }
    }

    /// Bilinear sample at `u`, `v` from 0 to 1. Outside the map clamps.
    pub fn sample(&self, u: f32, v: f32) -> f32 {
        if self.width == 0 || self.height == 0 || self.values.is_empty() {
            return 0.0;
        }
        let u = if u.is_finite() {
            u.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let v = if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let x = u * (self.width.saturating_sub(1)) as f32;
        let y = v * (self.height.saturating_sub(1)) as f32;
        let x0 = (x.floor() as usize).min(self.width - 1);
        let y0 = (y.floor() as usize).min(self.height - 1);
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let fx = x - x0 as f32;
        let fy = y - y0 as f32;
        let at = |ix: usize, iy: usize| {
            self.values
                .get(iy * self.width + ix)
                .copied()
                .unwrap_or(0.0)
        };
        let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
        let bottom = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
        top * (1.0 - fy) + bottom * fy
    }
}

/// The terrain under the plant: elevation, slope and surface type.
#[derive(Clone, Debug)]
pub struct TerrainField {
    source: TerrainSource,
    height_scale: f32,
    wavelength: f32,
    map_size: f32,
    seed: u64,
    heightmap: Option<ScalarMap>,
    surface: SurfaceKind,
    rock_slope: f32,
    snow_line: f32,
    sand_level: f32,
}

impl TerrainField {
    /// Build the field from environment settings.
    pub fn from_environment(env: &Environment, seed: u64) -> Self {
        let env = env.clamped();
        let heightmap = if env.terrain == TerrainSource::Image {
            ScalarMap::load(&env.heightmap)
        } else {
            None
        };
        Self {
            source: if env.terrain == TerrainSource::Image && heightmap.is_none() {
                TerrainSource::Flat
            } else {
                env.terrain
            },
            height_scale: env.height_scale,
            wavelength: env.wavelength,
            map_size: env.map_size,
            seed,
            heightmap,
            surface: env.surface,
            rock_slope: env.rock_slope,
            snow_line: env.snow_line,
            sand_level: env.sand_level,
        }
    }

    /// A procedural field with explicit amplitude and wavelength, for the
    /// forest heightfield ground.
    pub fn procedural(env: &Environment, amplitude: f32, wavelength: f32, seed: u64) -> Self {
        let env = env.clamped();
        Self {
            source: if amplitude > 0.0 {
                TerrainSource::Procedural
            } else {
                TerrainSource::Flat
            },
            height_scale: amplitude.max(0.0),
            wavelength: wavelength.max(0.1),
            map_size: env.map_size,
            seed,
            heightmap: None,
            surface: env.surface,
            rock_slope: env.rock_slope,
            snow_line: env.snow_line,
            sand_level: env.sand_level,
        }
    }

    /// True when the terrain has any height at all.
    pub fn is_flat(&self) -> bool {
        self.source == TerrainSource::Flat || self.height_scale <= 0.0
    }

    /// Map coordinates of a world point, `u` and `v` from 0 to 1.
    pub fn map_uv(&self, x: f32, z: f32) -> (f32, f32) {
        self.map_uv_with(x, z, self.map_size)
    }

    /// Map coordinates of a world point for a map that covers `size` metres.
    pub fn map_uv_with(&self, x: f32, z: f32, size: f32) -> (f32, f32) {
        let size = size.max(0.1);
        (x / size + 0.5, z / size + 0.5)
    }

    fn procedural_height(&self, x: f32, z: f32) -> f32 {
        let s = self.wavelength.max(0.1);
        let phase = (self.seed % 100_000) as f32 * 0.0017;
        let u = x / s;
        let v = z / s;
        let h = (u * 1.3 + v * 0.4 + phase).sin() * 0.55
            + (u * 0.6 - v * 1.1 + phase * 1.7 + 1.2).sin() * 0.28
            + (u * 2.3 + v * 1.9 + phase * 0.7 + 2.4).sin() * 0.17;
        self.height_scale * h
    }

    /// Ground elevation at `x`, `z`, in metres.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        if self.is_flat() {
            return 0.0;
        }
        match self.source {
            TerrainSource::Procedural => self.procedural_height(x, z),
            TerrainSource::Image => {
                let Some(map) = &self.heightmap else {
                    return 0.0;
                };
                let (u, v) = self.map_uv(x, z);
                // Outside the map the terrain returns to zero.
                if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
                    return 0.0;
                }
                (map.sample(u, v) * 2.0 - 1.0) * self.height_scale
            }
            TerrainSource::Flat => 0.0,
        }
    }

    /// Height as a fraction from 0 (lowest) to 1 (highest).
    pub fn height_fraction(&self, x: f32, z: f32) -> f32 {
        if self.is_flat() {
            return 0.5;
        }
        (self.height(x, z) / (2.0 * self.height_scale.max(1e-4)) + 0.5).clamp(0.0, 1.0)
    }

    /// Ground slope at `x`, `z`, in degrees from horizontal.
    pub fn slope_degrees(&self, x: f32, z: f32) -> f32 {
        if self.is_flat() {
            return 0.0;
        }
        let scale = match self.source {
            TerrainSource::Image => self.map_size,
            _ => self.wavelength,
        };
        let eps = (scale * 0.01).clamp(0.02, 0.5);
        let dx = (self.height(x + eps, z) - self.height(x - eps, z)) / (2.0 * eps);
        let dz = (self.height(x, z + eps) - self.height(x, z - eps)) / (2.0 * eps);
        dx.hypot(dz).atan().to_degrees()
    }

    /// Unit normal of the ground at `x`, `z`, pointing up.
    pub fn normal(&self, x: f32, z: f32) -> Vec3 {
        if self.is_flat() {
            return Vec3::Y;
        }
        let scale = match self.source {
            TerrainSource::Image => self.map_size,
            _ => self.wavelength,
        };
        let eps = (scale * 0.01).clamp(0.02, 0.5);
        let dx = (self.height(x + eps, z) - self.height(x - eps, z)) / (2.0 * eps);
        let dz = (self.height(x, z + eps) - self.height(x, z - eps)) / (2.0 * eps);
        Vec3::new(-dx, 1.0, -dz).normalize_or_zero()
    }

    /// How much sun the ground at `x`, `z` gets, from 0 (facing away from the
    /// sun, or the sun below the horizon) to 1 (flat ground in full sun). A
    /// slope that faces the sun clamps to 1.
    pub fn sun_exposure(&self, x: f32, z: f32, sun: Vec3) -> f32 {
        if sun.y <= 0.02 {
            return 0.0;
        }
        (self.normal(x, z).dot(sun) / sun.y).clamp(0.0, 1.0)
    }

    /// Surface type at `x`, `z`: steep ground is rock, high soil is snow and
    /// low soil can be sand; everything else is the plain surface setting.
    pub fn surface(&self, x: f32, z: f32) -> SurfaceKind {
        if self.is_flat() {
            return self.surface;
        }
        let slope = self.slope_degrees(x, z);
        if slope >= self.rock_slope {
            return SurfaceKind::Rock;
        }
        if self.surface == SurfaceKind::Soil {
            let fraction = self.height_fraction(x, z);
            if fraction >= self.snow_line {
                return SurfaceKind::Snow;
            }
            if self.sand_level > 0.0 && fraction <= self.sand_level {
                return SurfaceKind::Sand;
            }
        }
        self.surface
    }
}

/// One tube already grown, as a sphere for the sky visibility test.
#[derive(Clone, Copy, Debug)]
struct Occluder {
    centre: Vec3,
    radius: f32,
}

/// How many occluder spheres the light test keeps at most.
const MAX_OCCLUDERS: usize = 160;
/// Directions sampled around the sun for the sky visibility test.
const LIGHT_RAYS: usize = 5;

/// The environment as the generator reads it for one plant at one place.
#[derive(Clone, Debug)]
pub struct GrowthEnv {
    pub active: bool,
    pub field: TerrainField,
    pub place: [f32; 2],
    base_height: f32,
    slope_limit: f32,
    snow_shorten: f32,
    pub light_on: bool,
    pub light_strength: f32,
    pub sun: Vec3,
    pub obstacles: Vec<RootObstacle>,
    pub obstacle_bend: bool,
    occluders: Vec<Occluder>,
    scale_cache: f32,
    surface_cache: SurfaceKind,
}

impl GrowthEnv {
    /// Build the environment for `params` at `params.place`.
    pub fn new(params: &TreeParams) -> Self {
        let env = params.environment.clamped();
        let place = params.place;
        let field = TerrainField::from_environment(&env, params.seed);
        let base_height = field.height(place[0], place[1]);
        let mut growth = Self {
            active: env.on,
            field,
            place,
            base_height,
            slope_limit: env.slope_limit,
            snow_shorten: env.snow_shorten,
            light_on: env.light_on,
            light_strength: env.light_strength,
            sun: env.sun_direction(),
            obstacles: params.roots.clamped().obstacles,
            obstacle_bend: env.obstacle_bend,
            occluders: Vec::new(),
            scale_cache: 1.0,
            surface_cache: SurfaceKind::Soil,
        };
        if growth.active {
            let slope = growth.field.slope_degrees(place[0], place[1]);
            let limit = growth.slope_limit.max(1.0);
            let slope_factor = if slope <= 0.0 {
                1.0
            } else if slope > limit {
                // Growth stops past the limit.
                0.05
            } else {
                1.0 - 0.8 * (slope / limit)
            };
            let surface = growth.field.surface(place[0], place[1]);
            let snow_factor = if surface == SurfaceKind::Snow {
                1.0 - 0.45 * growth.snow_shorten
            } else {
                1.0
            };
            growth.scale_cache = (slope_factor * snow_factor).clamp(0.05, 1.0);
            growth.surface_cache = surface;
        }
        growth
    }

    /// The growth multiplier at the plant's place: 1 on flat ground, smaller
    /// on steeper slopes, 0.05 past the slope limit, and smaller again on snow
    /// where the season is shorter.
    pub fn growth_scale(&self) -> f32 {
        self.scale_cache
    }

    /// The surface at the plant's place.
    pub fn surface(&self) -> SurfaceKind {
        self.surface_cache
    }

    /// Terrain height at a point local to the plant (tree space), relative to
    /// the plant base at y = 0. Roots follow this surface.
    pub fn surface_offset(&self, x: f32, z: f32) -> f32 {
        if !self.active || self.field.is_flat() {
            return 0.0;
        }
        self.field.height(self.place[0] + x, self.place[1] + z) - self.base_height
    }

    /// Record one more tube sphere for the light test. The spheres are spread
    /// over the tube so a whole trunk blocks the sun for a branch behind it.
    pub fn add_occluder(&mut self, centre: Vec3, radius: f32) {
        if !self.active
            || !self.light_on
            || self.light_strength <= 0.0
            || self.occluders.len() >= MAX_OCCLUDERS
            || !centre.is_finite()
        {
            return;
        }
        self.occluders.push(Occluder {
            centre,
            radius: radius.max(0.02),
        });
    }

    /// Record a whole spine as occluders, at most `step` points apart.
    pub fn add_spine_occluders(&mut self, spine: &[Vec3], radii: &[f32], scale: f32) {
        if spine.is_empty() {
            return;
        }
        let stride = (spine.len() / 6).max(1);
        for (index, point) in spine.iter().enumerate() {
            if index % stride != 0 && index + 1 != spine.len() {
                continue;
            }
            let radius = radii.get(index).copied().unwrap_or(0.05) * scale;
            self.add_occluder(*point, radius);
        }
    }

    /// Sky shade at `point`, 0 in full sun and 1 fully blocked, from the sun
    /// ray and four rays in a narrow cone around it. Only the plant's own
    /// tubes block the light: the test runs against the occluders recorded so
    /// far, so a branch on the shaded side of the trunk sees less sky.
    pub fn shade_at(&self, point: Vec3) -> f32 {
        if !self.active || !self.light_on || self.light_strength <= 0.0 || self.occluders.is_empty()
        {
            return 0.0;
        }
        let sun = if self.sun.length_squared() > 1e-6 {
            self.sun
        } else {
            Vec3::Y
        };
        let side = sun.cross(Vec3::Y);
        let side = if side.length_squared() > 1e-6 {
            side.normalize()
        } else {
            Vec3::X
        };
        let other = sun.cross(side).normalize_or_zero();
        let cone = 0.38;
        let directions = [
            sun,
            (sun + side * cone).normalize(),
            (sun - side * cone).normalize(),
            (sun + other * cone).normalize(),
            (sun - other * cone).normalize(),
        ];
        let mut blocked = 0usize;
        for direction in directions.iter().take(LIGHT_RAYS) {
            if self.ray_blocked(point, *direction) {
                blocked += 1;
            }
        }
        blocked as f32 / LIGHT_RAYS as f32
    }

    fn ray_blocked(&self, origin: Vec3, direction: Vec3) -> bool {
        for occluder in &self.occluders {
            let to_centre = occluder.centre - origin;
            let along = to_centre.dot(direction);
            if along < 0.0 {
                continue;
            }
            let closest = origin + direction * along;
            if closest.distance_squared(occluder.centre) < occluder.radius * occluder.radius {
                return true;
            }
        }
        false
    }

    /// Push `point` out of any obstacle it sits inside, with the same rule
    /// the roots use: the horizontal direction from the obstacle centre to
    /// the point is the outward normal, and the point is placed on the
    /// obstacle surface plus the tube radius and the margin. Returns true when
    /// an obstacle pushed the point, so the caller can shorten its step.
    pub fn push_out(&self, point: &mut Vec3, radius: f32) -> bool {
        if !self.active || !self.obstacle_bend || self.obstacles.is_empty() {
            return false;
        }
        let mut hit = false;
        for obstacle in &self.obstacles {
            // Obstacles reach from the ground up to their height.
            if point.y > obstacle.height + 0.001 {
                continue;
            }
            let dx = point.x - obstacle.center[0];
            let dz = point.z - obstacle.center[1];
            let limit = obstacle.radius + radius + OBSTACLE_MARGIN;
            let distance_sq = dx * dx + dz * dz;
            if distance_sq < limit * limit {
                let distance = distance_sq.sqrt();
                let (nx, nz) = if distance > 1e-4 {
                    (dx / distance, dz / distance)
                } else {
                    (1.0, 0.0)
                };
                point.x = obstacle.center[0] + nx * limit;
                point.z = obstacle.center[1] + nz * limit;
                hit = true;
            }
        }
        hit
    }

    /// Whether a horizontal circle at `point` is clear of every obstacle up to
    /// `height`. Tests use this to prove a branch bends clear of an obstacle.
    pub fn is_clear(&self, point: Vec3, radius: f32) -> bool {
        for obstacle in &self.obstacles {
            if point.y > obstacle.height + 0.001 {
                continue;
            }
            let dx = point.x - obstacle.center[0];
            let dz = point.z - obstacle.center[1];
            let limit = obstacle.radius + radius + OBSTACLE_MARGIN * 0.5;
            if dx * dx + dz * dz < limit * limit {
                return false;
            }
        }
        true
    }
}

/// The gap kept between a branch tube and an obstacle surface, in metres.
const OBSTACLE_MARGIN: f32 = 0.04;

/// The branch length multiplier for a branch standing in `shade` (0 to 1).
/// Shaded branches stretch longer, by up to half the length at strength 1.
pub fn shaded_length_multiplier(shade: f32, strength: f32) -> f32 {
    1.0 + shade.clamp(0.0, 1.0) * strength.clamp(0.0, 1.0) * 0.5
}

/// True when a low branch in this shade dies back: it needs both deep shade
/// and a low place on the trunk, scaled by the light response strength.
pub fn branch_dies_back(shade: f32, along: f32, strength: f32) -> bool {
    shade.clamp(0.0, 1.0) * strength.clamp(0.0, 1.0) >= 0.36 && along < 0.5
}

/// Unused helper kept close to the field: the angle of the sun vector.
pub fn sun_azimuth_degrees(sun: Vec3) -> f32 {
    sun.z.atan2(sun.x).rem_euclid(TAU).to_degrees()
}
