//! Seasons: leaf colour tints, leaf density, bark tint and snow or frost.
//!
//! A season is a look over the base materials and parameters of a plant. The
//! base colour and the base leaf density stay untouched, so the same tree can
//! be shown, exported or rendered as any season, or as a blend between two
//! neighbouring seasons with the amount slider.
//!
//! Summer is the neutral season: its tints are 1 and its density is 1, so a
//! plant with no season change looks exactly as it did before seasons existed.

use crate::model::{Materials, TreeParams};
use serde::{Deserialize, Serialize};

/// The four seasons of the year.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Season {
    Spring,
    #[default]
    Summer,
    Autumn,
    Winter,
}

/// The default blend amount: 1 is the selected season, 0 the one before it.
pub fn default_amount() -> f32 {
    1.0
}

/// Everything a season does to a plant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeasonLook {
    /// Multiplies the base leaf colour, channel by channel, in sRGB.
    pub leaf_tint: [f32; 3],
    /// Fraction of the base leaf density that stays on the plant, 0 to 1.
    pub leaf_density: f32,
    /// Multiplies the base bark colour, channel by channel, in sRGB.
    pub bark_tint: [f32; 3],
    /// Snow or frost cover, 0 to 1. It lands on upward-facing surfaces.
    pub snow: f32,
}

impl Season {
    pub const ALL: [Season; 4] = [
        Season::Spring,
        Season::Summer,
        Season::Autumn,
        Season::Winter,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Season::Spring => "Spring",
            Season::Summer => "Summer",
            Season::Autumn => "Autumn",
            Season::Winter => "Winter",
        }
    }

    /// The lowercase identifier used on the command line and in file names.
    pub fn id(self) -> &'static str {
        match self {
            Season::Spring => "spring",
            Season::Summer => "summer",
            Season::Autumn => "autumn",
            Season::Winter => "winter",
        }
    }

    /// Read a season name, ignoring case and surrounding spaces.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "spring" => Some(Season::Spring),
            "summer" => Some(Season::Summer),
            "autumn" | "fall" => Some(Season::Autumn),
            "winter" => Some(Season::Winter),
            _ => None,
        }
    }

    /// The season before this one in the year. Spring follows Winter.
    pub fn previous(self) -> Self {
        match self {
            Season::Spring => Season::Winter,
            Season::Summer => Season::Spring,
            Season::Autumn => Season::Summer,
            Season::Winter => Season::Autumn,
        }
    }

    /// The season after this one in the year. Winter is followed by Spring.
    pub fn next(self) -> Self {
        match self {
            Season::Spring => Season::Summer,
            Season::Summer => Season::Autumn,
            Season::Autumn => Season::Winter,
            Season::Winter => Season::Spring,
        }
    }

    /// The full look of the season, with no blend.
    pub fn look(self) -> SeasonLook {
        match self {
            Season::Spring => SeasonLook {
                leaf_tint: [1.10, 1.18, 0.78],
                leaf_density: 0.85,
                bark_tint: [0.98, 1.0, 0.96],
                snow: 0.0,
            },
            Season::Summer => SeasonLook {
                leaf_tint: [1.0, 1.0, 1.0],
                leaf_density: 1.0,
                bark_tint: [1.0, 1.0, 1.0],
                snow: 0.0,
            },
            Season::Autumn => SeasonLook {
                leaf_tint: [2.05, 0.72, 0.40],
                leaf_density: 0.90,
                bark_tint: [0.97, 0.93, 0.88],
                snow: 0.0,
            },
            Season::Winter => SeasonLook {
                leaf_tint: [1.10, 0.68, 0.52],
                leaf_density: 0.12,
                bark_tint: [0.80, 0.84, 0.92],
                snow: 0.85,
            },
        }
    }

    /// The look at a blend amount: 0 is the previous season, 1 this season,
    /// and values in between mix the two.
    pub fn look_at(self, amount: f32) -> SeasonLook {
        let t = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            1.0
        };
        if t <= 0.0 {
            return self.previous().look();
        }
        if t >= 1.0 {
            return self.look();
        }
        let from = self.previous().look();
        let to = self.look();
        SeasonLook {
            leaf_tint: lerp3(from.leaf_tint, to.leaf_tint, t),
            leaf_density: lerp(from.leaf_density, to.leaf_density, t),
            bark_tint: lerp3(from.bark_tint, to.bark_tint, t),
            snow: lerp(from.snow, to.snow, t),
        }
    }
}

