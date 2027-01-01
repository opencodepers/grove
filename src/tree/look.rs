//! Lighting and look: the sun, sky, ambient fill, image grade, shadows and fog
//! that shape the viewport image. Every value is a real control, saved with the
//! scene and passed to the renderer as one uniform. The software preview uses
//! the same values, so an export or a headless render keeps the look.
//!
//! Colours are sRGB display values (0..1) for the sky and light colours; the
//! shader multiplies light colours into linear light directly, as the old
//! fixed sun colour did, so 1.0 is the old full strength.

use serde::{Deserialize, Serialize};

/// A built-in sky: sets the sky colours, brightness and ambient fill together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkyPreset {
    /// Clear midday sky: blue zenith, pale horizon.
    #[default]
    Clear,
    /// Low warm sun, peach horizon, soft ambient.
    GoldenHour,
    /// Flat grey overcast: soft light, muted sky, stronger ambient.
    Overcast,
    /// A lush green-canopy daylight: bright humid sky, green bounce.
    Jungle,
    /// A neat neutral studio backdrop for inspection.
    Studio,
    /// A dark viewport with a cool moonlit rim.
    Night,
}

impl SkyPreset {
    pub const ALL: [SkyPreset; 6] = [
        SkyPreset::Clear,
        SkyPreset::GoldenHour,
        SkyPreset::Overcast,
        SkyPreset::Jungle,
        SkyPreset::Studio,
        SkyPreset::Night,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SkyPreset::Clear => "Clear",
            SkyPreset::GoldenHour => "Golden hour",
            SkyPreset::Overcast => "Overcast",
            SkyPreset::Jungle => "Jungle",
            SkyPreset::Studio => "Studio",
            SkyPreset::Night => "Night",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            SkyPreset::Clear => "clear",
            SkyPreset::GoldenHour => "golden_hour",
            SkyPreset::Overcast => "overcast",
            SkyPreset::Jungle => "jungle",
            SkyPreset::Studio => "studio",
            SkyPreset::Night => "night",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        let name = name.trim();
        Self::ALL.into_iter().find(|preset| {
            preset.id().eq_ignore_ascii_case(name)
                || preset.label().eq_ignore_ascii_case(name)
                || preset.id().replace('_', " ").eq_ignore_ascii_case(name)
        })
    }
}

/// What fills the viewport behind the plant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LookBackdrop {
    /// A sky gradient from the horizon colour to the zenith colour.
    #[default]
    SkyGradient,
    /// A calm neutral studio gradient.
    StudioNeutral,
    /// A dark viewport gradient, like the old backdrop.
    DarkViewport,
}

impl LookBackdrop {
    pub const ALL: [LookBackdrop; 3] = [
        LookBackdrop::SkyGradient,
        LookBackdrop::StudioNeutral,
        LookBackdrop::DarkViewport,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LookBackdrop::SkyGradient => "Sky gradient",
            LookBackdrop::StudioNeutral => "Studio neutral",
            LookBackdrop::DarkViewport => "Dark viewport",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            LookBackdrop::SkyGradient => "sky_gradient",
            LookBackdrop::StudioNeutral => "studio_neutral",
            LookBackdrop::DarkViewport => "dark_viewport",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        let name = name.trim();
        Self::ALL.into_iter().find(|backdrop| {
            backdrop.id().eq_ignore_ascii_case(name)
                || backdrop.label().eq_ignore_ascii_case(name)
                || backdrop.id().replace('_', " ").eq_ignore_ascii_case(name)
        })
    }

    /// The value the shader reads: 0 sky gradient, 1 studio neutral, 2 dark.
    pub fn code(self) -> f32 {
        match self {
            LookBackdrop::SkyGradient => 0.0,
            LookBackdrop::StudioNeutral => 1.0,
            LookBackdrop::DarkViewport => 2.0,
        }
    }
}

