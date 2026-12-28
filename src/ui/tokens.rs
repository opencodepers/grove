//! Grove's own three-tier token system.
//!
//! * **Tier 1 — core scales** ([`Core`]): the full neutral ramp, the five
//!   semantic ramps (accent, success, warning, danger, info), radii, border
//!   widths, the 4 px spacing scale, z-layers, motion and elevation. This is the
//!   only place raw colour values exist.
//! * **Tier 2 — semantic tokens** ([`Semantic`]): surface, ink, border, focus
//!   ring, status and density roles. A theme picks a Tier 1 core and Tier 2 is
//!   derived from it by role, never by widget.
//! * **Tier 3 — component tokens** ([`Components`]): one token block per
//!   primitive (button, input, menu, tab, table, toast, ...), derived from
//!   Tier 2 only.
//!
//! Widget and primitive code reads Tier 3 (or Tier 2 for general layout) and
//! never writes a raw colour or a raw control size.

use eframe::egui::{self, Color32};

// ---- helpers ---------------------------------------------------------------

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Linear blend in sRGB: `t = 0` gives `a`, `t = 1` gives `b`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        f(a.r(), b.r()),
        f(a.g(), b.g()),
        f(a.b(), b.b()),
        f(a.a(), b.a()),
    )
}

/// The same colour with a new alpha.
pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

/// A colour from data bytes (material tints, canopy layers). This is data, not
/// a design token; it lives here so no widget module builds a colour itself.
pub fn rgb_bytes(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// A colour from a 0..1 data triple (a material colour preview).
pub fn rgb_unit(colour: [f32; 3]) -> Color32 {
    rgb_bytes(
        (colour[0].clamp(0.0, 1.0) * 255.0) as u8,
        (colour[1].clamp(0.0, 1.0) * 255.0) as u8,
        (colour[2].clamp(0.0, 1.0) * 255.0) as u8,
    )
}

/// WCAG 2 relative luminance.
pub fn luminance(color: Color32) -> f32 {
    fn channel(v: u8) -> f32 {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
}

/// WCAG 2 relative contrast ratio between two opaque colours.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

// ---- Tier 1: core scales ---------------------------------------------------

/// The two colour modes. Grove opens in dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    Light,
    #[default]
    Dark,
}

impl Mode {
    pub const ALL: [Mode; 2] = [Mode::Light, Mode::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Mode::Light => "Light",
            Mode::Dark => "Dark",
        }
    }

    pub fn is_dark(self) -> bool {
        self == Mode::Dark
    }
}

/// How tight the control scale is. Dense is Grove's workbench default;
/// comfortable is the larger reading scale.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    #[default]
    Dense,
    Comfortable,
}

impl Density {
    pub const ALL: [Density; 2] = [Density::Dense, Density::Comfortable];

    pub fn label(self) -> &'static str {
        match self {
            Density::Dense => "Dense",
            Density::Comfortable => "Comfortable",
        }
    }
}

/// Button variant style. Solid is the default Grove look.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum ButtonStyle {
    #[default]
    Solid,
    Outline,
    Soft,
}

impl ButtonStyle {
    pub const ALL: [ButtonStyle; 3] = [ButtonStyle::Solid, ButtonStyle::Outline, ButtonStyle::Soft];

    pub fn label(self) -> &'static str {
        match self {
            ButtonStyle::Solid => "Solid",
            ButtonStyle::Outline => "Outline",
            ButtonStyle::Soft => "Soft",
        }
    }
}

/// What a checkbox draws: a tick box (default) or a switch.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum ToggleStyle {
    #[default]
    Checkbox,
    Switch,
}

impl ToggleStyle {
    pub const ALL: [ToggleStyle; 2] = [ToggleStyle::Checkbox, ToggleStyle::Switch];

    pub fn label(self) -> &'static str {
        match self {
            ToggleStyle::Checkbox => "Checkbox",
            ToggleStyle::Switch => "Switch",
        }
    }
}

/// Tag and badge shape: soft tint, outline, or solid fill.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum TagStyle {
    #[default]
    Soft,
    Outline,
    Solid,
}

impl TagStyle {
    pub const ALL: [TagStyle; 3] = [TagStyle::Soft, TagStyle::Outline, TagStyle::Solid];

    pub fn label(self) -> &'static str {
        match self {
            TagStyle::Soft => "Soft",
            TagStyle::Outline => "Outline",
            TagStyle::Solid => "Solid",
        }
    }
}

/// Panel header look: flat bar, raised fill, or accent wash.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum PanelHeaderStyle {
    #[default]
    Flat,
    Filled,
    Accent,
}

impl PanelHeaderStyle {
    pub const ALL: [PanelHeaderStyle; 3] = [
        PanelHeaderStyle::Flat,
        PanelHeaderStyle::Filled,
        PanelHeaderStyle::Accent,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PanelHeaderStyle::Flat => "Flat",
            PanelHeaderStyle::Filled => "Filled",
            PanelHeaderStyle::Accent => "Accent",
        }
    }
}

/// The names of the thirteen steps in every ramp, light to dark.
pub const RAMP_STEPS: [&str; 13] = [
    "0", "50", "100", "200", "300", "400", "500", "600", "700", "800", "900", "950", "1000",
];

/// A complete colour ramp: 0 (lightest) to 1000 (darkest), with the usual
/// 50-step anchors in between.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramp {
    pub steps: [Color32; 13],
}

impl Ramp {
    pub const fn from_hex(hex: [u32; 13]) -> Self {
        let mut steps = [Color32::BLACK; 13];
        let mut i = 0;
        while i < 13 {
            steps[i] = rgb(hex[i]);
            i += 1;
        }
        Self { steps }
    }

    pub fn step(&self, index: usize) -> Color32 {
        self.steps[index.min(12)]
    }

    /// Look a step up by its name ("500", "950", ...).
    pub fn named(&self, step: &str) -> Option<Color32> {
        RAMP_STEPS
            .iter()
            .position(|name| *name == step)
            .map(|index| self.steps[index])
    }

    /// Every step as `(name, colour)` for the token tables and tests.
    pub fn tokens(&self, prefix: &str) -> Vec<(String, Color32)> {
        RAMP_STEPS
            .iter()
            .enumerate()
            .map(|(index, step)| (format!("{prefix}.{step}"), self.steps[index]))
            .collect()
    }
}

/// Step indices, so semantic code reads `neutral.steps[N_800]` rather than a
/// bare number.
pub const R0: usize = 0;
pub const R50: usize = 1;
pub const R100: usize = 2;
pub const R200: usize = 3;
pub const R300: usize = 4;
pub const R400: usize = 5;
pub const R500: usize = 6;
pub const R600: usize = 7;
pub const R700: usize = 8;
pub const R800: usize = 9;
pub const R900: usize = 10;
pub const R950: usize = 11;
pub const R1000: usize = 12;

// Light neutral ramp: paper to ink.
const NEUTRAL_LIGHT: [u32; 13] = [
    0xFFFFFF, 0xF5F5F5, 0xEAEAEA, 0xE1E1E1, 0xDDDDDD, 0xD5D5D5, 0xC4C4C4, 0xA8A8A8, 0x7A7A7A,
    0x616161, 0x505050, 0x222222, 0x0F0F0F,
];
// Dark neutral ramp: soft white to graphite.
const NEUTRAL_DARK: [u32; 13] = [
    0xFFFFFF, 0xEFEFEF, 0xD0D0D0, 0xB0B0B0, 0x9C9C9C, 0x8E8E8E, 0x5C5C5C, 0x454545, 0x3A3A3A,
    0x323232, 0x262626, 0x1D1D1D, 0x121212,
];
// GROVE accent: step 600 is the Grove fill #12805C, step 300 the on-dark
// #7CDDB4, step 700 the light-theme text green.
const ACCENT_RAMP: [u32; 13] = [
    0xF0FAF6, 0xD9F3EA, 0xB7E7D8, 0x9CE3D0, 0x7CDDB4, 0x3FA987, 0x1E9370, 0x12805C, 0x0F694B,
    0x0C553D, 0x0A4231, 0x073024, 0x051F17,
];
const SUCCESS_RAMP: [u32; 13] = [
    0xEAF7E6, 0xD2EECB, 0xADE2A2, 0x82D374, 0x6BD05C, 0x43A835, 0x33902A, 0x287A21, 0x1F651A,
    0x184F15, 0x123C10, 0x0C2A0B, 0x071A07,
];
const WARNING_RAMP: [u32; 13] = [
    0xFFFCF5, 0xFDF6E3, 0xFAEBC4, 0xF6DFA6, 0xEBC788, 0xD9A64E, 0xAF7418, 0x8F5E12, 0x754E06,
    0x5E3E05, 0x473003, 0x322202, 0x1F1501,
];
const DANGER_RAMP: [u32; 13] = [
    0xFEF2F2, 0xFCE0E1, 0xF9C7C9, 0xF5B0B3, 0xF0A0A4, 0xE05A60, 0xD7373F, 0xC9252D, 0xB81F27,
    0xA81A22, 0x8A141B, 0x6A0F14, 0x4A0A0E,
];
const INFO_RAMP: [u32; 13] = [
    0xECF4FF, 0xD6E8FF, 0xB8D8FF, 0x94C8FF, 0x6CB2FB, 0x3D96F2, 0x1473E6, 0x0F63C9, 0x0F5EC2,
    0x0D55AE, 0x0B4999, 0x083776, 0x052654,
];

/// Corner radii, in points. Tunnel-free: controls are rectangles with a small
/// radius; pills are the exception.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    pub none: f32,
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub pill: f32,
}

impl Radii {
    pub const fn new() -> Self {
        Self {
            none: 0.0,
            xs: 2.0,
            sm: 4.0,
            md: 6.0,
            lg: 8.0,
            pill: 999.0,
        }
    }

    pub fn tokens(self) -> Vec<(&'static str, f32)> {
        vec![
            ("radius.none", self.none),
            ("radius.xs", self.xs),
            ("radius.sm", self.sm),
            ("radius.md", self.md),
            ("radius.lg", self.lg),
            ("radius.pill", self.pill),
        ]
    }
}