impl Default for SeasonLook {
    fn default() -> Self {
        Season::Summer.look()
    }
}

impl Season {
    /// The full look of an evergreen plant: it keeps its dark needles or
    /// leaves through winter instead of dropping them, so winter only cools
    /// and darkens the colour a little and adds snow on top.
    pub fn look_evergreen(self) -> SeasonLook {
        match self {
            Season::Spring => SeasonLook {
                leaf_tint: [1.04, 1.08, 0.92],
                leaf_density: 0.98,
                bark_tint: [0.98, 1.0, 0.96],
                snow: 0.0,
            },
            Season::Summer => SeasonLook {
                leaf_tint: [1.0, 1.0, 1.0],
                leaf_density: 1.0,
                bark_tint: [1.0, 1.0, 1.0],
                snow: 0.0,
            },
            Season::Autumn => SeasonLook {
                leaf_tint: [0.94, 0.98, 0.90],
                leaf_density: 1.0,
                bark_tint: [0.97, 0.95, 0.92],
                snow: 0.0,
            },
            Season::Winter => SeasonLook {
                leaf_tint: [0.82, 0.90, 0.88],
                leaf_density: 0.96,
                bark_tint: [0.80, 0.84, 0.92],
                snow: 0.85,
            },
        }
    }

    /// The evergreen look at a blend amount: 0 is the previous season, 1 this
    /// season, and values in between mix the two.
    pub fn look_evergreen_at(self, amount: f32) -> SeasonLook {
        let t = if amount.is_finite() {
            amount.clamp(0.0, 1.0)
        } else {
            1.0
        };
        if t <= 0.0 {
            return self.previous().look_evergreen();
        }
        if t >= 1.0 {
            return self.look_evergreen();
        }
        let from = self.previous().look_evergreen();
        let to = self.look_evergreen();
        SeasonLook {
            leaf_tint: lerp3(from.leaf_tint, to.leaf_tint, t),
            leaf_density: lerp(from.leaf_density, to.leaf_density, t),
            bark_tint: lerp3(from.bark_tint, to.bark_tint, t),
            snow: lerp(from.snow, to.snow, t),
        }
    }
}

/// An absolute colour override for one season. Leaf and bark are sRGB colours;
/// `None` keeps the tinted base colour.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeasonColour {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leaf: Option<[f32; 3]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bark: Option<[f32; 3]>,
}

/// Per-season colour overrides for a species, a tree or a material set. This
/// is how an oak and a maple can have different autumn colours.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeasonPalette {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spring: Option<SeasonColour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summer: Option<SeasonColour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autumn: Option<SeasonColour>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub winter: Option<SeasonColour>,
}

impl SeasonPalette {
    /// True when no season has an override.
    pub fn is_default(&self) -> bool {
        self.spring.is_none()
            && self.summer.is_none()
            && self.autumn.is_none()
            && self.winter.is_none()
    }

    /// The colour override for one season, if any.
    pub fn get(&self, season: Season) -> Option<&SeasonColour> {
        match season {
            Season::Spring => self.spring.as_ref(),
            Season::Summer => self.summer.as_ref(),
            Season::Autumn => self.autumn.as_ref(),
            Season::Winter => self.winter.as_ref(),
        }
    }

    /// The colour override for one season, creating it when empty.
    pub fn get_or_insert(&mut self, season: Season) -> &mut SeasonColour {
        let slot = match season {
            Season::Spring => &mut self.spring,
            Season::Summer => &mut self.summer,
            Season::Autumn => &mut self.autumn,
            Season::Winter => &mut self.winter,
        };
        slot.get_or_insert_with(SeasonColour::default)
    }