/// The complete lighting and look. Defaults give a warm, bright, readable
/// daylight look with a soft ground shadow, a clear sky gradient and a gentle
/// grade, so the viewport looks finished without touching a control.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// Time of day in hours (0..24). Moving it drives sun, sky and ambient
    /// together through the preset sky curve.
    pub time_of_day: f32,
    /// Sun elevation above the horizon, degrees (-10..90).
    pub sun_elevation: f32,
    /// Sun azimuth around the plant, degrees (0..360); 0 is +X, 90 is +Z.
    pub sun_azimuth: f32,
    /// Sun strength multiplier (0..4).
    pub sun_intensity: f32,
    /// Sun colour (sRGB-like light colour, 1.0 keeps full strength).
    pub sun_colour: [f32; 3],
    /// Sun softness (0..1): softens the terminator and the shadow edge.
    pub sun_softness: f32,
    pub sky_preset: SkyPreset,
    /// Sky zenith colour.
    pub sky_colour: [f32; 3],
    /// Sky horizon colour.
    pub horizon_colour: [f32; 3],
    /// Sky brightness multiplier (0.2..2).
    pub sky_brightness: f32,
    pub backdrop: LookBackdrop,
    /// Ambient and fill light strength (0..2).
    pub ambient_intensity: f32,
    /// Ambient and fill light colour.
    pub ambient_colour: [f32; 3],
    /// Ground bounce colour: warm light reflected up from the ground.
    pub ground_bounce: [f32; 3],
    /// Exposure in stops (-3..3); 0 leaves the image unchanged.
    pub exposure: f32,
    /// Contrast around mid grey (0.5..1.8).
    pub contrast: f32,
    /// Display gamma (0.6..1.6); 1.0 is the standard curve.
    pub gamma: f32,
    /// Colour saturation (0..2).
    pub saturation: f32,
    /// Shadow darkness (0..1): how strong the ground contact shadow is.
    pub shadow_strength: f32,
    /// Shadow softness (0..1).
    pub shadow_softness: f32,
    /// Fog density at the base height, per metre (0..0.15); 0 is no fog.
    pub fog_density: f32,
    /// Fog colour at the base of the layer.
    pub fog_colour: [f32; 3],
    /// Base height of the fog layer in metres: density falls off above it.
    pub fog_height: f32,
    /// Height falloff in metres: density halves every falloff * ln 2 metres.
    pub fog_falloff: f32,
    /// How far the fog layer reaches from the camera in metres.
    pub fog_distance: f32,
    /// Light shafts through the canopy (0..1): the strength of the sun beams
    /// in the air and the glow near the sun in the sky. Off by default; the
    /// Jungle sky preset turns them on.
    pub light_shafts: f32,
    /// Light shaft beam length in metres (2..80): how far from the lens the
    /// air beams reach into the scene.
    pub light_shaft_length: f32,
    /// Light shaft beam width in metres (0.2..6): the width of one beam band.
    pub light_shaft_width: f32,
    /// Light shaft beam colour: warm sunlit air by default.
    pub light_shaft_colour: [f32; 3],
}

impl Default for Look {
    fn default() -> Self {
        Self {
            time_of_day: 15.0,
            sun_elevation: 46.0,
            sun_azimuth: 42.0,
            sun_intensity: 1.0,
            sun_colour: [1.04, 0.97, 0.82],
            sun_softness: 0.45,
            sky_preset: SkyPreset::Clear,
            sky_colour: [0.22, 0.45, 0.78],
            horizon_colour: [0.72, 0.83, 0.93],
            sky_brightness: 1.0,
            backdrop: LookBackdrop::SkyGradient,
            ambient_intensity: 0.66,
            ambient_colour: [0.88, 0.94, 1.0],
            ground_bounce: [0.34, 0.30, 0.20],
            exposure: 0.0,
            contrast: 1.05,
            gamma: 1.0,
            saturation: 1.08,
            shadow_strength: 0.55,
            shadow_softness: 0.55,
            fog_density: 0.002,
            fog_colour: [0.72, 0.80, 0.88],
            fog_height: 0.0,
            fog_falloff: 12.0,
            fog_distance: 120.0,
            light_shafts: 0.0,
            light_shaft_length: 24.0,
            light_shaft_width: 1.4,
            light_shaft_colour: [1.0, 0.84, 0.58],
        }
    }
}

fn finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

fn colour(value: [f32; 3], fallback: [f32; 3]) -> [f32; 3] {
    [
        finite(value[0], fallback[0]).clamp(0.0, 2.0),
        finite(value[1], fallback[1]).clamp(0.0, 2.0),
        finite(value[2], fallback[2]).clamp(0.0, 2.0),
    ]
}

impl Look {
    /// True when every field equals the default look.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Every value clamped to its range; non-finite values fall back to the
    /// default. Unknown data never reaches the shader as NaN.
    pub fn clamped(&self) -> Self {
        let d = Self::default();
        Self {
            time_of_day: finite(self.time_of_day, d.time_of_day).rem_euclid(24.0),
            sun_elevation: finite(self.sun_elevation, d.sun_elevation).clamp(-10.0, 90.0),
            sun_azimuth: finite(self.sun_azimuth, d.sun_azimuth).rem_euclid(360.0),
            sun_intensity: finite(self.sun_intensity, d.sun_intensity).clamp(0.0, 4.0),
            sun_colour: colour(self.sun_colour, d.sun_colour),
            sun_softness: finite(self.sun_softness, d.sun_softness).clamp(0.0, 1.0),
            sky_preset: self.sky_preset,
            sky_colour: colour(self.sky_colour, d.sky_colour),
            horizon_colour: colour(self.horizon_colour, d.horizon_colour),
            sky_brightness: finite(self.sky_brightness, d.sky_brightness).clamp(0.2, 2.0),
            backdrop: self.backdrop,
            ambient_intensity: finite(self.ambient_intensity, d.ambient_intensity).clamp(0.0, 2.0),
            ambient_colour: colour(self.ambient_colour, d.ambient_colour),
            ground_bounce: colour(self.ground_bounce, d.ground_bounce),
            exposure: finite(self.exposure, d.exposure).clamp(-3.0, 3.0),
            contrast: finite(self.contrast, d.contrast).clamp(0.5, 1.8),
            gamma: finite(self.gamma, d.gamma).clamp(0.6, 1.6),
            saturation: finite(self.saturation, d.saturation).clamp(0.0, 2.0),
            shadow_strength: finite(self.shadow_strength, d.shadow_strength).clamp(0.0, 1.0),
            shadow_softness: finite(self.shadow_softness, d.shadow_softness).clamp(0.0, 1.0),
            fog_density: finite(self.fog_density, d.fog_density).clamp(0.0, 0.15),
            fog_colour: colour(self.fog_colour, d.fog_colour),
            fog_height: finite(self.fog_height, d.fog_height).clamp(-50.0, 200.0),
            fog_falloff: finite(self.fog_falloff, d.fog_falloff).clamp(0.5, 200.0),
            fog_distance: finite(self.fog_distance, d.fog_distance).clamp(5.0, 500.0),
            light_shafts: finite(self.light_shafts, d.light_shafts).clamp(0.0, 1.0),
            light_shaft_length: finite(self.light_shaft_length, d.light_shaft_length)
                .clamp(2.0, 80.0),
            light_shaft_width: finite(self.light_shaft_width, d.light_shaft_width).clamp(0.2, 6.0),
            light_shaft_colour: colour(self.light_shaft_colour, d.light_shaft_colour),
        }
    }