impl Default for Radii {
    fn default() -> Self {
        Self::new()
    }
}

/// Border widths. A hairline is exactly one physical pixel at every DPI;
/// `thin` and `focus` are logical widths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderWidths {
    /// Logical width of a normal control outline.
    pub thin: f32,
    /// Logical width of the focus ring.
    pub focus: f32,
    /// Logical width of a panel divider.
    pub divider: f32,
    /// Logical width of a slider track.
    pub track: f32,
}

impl BorderWidths {
    pub const fn new() -> Self {
        Self {
            thin: 1.0,
            focus: 2.0,
            divider: 1.0,
            track: 4.0,
        }
    }

    /// One physical pixel, in logical points, at `pixels_per_point`.
    pub fn hairline(self, pixels_per_point: f32) -> f32 {
        1.0 / pixels_per_point.max(1.0)
    }

    /// Snap a logical coordinate to the physical pixel grid.
    pub fn snap(self, pixels_per_point: f32, value: f32) -> f32 {
        let ppp = pixels_per_point.max(1.0);
        (value * ppp).round() / ppp
    }

    /// Snap a centre line so an odd-width stroke lands on whole pixels.
    pub fn snap_center(self, pixels_per_point: f32, value: f32) -> f32 {
        let ppp = pixels_per_point.max(1.0);
        ((value * ppp).floor() + 0.5) / ppp
    }

    pub fn tokens(self) -> Vec<(&'static str, f32)> {
        vec![
            ("border.thin", self.thin),
            ("border.focus", self.focus),
            ("border.divider", self.divider),
            ("border.track", self.track),
        ]
    }
}

impl Default for BorderWidths {
    fn default() -> Self {
        Self::new()
    }
}

/// The 4 px spacing scale (with 2 px for hairline gaps).
pub mod space {
    pub const S0: f32 = 0.0;
    pub const S1: f32 = 2.0;
    pub const S2: f32 = 4.0;
    pub const S3: f32 = 8.0;
    pub const S4: f32 = 12.0;
    pub const S5: f32 = 16.0;
    pub const S6: f32 = 20.0;
    pub const S7: f32 = 24.0;
    pub const S8: f32 = 32.0;
    pub const S9: f32 = 40.0;
    pub const S10: f32 = 48.0;

    /// The scale as `(name, value)` pairs; every step above 2 px is a multiple
    /// of 4.
    pub const TOKENS: [(&str, f32); 11] = [
        ("space.0", S0),
        ("space.1", S1),
        ("space.2", S2),
        ("space.3", S3),
        ("space.4", S4),
        ("space.5", S5),
        ("space.6", S6),
        ("space.7", S7),
        ("space.8", S8),
        ("space.9", S9),
        ("space.10", S10),
    ];
}

/// Stacking layers, low to high. Overlay primitives map these onto egui
/// [`egui::Order`]s and addition order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZLayers {
    pub base: i32,
    pub panel: i32,
    pub flying: i32,
    pub drawer: i32,
    pub dropdown: i32,
    pub tooltip: i32,
    pub modal: i32,
    pub toast: i32,
}

impl ZLayers {
    pub const fn new() -> Self {
        Self {
            base: 0,
            panel: 10,
            flying: 20,
            drawer: 30,
            dropdown: 40,
            tooltip: 50,
            modal: 60,
            toast: 70,
        }
    }

    pub fn tokens(self) -> Vec<(&'static str, i32)> {
        vec![
            ("z.base", self.base),
            ("z.panel", self.panel),
            ("z.flying", self.flying),
            ("z.drawer", self.drawer),
            ("z.dropdown", self.dropdown),
            ("z.tooltip", self.tooltip),
            ("z.modal", self.modal),
            ("z.toast", self.toast),
        ]
    }

    /// The egui layer order a z-token lives in. egui has five fixed orders;
    /// the layers above `foreground` share it and sort by insertion.
    pub fn order(self, z: i32) -> egui::Order {
        if z >= self.tooltip {
            egui::Order::Tooltip
        } else if z >= self.flying {
            egui::Order::Foreground
        } else if z >= self.panel {
            egui::Order::Middle
        } else {
            egui::Order::Background
        }
    }
}

impl Default for ZLayers {
    fn default() -> Self {
        Self::new()
    }
}

/// A cubic Bézier curve in unit space, as CSS `cubic-bezier(x1, y1, x2, y2)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

impl Curve {
    pub const fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self { x1, y1, x2, y2 }
    }

    fn sample(t: f32, a: f32, b: f32) -> f32 {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    }

    fn slope(t: f32, a: f32, b: f32) -> f32 {
        let u = 1.0 - t;
        3.0 * u * u * a + 6.0 * u * t * (b - a) + 3.0 * t * t * (1.0 - b)
    }

    /// Evaluate the curve at time `t` (clamped to 0..=1).
    pub fn ease(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        if t == 0.0 || t == 1.0 {
            return t;
        }
        // Solve x(s) = t with Newton steps, falling back to bisection.
        let mut s = t;
        for _ in 0..8 {
            let x = Self::sample(s, self.x1, self.x2) - t;
            if x.abs() < 1e-5 {
                return Self::sample(s, self.y1, self.y2);
            }
            let d = Self::slope(s, self.x1, self.x2);
            if d.abs() < 1e-6 {
                break;
            }
            s = (s - x / d).clamp(0.0, 1.0);
        }
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        s = t;
        for _ in 0..24 {
            let x = Self::sample(s, self.x1, self.x2);
            if (x - t).abs() < 1e-5 {
                break;
            }
            if x < t {
                lo = s;
            } else {
                hi = s;
            }
            s = (lo + hi) * 0.5;
        }
        Self::sample(s, self.y1, self.y2)
    }
}

/// Durations in seconds and the motion curves every animation reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub instant: f32,
    pub fast: f32,
    pub base: f32,
    pub slow: f32,
    pub standard: Curve,
    pub decelerate: Curve,
    pub accelerate: Curve,
    pub linear: Curve,
}

impl Motion {
    pub const fn new() -> Self {
        Self {
            instant: 0.0,
            fast: 0.08,
            base: 0.14,
            slow: 0.24,
            standard: Curve::new(0.2, 0.0, 0.0, 1.0),
            decelerate: Curve::new(0.0, 0.0, 0.0, 1.0),
            accelerate: Curve::new(0.3, 0.0, 1.0, 1.0),
            linear: Curve::new(0.0, 0.0, 1.0, 1.0),
        }
    }

    /// A duration with the reduced-motion switch applied.
    pub fn duration(self, base: f32, reduced_motion: bool) -> f32 {
        if reduced_motion { self.instant } else { base }
    }

    pub fn tokens(self) -> Vec<(&'static str, f32)> {
        vec![
            ("motion.instant", self.instant),
            ("motion.fast", self.fast),
            ("motion.base", self.base),
            ("motion.slow", self.slow),
        ]
    }
}

impl Default for Motion {
    fn default() -> Self {
        Self::new()
    }
}

/// One elevation step: a drop shadow that lifts a surface off the one below.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElevationStep {
    pub offset_y: f32,
    pub blur: f32,
    pub spread: f32,
    pub alpha: f32,
}

/// The four elevation steps. Flat sits on the canvas; raised is a flying
/// panel or header; overlay is a menu or tooltip; modal is a dialog.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Elevations {
    pub flat: ElevationStep,
    pub raised: ElevationStep,
    pub overlay: ElevationStep,
    pub modal: ElevationStep,
}

impl Elevations {
    pub const fn new() -> Self {
        Self {
            flat: ElevationStep {
                offset_y: 0.0,
                blur: 0.0,
                spread: 0.0,
                alpha: 0.0,
            },
            raised: ElevationStep {
                offset_y: 1.0,
                blur: 3.0,
                spread: 0.0,
                alpha: 0.22,
            },
            overlay: ElevationStep {
                offset_y: 4.0,
                blur: 12.0,
                spread: 0.0,
                alpha: 0.30,
            },
            modal: ElevationStep {
                offset_y: 8.0,
                blur: 28.0,
                spread: 0.0,
                alpha: 0.40,
            },
        }
    }

    /// An egui shadow for `step`, in `shadow` colour.
    pub fn shadow(self, step: ElevationStep, shadow: Color32) -> egui::Shadow {
        egui::Shadow {
            offset: [0, step.offset_y.round() as i8],
            blur: step.blur.round() as u8,
            spread: step.spread.round() as u8,
            color: with_alpha(shadow, (step.alpha * 255.0).round() as u8),
        }
    }

    pub fn tokens(self) -> Vec<(&'static str, ElevationStep)> {
        vec![
            ("elevation.flat", self.flat),
            ("elevation.raised", self.raised),
            ("elevation.overlay", self.overlay),
            ("elevation.modal", self.modal),
        ]
    }
}

impl Default for Elevations {
    fn default() -> Self {
        Self::new()
    }
}

/// **Tier 1.** The core scales. `light()` and `dark()` are two complete cores;
/// a theme switch replaces this struct and every tier below is derived again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Core {
    pub mode: Mode,
    pub neutral: Ramp,
    pub accent: Ramp,
    pub success: Ramp,
    pub warning: Ramp,
    pub danger: Ramp,
    pub info: Ramp,
    pub radius: Radii,
    pub border: BorderWidths,
    pub z: ZLayers,
    pub motion: Motion,
    pub elevation: Elevations,
    /// Shadow colour used by every elevation step.
    pub shadow: Color32,
    /// Backdrop behind a modal dialog.
    pub scrim: Color32,
}

impl Core {
    pub fn for_mode(mode: Mode) -> Self {
        let neutral = match mode {
            Mode::Light => Ramp::from_hex(NEUTRAL_LIGHT),
            Mode::Dark => Ramp::from_hex(NEUTRAL_DARK),
        };
        let (shadow, scrim) = match mode {
            Mode::Light => (rgb(0x0F0F0F), rgb(0x1D1D1D)),
            Mode::Dark => (rgb(0x000000), rgb(0x000000)),
        };
        Self {
            mode,
            neutral,
            accent: Ramp::from_hex(ACCENT_RAMP),
            success: Ramp::from_hex(SUCCESS_RAMP),
            warning: Ramp::from_hex(WARNING_RAMP),
            danger: Ramp::from_hex(DANGER_RAMP),
            info: Ramp::from_hex(INFO_RAMP),
            radius: Radii::new(),
            border: BorderWidths::new(),
            z: ZLayers::new(),
            motion: Motion::new(),
            elevation: Elevations::new(),
            shadow,
            scrim,
        }
    }