    /// Remove the override of one season. Seasons without overrides are left
    /// empty so the file stays short.
    pub fn clear(&mut self, season: Season) {
        match season {
            Season::Spring => self.spring = None,
            Season::Summer => self.summer = None,
            Season::Autumn => self.autumn = None,
            Season::Winter => self.winter = None,
        }
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}

/// One sRGB colour channel, safe for NaN and out of range input.
fn channel(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// A safe sRGB colour: finite and in the 0..1 range.
pub fn clean_colour(colour: [f32; 3]) -> [f32; 3] {
    [channel(colour[0]), channel(colour[1]), channel(colour[2])]
}

/// Multiply a base sRGB colour by a season tint, channel by channel, and
/// clamp to the 0..1 range. Non-finite values never leak through.
pub fn tint_colour(base: [f32; 3], tint: [f32; 3]) -> [f32; 3] {
    let mut out = [0.0; 3];
    for index in 0..3 {
        let b = if base[index].is_finite() {
            base[index].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let t = if tint[index].is_finite() {
            tint[index].max(0.0)
        } else {
            1.0
        };
        out[index] = (b * t).clamp(0.0, 1.0);
    }
    out
}

/// The effective colour of one season before blending: an override replaces
/// the tinted base colour completely.
fn season_leaf(base: [f32; 3], palette: &SeasonPalette, season: Season) -> [f32; 3] {
    match palette.get(season).and_then(|colour| colour.leaf) {
        Some(colour) => clean_colour(colour),
        None => tint_colour(base, season.look().leaf_tint),
    }
}

fn season_bark(base: [f32; 3], palette: &SeasonPalette, season: Season) -> [f32; 3] {
    match palette.get(season).and_then(|colour| colour.bark) {
        Some(colour) => clean_colour(colour),
        None => tint_colour(base, season.look().bark_tint),
    }
}

fn blend_colour(from: [f32; 3], to: [f32; 3], t: f32) -> [f32; 3] {
    clean_colour(lerp3(from, to, t))
}

/// The effective leaf and bark colours of a season at a blend amount.
pub fn season_colours(
    base_leaf: [f32; 3],
    base_bark: [f32; 3],
    palette: &SeasonPalette,
    season: Season,
    amount: f32,
) -> ([f32; 3], [f32; 3]) {
    let t = if amount.is_finite() {
        amount.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let previous = season.previous();
    if t <= 0.0 {
        return (
            season_leaf(base_leaf, palette, previous),
            season_bark(base_bark, palette, previous),
        );
    }
    let leaf_to = season_leaf(base_leaf, palette, season);
    let bark_to = season_bark(base_bark, palette, season);
    if t >= 1.0 {
        return (leaf_to, bark_to);
    }
    let leaf_from = season_leaf(base_leaf, palette, previous);
    let bark_from = season_bark(base_bark, palette, previous);
    (
        blend_colour(leaf_from, leaf_to, t),
        blend_colour(bark_from, bark_to, t),
    )
}

/// The leaf density after a season: the base density multiplied by the
/// blended seasonal density, clamped to 0..1. An evergreen plant keeps its
/// leaves through winter, so its winter density stays near 1.
pub fn seasonal_leaf_density(base: f32, season: Season, amount: f32) -> f32 {
    seasonal_leaf_density_for(base, season, amount, false)
}

/// The leaf density after a season for a deciduous or evergreen plant.
pub fn seasonal_leaf_density_for(base: f32, season: Season, amount: f32, evergreen: bool) -> f32 {
    let base = if base.is_finite() {
        base.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let look = if evergreen {
        if amount.is_finite() {
            season.look_evergreen_at(amount)
        } else {
            season.look_evergreen()
        }
    } else if amount.is_finite() {
        season.look_at(amount)
    } else {
        season.look()
    };
    (base * look.leaf_density.clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

/// The snow or frost amount of a season at a blend amount.
pub fn seasonal_snow(season: Season, amount: f32) -> f32 {
    let look = if amount.is_finite() {
        season.look_at(amount)
    } else {
        season.look()
    };
    if look.snow > 0.0 {
        look.snow.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The season colours for a deciduous or evergreen plant. An evergreen plant
/// tints its dark needles instead of dropping them.
pub fn season_colours_for(
    base_leaf: [f32; 3],
    base_bark: [f32; 3],
    palette: &SeasonPalette,
    season: Season,
    amount: f32,
    evergreen: bool,
) -> ([f32; 3], [f32; 3]) {
    if !evergreen {
        return season_colours(base_leaf, base_bark, palette, season, amount);
    }
    let t = if amount.is_finite() {
        amount.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let leaf_of = |s: Season| match palette.get(s).and_then(|colour| colour.leaf) {
        Some(colour) => clean_colour(colour),
        None => tint_colour(base_leaf, s.look_evergreen().leaf_tint),
    };
    let previous = season.previous();
    let bark_to = season_bark(base_bark, palette, season);
    if t <= 0.0 {
        return (leaf_of(previous), season_bark(base_bark, palette, previous));
    }
    let leaf_to = leaf_of(season);
    if t >= 1.0 {
        return (leaf_to, bark_to);
    }
    let bark_from = season_bark(base_bark, palette, previous);
    (
        blend_colour(leaf_of(previous), leaf_to, t),
        blend_colour(bark_from, bark_to, t),
    )
}

/// The season colours and snow of a plant: evergreen plants keep their dark
/// needles, deciduous plants drop their leaves.
pub fn seasonal_materials_for(
    materials: &Materials,
    evergreen: bool,
    season: Season,
    amount: f32,
) -> Materials {
    let (leaf, bark) = season_colours_for(
        materials.leaf_color,
        materials.bark_color,
        &materials.season_colors,
        season,
        amount,
        evergreen,
    );
    let mut tinted = materials.clone();
    tinted.leaf_color = leaf;
    tinted.bark_color = bark;
    tinted.snow = seasonal_snow(season, amount);
    tinted
}

/// A copy of the materials with the season's leaf colour, bark colour and
/// snow amount applied. The textures and the other material settings stay.
/// The palette overrides travel with the copy unchanged.
pub fn seasonal_materials(materials: &Materials, season: Season, amount: f32) -> Materials {
    let (leaf, bark) = season_colours(
        materials.leaf_color,
        materials.bark_color,
        &materials.season_colors,
        season,
        amount,
    );
    let mut tinted = materials.clone();
    tinted.leaf_color = leaf;
    tinted.bark_color = bark;
    tinted.snow = seasonal_snow(season, amount);
    tinted
}

/// The generator settings with the season's leaf density and snow weight
/// applied. The snow weight is the season's snow amount times the snow load
/// slider, so it is zero in summer and zero when the load is off.
pub fn seasonal_params(params: &TreeParams, season: Season, amount: f32) -> TreeParams {
    let mut adjusted = params.clone();
    adjusted.leaf_density =
        seasonal_leaf_density_for(params.leaf_density, season, amount, params.evergreen);
    adjusted.snow_weight = params.snow.weight(season, amount);
    adjusted
}

/// Snow cover on a surface from its normal and the snow amount: upward-facing
/// faces catch the most, sides and undersides stay clear. Shared by the shader
/// look, the software preview and the tests.
pub fn snow_cover(normal_y: f32, snow: f32) -> f32 {
    if !normal_y.is_finite() || !snow.is_finite() || snow <= 0.0 {
        return 0.0;
    }
    let up = normal_y.clamp(0.0, 1.0);
    let low = 0.20;
    let high = 0.85;
    let t = ((up - low) / (high - low)).clamp(0.0, 1.0);
    let curve = t * t * (3.0 - 2.0 * t);
    (curve * snow.clamp(0.0, 1.0) * 0.88).clamp(0.0, 1.0)
}

/// The sRGB colour of snow, used by the OBJ/glTF writers and the previews.
pub fn snow_color() -> [f32; 3] {
    [0.90, 0.93, 0.98]
}

/// Default seconds a season change takes to animate in the viewport.
pub fn default_blend_seconds() -> f32 {
    1.5
}

/// One look blended from two seasons by a 0..1 amount: the CPU reference of
/// the GPU season blend.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeasonBlendLook {
    pub leaf: [f32; 3],
    pub bark: [f32; 3],
    /// Fraction of the base leaves kept at the blend amount.
    pub leaf_density: f32,
    pub snow: f32,
}

/// The season blend the viewport shader receives in the wind uniform: the
/// settled look of `from` mixed into `to` (resolved at the season Amount
/// slider `to_amount`) by a 0..1 `amount`. The shader tints leaves and bark,
/// drops leaves and mixes snow per frame from it, so a season change never
/// rebuilds the mesh.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeasonBlend {
    pub from: Season,
    pub to: Season,
    /// Effective sRGB leaf colours of the two seasons, palette included.
    pub leaf_from: [f32; 3],
    pub leaf_to: [f32; 3],
    pub bark_from: [f32; 3],
    pub bark_to: [f32; 3],
    pub density_from: f32,
    pub density_to: f32,
    pub snow_from: f32,
    pub snow_to: f32,
    pub amount: f32,
}

impl SeasonBlend {
    /// A blend that is off: the viewport materials carry the settled season.
    pub fn off() -> Self {
        let look = Season::Summer.look();
        Self {
            from: Season::Summer,
            to: Season::Summer,
            leaf_from: [1.0; 3],
            leaf_to: [1.0; 3],
            bark_from: [1.0; 3],
            bark_to: [1.0; 3],
            density_from: look.leaf_density,
            density_to: look.leaf_density,
            snow_from: 0.0,
            snow_to: 0.0,
            amount: 1.0,
        }
    }

    /// The blend from season `from` to season `to` at `amount` for a
    /// deciduous plant.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        base_leaf: [f32; 3],
        base_bark: [f32; 3],
        palette: &SeasonPalette,
        from: Season,
        to: Season,
        to_amount: f32,
        amount: f32,
    ) -> Self {
        let (leaf_from, bark_from) = season_colours(base_leaf, base_bark, palette, from, 1.0);
        let (leaf_to, bark_to) = season_colours(base_leaf, base_bark, palette, to, to_amount);
        let from_look = from.look();
        let to_look = if to_amount.is_finite() {
            to.look_at(to_amount)
        } else {
            to.look()
        };
        Self {
            from,
            to,
            leaf_from,
            leaf_to,
            bark_from,
            bark_to,
            density_from: from_look.leaf_density.clamp(0.0, 1.0),
            density_to: to_look.leaf_density.clamp(0.0, 1.0),
            snow_from: from_look.snow.clamp(0.0, 1.0),
            snow_to: to_look.snow.clamp(0.0, 1.0),
            amount: if amount.is_finite() {
                amount.clamp(0.0, 1.0)
            } else {
                1.0
            },
        }
    }

    /// The blend amount, clamped 0 to 1.
    pub fn t(&self) -> f32 {
        if self.amount.is_finite() {
            self.amount.clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// True while the blend is part-way through and overrides the material
    /// colours, snow and leaf density in the shader.
    pub fn is_active(&self) -> bool {
        self.t() < 1.0 - 1e-4
    }

    /// The expected look at the current amount: the reference for the GPU
    /// blend. Leaf and bark colours mix in sRGB like `season_colours`; the
    /// leaf keep fraction and the snow mix linearly.
    pub fn look(&self) -> SeasonBlendLook {
        let t = self.t();
        SeasonBlendLook {
            leaf: clean_colour(lerp3(self.leaf_from, self.leaf_to, t)),
            bark: clean_colour(lerp3(self.bark_from, self.bark_to, t)),
            leaf_density: lerp(self.density_from, self.density_to, t).clamp(0.0, 1.0),
            snow: lerp(self.snow_from, self.snow_to, t).clamp(0.0, 1.0),
        }
    }
}

impl Default for SeasonBlend {
    fn default() -> Self {
        Self::off()
    }
}