    /// The sun direction (unit vector toward the sun) from elevation and
    /// azimuth.
    pub fn sun_dir(&self) -> [f32; 3] {
        let elevation = self.sun_elevation.clamp(-90.0, 90.0).to_radians();
        let azimuth = self.sun_azimuth.to_radians();
        let horizontal = elevation.cos();
        [
            horizontal * azimuth.cos(),
            elevation.sin(),
            horizontal * azimuth.sin(),
        ]
    }

    /// The sun colour times its intensity: the light the shader multiplies in.
    pub fn sun_light(&self) -> [f32; 3] {
        [
            self.sun_colour[0] * self.sun_intensity,
            self.sun_colour[1] * self.sun_intensity,
            self.sun_colour[2] * self.sun_intensity,
        ]
    }

    /// The ambient colour times its intensity.
    pub fn ambient_light(&self) -> [f32; 3] {
        [
            self.ambient_colour[0] * self.ambient_intensity,
            self.ambient_colour[1] * self.ambient_intensity,
            self.ambient_colour[2] * self.ambient_intensity,
        ]
    }

    /// Apply a built-in sky preset: its sky colours, brightness, ambient fill
    /// and bounce, leaving the sun position and grade alone.
    pub fn apply_sky_preset(&mut self, preset: SkyPreset) {
        self.sky_preset = preset;
        match preset {
            SkyPreset::Clear => {
                self.sky_colour = [0.22, 0.45, 0.78];
                self.horizon_colour = [0.72, 0.83, 0.93];
                self.sky_brightness = 1.0;
                self.ambient_intensity = 0.66;
                self.ambient_colour = [0.88, 0.94, 1.0];
                self.ground_bounce = [0.34, 0.30, 0.20];
                self.fog_density = 0.002;
                self.fog_colour = [0.72, 0.80, 0.88];
                self.light_shafts = 0.0;
                self.backdrop = LookBackdrop::SkyGradient;
            }
            SkyPreset::GoldenHour => {
                self.sky_colour = [0.32, 0.34, 0.56];
                self.horizon_colour = [0.98, 0.66, 0.38];
                self.sky_brightness = 0.95;
                self.ambient_intensity = 0.58;
                self.ambient_colour = [1.0, 0.82, 0.68];
                self.ground_bounce = [0.42, 0.28, 0.16];
                self.fog_density = 0.004;
                self.fog_colour = [0.92, 0.72, 0.52];
                self.light_shafts = 0.0;
                self.backdrop = LookBackdrop::SkyGradient;
            }
            SkyPreset::Overcast => {
                self.sky_colour = [0.62, 0.66, 0.70];
                self.horizon_colour = [0.82, 0.84, 0.86];
                self.sky_brightness = 0.98;
                self.ambient_intensity = 0.94;
                self.ambient_colour = [0.92, 0.95, 1.0];
                self.ground_bounce = [0.30, 0.30, 0.28];
                self.fog_density = 0.006;
                self.fog_colour = [0.80, 0.83, 0.86];
                self.light_shafts = 0.0;
                self.backdrop = LookBackdrop::SkyGradient;
            }
            SkyPreset::Jungle => {
                self.sky_colour = [0.20, 0.44, 0.76];
                // A hazy green-teal horizon, darker than the sky above it, so
                // the far ground melts into the horizon without a pale band.
                self.horizon_colour = [0.36, 0.54, 0.56];
                self.sky_brightness = 1.06;
                self.ambient_intensity = 0.76;
                self.ambient_colour = [0.86, 0.98, 0.88];
                self.ground_bounce = [0.24, 0.36, 0.16];
                self.fog_density = 0.008;
                self.fog_colour = [0.40, 0.56, 0.48];
                // The jungle look carries sun shafts through the canopy.
                self.light_shafts = 1.0;
                self.backdrop = LookBackdrop::SkyGradient;
            }
            SkyPreset::Studio => {
                self.sky_colour = [0.34, 0.35, 0.37];
                self.horizon_colour = [0.50, 0.51, 0.53];
                self.sky_brightness = 1.0;
                self.ambient_intensity = 0.82;
                self.ambient_colour = [0.96, 0.96, 0.98];
                self.ground_bounce = [0.32, 0.32, 0.32];
                self.fog_density = 0.0;
                self.light_shafts = 0.0;
                self.backdrop = LookBackdrop::StudioNeutral;
            }
            SkyPreset::Night => {
                self.sky_colour = [0.03, 0.05, 0.11];
                self.horizon_colour = [0.10, 0.14, 0.24];
                self.sky_brightness = 0.9;
                self.ambient_intensity = 0.34;
                self.ambient_colour = [0.52, 0.64, 0.96];
                self.ground_bounce = [0.10, 0.12, 0.18];
                self.fog_density = 0.008;
                self.fog_colour = [0.08, 0.11, 0.18];
                self.light_shafts = 0.0;
                self.backdrop = LookBackdrop::DarkViewport;
            }
        }
    }