    /// Every Tier 1 colour token with its name, for the token tables.
    pub fn colour_tokens(&self) -> Vec<(String, Color32)> {
        let mut out = Vec::new();
        out.extend(self.neutral.tokens("neutral"));
        out.extend(self.accent.tokens("accent"));
        out.extend(self.success.tokens("success"));
        out.extend(self.warning.tokens("warning"));
        out.extend(self.danger.tokens("danger"));
        out.extend(self.info.tokens("info"));
        out.push(("core.shadow".to_owned(), self.shadow));
        out.push(("core.scrim".to_owned(), self.scrim));
        out
    }

    /// Every Tier 1 dimension token with its name.
    pub fn scale_tokens(&self) -> Vec<(&'static str, f32)> {
        let mut out = Vec::new();
        out.extend(self.radius.tokens());
        out.extend(self.border.tokens());
        out.extend(space::TOKENS.iter().copied());
        out.extend(self.motion.tokens());
        for (name, step) in self.elevation.tokens() {
            out.push((name, step.blur));
        }
        out
    }
}

// ---- Tier 2: semantic tokens -----------------------------------------------

/// Surface roles, from the window behind everything to a pressed control.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surfaces {
    /// Window background behind panels.
    pub canvas: Color32,
    /// Panel background.
    pub panel: Color32,
    /// Surface that sits above a panel: headers and flying groups.
    pub raised: Color32,
    /// Recessed well: viewports and the background of fields.
    pub sunken: Color32,
    /// Menus, tooltips and floating overlays.
    pub overlay: Color32,
    /// Hover state for a row or a subtle target.
    pub hover: Color32,
    /// Pressed state for a row or a subtle target.
    pub press: Color32,
    /// Selected row or token background.
    pub selected: Color32,
}

impl Surfaces {
    pub fn tokens(self) -> Vec<(&'static str, Color32)> {
        vec![
            ("surface.canvas", self.canvas),
            ("surface.panel", self.panel),
            ("surface.raised", self.raised),
            ("surface.sunken", self.sunken),
            ("surface.overlay", self.overlay),
            ("surface.hover", self.hover),
            ("surface.press", self.press),
            ("surface.selected", self.selected),
        ]
    }

    /// The list of surfaces an ink token must be readable on.
    pub fn all(self) -> [(&'static str, Color32); 8] {
        [
            ("canvas", self.canvas),
            ("panel", self.panel),
            ("raised", self.raised),
            ("sunken", self.sunken),
            ("overlay", self.overlay),
            ("hover", self.hover),
            ("press", self.press),
            ("selected", self.selected),
        ]
    }
}

/// Text and icon roles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub primary: Color32,
    pub secondary: Color32,
    pub muted: Color32,
    pub disabled: Color32,
    pub on_accent: Color32,
    pub on_status: Color32,
    pub link: Color32,
}

impl Ink {
    /// The ink tokens that sit on ordinary surfaces (everything except
    /// `on_accent` and `on_status`, which sit on filled status colours).
    pub fn on_surfaces(self) -> [(&'static str, Color32); 5] {
        [
            ("primary", self.primary),
            ("secondary", self.secondary),
            ("muted", self.muted),
            ("disabled", self.disabled),
            ("link", self.link),
        ]
    }

    pub fn tokens(self) -> Vec<(&'static str, Color32)> {
        vec![
            ("ink.primary", self.primary),
            ("ink.secondary", self.secondary),
            ("ink.muted", self.muted),
            ("ink.disabled", self.disabled),
            ("ink.on_accent", self.on_accent),
            ("ink.on_status", self.on_status),
            ("ink.link", self.link),
        ]
    }
}

/// Outline roles. `strong` carries the 3:1 control outline contrast; `subtle`
/// is a divider; `default` is a resting border that is not the only signal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Borders {
    pub subtle: Color32,
    pub default: Color32,
    pub strong: Color32,
    pub focus: Color32,
}

impl Borders {
    pub fn tokens(self) -> Vec<(&'static str, Color32)> {
        vec![
            ("border.subtle", self.subtle),
            ("border.default", self.default),
            ("border.strong", self.strong),
            ("border.focus", self.focus),
        ]
    }
}

/// The focus ring: colour, width, gap to the control and radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusRing {
    pub color: Color32,
    pub width: f32,
    pub offset: f32,
    pub gap: Color32,
}

/// One status family: filled controls, text/icons on panels, and a soft wash
/// for badges and selected rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StatusRole {
    pub fill: Color32,
    pub hover: Color32,
    pub active: Color32,
    pub on: Color32,
    pub text: Color32,
    pub soft: Color32,
    pub border: Color32,
}

/// The five status families.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Status {
    pub accent: StatusRole,
    pub success: StatusRole,
    pub warning: StatusRole,
    pub danger: StatusRole,
    pub info: StatusRole,
}

impl Status {
    pub fn all(self) -> [(&'static str, StatusRole); 5] {
        [
            ("accent", self.accent),
            ("success", self.success),
            ("warning", self.warning),
            ("danger", self.danger),
            ("info", self.info),
        ]
    }
}

/// One density set: every size that changes between dense and comfortable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DensityScale {
    pub control_h: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub gap: f32,
    pub row_h: f32,
    pub table_row_h: f32,
    pub panel_pad: f32,
    pub label_col: f32,
    pub tab_h: f32,
    pub section_h: f32,
    pub icon: f32,
    pub toggle_w: f32,
    pub toggle_h: f32,
    pub thumb: f32,
    pub font_body: f32,
    pub font_micro: f32,
    pub stepper_w: f32,
    pub slider_track: f32,
    pub slider_thumb: f32,
    pub value_w: f32,
    pub menu_item_h: f32,
    pub toast_w: f32,
    pub checkbox: f32,
    pub radio: f32,
}

impl DensityScale {
    pub const fn dense() -> Self {
        Self {
            control_h: 22.0,
            pad_x: 6.0,
            pad_y: 2.0,
            gap: 4.0,
            row_h: 20.0,
            table_row_h: 20.0,
            panel_pad: 8.0,
            label_col: 84.0,
            tab_h: 26.0,
            section_h: 24.0,
            icon: 12.0,
            toggle_w: 24.0,
            toggle_h: 14.0,
            thumb: 10.0,
            font_body: 12.0,
            font_micro: 10.0,
            stepper_w: 14.0,
            slider_track: 4.0,
            slider_thumb: 10.0,
            value_w: 52.0,
            menu_item_h: 22.0,
            toast_w: 288.0,
            checkbox: 14.0,
            radio: 14.0,
        }
    }

    pub const fn comfortable() -> Self {
        Self {
            control_h: 28.0,
            pad_x: 10.0,
            pad_y: 4.0,
            gap: 8.0,
            row_h: 26.0,
            table_row_h: 26.0,
            panel_pad: 12.0,
            label_col: 104.0,
            tab_h: 32.0,
            section_h: 30.0,
            icon: 14.0,
            toggle_w: 32.0,
            toggle_h: 18.0,
            thumb: 14.0,
            font_body: 13.0,
            font_micro: 11.0,
            stepper_w: 18.0,
            slider_track: 4.0,
            slider_thumb: 12.0,
            value_w: 64.0,
            menu_item_h: 28.0,
            toast_w: 320.0,
            checkbox: 16.0,
            radio: 16.0,
        }
    }

    /// Every dimension in the set, by name.
    pub fn tokens(self, prefix: &str) -> Vec<(String, f32)> {
        vec![
            ("control_h", self.control_h),
            ("pad_x", self.pad_x),
            ("pad_y", self.pad_y),
            ("gap", self.gap),
            ("row_h", self.row_h),
            ("table_row_h", self.table_row_h),
            ("panel_pad", self.panel_pad),
            ("label_col", self.label_col),
            ("tab_h", self.tab_h),
            ("section_h", self.section_h),
            ("icon", self.icon),
            ("toggle_w", self.toggle_w),
            ("toggle_h", self.toggle_h),
            ("thumb", self.thumb),
            ("font_body", self.font_body),
            ("font_micro", self.font_micro),
            ("stepper_w", self.stepper_w),
            ("slider_track", self.slider_track),
            ("slider_thumb", self.slider_thumb),
            ("value_w", self.value_w),
            ("menu_item_h", self.menu_item_h),
            ("toast_w", self.toast_w),
            ("checkbox", self.checkbox),
            ("radio", self.radio),
        ]
        .into_iter()
        .map(|(name, value)| (format!("density.{prefix}.{name}"), value))
        .collect()
    }
}

/// Both density sets, as a Tier 2 token block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DensityTokens {
    pub dense: DensityScale,
    pub comfortable: DensityScale,
}

impl DensityTokens {
    pub const fn new() -> Self {
        Self {
            dense: DensityScale::dense(),
            comfortable: DensityScale::comfortable(),
        }
    }

    pub fn pick(self, density: Density) -> DensityScale {
        match density {
            Density::Dense => self.dense,
            Density::Comfortable => self.comfortable,
        }
    }

    pub fn tokens(self) -> Vec<(String, f32)> {
        let mut out = self.dense.tokens("dense");
        out.extend(self.comfortable.tokens("comfortable"));
        out
    }
}

impl Default for DensityTokens {
    fn default() -> Self {
        Self::new()
    }
}

/// **Tier 2.** Semantic roles derived from a [`Core`] only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Semantic {
    pub surface: Surfaces,
    pub ink: Ink,
    pub border: Borders,
    pub focus: FocusRing,
    pub status: Status,
    pub density: DensityTokens,
}

impl Semantic {
    pub fn derive(core: &Core) -> Self {
        let n = &core.neutral;
        let accent = &core.accent;
        let success = &core.success;
        let warning = &core.warning;
        let danger = &core.danger;
        let info = &core.info;
        let dark = core.mode.is_dark();

        let surface = match core.mode {
            Mode::Light => Surfaces {
                canvas: n.step(R200),
                panel: n.step(R50),
                raised: n.step(R0),
                sunken: n.step(R0),
                overlay: n.step(R0),
                hover: n.step(R100),
                press: n.step(R300),
                selected: mix(n.step(R50), accent.step(R600), 0.14),
            },
            Mode::Dark => Surfaces {
                canvas: n.step(R950),
                panel: n.step(R800),
                raised: n.step(R700),
                sunken: n.step(R900),
                overlay: mix(n.step(R800), n.step(R900), 0.5),
                hover: mix(n.step(R700), n.step(R600), 0.45),
                press: mix(n.step(R800), n.step(R900), 0.67),
                selected: mix(n.step(R800), accent.step(R600), 0.28),
            },
        };

        let ink = if dark {
            Ink {
                primary: n.step(R50),
                secondary: n.step(R100),
                muted: n.step(R200),
                disabled: n.step(R200),
                on_accent: n.step(R0),
                on_status: n.step(R0),
                link: accent.step(R300),
            }
        } else {
            Ink {
                primary: n.step(R950),
                secondary: n.step(R900),
                muted: n.step(R800),
                disabled: n.step(R800),
                on_accent: n.step(R0),
                on_status: n.step(R0),
                link: accent.step(R700),
            }
        };

        let focus_color = if dark {
            accent.step(R300)
        } else {
            accent.step(R700)
        };
        let border = Borders {
            subtle: if dark { n.step(R600) } else { n.step(R400) },
            default: if dark { n.step(R500) } else { n.step(R600) },
            strong: if dark { n.step(R400) } else { n.step(R700) },
            focus: focus_color,
        };
        let focus = FocusRing {
            color: focus_color,
            width: core.border.focus,
            offset: 1.0,
            gap: surface.panel,
        };

        // Each family starts from one filled step that carries white text at
        // AA, a darker hover and active step, a text step that reaches AA on
        // every surface, and a soft wash mixed into the panel for badges.
        let accent_fill = accent.step(R600);
        let success_fill = success.step(R600);
        let warning_fill = warning.step(R600);
        let danger_fill = if dark {
            danger.step(R500)
        } else {
            danger.step(R600)
        };
        let info_fill = info.step(R500);
        let status = Status {
            accent: StatusRole {
                fill: accent_fill,
                hover: accent.step(R700),
                active: accent.step(R800),
                on: ink.on_accent,
                text: if dark {
                    accent.step(R300)
                } else {
                    accent.step(R700)
                },
                soft: mix(surface.panel, accent_fill, if dark { 0.28 } else { 0.14 }),
                border: if dark {
                    accent.step(R500)
                } else {
                    accent.step(R600)
                },
            },
            success: StatusRole {
                fill: success_fill,
                hover: success.step(R700),
                active: success.step(R800),
                on: ink.on_status,
                text: if dark {
                    success.step(R300)
                } else {
                    success.step(R700)
                },
                soft: mix(surface.panel, success_fill, if dark { 0.24 } else { 0.14 }),
                border: if dark {
                    success.step(R500)
                } else {
                    success.step(R600)
                },
            },
            warning: StatusRole {
                fill: warning_fill,
                hover: warning.step(R700),
                active: warning.step(R800),
                on: ink.on_status,
                text: if dark {
                    warning.step(R300)
                } else {
                    warning.step(R700)
                },
                soft: if dark {
                    mix(surface.panel, warning_fill, 0.30)
                } else {
                    mix(surface.panel, warning.step(R300), 0.30)
                },
                border: warning.step(R500),
            },
            danger: StatusRole {
                fill: danger_fill,
                hover: if dark {
                    danger.step(R600)
                } else {
                    danger.step(R700)
                },
                active: if dark {
                    danger.step(R700)
                } else {
                    danger.step(R800)
                },
                on: ink.on_status,
                text: if dark {
                    danger.step(R300)
                } else {
                    danger.step(R700)
                },
                soft: mix(surface.panel, danger_fill, if dark { 0.26 } else { 0.14 }),
                border: if dark {
                    danger.step(R400)
                } else {
                    danger.step(R500)
                },
            },
            info: StatusRole {
                fill: info_fill,
                hover: info.step(R600),
                active: info.step(R700),
                on: ink.on_status,
                text: if dark {
                    info.step(R200)
                } else {
                    info.step(R700)
                },
                soft: mix(surface.panel, info_fill, if dark { 0.26 } else { 0.14 }),
                border: if dark {
                    info.step(R400)
                } else {
                    info.step(R500)
                },
            },
        };

        Self {
            surface,
            ink,
            border,
            focus,
            status,
            density: DensityTokens::new(),
        }
    }

    /// Every semantic colour token by name, for the tables and tests.
    pub fn colour_tokens(self) -> Vec<(String, Color32)> {
        let mut out: Vec<(String, Color32)> = Vec::new();
        for (name, color) in self.surface.tokens() {
            out.push((name.to_owned(), color));
        }
        for (name, color) in self.ink.tokens() {
            out.push((name.to_owned(), color));
        }
        for (name, color) in self.border.tokens() {
            out.push((name.to_owned(), color));
        }
        out.push(("focus.color".to_owned(), self.focus.color));
        out.push(("focus.gap".to_owned(), self.focus.gap));
        for (family, role) in self.status.all() {
            out.push((format!("status.{family}.fill"), role.fill));
            out.push((format!("status.{family}.hover"), role.hover));
            out.push((format!("status.{family}.active"), role.active));
            out.push((format!("status.{family}.on"), role.on));
            out.push((format!("status.{family}.text"), role.text));
            out.push((format!("status.{family}.soft"), role.soft));
            out.push((format!("status.{family}.border"), role.border));
        }
        out
    }

    pub fn scale_tokens(self) -> Vec<(String, f32)> {
        let mut out = vec![
            ("focus.width".to_owned(), self.focus.width),
            ("focus.offset".to_owned(), self.focus.offset),
        ];
        out.extend(self.density.tokens());
        out
    }
}

// ---- Tier 3: component tokens ----------------------------------------------

/// One button variant (primary fill, secondary outline, subtle, ghost).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonVariant {
    pub bg: Color32,
    pub hover: Color32,
    pub active: Color32,
    pub fg: Color32,
    pub border: Color32,
    pub border_hover: Color32,
}

/// Button tokens for every variant and state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonTokens {
    pub primary: ButtonVariant,
    pub secondary: ButtonVariant,
    pub subtle: ButtonVariant,
    pub ghost: ButtonVariant,
    pub danger: ButtonVariant,
    pub disabled_bg: Color32,
    pub disabled_fg: Color32,
    pub disabled_border: Color32,
    pub selected_bg: Color32,
    pub selected_fg: Color32,
    pub selected_border: Color32,
    pub radius: f32,
    pub height: f32,
    pub pad_x: f32,
    pub gap: f32,
}

/// Square icon button tokens (panel headers, transport, clear buttons).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IconButtonTokens {
    pub fg: Color32,
    pub fg_hover: Color32,
    pub fg_active: Color32,
    pub bg: Color32,
    pub bg_hover: Color32,
    pub bg_active: Color32,
    pub border_hover: Color32,
    pub disabled_fg: Color32,
    pub size: f32,
    pub icon: f32,
    pub radius: f32,
}

/// Toolbar toggle tokens: a labelled button that can stay on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarToggleTokens {
    pub on_bg: Color32,
    pub on_border: Color32,
    pub on_fg: Color32,
    pub off_bg: Color32,
    pub off_border: Color32,
    pub off_fg: Color32,
    pub hover_bg: Color32,
    pub hover_border: Color32,
    pub disabled_fg: Color32,
    pub radius: f32,
    pub height: f32,
    pub icon: f32,
    pub pad_x: f32,
    pub gap: f32,
}

/// Text and numeric input tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputTokens {
    pub bg: Color32,
    pub bg_hover: Color32,
    pub bg_focus: Color32,
    pub bg_disabled: Color32,
    pub bg_error: Color32,
    pub fg: Color32,
    pub fg_disabled: Color32,
    pub placeholder: Color32,
    pub selection: Color32,
    pub border: Color32,
    pub border_hover: Color32,
    pub border_focus: Color32,
    pub border_error: Color32,
    pub border_disabled: Color32,
    pub radius: f32,
    pub height: f32,
    pub pad_x: f32,
    pub gap: f32,
    pub stepper_w: f32,
    pub value_w: f32,
}

/// Dropdown menu, context menu and menu item tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuTokens {
    pub bg: Color32,
    pub border: Color32,
    pub fg: Color32,
    pub fg_disabled: Color32,
    pub shortcut_fg: Color32,
    pub hover_bg: Color32,
    pub hover_fg: Color32,
    pub checked_fg: Color32,
    pub separator: Color32,
    pub radius: f32,
    pub pad_y: f32,
    pub pad_x: f32,
    pub item_h: f32,
    pub gap: f32,
    pub min_width: f32,
    pub shadow: egui::Shadow,
}

/// Select and combobox tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectTokens {
    pub bg: Color32,
    pub fg: Color32,
    pub placeholder: Color32,
    pub border: Color32,
    pub chevron: Color32,
    pub option_bg: Color32,
    pub option_fg: Color32,
    pub option_hover_bg: Color32,
    pub option_selected_bg: Color32,
    pub option_selected_fg: Color32,
    pub option_h: f32,
    pub radius: f32,
    pub shadow: egui::Shadow,
}

/// Checkbox tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CheckboxTokens {
    pub box_size: f32,
    pub bg: Color32,
    pub bg_hover: Color32,
    pub border: Color32,
    pub border_hover: Color32,
    pub checked_bg: Color32,
    pub checked_hover: Color32,
    pub checked_fg: Color32,
    pub fg: Color32,
    pub fg_disabled: Color32,
    pub radius: f32,
    pub gap: f32,
}