    /// Drive sun, sky and ambient from the time of day (hours 0..24): the sun
    /// rises in the east at 06:00, peaks at 12:30 and sets in the west around
    /// 19:00. Night hours drop the sun below the horizon and cool the sky.
    pub fn apply_time_of_day(&mut self) {
        let hours = self.time_of_day.rem_euclid(24.0);
        // 0 = midnight, 0.5 = noon.
        let day = ((hours - 6.0) / 13.0).clamp(0.0, 1.0);
        let arc = (day * std::f32::consts::PI).sin();
        self.sun_elevation = (-8.0 + arc * 66.0).clamp(-10.0, 90.0);
        // East (+X at dawn) to west (-X at dusk), with a slight southern swing.
        self.sun_azimuth = (180.0 - day * 180.0).rem_euclid(360.0);
        let daylight = day > 0.0 && day < 1.0;
        let warm = (!daylight || day < 0.16 || day > 0.84) as i32 as f32;
        let twilight = if day <= 0.0 || day >= 1.0 {
            0.0
        } else {
            ((day * std::f32::consts::PI).sin()).clamp(0.0, 1.0)
        };
        if day <= 0.0 || day >= 1.0 {
            // Night: moonlit cool light.
            self.sun_intensity = 0.35;
            self.sun_colour = [0.62, 0.72, 1.0];
            self.sky_colour = [0.03, 0.05, 0.11];
            self.horizon_colour = [0.10, 0.14, 0.24];
            self.sky_brightness = 0.9;
            self.ambient_intensity = 0.34;
            self.ambient_colour = [0.52, 0.64, 0.96];
            self.ground_bounce = [0.10, 0.12, 0.18];
        } else if warm > 0.5 {
            // Dawn or dusk: low warm sun, peach horizon.
            self.sun_intensity = 0.95 + twilight * 0.25;
            self.sun_colour = [1.05, 0.72 + twilight * 0.2, 0.48 + twilight * 0.25];
            self.sky_colour = [0.32, 0.34, 0.56];
            self.horizon_colour = [0.98, 0.66 + twilight * 0.12, 0.38 + twilight * 0.22];
            self.sky_brightness = 0.95;
            self.ambient_intensity = 0.58;
            self.ambient_colour = [1.0, 0.82, 0.68];
            self.ground_bounce = [0.42, 0.28, 0.16];
        } else {
            // Day: a clear sky, warmer near noon.
            self.sun_intensity = 1.0 + arc * 0.12;
            self.sun_colour = [1.04, 0.96 + arc * 0.03, 0.82 + arc * 0.06];
            self.sky_colour = [0.22, 0.45, 0.78];
            self.horizon_colour = [0.72, 0.83, 0.93];
            self.sky_brightness = 1.0;
            self.ambient_intensity = 0.66;
            self.ambient_colour = [0.88, 0.94, 1.0];
            self.ground_bounce = [0.34, 0.30, 0.20];
        }
        self.sky_preset = if day <= 0.0 || day >= 1.0 {
            SkyPreset::Night
        } else if warm > 0.5 {
            SkyPreset::GoldenHour
        } else {
            SkyPreset::Clear
        };
    }

    /// The shadow reach multiplier for the soft ground shadow: stronger
    /// shadows are darker, softer ones fade out earlier.
    pub fn shadow_alpha(&self) -> f32 {
        (self.shadow_strength * 1.15).clamp(0.0, 1.0)
    }

    /// The viewport uniform: ready-to-use shader values.
    pub fn gpu(&self) -> LookGpu {
        let dir = self.sun_dir();
        let sun = self.sun_light();
        let ambient = self.ambient_light();
        LookGpu {
            light_dir: [dir[0], dir[1], dir[2], 1.0],
            sun: [sun[0], sun[1], sun[2], self.sun_softness],
            ambient: [ambient[0], ambient[1], ambient[2], self.sky_brightness],
            bounce: [
                self.ground_bounce[0],
                self.ground_bounce[1],
                self.ground_bounce[2],
                self.shadow_strength,
            ],
            fog: [
                self.fog_colour[0],
                self.fog_colour[1],
                self.fog_colour[2],
                self.fog_density,
            ],
            tone: [
                2f32.powf(self.exposure),
                self.contrast,
                self.gamma,
                self.saturation,
            ],
            sky_top: [
                self.sky_colour[0],
                self.sky_colour[1],
                self.sky_colour[2],
                self.backdrop.code(),
            ],
            sky_horizon: [
                self.horizon_colour[0],
                self.horizon_colour[1],
                self.horizon_colour[2],
                self.shadow_softness,
            ],
            shaft: [
                self.light_shafts,
                self.light_shaft_length,
                self.light_shaft_width,
                0.0,
            ],
            shaft_colour: [
                self.light_shaft_colour[0],
                self.light_shaft_colour[1],
                self.light_shaft_colour[2],
                0.0,
            ],
            fog_shape: [self.fog_height, self.fog_falloff, self.fog_distance, 0.0],
        }
    }
}