/// Radio button tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadioTokens {
    pub size: f32,
    pub bg: Color32,
    pub border: Color32,
    pub border_hover: Color32,
    pub dot: Color32,
    pub selected_border: Color32,
    pub fg: Color32,
    pub gap: f32,
}

/// Switch tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchTokens {
    pub track_w: f32,
    pub track_h: f32,
    pub thumb: f32,
    pub off_bg: Color32,
    pub off_hover: Color32,
    pub off_border: Color32,
    pub on_bg: Color32,
    pub on_hover: Color32,
    pub thumb_fg: Color32,
    pub fg: Color32,
    pub gap: f32,
}

/// Slider and its value box tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderTokens {
    pub track_bg: Color32,
    pub track_fill: Color32,
    pub track_disabled: Color32,
    pub track_h: f32,
    pub thumb: f32,
    pub thumb_fg: Color32,
    pub thumb_border: Color32,
    pub thumb_hover_border: Color32,
    pub value_w: f32,
    pub gap: f32,
}

/// Segmented control tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentedTokens {
    pub container_bg: Color32,
    pub container_border: Color32,
    pub item_fg: Color32,
    pub item_hover_bg: Color32,
    pub selected_bg: Color32,
    pub selected_fg: Color32,
    pub selected_border: Color32,
    pub radius: f32,
    pub pad: f32,
    pub gap: f32,
}

/// Colour and gradient field tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorTokens {
    pub swatch_w: f32,
    pub swatch_h: f32,
    pub swatch_radius: f32,
    pub swatch_border: Color32,
    pub swatch_border_hover: Color32,
    pub checker_a: Color32,
    pub checker_b: Color32,
    pub popup_bg: Color32,
    pub popup_border: Color32,
    pub popup_radius: f32,
    pub popup_shadow: egui::Shadow,
    pub popup_w: f32,
    pub gradient_stop: f32,
    pub gradient_handle: Color32,
    pub gradient_handle_border: Color32,
    pub gradient_handle_selected: Color32,
    pub gradient_track: f32,
    pub hex_w: f32,
}

/// Tab bar tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabTokens {
    pub strip_bg: Color32,
    pub strip_border: Color32,
    pub fg: Color32,
    pub fg_hover: Color32,
    pub fg_selected: Color32,
    pub fg_disabled: Color32,
    pub hover_bg: Color32,
    pub selected_bg: Color32,
    pub indicator: Color32,
    pub height: f32,
    pub pad_x: f32,
    pub radius: f32,
    pub gap: f32,
}

/// Table tokens: sortable headers, rules, stripes and row selection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableTokens {
    pub bg: Color32,
    pub header_bg: Color32,
    pub header_fg: Color32,
    pub header_fg_sorted: Color32,
    pub row_bg: Color32,
    pub row_alt_bg: Color32,
    pub row_hover_bg: Color32,
    pub row_selected_bg: Color32,
    pub row_selected_fg: Color32,
    pub row_fg: Color32,
    pub rule: Color32,
    pub rule_strong: Color32,
    pub resize_handle: Color32,
    pub resize_handle_hover: Color32,
    pub header_h: f32,
    pub row_h: f32,
    pub cell_pad_x: f32,
    pub resize_hit: f32,
    pub min_col_w: f32,
}

/// Property grid tokens: label column, value column and gutters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropertyTokens {
    pub label_fg: Color32,
    pub label_fg_required: Color32,
    pub value_fg: Color32,
    pub unit_fg: Color32,
    pub label_col: f32,
    pub gutter: f32,
    pub row_gap: f32,
}

/// Badge and status pill tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BadgeTokens {
    pub neutral_bg: Color32,
    pub neutral_fg: Color32,
    pub neutral_border: Color32,
    pub accent_bg: Color32,
    pub accent_fg: Color32,
    pub accent_border: Color32,
    pub success_bg: Color32,
    pub success_fg: Color32,
    pub success_border: Color32,
    pub warning_bg: Color32,
    pub warning_fg: Color32,
    pub warning_border: Color32,
    pub danger_bg: Color32,
    pub danger_fg: Color32,
    pub danger_border: Color32,
    pub info_bg: Color32,
    pub info_fg: Color32,
    pub info_border: Color32,
    pub height: f32,
    pub pad_x: f32,
    pub gap: f32,
    pub dot: f32,
    pub radius: f32,
}

/// Tooltip tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooltipTokens {
    pub bg: Color32,
    pub fg: Color32,
    pub border: Color32,
    pub radius: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub shadow: egui::Shadow,
    pub max_width: f32,
}

/// Toast tokens, including the accent strip for each level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToastTokens {
    pub bg: Color32,
    pub fg: Color32,
    pub title_fg: Color32,
    pub border: Color32,
    pub info: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub radius: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub gap: f32,
    pub width: f32,
    pub shadow: egui::Shadow,
    pub close_bg_hover: Color32,
}

/// Modal dialog and confirm-dialog tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DialogTokens {
    pub scrim: Color32,
    pub bg: Color32,
    pub fg: Color32,
    pub title_fg: Color32,
    pub border: Color32,
    pub radius: f32,
    pub shadow: egui::Shadow,
    pub pad: f32,
    pub gap: f32,
    pub header_h: f32,
    pub footer_h: f32,
    pub min_width: f32,
    pub max_width: f32,
}

/// Split pane handle tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitTokens {
    pub handle: Color32,
    pub handle_hover: Color32,
    pub handle_active: Color32,
    pub grip: Color32,
    pub grip_active: Color32,
    pub hit: f32,
    pub line: f32,
    pub grip_long: f32,
    pub radius: f32,
}

/// Edge drawer tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawerTokens {
    pub bg: Color32,
    pub title_bg: Color32,
    pub fg: Color32,
    pub title_fg: Color32,
    pub border: Color32,
    pub shadow: egui::Shadow,
    pub width: f32,
    pub pad: f32,
    pub header_h: f32,
    pub radius: f32,
}

/// Flying panel (a non-modal floating window) tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlyingTokens {
    pub bg: Color32,
    pub title_bg: Color32,
    pub title_fg: Color32,
    pub border: Color32,
    pub title_border: Color32,
    pub shadow: egui::Shadow,
    pub radius: f32,
    pub title_h: f32,
    pub pad: f32,
    pub title_pad_x: f32,
}

/// Empty state tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmptyTokens {
    pub fg: Color32,
    pub title_fg: Color32,
    pub icon: Color32,
    pub pad: f32,
    pub gap: f32,
    pub icon_size: f32,
}

/// Loading state tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoadingTokens {
    pub track: Color32,
    pub arc: Color32,
    pub fg: Color32,
    pub size: f32,
    pub stroke: f32,
    pub gap: f32,
}

/// Scrollbar tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollbarTokens {
    pub track: Color32,
    pub thumb: Color32,
    pub thumb_hover: Color32,
    pub width: f32,
    pub radius: f32,
}

/// Viewport overlay and data-visualisation tokens: the colours painted over
/// or for scene data rather than interface chrome.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewportTokens {
    pub plate_bg: Color32,
    pub plate_border: Color32,
    pub plate_fg: Color32,
    pub plate_muted: Color32,
    pub brush_ring: Color32,
    pub brush_edge: Color32,
    pub axis_x: Color32,
    pub axis_y: Color32,
    pub axis_z: Color32,
    pub heat_low: Color32,
    pub heat_high: Color32,
    pub heat_bg: Color32,
    pub data_low: Color32,
    pub data_high: Color32,
    pub checker_a: Color32,
    pub checker_b: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub highlight: Color32,
}

/// Spacing shared by the workspace chrome and the workbench screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarTokens {
    /// Gap between icon cells and controls in a toolbar, a top bar or a row.
    pub gap: f32,
    /// Equal padding on all sides of a pane, its header and a control group.
    pub pad: f32,
    /// Height of one list row; the table row uses the same density height.
    pub row: f32,
}

/// Panel header bar tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelHeaderTokens {
    pub bg: Color32,
    pub fg: Color32,
    pub icon: Color32,
    pub border: Color32,
}

/// **Tier 3.** Component-scoped tokens, derived from [`Semantic`] only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Components {
    pub button: ButtonTokens,
    pub icon_button: IconButtonTokens,
    pub toggle: ToolbarToggleTokens,
    pub input: InputTokens,
    pub menu: MenuTokens,
    pub select: SelectTokens,
    pub checkbox: CheckboxTokens,
    pub radio: RadioTokens,
    pub switch: SwitchTokens,
    pub slider: SliderTokens,
    pub segmented: SegmentedTokens,
    pub color: ColorTokens,
    pub tabs: TabTokens,
    pub table: TableTokens,
    pub property: PropertyTokens,
    pub badge: BadgeTokens,
    pub tooltip: TooltipTokens,
    pub toast: ToastTokens,
    pub dialog: DialogTokens,
    pub split: SplitTokens,
    pub drawer: DrawerTokens,
    pub flying: FlyingTokens,
    pub empty: EmptyTokens,
    pub loading: LoadingTokens,
    pub scrollbar: ScrollbarTokens,
    pub viewport: ViewportTokens,
    pub toolbar: ToolbarTokens,
    /// User-selected variant styles. The defaults keep the base Grove look.
    pub button_style: ButtonStyle,
    pub toggle_style: ToggleStyle,
    pub tag_style: TagStyle,
    pub panel_header_style: PanelHeaderStyle,
    /// The panel header bar colours, derived from the active semantic tokens.
    pub panel_header: PanelHeaderTokens,
}

impl Components {
    pub fn derive(core: &Core, semantic: &Semantic, density: Density) -> Self {
        let s = &semantic.surface;
        let i = &semantic.ink;
        let b = &semantic.border;
        let st = &semantic.status;
        let r = &core.radius;
        let d = semantic.density.pick(density);
        let dark = core.mode.is_dark();
        let shadow_overlay = core.elevation.shadow(core.elevation.overlay, core.shadow);
        let shadow_modal = core.elevation.shadow(core.elevation.modal, core.shadow);

        let button = ButtonTokens {
            primary: ButtonVariant {
                bg: st.accent.fill,
                hover: st.accent.hover,
                active: st.accent.active,
                fg: st.accent.on,
                border: st.accent.fill,
                border_hover: st.accent.hover,
            },
            secondary: ButtonVariant {
                bg: s.raised,
                hover: s.hover,
                active: s.press,
                fg: i.primary,
                border: b.strong,
                border_hover: i.secondary,
            },
            subtle: ButtonVariant {
                bg: mix(s.panel, s.raised, 0.5),
                hover: s.hover,
                active: s.press,
                fg: i.primary,
                border: b.subtle,
                border_hover: b.default,
            },
            ghost: ButtonVariant {
                bg: Color32::TRANSPARENT,
                hover: s.hover,
                active: s.press,
                fg: i.secondary,
                border: Color32::TRANSPARENT,
                border_hover: b.subtle,
            },
            danger: ButtonVariant {
                bg: st.danger.fill,
                hover: st.danger.hover,
                active: st.danger.active,
                fg: st.danger.on,
                border: st.danger.fill,
                border_hover: st.danger.hover,
            },
            disabled_bg: s.sunken,
            disabled_fg: i.disabled,
            disabled_border: b.subtle,
            selected_bg: st.accent.fill,
            selected_fg: st.accent.on,
            selected_border: st.accent.fill,
            radius: r.sm,
            height: d.control_h,
            pad_x: d.pad_x,
            gap: d.gap,
        };

        let icon_button = IconButtonTokens {
            fg: i.secondary,
            fg_hover: i.primary,
            fg_active: i.primary,
            bg: Color32::TRANSPARENT,
            bg_hover: s.hover,
            bg_active: s.press,
            border_hover: b.default,
            disabled_fg: i.disabled,
            size: d.control_h,
            icon: d.icon,
            radius: r.sm,
        };

        let toggle = ToolbarToggleTokens {
            on_bg: st.accent.soft,
            on_border: st.accent.fill,
            on_fg: i.primary,
            off_bg: s.raised,
            off_border: b.default,
            off_fg: i.secondary,
            hover_bg: s.hover,
            hover_border: b.strong,
            disabled_fg: i.disabled,
            radius: r.md,
            height: d.control_h,
            icon: d.icon,
            // A toggle cell is an icon cell: one 4 px step on each side and
            // one between the icon and its label.
            pad_x: space::S2,
            gap: space::S2,
        };

        let input = InputTokens {
            bg: s.sunken,
            bg_hover: if dark {
                mix(s.sunken, s.raised, 0.35)
            } else {
                s.sunken
            },
            bg_focus: s.sunken,
            bg_disabled: mix(s.sunken, s.panel, 0.5),
            bg_error: mix(s.sunken, st.danger.fill, if dark { 0.16 } else { 0.06 }),
            fg: i.primary,
            fg_disabled: i.disabled,
            placeholder: i.muted,
            selection: st.accent.soft,
            border: b.default,
            border_hover: b.strong,
            border_focus: b.focus,
            border_error: st.danger.fill,
            border_disabled: b.subtle,
            radius: r.sm,
            height: d.control_h,
            pad_x: d.pad_x,
            gap: d.gap,
            stepper_w: d.stepper_w,
            value_w: d.value_w,
        };

        let menu = MenuTokens {
            bg: s.overlay,
            border: b.strong,
            fg: i.primary,
            fg_disabled: i.disabled,
            shortcut_fg: i.muted,
            hover_bg: s.selected,
            hover_fg: i.primary,
            checked_fg: st.accent.text,
            separator: b.subtle,
            radius: r.md,
            pad_y: space::S2,
            pad_x: space::S2,
            item_h: d.menu_item_h,
            gap: space::S2,
            min_width: 168.0,
            shadow: shadow_overlay,
        };

        let select = SelectTokens {
            bg: s.sunken,
            fg: i.primary,
            placeholder: i.muted,
            border: b.default,
            chevron: i.secondary,
            option_bg: s.overlay,
            option_fg: i.primary,
            option_hover_bg: s.selected,
            option_selected_bg: st.accent.soft,
            option_selected_fg: i.primary,
            option_h: d.menu_item_h,
            radius: r.md,
            shadow: shadow_overlay,
        };

        let checkbox = CheckboxTokens {
            box_size: d.checkbox,
            bg: s.sunken,
            bg_hover: s.hover,
            border: b.strong,
            border_hover: i.secondary,
            checked_bg: st.accent.fill,
            checked_hover: st.accent.hover,
            checked_fg: st.accent.on,
            fg: i.primary,
            fg_disabled: i.disabled,
            radius: r.xs,
            gap: space::S2 + 2.0,
        };

        let radio = RadioTokens {
            size: d.radio,
            bg: s.sunken,
            border: b.strong,
            border_hover: i.secondary,
            dot: st.accent.text,
            selected_border: st.accent.fill,
            fg: i.primary,
            gap: space::S2 + 2.0,
        };

        let switch = SwitchTokens {
            track_w: d.toggle_w,
            track_h: d.toggle_h,
            thumb: d.thumb,
            off_bg: if dark { s.sunken } else { s.press },
            off_hover: if dark { s.press } else { b.subtle },
            off_border: b.strong,
            on_bg: st.accent.fill,
            on_hover: st.accent.hover,
            thumb_fg: i.on_accent,
            fg: i.primary,
            gap: space::S2 + 2.0,
        };

        let slider = SliderTokens {
            track_bg: if dark { s.sunken } else { s.press },
            track_fill: st.accent.fill,
            track_disabled: b.subtle,
            track_h: d.slider_track,
            thumb: d.slider_thumb,
            thumb_fg: if dark { i.primary } else { s.raised },
            thumb_border: b.strong,
            thumb_hover_border: b.focus,
            value_w: d.value_w,
            gap: space::S2,
        };

        let segmented = SegmentedTokens {
            container_bg: s.sunken,
            container_border: b.default,
            item_fg: i.secondary,
            item_hover_bg: s.hover,
            selected_bg: s.overlay,
            selected_fg: i.primary,
            selected_border: b.strong,
            radius: r.sm,
            pad: space::S1,
            gap: space::S1,
        };

        let color = ColorTokens {
            swatch_w: d.control_h + 8.0,
            swatch_h: d.control_h,
            swatch_radius: r.sm,
            swatch_border: b.strong,
            swatch_border_hover: b.focus,
            checker_a: if dark { s.hover } else { s.press },
            checker_b: s.panel,
            popup_bg: s.overlay,
            popup_border: b.strong,
            popup_radius: r.md,
            popup_shadow: shadow_overlay,
            popup_w: 208.0,
            gradient_stop: 12.0,
            gradient_handle: s.overlay,
            gradient_handle_border: b.strong,
            gradient_handle_selected: st.accent.text,
            gradient_track: 14.0,
            hex_w: 64.0,
        };

        let tabs = TabTokens {
            strip_bg: s.panel,
            strip_border: b.subtle,
            fg: i.secondary,
            fg_hover: i.primary,
            fg_selected: i.primary,
            fg_disabled: i.disabled,
            hover_bg: s.hover,
            selected_bg: s.raised,
            indicator: st.accent.fill,
            height: d.tab_h,
            pad_x: space::S3,
            radius: r.sm,
            gap: space::S1,
        };

        let table = TableTokens {
            bg: s.panel,
            header_bg: s.raised,
            header_fg: i.secondary,
            header_fg_sorted: i.primary,
            row_bg: s.panel,
            row_alt_bg: if dark {
                mix(s.panel, s.raised, 0.45)
            } else {
                mix(s.panel, s.raised, 0.8)
            },
            row_hover_bg: s.hover,
            row_selected_bg: s.selected,
            row_selected_fg: i.primary,
            row_fg: i.primary,
            rule: b.subtle,
            rule_strong: b.default,
            resize_handle: b.subtle,
            resize_handle_hover: b.focus,
            header_h: d.section_h,
            row_h: d.table_row_h,
            cell_pad_x: space::S3,
            resize_hit: 6.0,
            min_col_w: 36.0,
        };

        let property = PropertyTokens {
            label_fg: i.secondary,
            label_fg_required: st.accent.text,
            value_fg: i.primary,
            unit_fg: i.muted,
            label_col: d.label_col,
            gutter: space::S3,
            row_gap: space::S1,
        };

        let badge = BadgeTokens {
            neutral_bg: mix(s.panel, s.raised, 0.6),
            neutral_fg: i.secondary,
            neutral_border: b.subtle,
            accent_bg: st.accent.soft,
            accent_fg: st.accent.text,
            accent_border: st.accent.border,
            success_bg: st.success.soft,
            success_fg: st.success.text,
            success_border: st.success.border,
            warning_bg: st.warning.soft,
            warning_fg: st.warning.text,
            warning_border: st.warning.border,
            danger_bg: st.danger.soft,
            danger_fg: st.danger.text,
            danger_border: st.danger.border,
            info_bg: st.info.soft,
            info_fg: st.info.text,
            info_border: st.info.border,
            height: d.row_h - 2.0,
            pad_x: space::S2 + 2.0,
            gap: space::S1 + 2.0,
            dot: 6.0,
            radius: r.pill,
        };

        let tooltip = TooltipTokens {
            bg: s.overlay,
            fg: i.primary,
            border: b.strong,
            radius: r.md,
            pad_x: space::S3,
            pad_y: space::S2 + 2.0,
            shadow: shadow_overlay,
            max_width: 260.0,
        };

        let toast = ToastTokens {
            bg: s.overlay,
            fg: i.primary,
            title_fg: i.primary,
            border: b.strong,
            info: st.info.text,
            success: st.success.text,
            warning: st.warning.text,
            danger: st.danger.text,
            radius: r.md,
            pad_x: space::S4,
            pad_y: space::S3,
            gap: space::S3,
            width: d.toast_w,
            shadow: shadow_overlay,
            close_bg_hover: s.hover,
        };

        let dialog = DialogTokens {
            scrim: with_alpha(core.scrim, if dark { 150 } else { 90 }),
            bg: s.overlay,
            fg: i.primary,
            title_fg: i.primary,
            border: b.strong,
            radius: r.lg,
            shadow: shadow_modal,
            pad: space::S5,
            gap: space::S3,
            header_h: d.section_h + 4.0,
            footer_h: d.control_h + space::S3 * 2.0,
            min_width: 320.0,
            max_width: 520.0,
        };

        let split = SplitTokens {
            handle: s.panel,
            handle_hover: st.accent.soft,
            handle_active: st.accent.soft,
            grip: b.default,
            grip_active: st.accent.text,
            hit: space::S3,
            line: core.border.thin,
            grip_long: space::S6,
            radius: r.xs,
        };

        let drawer = DrawerTokens {
            bg: s.panel,
            title_bg: s.raised,
            fg: i.primary,
            title_fg: i.primary,
            border: b.subtle,
            shadow: shadow_overlay,
            width: 300.0,
            pad: space::S4,
            header_h: d.section_h + 4.0,
            radius: r.none,
        };

        let flying = FlyingTokens {
            bg: s.panel,
            title_bg: s.raised,
            title_fg: i.primary,
            border: b.strong,
            title_border: b.subtle,
            shadow: shadow_overlay,
            radius: r.md,
            title_h: d.section_h,
            pad: space::S4,
            title_pad_x: space::S3,
        };

        let empty = EmptyTokens {
            fg: i.muted,
            title_fg: i.primary,
            icon: i.muted,
            pad: space::S6,
            gap: space::S2,
            icon_size: d.icon * 2.0,
        };

        let loading = LoadingTokens {
            track: b.subtle,
            arc: st.accent.fill,
            fg: i.secondary,
            size: d.icon + 4.0,
            stroke: 2.0,
            gap: space::S2 + 2.0,
        };

        let scrollbar = ScrollbarTokens {
            track: Color32::TRANSPARENT,
            thumb: if dark {
                mix(s.panel, b.strong, 0.55)
            } else {
                mix(s.panel, b.strong, 0.45)
            },
            thumb_hover: b.strong,
            width: 8.0,
            radius: r.sm,
        };

        let viewport = ViewportTokens {
            plate_bg: with_alpha(s.overlay, if dark { 236 } else { 240 }),
            plate_border: b.subtle,
            plate_fg: i.primary,
            plate_muted: i.muted,
            brush_ring: st.warning.text,
            brush_edge: st.warning.fill,
            axis_x: st.danger.fill,
            axis_y: st.success.fill,
            axis_z: st.info.fill,
            heat_low: st.danger.fill,
            heat_high: st.success.fill,
            heat_bg: s.sunken,
            data_low: st.warning.fill,
            data_high: st.success.fill,
            checker_a: if dark { s.raised } else { s.press },
            checker_b: s.panel,
            accent: st.accent.fill,
            accent_soft: st.accent.soft,
            highlight: st.warning.text,
        };

        // One spacing scale for every toolbar, top bar, pane pad and list
        // row: the density scale's gap, pane pad and row height.
        let toolbar = ToolbarTokens {
            gap: d.gap,
            pad: d.panel_pad,
            row: d.row_h,
        };

        let panel_header = match PanelHeaderStyle::default() {
            PanelHeaderStyle::Flat => PanelHeaderTokens {
                bg: s.raised,
                fg: i.primary,
                icon: i.secondary,
                border: b.subtle,
            },
            PanelHeaderStyle::Filled => PanelHeaderTokens {
                bg: s.hover,
                fg: i.primary,
                icon: i.primary,
                border: b.default,
            },
            PanelHeaderStyle::Accent => PanelHeaderTokens {
                bg: st.accent.soft,
                fg: st.accent.text,
                icon: st.accent.text,
                border: st.accent.fill,
            },
        };

        Self {
            button,
            icon_button,
            toggle,
            input,
            menu,
            select,
            checkbox,
            radio,
            switch,
            slider,
            segmented,
            color,
            tabs,
            table,
            property,
            badge,
            tooltip,
            toast,
            dialog,
            split,
            drawer,
            flying,
            empty,
            loading,
            scrollbar,
            viewport,
            toolbar,
            button_style: ButtonStyle::default(),
            toggle_style: ToggleStyle::default(),
            tag_style: TagStyle::default(),
            panel_header_style: PanelHeaderStyle::default(),
            panel_header,
        }
    }
}