/// The shader-ready values of a [`Look`], split into vec4 rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LookGpu {
    /// xyz sun direction toward the sun, w light on/off.
    pub light_dir: [f32; 4],
    /// rgb sun colour times intensity, w sun softness.
    pub sun: [f32; 4],
    /// rgb ambient colour times intensity, w sky brightness.
    pub ambient: [f32; 4],
    /// rgb ground bounce colour, w shadow strength.
    pub bounce: [f32; 4],
    /// rgb fog colour, w fog density.
    pub fog: [f32; 4],
    /// x exposure multiplier, y contrast, z gamma, w saturation.
    pub tone: [f32; 4],
    /// rgb sky zenith, w backdrop code.
    pub sky_top: [f32; 4],
    /// rgb sky horizon, w shadow softness.
    pub sky_horizon: [f32; 4],
    /// x strength (0..1), y beam length in metres, z beam width in metres.
    pub shaft: [f32; 4],
    /// rgb beam colour, w unused.
    pub shaft_colour: [f32; 4],
    /// x base height, y height falloff metres, z fog distance metres, w unused.
    pub fog_shape: [f32; 4],
}

impl LookGpu {
    /// The uniform of the default look, with the light switched on.
    pub fn default_on() -> Self {
        Look::default().gpu()
    }
}

/// The software-preview lighting of the look: sun direction, sun light,
/// ambient light, bounce, grade, shadow and fog. The preview multiplies the
/// same values the shader uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewLight {
    pub sun_dir: [f32; 3],
    pub sun: [f32; 3],
    pub ambient: [f32; 3],
    pub bounce: [f32; 3],
    pub exposure: f32,
    pub contrast: f32,
    pub gamma: f32,
    pub saturation: f32,
    pub shadow_strength: f32,
    pub fog_density: f32,
    pub fog_colour: [f32; 3],
    pub fog_height: f32,
    pub fog_falloff: f32,
    pub fog_distance: f32,
    pub backdrop: LookBackdrop,
}

impl Look {
    /// The values the software preview uses.
    pub fn preview(&self) -> PreviewLight {
        let dir = self.sun_dir();
        PreviewLight {
            sun_dir: dir,
            sun: self.sun_light(),
            ambient: self.ambient_light(),
            bounce: self.ground_bounce,
            exposure: 2f32.powf(self.exposure),
            contrast: self.contrast,
            gamma: self.gamma,
            saturation: self.saturation,
            shadow_strength: self.shadow_strength,
            fog_density: self.fog_density,
            fog_colour: self.fog_colour,
            fog_height: self.fog_height,
            fog_falloff: self.fog_falloff,
            fog_distance: self.fog_distance,
            backdrop: self.backdrop,
        }
    }
}

impl Default for PreviewLight {
    fn default() -> Self {
        Look::default().preview()
    }
}

impl PreviewLight {
    /// Apply the look grade to an sRGB preview colour: exposure, contrast
    /// around mid grey and saturation, clamped to 0..1. The viewport shader's
    /// `finish` does the same steps in linear light before its gamma curve.
    pub fn finish(&self, colour: [f32; 3]) -> [f32; 3] {
        let mut c = [0.0f32; 3];
        for i in 0..3 {
            c[i] = ((colour[i].max(0.0) * self.exposure - 0.18) * self.contrast + 0.18)
                .clamp(0.0, 1.0);
        }
        let luma = c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
        let mut out = [0.0f32; 3];
        for i in 0..3 {
            let graded = luma + (c[i] - luma) * self.saturation;
            out[i] = graded.clamp(0.0, 1.0);
        }
        out
    }

    /// Optical depth of the height fog along the ray from `eye` to `point`.
    ///
    /// Density decays with height: `density(h) = density0 * exp(-(h - h0) / falloff)`.
    /// The ray is integrated over at most `fog_distance` metres, so a point
    /// beyond the fog layer keeps the veil reached at its far edge. This is
    /// the one CPU copy of the shader formula in `src/renderer.rs`.
    pub fn fog_optical_depth(&self, eye: [f32; 3], point: [f32; 3]) -> f32 {
        if self.fog_density <= 0.0 {
            return 0.0;
        }
        let dx = point[0] - eye[0];
        let dy_raw = point[1] - eye[1];
        let dz = point[2] - eye[2];
        let raw = (dx * dx + dy_raw * dy_raw + dz * dz).sqrt();
        if !raw.is_finite() || raw <= 1e-5 {
            return 0.0;
        }
        let falloff = self.fog_falloff.max(0.1);
        let dist = (self.fog_distance.max(0.1)).min(raw);
        let dir_y = dy_raw / raw;
        let dy = dir_y * dist;
        let rho0 = self.fog_density * (-(eye[1] - self.fog_height) / falloff).exp();
        let depth = if dy.abs() > 1e-3 {
            let k = dy / dist.max(1e-4);
            rho0 * falloff * (1.0 - (-dy / falloff).exp()) / k
        } else {
            rho0 * dist
        };
        depth.max(0.0)
    }

    /// Fog amount at `distance` metres from the camera, ignoring height.
    pub fn fog(&self, distance: f32) -> f32 {
        if self.fog_density <= 0.0 || !distance.is_finite() {
            return 0.0;
        }
        1.0 - (-distance.max(0.0) * self.fog_density).exp()
    }

    /// The fog colour along a view direction, warmed toward the sun.
    pub fn fog_colour_at(&self, direction: [f32; 3]) -> [f32; 3] {
        let len = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt();
        let (dx, dy, dz) = if len > 1e-5 {
            (direction[0] / len, direction[1] / len, direction[2] / len)
        } else {
            (0.0, 0.0, 1.0)
        };
        let sun = self.sun;
        let sun = [sun[0].max(0.0), sun[1].max(0.0), sun[2].max(0.0)];
        let peak = sun[0].max(sun[1]).max(sun[2]).max(0.001);
        let hue = [
            (sun[0] / peak).clamp(0.0, 1.0),
            (sun[1] / peak).clamp(0.0, 1.0),
            (sun[2] / peak).clamp(0.0, 1.0),
        ];
        let s = self.sun_dir;
        let toward = (dx * s[0] + dy * s[1] + dz * s[2]).max(0.0);
        let warm = toward.powf(6.0) * 0.55;
        let mut out = [0.0f32; 3];
        for i in 0..3 {
            let base = self.fog_colour[i].clamp(0.0, 1.0);
            let target = ((base * 0.35 + hue[i] * 0.65).clamp(0.0, 1.0) * 1.08).clamp(0.0, 1.0);
            out[i] = (base + (target - base) * warm).clamp(0.0, 1.0);
        }
        out
    }

    /// Fog amount and fog colour at a surface point seen from `eye`.
    pub fn fog_at(&self, eye: [f32; 3], point: [f32; 3]) -> (f32, [f32; 3]) {
        let depth = self.fog_optical_depth(eye, point);
        let amount = (1.0 - (-depth).exp()).clamp(0.0, 1.0);
        let dir = [point[0] - eye[0], point[1] - eye[1], point[2] - eye[2]];
        (amount, self.fog_colour_at(dir))
    }
}