// ---- user overrides --------------------------------------------------------

/// User settings applied on top of a base theme. Every field is optional:
/// `None` keeps the token default.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overrides {
    pub accent: Option<Color32>,
    pub success: Option<Color32>,
    pub warning: Option<Color32>,
    pub danger: Option<Color32>,
    pub info: Option<Color32>,
    pub toolbar_gap: Option<f32>,
    pub toolbar_pad: Option<f32>,
    pub row_height: Option<f32>,
    pub control_height: Option<f32>,
    pub radius: Option<f32>,
    pub border_weight: Option<f32>,
    pub button_style: Option<ButtonStyle>,
    pub toggle_style: Option<ToggleStyle>,
    pub tag_style: Option<TagStyle>,
    pub panel_header_style: Option<PanelHeaderStyle>,
}

impl Overrides {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// Build a 13-step ramp from one chosen colour. Step 600 is the fill and
/// carries white text at WCAG AA; lighter and darker steps fan out from it.
fn ramp_from_base(base: Color32) -> Ramp {
    // Keep the chosen colour when white text already passes; otherwise darken
    // the colour (not the text) until it does.
    let fill = ensure_contrast(base, Color32::WHITE, 4.5);
    let mut steps = [fill; 13];
    // Step 600 is `R600` (index 7): seven lighter steps, then five darker.
    let lighter = [0.95, 0.88, 0.74, 0.56, 0.36, 0.17, 0.06];
    for (index, t) in lighter.iter().enumerate() {
        steps[index] = mix(fill, Color32::WHITE, *t);
    }
    // Index 7 (R600) stays the fill itself.
    let darker = [0.12, 0.24, 0.36, 0.48, 0.60];
    for (index, t) in darker.iter().enumerate() {
        steps[8 + index] = mix(fill, Color32::from_rgb(0x0F, 0x0F, 0x0F), *t);
    }
    Ramp { steps }
}

/// Move `fg` toward black or white until it reaches `ratio` against `bg`.
fn ensure_contrast(fg: Color32, bg: Color32, ratio: f32) -> Color32 {
    if contrast(fg, bg) >= ratio {
        return fg;
    }
    let dark = Color32::from_rgb(0x0F, 0x0F, 0x0F);
    let light = Color32::WHITE;
    let target = if contrast(dark, bg) >= contrast(light, bg) {
        dark
    } else {
        light
    };
    if contrast(target, bg) < ratio {
        return target;
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..18 {
        let mid = (lo + hi) * 0.5;
        if contrast(mix(fg, target, mid), bg) >= ratio {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    mix(fg, target, hi)
}

/// Keep a status family readable after a colour override: white text on the
/// fills and readable text on the panel and on the soft badge wash.
fn guard_status(role: &mut StatusRole, panel: Color32, dark: bool) {
    role.fill = ensure_contrast(role.fill, role.on, 4.5);
    role.hover = ensure_contrast(role.hover, role.on, 4.5);
    role.active = ensure_contrast(role.active, role.on, 4.5);
    role.soft = mix(panel, role.fill, if dark { 0.28 } else { 0.14 });
    role.text = ensure_contrast(role.text, panel, 4.5);
    role.text = ensure_contrast(role.text, role.soft, 4.5);
}

/// Restyle the Primary and Danger buttons for the Outline and Soft looks.
fn apply_button_style(button: &mut ButtonTokens, style: ButtonStyle, semantic: &Semantic) {
    let accent = &semantic.status.accent;
    let danger = &semantic.status.danger;
    match style {
        ButtonStyle::Solid => {}
        ButtonStyle::Outline => {
            button.primary = ButtonVariant {
                bg: Color32::TRANSPARENT,
                hover: accent.soft,
                active: accent.soft,
                fg: accent.text,
                border: accent.border,
                border_hover: accent.fill,
            };
            button.danger = ButtonVariant {
                bg: Color32::TRANSPARENT,
                hover: danger.soft,
                active: danger.soft,
                fg: danger.text,
                border: danger.border,
                border_hover: danger.fill,
            };
        }
        ButtonStyle::Soft => {
            button.primary = ButtonVariant {
                bg: accent.soft,
                hover: mix(accent.soft, accent.fill, 0.20),
                active: mix(accent.soft, accent.fill, 0.32),
                fg: accent.text,
                border: accent.border,
                border_hover: accent.fill,
            };
            button.danger = ButtonVariant {
                bg: danger.soft,
                hover: mix(danger.soft, danger.fill, 0.20),
                active: mix(danger.soft, danger.fill, 0.32),
                fg: danger.text,
                border: danger.border,
                border_hover: danger.fill,
            };
        }
    }
}

fn panel_header_tokens(style: PanelHeaderStyle, semantic: &Semantic) -> PanelHeaderTokens {
    match style {
        PanelHeaderStyle::Flat => PanelHeaderTokens {
            bg: semantic.surface.raised,
            fg: semantic.ink.primary,
            icon: semantic.ink.secondary,
            border: semantic.border.subtle,
        },
        PanelHeaderStyle::Filled => PanelHeaderTokens {
            bg: semantic.surface.hover,
            fg: semantic.ink.primary,
            icon: semantic.ink.primary,
            border: semantic.border.default,
        },
        PanelHeaderStyle::Accent => PanelHeaderTokens {
            bg: semantic.status.accent.soft,
            fg: semantic.status.accent.text,
            icon: semantic.status.accent.text,
            border: semantic.status.accent.fill,
        },
    }
}

// ---- the assembled theme ---------------------------------------------------

/// A complete theme: the active Tier 1 core, the Tier 2 semantic tokens
/// derived from it and the Tier 3 component tokens derived from those.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub mode: Mode,
    pub density: Density,
    pub reduced_motion: bool,
    pub core: Core,
    pub semantic: Semantic,
    pub components: Components,
}

impl Theme {
    pub fn for_mode(mode: Mode) -> Self {
        Self::with(mode, Density::Dense, false)
    }

    pub fn light() -> Self {
        Self::for_mode(Mode::Light)
    }

    pub fn dark() -> Self {
        Self::for_mode(Mode::Dark)
    }

    pub fn with(mode: Mode, density: Density, reduced_motion: bool) -> Self {
        let core = Core::for_mode(mode);
        let semantic = Semantic::derive(&core);
        let components = Components::derive(&core, &semantic, density);
        Self {
            mode,
            density,
            reduced_motion,
            core,
            semantic,
            components,
        }
    }

    /// Build a theme and apply the user settings on top of it. Colours are
    /// checked for WCAG AA, radius and border weight reshape the core scales,
    /// spacing reshapes the active density scale, and the variants reach the
    /// component tokens that the real widgets read.
    pub fn with_overrides(
        mode: Mode,
        density: Density,
        reduced_motion: bool,
        ov: &Overrides,
    ) -> Self {
        let mut core = Core::for_mode(mode);
        if let Some(radius) = ov.radius {
            let r = radius.clamp(0.0, 20.0);
            core.radius = Radii {
                none: 0.0,
                xs: r * 0.5,
                sm: r,
                md: r * 1.5,
                lg: r * 2.0,
                pill: 999.0,
            };
        }
        if let Some(weight) = ov.border_weight {
            let w = weight.clamp(0.5, 4.0);
            core.border.thin = w;
            core.border.divider = w.max(0.5);
            core.border.focus = (w + 1.0).max(2.0);
        }
        if let Some(colour) = ov.accent {
            core.accent = ramp_from_base(colour);
        }
        if let Some(colour) = ov.success {
            core.success = ramp_from_base(colour);
        }
        if let Some(colour) = ov.warning {
            core.warning = ramp_from_base(colour);
        }
        if let Some(colour) = ov.danger {
            core.danger = ramp_from_base(colour);
        }
        if let Some(colour) = ov.info {
            core.info = ramp_from_base(colour);
        }
        let mut semantic = Semantic::derive(&core);
        let panel = semantic.surface.panel;
        let dark = mode.is_dark();
        if ov.accent.is_some() {
            guard_status(&mut semantic.status.accent, panel, dark);
            semantic.ink.link = semantic.status.accent.text;
            semantic.focus.color = semantic.status.accent.text;
            semantic.border.focus = semantic.status.accent.text;
        }
        if ov.success.is_some() {
            guard_status(&mut semantic.status.success, panel, dark);
        }
        if ov.warning.is_some() {
            guard_status(&mut semantic.status.warning, panel, dark);
        }
        if ov.danger.is_some() {
            guard_status(&mut semantic.status.danger, panel, dark);
        }
        if ov.info.is_some() {
            guard_status(&mut semantic.status.info, panel, dark);
        }
        let mut scale = semantic.density.pick(density);
        if let Some(v) = ov.row_height {
            scale.row_h = v.clamp(16.0, 48.0);
            scale.table_row_h = scale.row_h;
        }
        if let Some(v) = ov.control_height {
            scale.control_h = v.clamp(16.0, 48.0);
        }
        if let Some(v) = ov.toolbar_gap {
            scale.gap = v.clamp(0.0, 16.0);
        }
        if let Some(v) = ov.toolbar_pad {
            scale.panel_pad = v.clamp(0.0, 32.0);
        }
        match density {
            Density::Dense => semantic.density.dense = scale,
            Density::Comfortable => semantic.density.comfortable = scale,
        }
        let mut components = Components::derive(&core, &semantic, density);
        components.button_style = ov.button_style.unwrap_or_default();
        components.toggle_style = ov.toggle_style.unwrap_or_default();
        components.tag_style = ov.tag_style.unwrap_or_default();
        components.panel_header_style = ov.panel_header_style.unwrap_or_default();
        components.panel_header = panel_header_tokens(components.panel_header_style, &semantic);
        apply_button_style(&mut components.button, components.button_style, &semantic);
        Self {
            mode,
            density,
            reduced_motion,
            core,
            semantic,
            components,
        }
    }

    /// The same core at another density, with every derived token rebuilt.
    pub fn with_density(self, density: Density) -> Self {
        Self::with(self.mode, density, self.reduced_motion)
    }

    /// Swap the Tier 1 core and re-derive Tier 2 and Tier 3.
    pub fn with_mode(self, mode: Mode) -> Self {
        Self::with(mode, self.density, self.reduced_motion)
    }

    pub fn with_reduced_motion(self, reduced_motion: bool) -> Self {
        Self::with(self.mode, self.density, reduced_motion)
    }

    /// The active density set.
    pub fn density_scale(&self) -> DensityScale {
        self.semantic.density.pick(self.density)
    }

    /// A motion duration with the reduced-motion switch applied.
    pub fn anim(&self, seconds: f32) -> f32 {
        self.core.motion.duration(seconds, self.reduced_motion)
    }

    /// Every token name and colour value in the theme, tier by tier. Used by
    /// the workbench token tables and the tests.
    pub fn all_colour_tokens(&self) -> Vec<(String, Color32)> {
        let mut out: Vec<(String, Color32)> = self
            .core
            .colour_tokens()
            .into_iter()
            .map(|(name, color)| (format!("t1.{name}"), color))
            .collect();
        out.extend(
            self.semantic
                .colour_tokens()
                .into_iter()
                .map(|(name, color)| (format!("t2.{name}"), color)),
        );
        out
    }
}

// ---- active theme helpers --------------------------------------------------

fn key() -> egui::Id {
    egui::Id::unique("grove/tokens")
}

/// Store the active token theme on a context. `theme::apply` does this too.
pub fn set_current(ctx: &egui::Context, theme: Theme) {
    ctx.data_mut(|data| data.insert_temp(key(), theme));
}

/// The active token theme: the stored one, or Grove dark dense before a theme
/// has been installed.
pub fn of(ctx: &egui::Context) -> Theme {
    ctx.data(|data| data.get_temp::<Theme>(key()))
        .unwrap_or_else(Theme::dark)
}

/// The active token theme from a `Ui`.
pub fn tokens(ui: &egui::Ui) -> Theme {
    of(ui.ctx())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacing_scale_sits_on_a_four_pixel_rhythm() {
        for (name, value) in space::TOKENS {
            if value > space::S1 {
                assert_eq!(value % 4.0, 0.0, "{name} = {value} is off the 4 px rhythm");
            }
        }
    }

    #[test]
    fn a_hairline_is_one_physical_pixel_at_every_scale() {
        let border = BorderWidths::new();
        for ppp in [1.0f32, 1.25, 1.5, 2.0, 3.0] {
            let points = border.hairline(ppp);
            assert!(
                (points * ppp - 1.0).abs() < 1e-4,
                "hairline at {ppp}x is {} px",
                points * ppp
            );
        }
    }

    #[test]
    fn curves_start_at_zero_and_end_at_one() {
        let motion = Motion::new();
        for curve in [
            motion.standard,
            motion.decelerate,
            motion.accelerate,
            motion.linear,
        ] {
            assert!(curve.ease(0.0).abs() < 1e-4);
            assert!((curve.ease(1.0) - 1.0).abs() < 1e-4);
            let mid = curve.ease(0.5);
            assert!((0.0..=1.0).contains(&mid));
        }
        assert!(motion.standard.ease(0.25) > 0.25);
    }

    #[test]
    fn a_theme_switch_swaps_tier_one_and_rederives_the_rest() {
        let dark = Theme::dark();
        let light = dark.with_mode(Mode::Light);
        assert_ne!(dark.core, light.core);
        assert_ne!(dark.semantic, light.semantic);
        assert_ne!(dark.components, light.components);
        assert_eq!(dark.core.mode, Mode::Dark);
        assert_eq!(light.core.mode, Mode::Light);
        // The accent identity is Grove in both.
        assert_eq!(dark.core.accent.step(R600), light.core.accent.step(R600));
        assert_eq!(dark.core.accent.step(R600), rgb(0x12805C));
    }

    /// The workbench screen and the workspace chrome keep one gap token for
    /// every toolbar and button row, equal padding on all sides of a pane and
    /// one list row height that matches the table rows.
    #[test]
    fn toolbar_spacing_matches_the_density_and_the_theme_does_not_change_it() {
        for density in Density::ALL {
            let dark = Theme::dark().with_density(density).components.toolbar;
            let light = Theme::light().with_density(density).components.toolbar;
            let scale = Theme::dark().with_density(density).density_scale();
            assert_eq!(dark, light, "spacing never differs by theme");
            assert_eq!(dark.gap, scale.gap);
            assert_eq!(dark.pad, scale.panel_pad);
            assert_eq!(dark.row, scale.row_h);
            assert!(
                space::TOKENS.iter().any(|(_, value)| *value == dark.gap),
                "the toolbar gap is a spacing token"
            );
            assert!(
                space::TOKENS.iter().any(|(_, value)| *value == dark.pad),
                "the toolbar pad is a spacing token"
            );
            // The pad holds at least one gap on each side.
            assert!(dark.pad >= dark.gap);
        }
        let dense = Theme::dark().with_density(Density::Dense);
        let comfortable = Theme::dark().with_density(Density::Comfortable);
        assert!(dense.components.toolbar.gap < comfortable.components.toolbar.gap);
        assert!(dense.components.toolbar.pad < comfortable.components.toolbar.pad);
        assert!(dense.components.toolbar.row < comfortable.components.toolbar.row);
        // The table row uses the same density height as the list row token.
        assert_eq!(
            dense.components.table.row_h, dense.components.toolbar.row,
            "table row height equals the toolbar row token"
        );
        assert_eq!(
            comfortable.components.table.row_h,
            comfortable.components.toolbar.row
        );
    }

    #[test]
    fn density_rebuilds_the_derived_tokens() {
        let dense = Theme::dark();
        let comfy = dense.with_density(Density::Comfortable);
        assert_eq!(dense.core, comfy.core);
        assert_eq!(dense.semantic, comfy.semantic);
        assert_ne!(dense.components, comfy.components);
        assert!(comfy.components.button.height > dense.components.button.height);
        assert!(comfy.components.tabs.height > dense.components.tabs.height);
    }
}