/// Browser smoke report for the lighting and look controls: every control
/// changes the shader uniform, the look round-trips through JSON, the sky
/// presets parse back and the time-of-day slider drives sun, sky and ambient.
/// The browser test calls `grove_look_smoke_test()`.
pub fn smoke_report() -> String {
    let mut look = Look::default();
    let base = look.gpu();
    look.apply_sky_preset(SkyPreset::Jungle);
    look.sun_elevation = 28.0;
    look.sun_azimuth = 135.0;
    look.sun_intensity = 1.35;
    look.ambient_intensity = 0.55;
    look.exposure = 0.25;
    look.contrast = 1.1;
    look.saturation = 1.2;
    look.shadow_strength = 0.8;
    look.fog_density = 0.01;
    look.fog_height = 2.0;
    look.fog_falloff = 8.0;
    look.fog_distance = 90.0;
    let gpu = look.gpu();
    let json = serde_json::to_string(&look).unwrap_or_default();
    let back: Look = serde_json::from_str(&json).unwrap_or_default();
    let default = Look::default();
    let mut evening = Look::default();
    evening.time_of_day = 18.5;
    evening.apply_time_of_day();
    serde_json::json!({
        "sun_changed": gpu.sun != base.sun,
        "ambient_changed": gpu.ambient != base.ambient,
        "bounce_changed": gpu.bounce != base.bounce,
        "tone_changed": gpu.tone != base.tone,
        "fog_changed": gpu.fog != base.fog,
        "fog_shape_changed": gpu.fog_shape != base.fog_shape,
        "sky_changed": gpu.sky_top != base.sky_top,
        "round_trip": back == look,
        "time_changes_sun": evening.sun_elevation != default.sun_elevation
            && evening.sun_intensity != default.sun_intensity
            && evening.ambient_intensity != default.ambient_intensity,
        "time_changes_sky": evening.sky_colour != default.sky_colour,
        "preset_round_trip": SkyPreset::parse(look.sky_preset.id()) == Some(look.sky_preset),
        "backdrop_round_trip": LookBackdrop::parse(look.backdrop.id()) == Some(look.backdrop),
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_look_is_stable_and_inside_its_ranges() {
        let look = Look::default();
        assert_eq!(look.clamped(), look);
        assert!(look.is_default());
        assert!(look.sun_intensity >= 1.0, "the default sun is bright");
        assert!(look.ambient_intensity > 0.5);
        assert!(look.shadow_strength > 0.0);
        assert_eq!(look.backdrop, LookBackdrop::SkyGradient);
        assert!(
            look.sun_dir()[1] > 0.5,
            "the default sun sits above the horizon"
        );
    }

    #[test]
    fn bad_values_clamp_and_never_become_nan() {
        let look = Look {
            sun_intensity: f32::NAN,
            exposure: 99.0,
            gamma: -4.0,
            sun_elevation: f32::INFINITY,
            sun_colour: [f32::NAN, 5.0, -1.0],
            ..Look::default()
        }
        .clamped();
        let gpu = look.gpu();
        for row in [gpu.sun, gpu.ambient, gpu.tone, gpu.fog, gpu.light_dir] {
            for value in row {
                assert!(value.is_finite(), "{row:?} has a non-finite value");
            }
        }
        assert_eq!(look.exposure, 3.0);
        assert_eq!(look.gamma, 0.6);
    }

    #[test]
    fn the_time_of_day_drives_sun_sky_and_ambient_together() {
        let mut noon = Look::default();
        noon.time_of_day = 12.5;
        noon.apply_time_of_day();
        let mut dusk = Look::default();
        dusk.time_of_day = 18.5;
        dusk.apply_time_of_day();
        let mut night = Look::default();
        night.time_of_day = 1.0;
        night.apply_time_of_day();
        assert!(noon.sun_elevation > 50.0, "noon sun is high");
        assert!(dusk.sun_elevation < noon.sun_elevation);
        assert!(dusk.sun_colour[2] < noon.sun_colour[2], "dusk is warmer");
        assert!(dusk.horizon_colour[2] < noon.horizon_colour[2]);
        assert!(night.sun_intensity < noon.sun_intensity);
        assert!(night.ambient_intensity < noon.ambient_intensity);
        assert_ne!(
            noon.gpu().sun[0..3],
            dusk.gpu().sun[0..3],
            "the slider moves the sun light"
        );
        // Round trip through JSON.
        let text = serde_json::to_string(&noon).unwrap();
        let back: Look = serde_json::from_str(&text).unwrap();
        assert_eq!(back, noon);
    }

    #[test]
    fn sky_presets_change_the_sky_and_old_json_loads_the_default() {
        let mut look = Look::default();
        for preset in SkyPreset::ALL {
            look.apply_sky_preset(preset);
            assert_eq!(look.sky_preset, preset);
            assert_eq!(SkyPreset::parse(preset.id()), Some(preset));
            assert_eq!(LookBackdrop::parse(look.backdrop.id()), Some(look.backdrop));
        }
        let empty: Look = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, Look::default());
    }

    #[test]
    fn the_preview_grade_and_fog_follow_the_look() {
        let mut look = Look::default();
        let base = look.preview().finish([0.3, 0.3, 0.3]);
        look.exposure = 1.0;
        let brighter = look.preview().finish([0.3, 0.3, 0.3]);
        assert!(brighter[0] > base[0]);
        let grey = Look::default().preview().finish([0.3, 0.3, 0.3]);
        let mut colourful = Look::default();
        colourful.saturation = 1.5;
        let red = colourful.preview().finish([0.4, 0.2, 0.2]);
        let grey_red = Look::default().preview().finish([0.4, 0.2, 0.2]);
        assert!(red[0] - red[1] > grey_red[0] - grey_red[1]);
        assert!(grey[0] > 0.0);
        assert_eq!(
            look.preview()
                .fog_optical_depth([0.0, 1.0, 0.0], [0.0, 1.0, -10.0])
                > 0.0,
            look.fog_density > 0.0
        );
    }
}

impl Look {
    /// Optical depth of the height fog along the ray from `eye` to `point`.
    ///
    /// Density decays with height: `density(h) = density0 * exp(-(h - h0) / falloff)`.
    /// The ray is integrated over at most `fog_distance` metres, so a point
    /// beyond the fog layer keeps the veil reached at its far edge. This is
    /// the one CPU copy of the shader formula in `src/renderer.rs`.
    pub fn fog_optical_depth(&self, eye: [f32; 3], point: [f32; 3]) -> f32 {
        if self.fog_density <= 0.0 {
            return 0.0;
        }
        let dx = point[0] - eye[0];
        let dy_raw = point[1] - eye[1];
        let dz = point[2] - eye[2];
        let raw = (dx * dx + dy_raw * dy_raw + dz * dz).sqrt();
        if !raw.is_finite() || raw <= 1e-5 {
            return 0.0;
        }
        let falloff = self.fog_falloff.max(0.1);
        let dist = (self.fog_distance.max(0.1)).min(raw);
        let dir_y = dy_raw / raw;
        let dy = dir_y * dist;
        let rho0 = self.fog_density * (-(eye[1] - self.fog_height) / falloff).exp();
        let depth = if dy.abs() > 1e-3 {
            let k = dy / dist.max(1e-4);
            rho0 * falloff * (1.0 - (-dy / falloff).exp()) / k
        } else {
            rho0 * dist
        };
        depth.max(0.0)
    }

    /// The fog colour along a view direction, warmed toward the sun.
    pub fn fog_colour_at(&self, direction: [f32; 3]) -> [f32; 3] {
        let len = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt();
        let (dx, dy, dz) = if len > 1e-5 {
            (direction[0] / len, direction[1] / len, direction[2] / len)
        } else {
            (0.0, 0.0, 1.0)
        };
        let sun = self.sun_light();
        let sun = [sun[0].max(0.0), sun[1].max(0.0), sun[2].max(0.0)];
        let peak = sun[0].max(sun[1]).max(sun[2]).max(0.001);
        let hue = [
            (sun[0] / peak).clamp(0.0, 1.0),
            (sun[1] / peak).clamp(0.0, 1.0),
            (sun[2] / peak).clamp(0.0, 1.0),
        ];
        let s = self.sun_dir();
        let toward = (dx * s[0] + dy * s[1] + dz * s[2]).max(0.0);
        let warm = toward.powf(6.0) * 0.55;
        let mut out = [0.0f32; 3];
        for i in 0..3 {
            let base = self.fog_colour[i].clamp(0.0, 1.0);
            let target = ((base * 0.35 + hue[i] * 0.65).clamp(0.0, 1.0) * 1.08).clamp(0.0, 1.0);
            out[i] = (base + (target - base) * warm).clamp(0.0, 1.0);
        }
        out
    }

    /// Fog amount and fog colour at a surface point seen from `eye`.
    pub fn fog_at(&self, eye: [f32; 3], point: [f32; 3]) -> (f32, [f32; 3]) {
        let depth = self.fog_optical_depth(eye, point);
        let amount = (1.0 - (-depth).exp()).clamp(0.0, 1.0);
        let dir = [point[0] - eye[0], point[1] - eye[1], point[2] - eye[2]];
        (amount, self.fog_colour_at(dir))
    }
}

/// Browser and desktop smoke report for the height fog: the shared optical
/// depth formula, height falloff, the fog distance cap, sun warming and the
/// software preview copy are checked on the same numbers. The browser test
/// calls `grove_fog_smoke_test()`.
pub fn fog_smoke_report() -> String {
    let mut look = Look::default();
    look.fog_density = 0.03;
    look.fog_height = 0.0;
    look.fog_falloff = 6.0;
    look.fog_distance = 120.0;
    look.fog_colour = [0.72, 0.80, 0.88];
    look.sun_elevation = 35.0;
    look.sun_azimuth = 40.0;
    let eye = [0.0f32, 1.7, 0.0];
    let base = [0.0f32, 0.6, -40.0];
    let crown = [0.0f32, 7.4, -39.3];
    let (base_veil, _) = look.fog_at(eye, base);
    let (crown_veil, _) = look.fog_at(eye, crown);
    let preview = look.preview();
    let (preview_veil, _) = preview.fog_at(eye, base);
    let same_base = look.fog_optical_depth(eye, [0.0, 1.7, -30.0]);
    let same_base_again = look.preview().fog_optical_depth(eye, [0.0, 1.7, -30.0]);
    let near = look.fog_optical_depth([0.0, 2.0, 0.0], [0.0, 2.0, -10.0]);
    let far = look.fog_optical_depth([0.0, 2.0, 0.0], [0.0, 2.0, -80.0]);
    let capped = look.fog_optical_depth([0.0, 2.0, 0.0], [0.0, 2.0, -120.0]);
    let capped_far = look.fog_optical_depth([0.0, 2.0, 0.0], [0.0, 2.0, -400.0]);
    let sun = look.sun_dir();
    let warm = look.fog_colour_at(sun);
    let cool = look.fog_colour_at([-sun[0], -sun[1], -sun[2]]);
    let warm_lift = (warm[0] - cool[0]) + (warm[1] - cool[1]) + (warm[2] - cool[2]);
    let mut capped_look = look.clone();
    capped_look.fog_distance = 20.0;
    let short_layer = capped_look.fog_optical_depth([0.0, 2.0, 0.0], [0.0, 2.0, -80.0]);
    let no_fog = {
        let mut off = look.clone();
        off.fog_density = 0.0;
        off.fog_optical_depth(eye, base)
    };
    serde_json::json!({
        "base_veil": base_veil,
        "crown_veil": crown_veil,
        "base_more_than_crown": base_veil > crown_veil + 0.05,
        "preview_veil": preview_veil,
        "preview_matches_look": (preview_veil - base_veil).abs() < 1e-6,
        "same_depth": same_base,
        "same_depth_preview": same_base_again,
        "same_depth_matches_preview": (same_base - same_base_again).abs() < 1e-6,
        "near_depth": near,
        "far_depth": far,
        "far_more_than_near": far > near * 4.0,
        "capped_depth": capped,
        "capped_far_depth": capped_far,
        "fog_distance_caps": (capped - capped_far).abs() < 1e-6,
        "short_layer_depth": short_layer,
        "short_layer_shorter": short_layer < capped * 0.4,
        "warm_lift": warm_lift,
        "warm_toward_sun": warm_lift > 0.02,
        "no_fog_depth": no_fog,
        "gpu_fog": look.gpu().fog,
        "gpu_fog_shape": look.gpu().fog_shape,
    })
    .to_string()
}
