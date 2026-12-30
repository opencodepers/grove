//! Node shader graphs for bark, leaf and snow materials.
//!
//! A graph is a list of nodes with real inputs and outputs, joined by links.
//! It is saved with the scene materials (`Materials::shaders`), evaluated in
//! software for previews and export baking, compiled into a small look for the
//! real-time viewport shader, and exported to glTF in a form glTF can carry.
//! Any node glTF cannot carry is baked into a base colour or tint and a
//! roughness, and reported in the export report for the node.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

/// Current shader graph format version.
pub const SHADER_VERSION: u32 = 1;

/// The material a graph builds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShaderTarget {
    #[default]
    Bark,
    Leaf,
    Snow,
}

impl ShaderTarget {
    pub const ALL: [ShaderTarget; 3] = [ShaderTarget::Bark, ShaderTarget::Leaf, ShaderTarget::Snow];

    pub fn label(self) -> &'static str {
        match self {
            ShaderTarget::Bark => "Bark",
            ShaderTarget::Leaf => "Leaf",
            ShaderTarget::Snow => "Snow",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            ShaderTarget::Bark => "bark",
            ShaderTarget::Leaf => "leaf",
            ShaderTarget::Snow => "snow",
        }
    }

    /// Read a target from `bark`, `leaf` or `snow`, in any case.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "bark" | "wood" => Some(ShaderTarget::Bark),
            "leaf" | "leaves" | "foliage" => Some(ShaderTarget::Leaf),
            "snow" | "frost" => Some(ShaderTarget::Snow),
            _ => None,
        }
    }

    /// The colour a starting graph uses, in sRGB.
    pub fn default_colour(self) -> [f32; 3] {
        match self {
            ShaderTarget::Bark => [0.36, 0.28, 0.20],
            ShaderTarget::Leaf => [0.33, 0.56, 0.22],
            ShaderTarget::Snow => [0.90, 0.93, 0.98],
        }
    }

    /// The roughness a starting graph uses.
    pub fn default_roughness(self) -> f32 {
        match self {
            ShaderTarget::Bark => 0.86,
            ShaderTarget::Leaf => 0.62,
            ShaderTarget::Snow => 0.42,
        }
    }
}

/// What a socket carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocketKind {
    Colour,
    Float,
    Normal,
}

impl SocketKind {
    pub fn label(self) -> &'static str {
        match self {
            SocketKind::Colour => "colour",
            SocketKind::Float => "float",
            SocketKind::Normal => "normal",
        }
    }
}

/// One input or output socket on a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Socket {
    pub name: &'static str,
    pub kind: SocketKind,
}

/// The noise patterns the Noise node makes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoiseKind {
    #[default]
    Perlin,
    Ridged,
    Cellular,
    Value,
}

impl NoiseKind {
    pub const ALL: [NoiseKind; 4] = [
        NoiseKind::Perlin,
        NoiseKind::Ridged,
        NoiseKind::Cellular,
        NoiseKind::Value,
    ];

    pub fn label(self) -> &'static str {
        match self {
            NoiseKind::Perlin => "Perlin",
            NoiseKind::Ridged => "Ridged",
            NoiseKind::Cellular => "Cellular",
            NoiseKind::Value => "Value",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            NoiseKind::Perlin => "perlin",
            NoiseKind::Ridged => "ridged",
            NoiseKind::Cellular => "cellular",
            NoiseKind::Value => "value",
        }
    }

    pub fn code(self) -> f32 {
        match self {
            NoiseKind::Perlin => 0.0,
            NoiseKind::Ridged => 1.0,
            NoiseKind::Cellular => 2.0,
            NoiseKind::Value => 3.0,
        }
    }
}

/// Where a gradient reads its position from when nothing is linked to Factor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradientKind {
    #[default]
    Vertical,
    Radial,
    Diagonal,
    NormalUp,
}

impl GradientKind {
    pub const ALL: [GradientKind; 4] = [
        GradientKind::Vertical,
        GradientKind::Radial,
        GradientKind::Diagonal,
        GradientKind::NormalUp,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GradientKind::Vertical => "Vertical",
            GradientKind::Radial => "Radial",
            GradientKind::Diagonal => "Diagonal",
            GradientKind::NormalUp => "Normal Up",
        }
    }

    pub fn code(self) -> f32 {
        match self {
            GradientKind::Vertical => 0.0,
            GradientKind::Radial => 1.0,
            GradientKind::Diagonal => 2.0,
            GradientKind::NormalUp => 3.0,
        }
    }
}

/// How a Mix node blends A into B.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MixMode {
    #[default]
    Mix,
    Add,
    Multiply,
    Screen,
    Overlay,
}

impl MixMode {
    pub const ALL: [MixMode; 5] = [
        MixMode::Mix,
        MixMode::Add,
        MixMode::Multiply,
        MixMode::Screen,
        MixMode::Overlay,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MixMode::Mix => "Mix",
            MixMode::Add => "Add",
            MixMode::Multiply => "Multiply",
            MixMode::Screen => "Screen",
            MixMode::Overlay => "Overlay",
        }
    }
}

fn one() -> f32 {
    1.0
}

fn half() -> f32 {
    0.5
}

fn two() -> f32 {
    2.0
}

fn four() -> f32 {
    4.0
}

fn six() -> f32 {
    6.0
}

fn default_white() -> [f32; 3] {
    [1.0, 1.0, 1.0]
}

fn default_gradient_start() -> [f32; 3] {
    [0.22, 0.16, 0.11]
}

fn default_gradient_end() -> [f32; 3] {
    [0.52, 0.40, 0.28]
}

fn default_warmth() -> [f32; 3] {
    [1.18, 1.22, 0.90]
}

fn default_roughness() -> f32 {
    0.75
}

fn default_snow_colour() -> [f32; 3] {
    crate::tree::season::snow_color()
}

fn default_snow_threshold() -> f32 {
    0.35
}

/// The parameters and sockets of one kind of node.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "node", rename_all = "snake_case")]
pub enum ShaderNodeKind {
    /// A flat colour with an alpha value.
    Colour {
        #[serde(default = "default_white")]
        color: [f32; 3],
        #[serde(default = "one")]
        alpha: f32,
    },
    /// An image sampled at UV coordinates, multiplied by a tint.
    Texture {
        #[serde(default)]
        path: String,
        #[serde(default = "one")]
        tiling: f32,
        #[serde(default = "default_white")]
        tint: [f32; 3],
    },
    /// A procedural noise pattern.
    Noise {
        #[serde(default)]
        kind: NoiseKind,
        #[serde(default = "six")]
        scale: f32,
        #[serde(default = "four")]
        detail: f32,
        #[serde(default)]
        seed: u64,
    },
    /// A two-colour gradient.
    Gradient {
        #[serde(default)]
        kind: GradientKind,
        #[serde(default = "default_gradient_start")]
        start: [f32; 3],
        #[serde(default = "default_gradient_end")]
        end: [f32; 3],
        #[serde(default = "half")]
        position: f32,
        #[serde(default = "one")]
        amount: f32,
    },
    /// A blend of two colours.
    Mix {
        #[serde(default)]
        mode: MixMode,
        #[serde(default = "half")]
        factor: f32,
    },
    /// A view-angle fresnel factor.
    Fresnel {
        #[serde(default = "two")]
        power: f32,
        #[serde(default)]
        bias: f32,
        #[serde(default = "one")]
        strength: f32,
    },
    /// Light that passes through a leaf.
    Translucency {
        #[serde(default = "half")]
        strength: f32,
        #[serde(default = "default_warmth")]
        warmth: [f32; 3],
    },
    /// A surface normal, bent by a map or a bump pattern.
    Normal {
        #[serde(default)]
        map: String,
        #[serde(default = "half")]
        strength: f32,
        #[serde(default)]
        bump: f32,
        #[serde(default = "four")]
        scale: f32,
    },
    /// A roughness value with optional variation.
    Roughness {
        #[serde(default = "default_roughness")]
        value: f32,
        #[serde(default)]
        variation: f32,
        #[serde(default = "four")]
        scale: f32,
    },
    /// Snow cover on upward-facing surfaces.
    Snow {
        #[serde(default = "default_snow_colour")]
        color: [f32; 3],
        #[serde(default = "one")]
        amount: f32,
        #[serde(default = "default_snow_threshold")]
        threshold: f32,
    },
    /// A UV coordinate mapping: scale, offset and rotate the surface UV.
    Mapping {
        #[serde(default = "default_uv_scale")]
        scale: [f32; 2],
        #[serde(default)]
        offset: [f32; 2],
        #[serde(default)]
        rotation: f32,
    },
    /// Surface curvature from the normal and the surrounding height.
    Curvature {
        #[serde(default = "two")]
        radius: f32,
        #[serde(default = "one")]
        strength: f32,
    },
    /// Reads the baked ambient occlusion value of the surface sample.
    AmbientOcclusion {
        #[serde(default = "one")]
        strength: f32,
    },
    /// A deterministic per-plant random value in 0 to 1.
    ObjectRandom {
        #[serde(default)]
        offset: f32,
    },
    /// A gradient along the height of the plant, measured in metres.
    HeightGradient {
        #[serde(default)]
        min_m: f32,
        #[serde(default = "default_height_span")]
        max_m: f32,
    },
    /// A colour ramp with several constant stops.
    ColorRamp {
        #[serde(default = "default_ramp_stops")]
        stops: Vec<RampStop>,
    },
    /// Value A plus value B.
    Add {
        #[serde(default)]
        a: f32,
        #[serde(default)]
        b: f32,
    },
    /// Value A times value B.
    Multiply {
        #[serde(default = "one")]
        a: f32,
        #[serde(default = "one")]
        b: f32,
    },
    /// Value A raised to the power B.
    Power {
        #[serde(default = "one")]
        base: f32,
        #[serde(default = "two")]
        exponent: f32,
    },
    /// Clamp a value between a low and a high bound.
    Clamp {
        #[serde(default)]
        min: f32,
        #[serde(default = "one")]
        max: f32,
    },
    /// Split a colour into red, green and blue values.
    SeparateColor,
    /// Join red, green and blue values into a colour.
    CombineColor,
    /// Bend the normal from a height value and a height gradient.
    Bump {
        #[serde(default = "one")]
        strength: f32,
        #[serde(default = "four")]
        distance: f32,
    },
    /// The material output. Its four inputs are the material channels.
    Output,
}

/// One stop of a colour ramp: a position from 0 to 1 and a colour.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RampStop {
    #[serde(default)]
    pub position: f32,
    #[serde(default = "default_white")]
    pub color: [f32; 3],
}

impl Default for RampStop {
    fn default() -> Self {
        Self {
            position: 0.0,
            color: [0.5, 0.5, 0.5],
        }
    }
}

fn default_uv_scale() -> [f32; 2] {
    [1.0, 1.0]
}

fn default_height_span() -> f32 {
    10.0
}

fn default_ramp_stops() -> Vec<RampStop> {
    vec![
        RampStop {
            position: 0.0,
            color: [0.06, 0.05, 0.04],
        },
        RampStop {
            position: 0.35,
            color: [0.34, 0.24, 0.14],
        },
        RampStop {
            position: 0.7,
            color: [0.56, 0.50, 0.30],
        },
        RampStop {
            position: 1.0,
            color: [0.92, 0.90, 0.84],
        },
    ]
}

const NO_SOCKETS: &[Socket] = &[];
const OUT_COLOUR: &[Socket] = &[Socket {
    name: "Colour",
    kind: SocketKind::Colour,
}];
const OUT_COLOUR_ALPHA: &[Socket] = &[
    Socket {
        name: "Colour",
        kind: SocketKind::Colour,
    },
    Socket {
        name: "Alpha",
        kind: SocketKind::Float,
    },
];
const OUT_VALUE_COLOUR: &[Socket] = &[
    Socket {
        name: "Value",
        kind: SocketKind::Float,
    },
    Socket {
        name: "Colour",
        kind: SocketKind::Colour,
    },
];
const OUT_FACTOR: &[Socket] = &[Socket {
    name: "Factor",
    kind: SocketKind::Float,
}];
const OUT_NORMAL: &[Socket] = &[Socket {
    name: "Normal",
    kind: SocketKind::Normal,
}];
const OUT_ROUGHNESS: &[Socket] = &[Socket {
    name: "Roughness",
    kind: SocketKind::Float,
}];
const OUT_TRANSLUCENCY: &[Socket] = &[
    Socket {
        name: "Translucency",
        kind: SocketKind::Float,
    },
    Socket {
        name: "Colour",
        kind: SocketKind::Colour,
    },
];
const OUT_SNOW: &[Socket] = &[
    Socket {
        name: "Cover",
        kind: SocketKind::Float,
    },
    Socket {
        name: "Colour",
        kind: SocketKind::Colour,
    },
];

const IN_MIX: &[Socket] = &[
    Socket {
        name: "A",
        kind: SocketKind::Colour,
    },
    Socket {
        name: "B",
        kind: SocketKind::Colour,
    },
    Socket {
        name: "Factor",
        kind: SocketKind::Float,
    },
];
const IN_NORMAL: &[Socket] = &[
    Socket {
        name: "Normal",
        kind: SocketKind::Normal,
    },
    Socket {
        name: "Height",
        kind: SocketKind::Float,
    },
];
const IN_TRANSLUCENCY: &[Socket] = &[Socket {
    name: "Colour",
    kind: SocketKind::Colour,
}];
const IN_ROUGHNESS: &[Socket] = &[Socket {
    name: "Value",
    kind: SocketKind::Float,
}];
const IN_SNOW: &[Socket] = &[
    Socket {
        name: "Base",
        kind: SocketKind::Colour,
    },
    Socket {
        name: "Normal",
        kind: SocketKind::Normal,
    },
];
const IN_UV: &[Socket] = &[Socket {
    name: "UV",
    kind: SocketKind::Colour,
}];
const IN_GRADIENT: &[Socket] = &[
    Socket {
        name: "Factor",
        kind: SocketKind::Float,
    },
    Socket {
        name: "UV",
        kind: SocketKind::Colour,
    },
];
const IN_CURVATURE: &[Socket] = &[Socket {
    name: "Normal",
    kind: SocketKind::Normal,
}];
const IN_RAMP: &[Socket] = &[Socket {
    name: "Factor",
    kind: SocketKind::Float,
}];
const IN_MATH: &[Socket] = &[
    Socket {
        name: "A",
        kind: SocketKind::Float,
    },
    Socket {
        name: "B",
        kind: SocketKind::Float,
    },
];
const IN_POWER: &[Socket] = &[
    Socket {
        name: "Base",
        kind: SocketKind::Float,
    },
    Socket {
        name: "Exponent",
        kind: SocketKind::Float,
    },
];
const IN_CLAMP: &[Socket] = &[Socket {
    name: "Value",
    kind: SocketKind::Float,
}];
const IN_SEPARATE: &[Socket] = &[Socket {
    name: "Colour",
    kind: SocketKind::Colour,
}];
const IN_COMBINE: &[Socket] = &[
    Socket {
        name: "R",
        kind: SocketKind::Float,
    },
    Socket {
        name: "G",
        kind: SocketKind::Float,
    },
    Socket {
        name: "B",
        kind: SocketKind::Float,
    },
];
const IN_BUMP: &[Socket] = &[
    Socket {
        name: "Normal",
        kind: SocketKind::Normal,
    },
    Socket {
        name: "Height",
        kind: SocketKind::Float,
    },
];
const OUT_MAPPING: &[Socket] = &[Socket {
    name: "UV",
    kind: SocketKind::Colour,
}];
const OUT_SEPARATE: &[Socket] = &[
    Socket {
        name: "R",
        kind: SocketKind::Float,
    },
    Socket {
        name: "G",
        kind: SocketKind::Float,
    },
    Socket {
        name: "B",
        kind: SocketKind::Float,
    },
];
const IN_OUTPUT: &[Socket] = &[
    Socket {
        name: "Base Colour",
        kind: SocketKind::Colour,
    },
    Socket {
        name: "Normal",
        kind: SocketKind::Normal,
    },
    Socket {
        name: "Roughness",
        kind: SocketKind::Float,
    },
    Socket {
        name: "Translucency",
        kind: SocketKind::Float,
    },
];

impl ShaderNodeKind {
    pub const ALL: [ShaderNodeKind; 24] = [
        ShaderNodeKind::Colour {
            color: [0.5, 0.5, 0.5],
            alpha: 1.0,
        },
        ShaderNodeKind::Texture {
            path: String::new(),
            tiling: 1.0,
            tint: [1.0, 1.0, 1.0],
        },
        ShaderNodeKind::Noise {
            kind: NoiseKind::Perlin,
            scale: 6.0,
            detail: 4.0,
            seed: 0,
        },
        ShaderNodeKind::Gradient {
            kind: GradientKind::Vertical,
            start: [0.22, 0.16, 0.11],
            end: [0.52, 0.40, 0.28],
            position: 0.5,
            amount: 1.0,
        },
        ShaderNodeKind::Mix {
            mode: MixMode::Mix,
            factor: 0.5,
        },
        ShaderNodeKind::Fresnel {
            power: 2.0,
            bias: 0.0,
            strength: 1.0,
        },
        ShaderNodeKind::Translucency {
            strength: 0.5,
            warmth: [1.18, 1.22, 0.90],
        },
        ShaderNodeKind::Normal {
            map: String::new(),
            strength: 0.5,
            bump: 0.0,
            scale: 4.0,
        },
        ShaderNodeKind::Roughness {
            value: 0.75,
            variation: 0.0,
            scale: 4.0,
        },
        ShaderNodeKind::Snow {
            color: [0.90, 0.93, 0.98],
            amount: 1.0,
            threshold: 0.35,
        },
        ShaderNodeKind::Mapping {
            scale: [1.0, 1.0],
            offset: [0.0, 0.0],
            rotation: 0.0,
        },
        ShaderNodeKind::Curvature {
            radius: 2.0,
            strength: 1.0,
        },
        ShaderNodeKind::AmbientOcclusion { strength: 1.0 },
        ShaderNodeKind::ObjectRandom { offset: 0.0 },
        ShaderNodeKind::HeightGradient {
            min_m: 0.0,
            max_m: 10.0,
        },
        ShaderNodeKind::ColorRamp { stops: Vec::new() },
        ShaderNodeKind::Add { a: 0.0, b: 0.0 },
        ShaderNodeKind::Multiply { a: 1.0, b: 1.0 },
        ShaderNodeKind::Power {
            base: 1.0,
            exponent: 2.0,
        },
        ShaderNodeKind::Clamp { min: 0.0, max: 1.0 },
        ShaderNodeKind::SeparateColor,
        ShaderNodeKind::CombineColor,
        ShaderNodeKind::Bump {
            strength: 1.0,
            distance: 4.0,
        },
        ShaderNodeKind::Output,
    ];

    /// A fresh node of this kind with neutral values. The palette buttons and
    /// the tests use this, so every kind starts inside its ranges.
    pub fn fresh(self) -> Self {
        match self {
            ShaderNodeKind::Colour { color, alpha } => ShaderNodeKind::Colour { color, alpha },
            ShaderNodeKind::Texture { path, tiling, tint } => {
                ShaderNodeKind::Texture { path, tiling, tint }
            }
            ShaderNodeKind::Noise {
                kind,
                scale,
                detail,
                seed,
            } => ShaderNodeKind::Noise {
                kind,
                scale,
                detail,
                seed,
            },
            ShaderNodeKind::Gradient {
                kind,
                start,
                end,
                position,
                amount,
            } => ShaderNodeKind::Gradient {
                kind,
                start,
                end,
                position,
                amount,
            },
            ShaderNodeKind::Mix { mode, factor } => ShaderNodeKind::Mix { mode, factor },
            ShaderNodeKind::Fresnel {
                power,
                bias,
                strength,
            } => ShaderNodeKind::Fresnel {
                power,
                bias,
                strength,
            },
            ShaderNodeKind::Translucency { strength, warmth } => {
                ShaderNodeKind::Translucency { strength, warmth }
            }
            ShaderNodeKind::Normal {
                map,
                strength,
                bump,
                scale,
            } => ShaderNodeKind::Normal {
                map,
                strength,
                bump,
                scale,
            },
            ShaderNodeKind::Roughness {
                value,
                variation,
                scale,
            } => ShaderNodeKind::Roughness {
                value,
                variation,
                scale,
            },
            ShaderNodeKind::Snow {
                color,
                amount,
                threshold,
            } => ShaderNodeKind::Snow {
                color,
                amount,
                threshold,
            },
            ShaderNodeKind::Mapping {
                scale,
                offset,
                rotation,
            } => ShaderNodeKind::Mapping {
                scale,
                offset,
                rotation,
            },
            ShaderNodeKind::Curvature { radius, strength } => {
                ShaderNodeKind::Curvature { radius, strength }
            }
            ShaderNodeKind::AmbientOcclusion { strength } => {
                ShaderNodeKind::AmbientOcclusion { strength }
            }
            ShaderNodeKind::ObjectRandom { offset } => ShaderNodeKind::ObjectRandom { offset },
            ShaderNodeKind::HeightGradient { min_m, max_m } => {
                ShaderNodeKind::HeightGradient { min_m, max_m }
            }
            ShaderNodeKind::ColorRamp { stops } => ShaderNodeKind::ColorRamp { stops },
            ShaderNodeKind::Add { a, b } => ShaderNodeKind::Add { a, b },
            ShaderNodeKind::Multiply { a, b } => ShaderNodeKind::Multiply { a, b },
            ShaderNodeKind::Power { base, exponent } => ShaderNodeKind::Power { base, exponent },
            ShaderNodeKind::Clamp { min, max } => ShaderNodeKind::Clamp { min, max },
            ShaderNodeKind::SeparateColor => ShaderNodeKind::SeparateColor,
            ShaderNodeKind::CombineColor => ShaderNodeKind::CombineColor,
            ShaderNodeKind::Bump { strength, distance } => {
                ShaderNodeKind::Bump { strength, distance }
            }
            ShaderNodeKind::Output => ShaderNodeKind::Output,
        }
    }

    /// The kind name used in reports and files.
    pub fn node_name(&self) -> &'static str {
        match self {
            ShaderNodeKind::Colour { .. } => "colour",
            ShaderNodeKind::Texture { .. } => "texture",
            ShaderNodeKind::Noise { .. } => "noise",
            ShaderNodeKind::Gradient { .. } => "gradient",
            ShaderNodeKind::Mix { .. } => "mix",
            ShaderNodeKind::Fresnel { .. } => "fresnel",
            ShaderNodeKind::Translucency { .. } => "translucency",
            ShaderNodeKind::Normal { .. } => "normal",
            ShaderNodeKind::Roughness { .. } => "roughness",
            ShaderNodeKind::Snow { .. } => "snow",
            ShaderNodeKind::Mapping { .. } => "mapping",
            ShaderNodeKind::Curvature { .. } => "curvature",
            ShaderNodeKind::AmbientOcclusion { .. } => "ambient_occlusion",
            ShaderNodeKind::ObjectRandom { .. } => "object_random",
            ShaderNodeKind::HeightGradient { .. } => "height_gradient",
            ShaderNodeKind::ColorRamp { .. } => "color_ramp",
            ShaderNodeKind::Add { .. } => "add",
            ShaderNodeKind::Multiply { .. } => "multiply",
            ShaderNodeKind::Power { .. } => "power",
            ShaderNodeKind::Clamp { .. } => "clamp",
            ShaderNodeKind::SeparateColor => "separate_color",
            ShaderNodeKind::CombineColor => "combine_color",
            ShaderNodeKind::Bump { .. } => "bump",
            ShaderNodeKind::Output => "output",
        }
    }

    /// The display name of the node.
    pub fn label(&self) -> &'static str {
        match self {
            ShaderNodeKind::Colour { .. } => "Colour",
            ShaderNodeKind::Texture { .. } => "Texture",
            ShaderNodeKind::Noise { .. } => "Noise",
            ShaderNodeKind::Gradient { .. } => "Gradient",
            ShaderNodeKind::Mix { .. } => "Mix",
            ShaderNodeKind::Fresnel { .. } => "Fresnel",
            ShaderNodeKind::Translucency { .. } => "Translucency",
            ShaderNodeKind::Normal { .. } => "Normal",
            ShaderNodeKind::Roughness { .. } => "Roughness",
            ShaderNodeKind::Snow { .. } => "Snow",
            ShaderNodeKind::Mapping { .. } => "Mapping",
            ShaderNodeKind::Curvature { .. } => "Curvature",
            ShaderNodeKind::AmbientOcclusion { .. } => "Ambient Occlusion",
            ShaderNodeKind::ObjectRandom { .. } => "Object Random",
            ShaderNodeKind::HeightGradient { .. } => "Height Gradient",
            ShaderNodeKind::ColorRamp { .. } => "Color Ramp",
            ShaderNodeKind::Add { .. } => "Add",
            ShaderNodeKind::Multiply { .. } => "Multiply",
            ShaderNodeKind::Power { .. } => "Power",
            ShaderNodeKind::Clamp { .. } => "Clamp",
            ShaderNodeKind::SeparateColor => "Separate Colour",
            ShaderNodeKind::CombineColor => "Combine Colour",
            ShaderNodeKind::Bump { .. } => "Bump",
            ShaderNodeKind::Output => "Output",
        }
    }

    /// The input sockets of the node, top to bottom.
    pub fn inputs(&self) -> &'static [Socket] {
        match self {
            ShaderNodeKind::Colour { .. } => NO_SOCKETS,
            ShaderNodeKind::Texture { .. } | ShaderNodeKind::Noise { .. } => IN_UV,
            ShaderNodeKind::Gradient { .. } => IN_GRADIENT,
            ShaderNodeKind::Mix { .. } => IN_MIX,
            ShaderNodeKind::Fresnel { .. } => IN_NORMAL,
            ShaderNodeKind::Translucency { .. } => IN_TRANSLUCENCY,
            ShaderNodeKind::Normal { .. } => IN_NORMAL,
            ShaderNodeKind::Roughness { .. } => IN_ROUGHNESS,
            ShaderNodeKind::Snow { .. } => IN_SNOW,
            ShaderNodeKind::Mapping { .. } => IN_UV,
            ShaderNodeKind::Curvature { .. } => IN_CURVATURE,
            ShaderNodeKind::AmbientOcclusion { .. }
            | ShaderNodeKind::ObjectRandom { .. }
            | ShaderNodeKind::HeightGradient { .. } => NO_SOCKETS,
            ShaderNodeKind::ColorRamp { .. } => IN_RAMP,
            ShaderNodeKind::Add { .. } | ShaderNodeKind::Multiply { .. } => IN_MATH,
            ShaderNodeKind::Power { .. } => IN_POWER,
            ShaderNodeKind::Clamp { .. } => IN_CLAMP,
            ShaderNodeKind::SeparateColor => IN_SEPARATE,
            ShaderNodeKind::CombineColor => IN_COMBINE,
            ShaderNodeKind::Bump { .. } => IN_BUMP,
            ShaderNodeKind::Output => IN_OUTPUT,
        }
    }

    /// The output sockets of the node, top to bottom.
    pub fn outputs(&self) -> &'static [Socket] {
        match self {
            ShaderNodeKind::Colour { .. } => OUT_COLOUR,
            ShaderNodeKind::Texture { .. } => OUT_COLOUR_ALPHA,
            ShaderNodeKind::Noise { .. } => OUT_VALUE_COLOUR,
            ShaderNodeKind::Gradient { .. } => OUT_COLOUR,
            ShaderNodeKind::Mix { .. } => OUT_COLOUR,
            ShaderNodeKind::Fresnel { .. } => OUT_FACTOR,
            ShaderNodeKind::Translucency { .. } => OUT_TRANSLUCENCY,
            ShaderNodeKind::Normal { .. } => OUT_NORMAL,
            ShaderNodeKind::Roughness { .. } => OUT_ROUGHNESS,
            ShaderNodeKind::Snow { .. } => OUT_SNOW,
            ShaderNodeKind::Mapping { .. } => OUT_MAPPING,
            ShaderNodeKind::Curvature { .. }
            | ShaderNodeKind::AmbientOcclusion { .. }
            | ShaderNodeKind::ObjectRandom { .. }
            | ShaderNodeKind::HeightGradient { .. }
            | ShaderNodeKind::Clamp { .. } => OUT_FACTOR,
            ShaderNodeKind::ColorRamp { .. } | ShaderNodeKind::CombineColor => OUT_COLOUR,
            ShaderNodeKind::Add { .. }
            | ShaderNodeKind::Multiply { .. }
            | ShaderNodeKind::Power { .. } => OUT_VALUE_COLOUR,
            ShaderNodeKind::SeparateColor => OUT_SEPARATE,
            ShaderNodeKind::Bump { .. } => OUT_NORMAL,
            ShaderNodeKind::Output => NO_SOCKETS,
        }
    }

    /// A short line under the node title for the canvas.
    pub fn summary(&self) -> String {
        match self {
            ShaderNodeKind::Colour { color, .. } => format!(
                "rgb {:.2} {:.2} {:.2}",
                color[0].clamp(0.0, 1.0),
                color[1].clamp(0.0, 1.0),
                color[2].clamp(0.0, 1.0)
            ),
            ShaderNodeKind::Texture { tiling, .. } => format!("tiling {tiling:.1}"),
            ShaderNodeKind::Noise { kind, scale, .. } => format!("{} · {scale:.1}", kind.label()),
            ShaderNodeKind::Gradient { kind, .. } => kind.label().to_owned(),
            ShaderNodeKind::Mix { mode, factor } => format!("{} · {factor:.2}", mode.label()),
            ShaderNodeKind::Fresnel { power, .. } => format!("power {power:.1}"),
            ShaderNodeKind::Translucency { strength, .. } => format!("strength {strength:.2}"),
            ShaderNodeKind::Normal { bump, strength, .. } => {
                format!("bump {bump:.2} · {strength:.2}")
            }
            ShaderNodeKind::Roughness { value, .. } => format!("value {value:.2}"),
            ShaderNodeKind::Snow { amount, .. } => format!("amount {amount:.2}"),
            ShaderNodeKind::Mapping {
                scale, rotation, ..
            } => {
                format!("scale {:.1} · {:.0} deg", scale[0], rotation.to_degrees())
            }
            ShaderNodeKind::Curvature { strength, .. } => format!("strength {strength:.2}"),
            ShaderNodeKind::AmbientOcclusion { strength } => format!("strength {strength:.2}"),
            ShaderNodeKind::ObjectRandom { offset } => format!("offset {offset:.2}"),
            ShaderNodeKind::HeightGradient { min_m, max_m } => {
                format!("{min_m:.1} to {max_m:.1} m")
            }
            ShaderNodeKind::ColorRamp { stops } => format!("{} stops", stops.len()),
            ShaderNodeKind::Add { a, b } => format!("{a:.2} + {b:.2}"),
            ShaderNodeKind::Multiply { a, b } => format!("{a:.2} x {b:.2}"),
            ShaderNodeKind::Power { base, exponent } => format!("{base:.2} ^ {exponent:.2}"),
            ShaderNodeKind::Clamp { min, max } => format!("{min:.2} to {max:.2}"),
            ShaderNodeKind::SeparateColor => "RGB out".to_owned(),
            ShaderNodeKind::CombineColor => "RGB in".to_owned(),
            ShaderNodeKind::Bump { strength, .. } => format!("strength {strength:.2}"),
            ShaderNodeKind::Output => "material".to_owned(),
        }
    }
}

/// One node on the canvas. `pos` is its place in pixels at zoom 1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShaderNode {
    pub id: u32,
    #[serde(flatten)]
    pub kind: ShaderNodeKind,
    #[serde(default)]
    pub pos: [f32; 2],
}

/// A wire from one output socket to one input socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaderLink {
    pub from: u32,
    pub from_socket: usize,
    pub to: u32,
    pub to_socket: usize,
}

fn default_version() -> u32 {
    SHADER_VERSION
}

fn default_next_id() -> u32 {
    1
}

/// One shader graph for one material target.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShaderGraph {
    #[serde(default = "default_version")]
    pub version: u32,
    pub target: ShaderTarget,
    pub nodes: Vec<ShaderNode>,
    pub links: Vec<ShaderLink>,
    #[serde(default = "default_next_id")]
    pub next_id: u32,
}

impl Default for ShaderGraph {
    fn default() -> Self {
        Self {
            version: SHADER_VERSION,
            target: ShaderTarget::Bark,
            nodes: Vec::new(),
            links: Vec::new(),
            next_id: 1,
        }
    }
}

/// The graph a target starts with: one Colour node feeding the Output.
impl ShaderGraph {
    pub fn new(target: ShaderTarget) -> Self {
        let mut graph = Self {
            target,
            next_id: 1,
            ..Self::default()
        };
        let colour = graph.add_node(
            ShaderNodeKind::Colour {
                color: target.default_colour(),
                alpha: 1.0,
            },
            [20.0, 40.0],
        );
        let output = graph.add_node(ShaderNodeKind::Output, [420.0, 64.0]);
        let _ = graph.link(colour, 0, output, 0);
        graph
    }

    /// A built-in starting graph for bark, leaf or snow.
    pub fn preset(target: ShaderTarget) -> Self {
        match target {
            ShaderTarget::Bark => Self::bark_preset(),
            ShaderTarget::Leaf => Self::leaf_preset(),
            ShaderTarget::Snow => Self::snow_preset(),
        }
    }

    fn bark_preset() -> Self {
        let mut graph = Self {
            target: ShaderTarget::Bark,
            next_id: 1,
            ..Self::default()
        };
        let colour = graph.add_node(
            ShaderNodeKind::Colour {
                color: [0.40, 0.30, 0.21],
                alpha: 1.0,
            },
            [20.0, 16.0],
        );
        let gradient = graph.add_node(
            ShaderNodeKind::Gradient {
                kind: GradientKind::Vertical,
                start: [0.20, 0.15, 0.10],
                end: [0.56, 0.43, 0.30],
                position: 0.5,
                amount: 0.85,
            },
            [20.0, 122.0],
        );
        let noise = graph.add_node(
            ShaderNodeKind::Noise {
                kind: NoiseKind::Perlin,
                scale: 7.0,
                detail: 4.0,
                seed: 17,
            },
            [20.0, 240.0],
        );
        let mix = graph.add_node(
            ShaderNodeKind::Mix {
                mode: MixMode::Mix,
                factor: 0.45,
            },
            [220.0, 64.0],
        );
        let roughness = graph.add_node(
            ShaderNodeKind::Roughness {
                value: 0.86,
                variation: 0.16,
                scale: 5.0,
            },
            [220.0, 196.0],
        );
        let normal = graph.add_node(
            ShaderNodeKind::Normal {
                map: String::new(),
                strength: 0.6,
                bump: 0.45,
                scale: 8.0,
            },
            [220.0, 286.0],
        );
        let output = graph.add_node(ShaderNodeKind::Output, [440.0, 72.0]);
        let _ = graph.link(colour, 0, mix, 0);
        let _ = graph.link(gradient, 0, mix, 1);
        let _ = graph.link(noise, 0, mix, 2);
        let _ = graph.link(mix, 0, output, 0);
        let _ = graph.link(roughness, 0, output, 2);
        let _ = graph.link(normal, 0, output, 1);
        graph
    }

    fn leaf_preset() -> Self {
        let mut graph = Self {
            target: ShaderTarget::Leaf,
            next_id: 1,
            ..Self::default()
        };
        let colour = graph.add_node(
            ShaderNodeKind::Colour {
                color: [0.30, 0.55, 0.20],
                alpha: 1.0,
            },
            [20.0, 16.0],
        );
        let gradient = graph.add_node(
            ShaderNodeKind::Gradient {
                kind: GradientKind::Radial,
                start: [0.22, 0.42, 0.15],
                end: [0.58, 0.74, 0.26],
                position: 0.5,
                amount: 0.8,
            },
            [20.0, 122.0],
        );
        let noise = graph.add_node(
            ShaderNodeKind::Noise {
                kind: NoiseKind::Ridged,
                scale: 5.5,
                detail: 3.0,
                seed: 9,
            },
            [20.0, 240.0],
        );
        let mix = graph.add_node(
            ShaderNodeKind::Mix {
                mode: MixMode::Mix,
                factor: 0.35,
            },
            [220.0, 64.0],
        );
        let translucency = graph.add_node(
            ShaderNodeKind::Translucency {
                strength: 0.55,
                warmth: [1.18, 1.22, 0.90],
            },
            [220.0, 182.0],
        );
        let roughness = graph.add_node(
            ShaderNodeKind::Roughness {
                value: 0.62,
                variation: 0.18,
                scale: 4.0,
            },
            [220.0, 286.0],
        );
        let output = graph.add_node(ShaderNodeKind::Output, [440.0, 72.0]);
        let _ = graph.link(colour, 0, mix, 0);
        let _ = graph.link(gradient, 0, mix, 1);
        let _ = graph.link(noise, 0, mix, 2);
        let _ = graph.link(mix, 0, output, 0);
        let _ = graph.link(translucency, 0, output, 3);
        let _ = graph.link(roughness, 0, output, 2);
        graph
    }

    fn snow_preset() -> Self {
        let mut graph = Self {
            target: ShaderTarget::Snow,
            next_id: 1,
            ..Self::default()
        };
        let colour = graph.add_node(
            ShaderNodeKind::Colour {
                color: [0.80, 0.86, 0.94],
                alpha: 1.0,
            },
            [20.0, 16.0],
        );
        let noise = graph.add_node(
            ShaderNodeKind::Noise {
                kind: NoiseKind::Perlin,
                scale: 4.0,
                detail: 3.0,
                seed: 5,
            },
            [20.0, 122.0],
        );
        let mix = graph.add_node(
            ShaderNodeKind::Mix {
                mode: MixMode::Screen,
                factor: 0.35,
            },
            [220.0, 42.0],
        );
        let snow = graph.add_node(
            ShaderNodeKind::Snow {
                color: [0.93, 0.95, 1.0],
                amount: 0.9,
                threshold: 0.35,
            },
            [220.0, 152.0],
        );
        let roughness = graph.add_node(
            ShaderNodeKind::Roughness {
                value: 0.42,
                variation: 0.2,
                scale: 3.0,
            },
            [220.0, 286.0],
        );
        let output = graph.add_node(ShaderNodeKind::Output, [440.0, 72.0]);
        let _ = graph.link(colour, 0, mix, 0);
        let _ = graph.link(noise, 0, mix, 2);
        let _ = graph.link(mix, 0, snow, 0);
        let _ = graph.link(snow, 1, output, 0);
        let _ = graph.link(roughness, 0, output, 2);
        graph
    }

    /// Build a graph from a few values, as the `--shader-*` flags do.
    /// With `noise == 0` (or None) the graph is a Colour and a Roughness feeding
    /// the Output, which glTF carries exactly. A noise value above zero adds a
    /// Noise, a Gradient and a Mix, which glTF bakes and reports.
    pub fn from_values(
        target: ShaderTarget,
        colour: Option<[f32; 3]>,
        roughness: Option<f32>,
        noise: Option<f32>,
    ) -> Self {
        let colour = colour.unwrap_or_else(|| target.default_colour());
        let roughness = roughness
            .unwrap_or_else(|| target.default_roughness())
            .clamp(0.0, 1.0);
        let noise = noise.unwrap_or(0.0).clamp(0.0, 1.0);
        let mut graph = Self {
            target,
            next_id: 1,
            ..Self::default()
        };
        let colour_node = graph.add_node(
            ShaderNodeKind::Colour {
                color: colour,
                alpha: 1.0,
            },
            [20.0, 40.0],
        );
        let output = graph.add_node(ShaderNodeKind::Output, [440.0, 72.0]);
        let base = if noise > 0.0 {
            let gradient = graph.add_node(
                ShaderNodeKind::Gradient {
                    kind: GradientKind::Vertical,
                    start: colour.map(|c| (c * 0.65).clamp(0.0, 1.0)),
                    end: colour.map(|c| (c * 1.20 + 0.05).clamp(0.0, 1.0)),
                    position: 0.5,
                    amount: 0.85,
                },
                [20.0, 156.0],
            );
            let noise_node = graph.add_node(
                ShaderNodeKind::Noise {
                    kind: NoiseKind::Perlin,
                    scale: 6.0,
                    detail: 3.0,
                    seed: 3,
                },
                [20.0, 284.0],
            );
            let mix = graph.add_node(
                ShaderNodeKind::Mix {
                    mode: MixMode::Mix,
                    factor: noise,
                },
                [220.0, 84.0],
            );
            let _ = graph.link(colour_node, 0, mix, 0);
            let _ = graph.link(gradient, 0, mix, 1);
            let _ = graph.link(noise_node, 0, mix, 2);
            let _ = graph.link(mix, 0, output, 0);
            mix
        } else {
            let _ = graph.link(colour_node, 0, output, 0);
            colour_node
        };
        let _ = base;
        let roughness_node = graph.add_node(
            ShaderNodeKind::Roughness {
                value: roughness,
                variation: 0.0,
                scale: 4.0,
            },
            [220.0, 250.0],
        );
        let _ = graph.link(roughness_node, 0, output, 2);
        if target == ShaderTarget::Leaf {
            let translucency = graph.add_node(
                ShaderNodeKind::Translucency {
                    strength: 0.45,
                    warmth: [1.18, 1.22, 0.90],
                },
                [220.0, 160.0],
            );
            let _ = graph.link(translucency, 0, output, 3);
        }
        if target == ShaderTarget::Snow {
            graph.nodes.retain(|node| node.id != roughness_node);
            graph
                .links
                .retain(|link| link.from != roughness_node && link.to != roughness_node);
            let snow = graph.add_node(
                ShaderNodeKind::Snow {
                    color: [0.93, 0.95, 1.0],
                    amount: 0.9,
                    threshold: 0.35,
                },
                [220.0, 168.0],
            );
            let _ = graph.link(colour_node, 0, snow, 0);
            let _ = graph.link(snow, 1, output, 0);
        }
        graph
    }

    /// Set the colour, roughness and noise amount of the graph in place, as
    /// the `--shader-*` flags and the MCP options do. Missing nodes are added
    /// where the graph needs them.
    pub fn set_values(
        &mut self,
        colour: Option<[f32; 3]>,
        roughness: Option<f32>,
        noise: Option<f32>,
    ) {
        let Some(output) = self.output_node().map(|node| node.id) else {
            return;
        };
        let reachable: HashSet<u32> = self.reachable_nodes().into_iter().collect();
        // The socket whose feed is the visible base colour. In a snow graph a
        // Snow node takes the base colour and feeds the output.
        let mut base_consumer = (output, 0usize);
        if self.target == ShaderTarget::Snow
            && let Some((source, _)) = self.input_source(output, 0)
            && matches!(
                self.node(source).map(|node| &node.kind),
                Some(ShaderNodeKind::Snow { .. })
            )
        {
            base_consumer = (source, 0);
        }
        let colour = colour.map(|c| {
            [
                clean(c[0], 0.0, 1.0),
                clean(c[1], 0.0, 1.0),
                clean(c[2], 0.0, 1.0),
            ]
        });
        // Colour: update the reachable Colour node, or add one when the base is open.
        let reachable_colour = self
            .nodes
            .iter()
            .find(|node| {
                reachable.contains(&node.id) && matches!(node.kind, ShaderNodeKind::Colour { .. })
            })
            .map(|node| node.id);
        if let Some(value) = colour {
            if let Some(id) = reachable_colour {
                if let Some(ShaderNodeKind::Colour { color, .. }) =
                    self.node_mut(id).map(|node| &mut node.kind)
                {
                    *color = value;
                }
            } else if self
                .input_source(base_consumer.0, base_consumer.1)
                .is_none()
            {
                let pos = self.free_spot();
                let id = self.add_node(
                    ShaderNodeKind::Colour {
                        color: value,
                        alpha: 1.0,
                    },
                    pos,
                );
                let _ = self.link(id, 0, base_consumer.0, base_consumer.1);
            }
        }
        // Roughness: update the reachable Roughness node, or add one at the output.
        if let Some(value) = roughness {
            let reachable_roughness = self
                .nodes
                .iter()
                .find(|node| {
                    reachable.contains(&node.id)
                        && matches!(node.kind, ShaderNodeKind::Roughness { .. })
                })
                .map(|node| node.id);
            if let Some(id) = reachable_roughness {
                if let Some(ShaderNodeKind::Roughness { value: v, .. }) =
                    self.node_mut(id).map(|node| &mut node.kind)
                {
                    *v = clean(value, 0.02, 1.0);
                }
            } else if self.input_source(output, 2).is_none() {
                let pos = self.free_spot();
                let id = self.add_node(
                    ShaderNodeKind::Roughness {
                        value: clean(value, 0.02, 1.0),
                        variation: 0.0,
                        scale: 4.0,
                    },
                    pos,
                );
                let _ = self.link(id, 0, output, 2);
            }
        }
        // Noise: turn the Mix factor that the noise feeds, or add a Noise, a
        // Gradient and a Mix in front of the base when there is none yet.
        if let Some(amount) = noise {
            let amount = clean(amount, 0.0, 1.0);
            let noise_mix = self
                .nodes
                .iter()
                .find(|node| {
                    if !reachable.contains(&node.id)
                        || !matches!(node.kind, ShaderNodeKind::Mix { .. })
                    {
                        return false;
                    }
                    match self.input_source(node.id, 2) {
                        Some((source, _)) => matches!(
                            self.node(source).map(|n| &n.kind),
                            Some(ShaderNodeKind::Noise { .. })
                        ),
                        None => false,
                    }
                })
                .map(|node| node.id);
            if let Some(id) = noise_mix {
                if let Some(ShaderNodeKind::Mix { factor, .. }) =
                    self.node_mut(id).map(|node| &mut node.kind)
                {
                    *factor = amount;
                }
            } else if amount > 0.0 {
                let base_source = match self.input_source(base_consumer.0, base_consumer.1) {
                    Some(source) => source,
                    None => {
                        let pos = self.free_spot();
                        let base = colour.unwrap_or_else(|| self.target.default_colour());
                        let id = self.add_node(
                            ShaderNodeKind::Colour {
                                color: base,
                                alpha: 1.0,
                            },
                            pos,
                        );
                        let _ = self.link(id, 0, base_consumer.0, base_consumer.1);
                        (id, 0)
                    }
                };
                let base = colour.unwrap_or_else(|| self.target.default_colour());
                let top = self.free_spot()[1];
                let gradient = self.add_node(
                    ShaderNodeKind::Gradient {
                        kind: GradientKind::Vertical,
                        start: base.map(|c| (c * 0.65).clamp(0.0, 1.0)),
                        end: base.map(|c| (c * 1.20 + 0.05).clamp(0.0, 1.0)),
                        position: 0.5,
                        amount: 0.85,
                    },
                    [20.0, top + 120.0],
                );
                let noise_id = self.add_node(
                    ShaderNodeKind::Noise {
                        kind: NoiseKind::Perlin,
                        scale: 6.0,
                        detail: 3.0,
                        seed: 3,
                    },
                    [20.0, top + 260.0],
                );
                let mix = self.add_node(
                    ShaderNodeKind::Mix {
                        mode: MixMode::Mix,
                        factor: amount,
                    },
                    [220.0, top + 60.0],
                );
                let _ = self.link(base_source.0, base_source.1, mix, 0);
                let _ = self.link(gradient, 0, mix, 1);
                let _ = self.link(noise_id, 0, mix, 2);
                let _ = self.link(mix, 0, base_consumer.0, base_consumer.1);
            }
        }
    }

    /// A free canvas spot below the existing nodes.
    fn free_spot(&self) -> [f32; 2] {
        let low = self
            .nodes
            .iter()
            .map(|node| node.pos[1])
            .fold(-40.0f32, f32::max);
        [20.0, low + 130.0]
    }

    /// The next free node id.
    pub fn add_node(&mut self, kind: ShaderNodeKind, pos: [f32; 2]) -> u32 {
        if self.next_id == 0 {
            self.next_id = self
                .nodes
                .iter()
                .map(|node| node.id)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
        }
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.nodes.push(ShaderNode {
            id,
            kind: kind.fresh(),
            pos,
        });
        id
    }

    pub fn node(&self, id: u32) -> Option<&ShaderNode> {
        self.nodes.iter().find(|node| node.id == id)
    }

    pub fn node_mut(&mut self, id: u32) -> Option<&mut ShaderNode> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }

    pub fn output_node(&self) -> Option<&ShaderNode> {
        self.nodes
            .iter()
            .find(|node| matches!(node.kind, ShaderNodeKind::Output))
    }

    /// Remove a node and every link that touches it.
    pub fn remove_node(&mut self, id: u32) -> bool {
        let before = self.nodes.len();
        self.nodes.retain(|node| node.id != id);
        if self.nodes.len() == before {
            return false;
        }
        self.links.retain(|link| link.from != id && link.to != id);
        true
    }

    /// Remove the link at `index`.
    pub fn unlink(&mut self, index: usize) -> bool {
        if index < self.links.len() {
            self.links.remove(index);
            true
        } else {
            false
        }
    }

    /// True when `to` can be reached from `from` by following links.
    fn reaches(&self, from: u32, to: u32) -> bool {
        let mut stack = vec![from];
        let mut seen = HashSet::new();
        while let Some(id) = stack.pop() {
            if id == to {
                return true;
            }
            if !seen.insert(id) {
                continue;
            }
            for link in self.links.iter().filter(|link| link.from == id) {
                stack.push(link.to);
            }
        }
        false
    }

    /// Join an output socket to an input socket. The socket kinds must match,
    /// and a link that would make a loop is refused. An existing link into the
    /// same input is replaced.
    pub fn link(
        &mut self,
        from: u32,
        from_socket: usize,
        to: u32,
        to_socket: usize,
    ) -> Result<(), String> {
        if from == to {
            return Err("A node cannot link to itself.".to_owned());
        }
        let from_node = self
            .node(from)
            .ok_or_else(|| format!("No shader node {from}."))?;
        let to_node = self
            .node(to)
            .ok_or_else(|| format!("No shader node {to}."))?;
        let out =
            from_node.kind.outputs().get(from_socket).ok_or_else(|| {
                format!("{} has no output {from_socket}.", from_node.kind.label())
            })?;
        let input = to_node
            .kind
            .inputs()
            .get(to_socket)
            .ok_or_else(|| format!("{} has no input {to_socket}.", to_node.kind.label()))?;
        if out.kind != input.kind {
            return Err(format!(
                "{} output '{}' is {} and {} input '{}' is {}; link matching sockets.",
                from_node.kind.label(),
                out.name,
                out.kind.label(),
                to_node.kind.label(),
                input.name,
                input.kind.label()
            ));
        }
        if self.reaches(to, from) {
            return Err("That link would make a loop.".to_owned());
        }
        self.links
            .retain(|link| !(link.to == to && link.to_socket == to_socket));
        self.links.push(ShaderLink {
            from,
            from_socket,
            to,
            to_socket,
        });
        Ok(())
    }

    /// The output socket that feeds an input socket, if any.
    pub fn input_source(&self, to: u32, to_socket: usize) -> Option<(u32, usize)> {
        self.links
            .iter()
            .find(|link| link.to == to && link.to_socket == to_socket)
            .map(|link| (link.from, link.from_socket))
    }

    /// True when the graph is valid: every link joins real matching sockets
    /// and there is no loop.
    pub fn validate(&self) -> Result<(), String> {
        for link in &self.links {
            let from_node = self
                .node(link.from)
                .ok_or_else(|| format!("Link from missing node {}.", link.from))?;
            let to_node = self
                .node(link.to)
                .ok_or_else(|| format!("Link to missing node {}.", link.to))?;
            let out = from_node
                .kind
                .outputs()
                .get(link.from_socket)
                .ok_or_else(|| format!("Link from a missing output on {}.", link.from))?;
            let input = to_node
                .kind
                .inputs()
                .get(link.to_socket)
                .ok_or_else(|| format!("Link to a missing input on {}.", link.to))?;
            if out.kind != input.kind {
                return Err(format!(
                    "Link joins {} to {}.",
                    out.kind.label(),
                    input.kind.label()
                ));
            }
            if link.from == link.to {
                return Err("A node links to itself.".to_owned());
            }
        }
        // A loop has more edges than a tree can take. Walk each link's target
        // to see whether it comes back to the source.
        for link in &self.links {
            let mut stack = vec![link.to];
            let mut seen: HashSet<u32> = HashSet::new();
            while let Some(id) = stack.pop() {
                if id == link.from {
                    return Err("The graph has a loop.".to_owned());
                }
                if !seen.insert(id) {
                    continue;
                }
                for next in self.links.iter().filter(|other| other.from == id) {
                    stack.push(next.to);
                }
            }
        }
        Ok(())
    }

    /// Clamp every node value into its range and drop links to missing nodes.
    pub fn clamped(&self) -> Self {
        let mut graph = self.clone();
        graph.version = SHADER_VERSION;
        if graph.next_id == 0 {
            graph.next_id = graph
                .nodes
                .iter()
                .map(|node| node.id)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
        }
        for node in &mut graph.nodes {
            if !node.pos[0].is_finite() || !node.pos[1].is_finite() {
                node.pos = [20.0, 20.0];
            }
            node.pos[0] = node.pos[0].clamp(-2000.0, 4000.0);
            node.pos[1] = node.pos[1].clamp(-2000.0, 4000.0);
            normalize_node(&mut node.kind);
        }
        let ids: HashSet<u32> = graph.nodes.iter().map(|node| node.id).collect();
        graph
            .links
            .retain(|link| ids.contains(&link.from) && ids.contains(&link.to));
        graph
    }

    /// Arrange every node in columns by dependency depth and rows by node
    /// order, keeping every node and link. Output sits in the last column.
    pub fn tidy_layout(&mut self) {
        if self.nodes.is_empty() {
            return;
        }
        let ids: Vec<u32> = self.nodes.iter().map(|node| node.id).collect();
        let index_of = |id: u32| ids.iter().position(|other| *other == id).unwrap_or(0);
        let count = ids.len();
        let mut layer = vec![0usize; count];
        // Relax the longest path from sources. A bounded pass count keeps a
        // malformed cycle from looping forever.
        for _ in 0..count.max(1) {
            let mut moved = false;
            for link in &self.links {
                let from = index_of(link.from);
                let to = index_of(link.to);
                if from == to || !ids.contains(&link.from) || !ids.contains(&link.to) {
                    continue;
                }
                let candidate = layer[from].saturating_add(1).min(count);
                if candidate > layer[to] {
                    layer[to] = candidate;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        let mut columns: Vec<Vec<usize>> = vec![Vec::new(); count + 1];
        for (slot, id) in ids.iter().enumerate() {
            let is_output = matches!(
                self.node(*id).map(|node| &node.kind),
                Some(ShaderNodeKind::Output)
            );
            let col = if is_output {
                count
            } else {
                layer[slot].min(count.saturating_sub(1))
            };
            columns[col].push(slot);
        }
        // Compress empty columns so nodes stay close together.
        let columns: Vec<Vec<usize>> = columns.into_iter().filter(|col| !col.is_empty()).collect();
        for (col, slots) in columns.iter().enumerate() {
            for (row, slot) in slots.iter().enumerate() {
                if let Some(node) = self.node_mut(ids[*slot]) {
                    node.pos = [24.0 + col as f32 * 232.0, 24.0 + row as f32 * 132.0];
                }
            }
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("Cannot write shader graph: {e}"))
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let value: serde_json::Value = serde_json::from_str(text)
            .map_err(|e| format!("Cannot read shader graph JSON: {e}"))?;
        let graph: Self = serde_json::from_value(value)
            .map_err(|e| format!("Cannot read shader graph JSON: {e}"))?;
        let graph = graph.clamped();
        graph.validate()?;
        Ok(graph)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let text =
            fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
        Self::from_json(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = self.to_json()?;
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
        }
        fs::write(path, text).map_err(|e| format!("Cannot write {}: {e}", path.display()))
    }

    /// The ids of nodes that feed an input of the Output node.
    pub fn reachable_nodes(&self) -> Vec<u32> {
        let Some(output) = self.output_node() else {
            return Vec::new();
        };
        let mut seen = HashSet::new();
        let mut stack = Vec::new();
        for link in self.links.iter().filter(|link| link.to == output.id) {
            stack.push(link.from);
        }
        let mut order = Vec::new();
        while let Some(id) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            order.push(id);
            for link in self.links.iter().filter(|link| link.to == id) {
                stack.push(link.from);
            }
        }
        // Keep the graph's own node order so reports are stable.
        self.nodes
            .iter()
            .filter(|node| seen.contains(&node.id))
            .map(|node| node.id)
            .collect()
    }

    /// Evaluate the Output at one surface sample. Texture images are cached in
    /// `cache` for the whole call, so a mesh preview loads each image once.
    pub fn evaluate_cached(
        &self,
        ctx: &ShadeContext,
        cache: &mut HashMap<String, Option<image::RgbaImage>>,
    ) -> ShadeResult {
        let mut values: HashMap<(u32, usize), SocketValue> = HashMap::new();
        let mut visit_state: HashMap<u32, u8> = HashMap::new();
        for link in &self.links {
            self.eval_node(link.from, ctx, cache, &mut values, &mut visit_state, 0);
        }
        let Some(output) = self.output_node() else {
            return ShadeResult::fallback(ctx);
        };
        self.eval_node(output.id, ctx, cache, &mut values, &mut visit_state, 0);
        let read_colour = |socket: usize, default: [f32; 3]| -> [f32; 3] {
            match values.get(&(output.id, socket)) {
                Some(SocketValue::Colour(colour)) => [colour[0], colour[1], colour[2]],
                _ => default,
            }
        };
        let read_float = |socket: usize, default: f32| -> f32 {
            match values.get(&(output.id, socket)) {
                Some(SocketValue::Float(value)) => *value,
                _ => default,
            }
        };
        let read_normal = |socket: usize, default: [f32; 3]| -> [f32; 3] {
            match values.get(&(output.id, socket)) {
                Some(SocketValue::Normal(normal)) => *normal,
                _ => default,
            }
        };
        let base_color = read_colour(0, ctx.fallback).map(|c| clean(c, 0.0, 1.0));
        let normal = normalize3(read_normal(1, ctx.normal));
        let roughness = clean(read_float(2, 0.75), 0.02, 1.0);
        let translucency = clean(read_float(3, 0.0), 0.0, 1.0);
        let mut snow_amount = 0.0f32;
        let mut snow_color = crate::tree::season::snow_color();
        for node in &self.nodes {
            if let ShaderNodeKind::Snow {
                color,
                amount,
                threshold,
            } = &node.kind
            {
                let cover = snow_cover_at(ctx.normal[1], *threshold, *amount);
                if cover > snow_amount {
                    snow_amount = cover;
                    snow_color = color.map(|c| clean(c, 0.0, 1.0));
                }
            }
        }
        ShadeResult {
            base_color,
            normal,
            roughness,
            translucency,
            snow: snow_amount,
            snow_color,
        }
    }

    /// Evaluate the Output at one surface sample.
    pub fn evaluate(&self, ctx: &ShadeContext) -> ShadeResult {
        let mut cache = HashMap::new();
        self.evaluate_cached(ctx, &mut cache)
    }

    pub fn evaluate_value(&self, ctx: &ShadeContext) -> serde_json::Value {
        let result = self.evaluate(ctx);
        serde_json::json!(result)
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_node(
        &self,
        id: u32,
        ctx: &ShadeContext,
        cache: &mut HashMap<String, Option<image::RgbaImage>>,
        values: &mut HashMap<(u32, usize), SocketValue>,
        visit_state: &mut HashMap<u32, u8>,
        depth: u32,
    ) {
        if depth > 64 {
            return;
        }
        match visit_state.get(&id).copied() {
            Some(2) => return,
            Some(1) => return,
            _ => {}
        }
        visit_state.insert(id, 1);
        let Some(node) = self.node(id) else {
            return;
        };
        for link in self.links.iter().filter(|link| link.to == id) {
            self.eval_node(link.from, ctx, cache, values, visit_state, depth + 1);
        }
        let linked = |socket: usize| -> Option<SocketValue> {
            self.links
                .iter()
                .find(|link| link.to == id && link.to_socket == socket)
                .and_then(|link| values.get(&(link.from, link.from_socket)).copied())
        };
        let colour_input = |socket: usize, default: [f32; 3]| -> [f32; 3] {
            match linked(socket) {
                Some(SocketValue::Colour(colour)) => [colour[0], colour[1], colour[2]],
                _ => default,
            }
        };
        let float_input = |socket: usize, default: f32| -> f32 {
            match linked(socket) {
                Some(SocketValue::Float(value)) => value,
                _ => default,
            }
        };
        let normal_input = |socket: usize, default: [f32; 3]| -> [f32; 3] {
            match linked(socket) {
                Some(SocketValue::Normal(normal)) => normalize3(normal),
                _ => normalize3(default),
            }
        };
        match &node.kind {
            ShaderNodeKind::Colour { color, alpha } => {
                let color = color.map(|c| clean(c, 0.0, 1.0));
                values.insert(
                    (id, 0),
                    SocketValue::Colour([color[0], color[1], color[2], clean(*alpha, 0.0, 1.0)]),
                );
            }
            ShaderNodeKind::Texture { path, tiling, tint } => {
                let tiling = clean(*tiling, 0.05, 64.0);
                let base_uv = match linked(0) {
                    Some(SocketValue::Colour(c)) => [c[0], c[1]],
                    _ => ctx.uv,
                };
                let uv = [base_uv[0] * tiling, base_uv[1] * tiling];
                let (rgb, alpha) = sample_texture(path, uv, cache);
                let tint = tint.map(|c| clean(c, 0.0, 2.0));
                values.insert(
                    (id, 0),
                    SocketValue::Colour([
                        clean(rgb[0] * tint[0], 0.0, 1.0),
                        clean(rgb[1] * tint[1], 0.0, 1.0),
                        clean(rgb[2] * tint[2], 0.0, 1.0),
                        1.0,
                    ]),
                );
                values.insert((id, 1), SocketValue::Float(alpha));
            }
            ShaderNodeKind::Noise {
                kind,
                scale,
                detail,
                seed,
            } => {
                let uv = match linked(0) {
                    Some(SocketValue::Colour(c)) => [c[0], c[1]],
                    _ => ctx.uv,
                };
                let value = procedural_noise(
                    *kind,
                    uv,
                    clean(*scale, 0.01, 256.0),
                    clean(*detail, 1.0, 8.0),
                    *seed,
                );
                values.insert((id, 0), SocketValue::Float(value));
                values.insert((id, 1), SocketValue::Colour([value, value, value, 1.0]));
            }
            ShaderNodeKind::Gradient {
                kind,
                start,
                end,
                position,
                amount,
            } => {
                let uv = match linked(1) {
                    Some(SocketValue::Colour(c)) => [c[0], c[1]],
                    _ => ctx.uv,
                };
                let factor = float_input(0, gradient_factor_uv(*kind, ctx, uv));
                let amount = clean(*amount, 0.0, 1.0);
                let t = clean(
                    factor * amount + (1.0 - amount) * clean(*position, 0.0, 1.0),
                    0.0,
                    1.0,
                );
                let start = start.map(|c| clean(c, 0.0, 1.0));
                let end = end.map(|c| clean(c, 0.0, 1.0));
                let colour = [
                    start[0] + (end[0] - start[0]) * t,
                    start[1] + (end[1] - start[1]) * t,
                    start[2] + (end[2] - start[2]) * t,
                ];
                values.insert(
                    (id, 0),
                    SocketValue::Colour([colour[0], colour[1], colour[2], 1.0]),
                );
            }
            ShaderNodeKind::Mix { mode, factor } => {
                let a = colour_input(0, ctx.fallback);
                let b = colour_input(1, ctx.fallback);
                let f = clean(float_input(2, *factor), 0.0, 1.0);
                let mut out = [0.0f32; 3];
                for channel in 0..3 {
                    let av = clean(a[channel], 0.0, 1.0);
                    let bv = clean(b[channel], 0.0, 1.0);
                    let mixed = av + (bv - av) * f;
                    out[channel] = match mode {
                        MixMode::Mix => mixed,
                        MixMode::Add => (av + bv * f).clamp(0.0, 1.0),
                        MixMode::Multiply => (av * (1.0 - f + bv * f)).clamp(0.0, 1.0),
                        MixMode::Screen => (1.0 - (1.0 - av) * (1.0 - bv * f)).clamp(0.0, 1.0),
                        MixMode::Overlay => {
                            if av < 0.5 {
                                (2.0 * av * mixed).clamp(0.0, 1.0)
                            } else {
                                (1.0 - 2.0 * (1.0 - av) * (1.0 - mixed)).clamp(0.0, 1.0)
                            }
                        }
                    };
                }
                values.insert((id, 0), SocketValue::Colour([out[0], out[1], out[2], 1.0]));
            }
            ShaderNodeKind::Fresnel {
                power,
                bias,
                strength,
            } => {
                let normal = normal_input(0, ctx.normal);
                let view = normalize3(ctx.view);
                let facing = (normal[0] * view[0] + normal[1] * view[1] + normal[2] * view[2])
                    .abs()
                    .clamp(0.0, 1.0);
                let f = clean(
                    (1.0 - facing).powf(clean(*power, 0.05, 8.0)) * clean(*strength, 0.0, 1.0)
                        + clean(*bias, 0.0, 1.0),
                    0.0,
                    1.0,
                );
                values.insert((id, 0), SocketValue::Float(f));
            }
            ShaderNodeKind::Translucency { strength, warmth } => {
                let base = colour_input(0, ctx.fallback).map(|c| clean(c, 0.0, 1.0));
                let t = clean(*strength, 0.0, 1.0);
                let warmth = warmth.map(|c| clean(c, 0.0, 2.0));
                let colour = [
                    clean(base[0] * (1.0 + (warmth[0] - 1.0) * t), 0.0, 1.0),
                    clean(base[1] * (1.0 + (warmth[1] - 1.0) * t), 0.0, 1.0),
                    clean(base[2] * (1.0 + (warmth[2] - 1.0) * t), 0.0, 1.0),
                ];
                values.insert((id, 0), SocketValue::Float(t));
                values.insert(
                    (id, 1),
                    SocketValue::Colour([colour[0], colour[1], colour[2], 1.0]),
                );
            }
            ShaderNodeKind::Normal {
                map,
                strength,
                bump,
                scale,
            } => {
                let base = normal_input(0, ctx.normal);
                let height = float_input(1, ctx.height);
                let strength = clean(*strength, 0.0, 2.0);
                let bump = clean(*bump, 0.0, 1.0);
                let scale = clean(*scale, 0.05, 64.0);
                let normal = if strength > 0.0 && (!map.trim().is_empty() || bump > 0.0) {
                    let sample = |u: f32,
                                  v: f32,
                                  cache: &mut HashMap<String, Option<image::RgbaImage>>|
                     -> f32 {
                        if map.trim().is_empty() {
                            value_noise(u * scale, v * scale, 1)
                        } else {
                            let (rgb, _) = sample_texture(map, [u * scale, v * scale], cache);
                            rgb[0] * 0.299 + rgb[1] * 0.587 + rgb[2] * 0.114
                        }
                    };
                    let step = 0.02;
                    let h0 = sample(ctx.uv[0], ctx.uv[1], cache);
                    let hx = sample(ctx.uv[0] + step, ctx.uv[1], cache);
                    let hy = sample(ctx.uv[0], ctx.uv[1] + step, cache);
                    let gain = strength * bump.max(0.25) * (0.5 + height * 0.5) * 18.0;
                    let du = (hx - h0) * gain;
                    let dv = (hy - h0) * gain;
                    normalize3([base[0] - du, base[1] + dv, base[2] - du * 0.5])
                } else {
                    base
                };
                values.insert((id, 0), SocketValue::Normal(normal));
            }
            ShaderNodeKind::Roughness {
                value,
                variation,
                scale,
            } => {
                let base = float_input(0, *value);
                let variation = clean(*variation, 0.0, 1.0);
                let n = value_noise(
                    ctx.uv[0] * clean(*scale, 0.05, 64.0),
                    ctx.uv[1] * clean(*scale, 0.05, 64.0),
                    7,
                );
                let roughness = clean(base + (n - 0.5) * variation, 0.02, 1.0);
                values.insert((id, 0), SocketValue::Float(roughness));
            }
            ShaderNodeKind::Snow {
                color,
                amount,
                threshold,
            } => {
                let base = colour_input(0, ctx.fallback).map(|c| clean(c, 0.0, 1.0));
                let normal = normal_input(1, ctx.normal);
                let cover = snow_cover_at(normal[1], *threshold, *amount);
                let snow = color.map(|c| clean(c, 0.0, 1.0));
                let colour = [
                    base[0] + (snow[0] - base[0]) * cover,
                    base[1] + (snow[1] - base[1]) * cover,
                    base[2] + (snow[2] - base[2]) * cover,
                ];
                values.insert((id, 0), SocketValue::Float(cover));
                values.insert(
                    (id, 1),
                    SocketValue::Colour([colour[0], colour[1], colour[2], 1.0]),
                );
            }
            ShaderNodeKind::Mapping {
                scale,
                offset,
                rotation,
            } => {
                let uv = match linked(0) {
                    Some(SocketValue::Colour(c)) => [c[0], c[1]],
                    _ => ctx.uv,
                };
                let (sin, cos) = clean(*rotation, -360.0, 360.0).to_radians().sin_cos();
                let dx = uv[0] - 0.5;
                let dy = uv[1] - 0.5;
                let sx = clean(scale[0], -64.0, 64.0);
                let sy = clean(scale[1], -64.0, 64.0);
                let ox = clean(offset[0], -64.0, 64.0);
                let oy = clean(offset[1], -64.0, 64.0);
                let u = (dx * cos - dy * sin) * sx + 0.5 + ox;
                let v = (dx * sin + dy * cos) * sy + 0.5 + oy;
                values.insert(
                    (id, 0),
                    SocketValue::Colour([clean(u, 0.0, 1.0), clean(v, 0.0, 1.0), 0.0, 1.0]),
                );
            }
            ShaderNodeKind::Curvature { radius, strength } => {
                let normal = normal_input(0, ctx.normal);
                let radius = clean(*radius, 0.25, 16.0);
                let strength = clean(*strength, 0.0, 2.0);
                let bend = (1.0 - normal[1].abs()).clamp(0.0, 1.0);
                let step = 0.02;
                let h0 = value_noise(ctx.uv[0] * radius, ctx.uv[1] * radius, 13);
                let hx = value_noise((ctx.uv[0] + step) * radius, ctx.uv[1] * radius, 13);
                let hy = value_noise(ctx.uv[0] * radius, (ctx.uv[1] + step) * radius, 13);
                let ridge = (((hx - h0).abs() + (hy - h0).abs()) * 9.0).clamp(0.0, 1.0);
                let value = clean((bend * 0.65 + ridge * 0.35) * strength, 0.0, 1.0);
                values.insert((id, 0), SocketValue::Float(value));
            }
            ShaderNodeKind::AmbientOcclusion { strength } => {
                let strength = clean(*strength, 0.0, 1.0);
                let value = clean(1.0 - (1.0 - clean(ctx.ao, 0.0, 1.0)) * strength, 0.0, 1.0);
                values.insert((id, 0), SocketValue::Float(value));
            }
            ShaderNodeKind::ObjectRandom { offset } => {
                let value =
                    (clean(ctx.random, -64.0, 64.0) + clean(*offset, -64.0, 64.0)).rem_euclid(1.0);
                values.insert((id, 0), SocketValue::Float(clean(value, 0.0, 1.0)));
            }
            ShaderNodeKind::HeightGradient { min_m, max_m } => {
                let min_m = clean(*min_m, -1000.0, 1000.0);
                let max_m = clean(*max_m, -1000.0, 1000.0);
                let value = if (max_m - min_m).abs() < 1e-4 {
                    0.5
                } else {
                    ((ctx.height_m - min_m) / (max_m - min_m)).clamp(0.0, 1.0)
                };
                values.insert((id, 0), SocketValue::Float(clean(value, 0.0, 1.0)));
            }
            ShaderNodeKind::ColorRamp { stops } => {
                let t = clean(float_input(0, 0.5), 0.0, 1.0);
                let mut ramp: Vec<RampStop> = if stops.is_empty() {
                    default_ramp_stops()
                } else {
                    stops.clone()
                };
                for stop in &mut ramp {
                    stop.position = clean(stop.position, 0.0, 1.0);
                    for c in stop.color.iter_mut() {
                        *c = clean(*c, 0.0, 1.0);
                    }
                }
                ramp.sort_by(|a, b| {
                    a.position
                        .partial_cmp(&b.position)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                let mut colour = ramp[0].color;
                if t <= ramp[0].position {
                    colour = ramp[0].color;
                } else if t >= ramp[ramp.len() - 1].position {
                    colour = ramp[ramp.len() - 1].color;
                } else {
                    for pair in ramp.windows(2) {
                        if t >= pair[0].position && t <= pair[1].position {
                            let span = (pair[1].position - pair[0].position).max(1e-5);
                            let f = (t - pair[0].position) / span;
                            for c in 0..3 {
                                colour[c] =
                                    pair[0].color[c] + (pair[1].color[c] - pair[0].color[c]) * f;
                            }
                            break;
                        }
                    }
                }
                values.insert(
                    (id, 0),
                    SocketValue::Colour([
                        clean(colour[0], 0.0, 1.0),
                        clean(colour[1], 0.0, 1.0),
                        clean(colour[2], 0.0, 1.0),
                        1.0,
                    ]),
                );
            }
            ShaderNodeKind::Add { a, b } => {
                let value = clean(float_input(0, *a) + float_input(1, *b), 0.0, 8.0);
                values.insert((id, 0), SocketValue::Float(value));
                values.insert(
                    (id, 1),
                    SocketValue::Colour([
                        clean(value, 0.0, 1.0),
                        clean(value, 0.0, 1.0),
                        clean(value, 0.0, 1.0),
                        1.0,
                    ]),
                );
            }
            ShaderNodeKind::Multiply { a, b } => {
                let value = clean(float_input(0, *a) * float_input(1, *b), 0.0, 8.0);
                values.insert((id, 0), SocketValue::Float(value));
                values.insert(
                    (id, 1),
                    SocketValue::Colour([
                        clean(value, 0.0, 1.0),
                        clean(value, 0.0, 1.0),
                        clean(value, 0.0, 1.0),
                        1.0,
                    ]),
                );
            }
            ShaderNodeKind::Power { base, exponent } => {
                let base = float_input(0, *base).max(0.0);
                let exponent = clean(float_input(1, *exponent), 0.0, 8.0);
                let value = clean(base.powf(exponent), 0.0, 8.0);
                values.insert((id, 0), SocketValue::Float(value));
                values.insert(
                    (id, 1),
                    SocketValue::Colour([
                        clean(value, 0.0, 1.0),
                        clean(value, 0.0, 1.0),
                        clean(value, 0.0, 1.0),
                        1.0,
                    ]),
                );
            }
            ShaderNodeKind::Clamp { min, max } => {
                let low = clean(min.min(*max), -8.0, 8.0);
                let high = clean(min.max(*max), -8.0, 8.0);
                let value =
                    clean(float_input(0, low), 0.0, 1.0).clamp(low.min(high), low.max(high));
                values.insert((id, 0), SocketValue::Float(value));
            }
            ShaderNodeKind::SeparateColor => {
                let colour = colour_input(0, ctx.fallback);
                values.insert((id, 0), SocketValue::Float(clean(colour[0], 0.0, 1.0)));
                values.insert((id, 1), SocketValue::Float(clean(colour[1], 0.0, 1.0)));
                values.insert((id, 2), SocketValue::Float(clean(colour[2], 0.0, 1.0)));
            }
            ShaderNodeKind::CombineColor => {
                let r = clean(float_input(0, ctx.fallback[0]), 0.0, 1.0);
                let g = clean(float_input(1, ctx.fallback[1]), 0.0, 1.0);
                let b = clean(float_input(2, ctx.fallback[2]), 0.0, 1.0);
                values.insert((id, 0), SocketValue::Colour([r, g, b, 1.0]));
            }
            ShaderNodeKind::Bump { strength, distance } => {
                let base = normal_input(0, ctx.normal);
                let height = float_input(1, ctx.height_m);
                let strength = clean(*strength, 0.0, 2.0);
                let distance = clean(*distance, 0.0, 32.0);
                let step = 0.02;
                let scale = 4.0 + distance * 2.0;
                let h0 = value_noise(ctx.uv[0] * scale, ctx.uv[1] * scale, 29);
                let hx = value_noise((ctx.uv[0] + step) * scale, ctx.uv[1] * scale, 29);
                let hy = value_noise(ctx.uv[0] * scale, (ctx.uv[1] + step) * scale, 29);
                let gain = strength
                    * (0.25 + distance.clamp(0.0, 8.0) * 0.2)
                    * (0.4 + height.clamp(0.0, 2.0) * 0.3);
                let du = (hx - h0) * gain * 18.0;
                let dv = (hy - h0) * gain * 18.0;
                let normal = if strength > 0.0 {
                    normalize3([base[0] - du, base[1] + dv, base[2] - du * 0.5])
                } else {
                    base
                };
                values.insert((id, 0), SocketValue::Normal(normal));
            }
            ShaderNodeKind::Output => {
                let base = colour_input(0, ctx.fallback);
                let normal = normal_input(1, ctx.normal);
                let roughness = float_input(2, 0.75);
                let translucency = float_input(3, 0.0);
                values.insert(
                    (id, 0),
                    SocketValue::Colour([base[0], base[1], base[2], 1.0]),
                );
                values.insert((id, 1), SocketValue::Normal(normal));
                values.insert((id, 2), SocketValue::Float(roughness));
                values.insert((id, 3), SocketValue::Float(translucency));
            }
        }
        visit_state.insert(id, 2);
    }

    /// Compile the graph into the small look the viewport shader reads: a
    /// baked base colour, a secondary colour from a second sample, and the
    /// strength of the procedural noise and gradient terms.
    pub fn look(&self, ctx: &ShadeContext) -> ShaderLook {
        let result = self.evaluate(ctx);
        let second_ctx = ShadeContext {
            uv: [0.78, 0.22],
            height: 0.86,
            ..*ctx
        };
        let second = self.evaluate(&second_ctx);
        let reachable: HashSet<u32> = self.reachable_nodes().into_iter().collect();
        let mut has_noise = false;
        let mut has_gradient = false;
        let mut noise_scale = 4.0;
        let mut noise_seed = 0.0;
        let mut noise_kind = 0.0;
        let mut gradient_mode = 0.0;
        let mut normal_strength = 0.0f32;
        for node in &self.nodes {
            if !reachable.contains(&node.id) {
                continue;
            }
            match &node.kind {
                ShaderNodeKind::Noise {
                    kind, scale, seed, ..
                } => {
                    if !has_noise {
                        has_noise = true;
                        noise_scale = scale.clamp(0.05, 64.0);
                        noise_seed = (*seed % 997) as f32;
                        noise_kind = kind.code();
                    }
                }
                ShaderNodeKind::Gradient { kind, .. } => {
                    if !has_gradient {
                        has_gradient = true;
                        gradient_mode = kind.code();
                    }
                }
                ShaderNodeKind::Normal { strength, bump, .. } => {
                    normal_strength =
                        normal_strength.max((strength * bump.max(0.25)).clamp(0.0, 1.0));
                }
                ShaderNodeKind::Bump { strength, .. } => {
                    normal_strength = normal_strength.max(strength.clamp(0.0, 1.0));
                }
                _ => {}
            }
        }
        ShaderLook {
            target: self.target,
            base_color: result.base_color,
            secondary_color: second.base_color,
            noise_strength: if has_noise { 0.62 } else { 0.0 },
            noise_scale: if has_noise { noise_scale } else { 1.0 },
            noise_seed: if has_noise { noise_seed } else { 0.0 },
            noise_kind: if has_noise { noise_kind } else { 0.0 },
            gradient_strength: if has_gradient { 0.70 } else { 0.0 },
            gradient_mode: if has_gradient { gradient_mode } else { 0.0 },
            roughness: result.roughness,
            translucency: result.translucency,
            normal_strength,
            snow_amount: result.snow,
            snow_color: result.snow_color,
            has_noise,
            has_gradient,
        }
    }

    /// The export report for glTF and OBJ. Every node that cannot travel to
    /// glTF as it is gets baked and listed, so nothing is dropped silently.
    pub fn export_report(&self, fallback: [f32; 3], snow: f32) -> ShaderExportReport {
        let ctx = ShadeContext {
            fallback,
            snow,
            ..ShadeContext::default()
        };
        let evaluated = self.evaluate(&ctx);
        let mut dropped: Vec<ShaderDrop> = Vec::new();
        let mut exact_nodes: Vec<String> = Vec::new();
        let mut exported: HashSet<u32> = HashSet::new();
        let mut base_color = evaluated.base_color;
        let mut roughness = evaluated.roughness;
        let Some(output) = self.output_node() else {
            dropped.push(ShaderDrop {
                node: "output",
                label: "Output".to_owned(),
                reason: "the graph has no Output node; the fallback material colour is used"
                    .to_owned(),
            });
            return self.finish_report(
                fallback,
                evaluated,
                base_color,
                roughness,
                dropped,
                Vec::new(),
            );
        };
        // Base Colour: a Colour node strays straight into baseColorFactor.
        match self.input_source(output.id, 0) {
            Some((node_id, _)) => {
                if let Some(node) = self.node(node_id) {
                    if let ShaderNodeKind::Colour { color, .. } = &node.kind {
                        base_color = color.map(|c| clean(c, 0.0, 1.0));
                        if exported.insert(node_id) {
                            exact_nodes.push(format!(
                                "{} ({})",
                                node.kind.label(),
                                node.kind.node_name()
                            ));
                        }
                    }
                }
            }
            None => {
                base_color = fallback;
            }
        }
        // Roughness: a constant Roughness node goes straight into roughnessFactor.
        if let Some((node_id, _)) = self.input_source(output.id, 2)
            && let Some(node) = self.node(node_id)
            && let ShaderNodeKind::Roughness {
                value, variation, ..
            } = &node.kind
        {
            if clean(*variation, 0.0, 1.0) <= 1e-6 {
                roughness = clean(*value, 0.02, 1.0);
                if exported.insert(node_id) {
                    exact_nodes.push(format!("{} ({})", node.kind.label(), node.kind.node_name()));
                }
            } else {
                roughness = evaluated.roughness;
                dropped.push(ShaderDrop {
                    node: "roughness",
                    label: "Roughness variation".to_owned(),
                    reason: "procedural roughness variation is baked to a constant roughnessFactor"
                        .to_owned(),
                });
                exported.insert(node_id);
            }
        }
        // Every other reachable node is a drop with its reason.
        let reachable = self.reachable_nodes();
        for node_id in reachable {
            if exported.contains(&node_id) {
                continue;
            }
            let Some(node) = self.node(node_id) else {
                continue;
            };
            let (node_name, label, reason) = match &node.kind {
                ShaderNodeKind::Colour { .. } => (
                    "colour",
                    "Colour".to_owned(),
                    "colour feeding colour or roughness is baked into baseColorFactor".to_owned(),
                ),
                ShaderNodeKind::Texture { path, .. } => (
                    "texture",
                    "Texture".to_owned(),
                    if path.trim().is_empty() {
                        "texture node has no image; its tint is baked into baseColorFactor"
                            .to_owned()
                    } else {
                        "texture node is not bound to glTF; a baked base colour tint is used (set the Material bark or leaf texture for baseColorTexture)"
                            .to_owned()
                    },
                ),
                ShaderNodeKind::Noise { .. } => (
                    "noise",
                    "Noise".to_owned(),
                    "procedural noise has no glTF equivalent; baked into baseColorFactor"
                        .to_owned(),
                ),
                ShaderNodeKind::Gradient { .. } => (
                    "gradient",
                    "Gradient".to_owned(),
                    "gradient has no glTF equivalent; baked into baseColorFactor".to_owned(),
                ),
                ShaderNodeKind::Mix { .. } => (
                    "mix",
                    "Mix".to_owned(),
                    "node mix has no glTF equivalent; baked into baseColorFactor and roughnessFactor"
                        .to_owned(),
                ),
                ShaderNodeKind::Fresnel { .. } => (
                    "fresnel",
                    "Fresnel".to_owned(),
                    "view-dependent fresnel has no glTF equivalent; baked at the canonical sample"
                        .to_owned(),
                ),
                ShaderNodeKind::Translucency { .. } => (
                    "translucency",
                    "Translucency".to_owned(),
                    if self.input_source(output.id, 3) == Some((node_id, 0)) {
                        "glTF has no translucency property; value stored in extras.grove.shader.translucency and OBJ comments, and baked into the exported translucency"
                            .to_owned()
                    } else {
                        "translucency feeding colour is baked into baseColorFactor".to_owned()
                    },
                ),
                ShaderNodeKind::Normal { .. } => (
                    "normal",
                    "Normal".to_owned(),
                    "normal and bump node is not exported as normalTexture; bump is baked into previews and extras"
                        .to_owned(),
                ),
                ShaderNodeKind::Roughness { .. } => (
                    "roughness",
                    "Roughness".to_owned(),
                    "roughness node feeding colour is baked into baseColorFactor".to_owned(),
                ),
                ShaderNodeKind::Snow { .. } => (
                    "snow",
                    "Snow".to_owned(),
                    "snow node is baked into baseColorFactor, the snow material colour and snow amount"
                        .to_owned(),
                ),
                ShaderNodeKind::Mapping { .. } => (
                    "mapping",
                    "Mapping".to_owned(),
                    "UV mapping has no glTF equivalent; baked into baseColorFactor".to_owned(),
                ),
                ShaderNodeKind::Curvature { .. } => (
                    "curvature",
                    "Curvature".to_owned(),
                    "procedural curvature has no glTF equivalent; baked into baseColorFactor"
                        .to_owned(),
                ),
                ShaderNodeKind::AmbientOcclusion { .. } => (
                    "ambient_occlusion",
                    "Ambient Occlusion".to_owned(),
                    "ambient occlusion is baked into vertex colours and extras; the node result is baked into baseColorFactor"
                        .to_owned(),
                ),
                ShaderNodeKind::ObjectRandom { .. } => (
                    "object_random",
                    "Object Random".to_owned(),
                    "per-plant randomness cannot be stored in glTF; baked into baseColorFactor"
                        .to_owned(),
                ),
                ShaderNodeKind::HeightGradient { .. } => (
                    "height_gradient",
                    "Height Gradient".to_owned(),
                    "height gradient is procedural; baked into baseColorFactor".to_owned(),
                ),
                ShaderNodeKind::ColorRamp { .. } => (
                    "color_ramp",
                    "Color Ramp".to_owned(),
                    "colour ramp has no glTF equivalent; baked into baseColorFactor".to_owned(),
                ),
                ShaderNodeKind::Add { .. }
                | ShaderNodeKind::Multiply { .. }
                | ShaderNodeKind::Power { .. }
                | ShaderNodeKind::Clamp { .. }
                | ShaderNodeKind::SeparateColor
                | ShaderNodeKind::CombineColor => (
                    node.kind.node_name(),
                    node.kind.label().to_owned(),
                    "math and colour channel node has no glTF equivalent; baked into baseColorFactor and roughnessFactor".to_owned(),
                ),
                ShaderNodeKind::Bump { .. } => (
                    "bump",
                    "Bump".to_owned(),
                    "bump node is not exported as normalTexture; baked into previews and extras"
                        .to_owned(),
                ),
                ShaderNodeKind::Output => continue,
            };
            dropped.push(ShaderDrop {
                node: node_name,
                label,
                reason,
            });
        }
        // Normal and translucency links always count as drops, even when their
        // source node is already listed under another reason.
        if let Some((node_id, _)) = self.input_source(output.id, 1)
            && !dropped
                .iter()
                .any(|drop| drop.node == "normal" || drop.node == "bump")
            && let Some(node) = self.node(node_id)
        {
            dropped.push(ShaderDrop {
                node: node.kind.node_name(),
                label: node.kind.label().to_owned(),
                reason: "normal link is not exported as normalTexture; bump is baked into previews and extras"
                    .to_owned(),
            });
        }
        self.finish_report(
            fallback,
            evaluated,
            base_color,
            roughness,
            dropped,
            exact_nodes,
        )
    }

    fn finish_report(
        &self,
        _fallback: [f32; 3],
        evaluated: ShadeResult,
        base_color: [f32; 3],
        roughness: f32,
        dropped: Vec<ShaderDrop>,
        mut exact_nodes: Vec<String>,
    ) -> ShaderExportReport {
        exact_nodes.sort();
        exact_nodes.dedup();
        let exportable = dropped.is_empty();
        let hex = format!(
            "#{:02x}{:02x}{:02x}",
            (base_color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (base_color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (base_color[2].clamp(0.0, 1.0) * 255.0).round() as u8
        );
        let exact_note = if exact_nodes.is_empty() {
            String::new()
        } else {
            format!(", exact: {}", exact_nodes.join(", "))
        };
        let summary = if exportable {
            format!(
                "Shader graph ({}): glTF exact, base {}, roughness {:.2}{}",
                self.target.id(),
                hex,
                roughness,
                exact_note
            )
        } else {
            let mut names: Vec<String> = dropped.iter().map(|drop| drop.label.clone()).collect();
            names.sort();
            names.dedup();
            format!(
                "Shader graph ({}): baked for glTF, base {}, roughness {:.2}, translucency {:.2} ({} dropped: {}){}",
                self.target.id(),
                hex,
                roughness,
                evaluated.translucency,
                dropped.len(),
                names.join(", "),
                exact_note
            )
        };
        ShaderExportReport {
            target: self.target,
            exportable,
            baked: !exportable,
            exact_nodes,
            dropped,
            base_color,
            roughness,
            translucency: evaluated.translucency,
            snow: evaluated.snow,
            snow_color: evaluated.snow_color,
            summary,
        }
    }
}

impl ShaderExportReport {
    /// The base colour in linear light, ready for a glTF baseColorFactor.
    pub fn linear_base(&self) -> [f32; 3] {
        self.base_color.map(crate::model::srgb_to_linear)
    }

    /// The report as lines. The first line is the summary; every drop gets a
    /// line of its own.
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![self.summary.clone()];
        for exact in &self.exact_nodes {
            out.push(format!("  exact {exact}"));
        }
        for drop in &self.dropped {
            out.push(format!(
                "  drop {} ({}): {}",
                drop.label, drop.node, drop.reason
            ));
        }
        out
    }

    pub fn report_text(&self) -> String {
        self.lines().join("\n")
    }

    /// The JSON block that goes into `extras.grove.shader`.
    pub fn to_json(&self, graph: &ShaderGraph) -> serde_json::Value {
        serde_json::json!({
            "target": self.target.id(),
            "exportable": self.exportable,
            "baked": self.baked,
            "baseColor": self.base_color,
            "roughness": self.roughness,
            "translucency": self.translucency,
            "snow": self.snow,
            "exact": self.exact_nodes,
            "bakedNodes": self.dropped.iter().map(|drop| drop.label.clone()).collect::<Vec<_>>(),
            "dropped": self.dropped.iter().map(|drop| serde_json::json!({
                "node": drop.node,
                "label": drop.label,
                "reason": drop.reason,
            })).collect::<Vec<_>>(),
            "report": self.report_text(),
            "graph": serde_json::to_value(graph).unwrap_or(serde_json::Value::Null),
        })
    }
}

/// One node that could not be exported to glTF, with the plain reason.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShaderDrop {
    pub node: &'static str,
    pub label: String,
    pub reason: String,
}

/// What an exporter can carry from one shader graph.
#[derive(Clone, Debug, PartialEq)]
pub struct ShaderExportReport {
    pub target: ShaderTarget,
    /// True when glTF carries the graph exactly, with no drops.
    pub exportable: bool,
    /// True when the graph was baked into base colour and roughness.
    pub baked: bool,
    /// The nodes glTF carries exactly, by label and kind.
    pub exact_nodes: Vec<String>,
    /// The nodes that were baked, each with its reason.
    pub dropped: Vec<ShaderDrop>,
    /// The exported base colour, in sRGB.
    pub base_color: [f32; 3],
    pub roughness: f32,
    pub translucency: f32,
    pub snow: f32,
    pub snow_color: [f32; 3],
    pub summary: String,
}

/// The graphs for the three materials, saved with the materials and scene.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShaderSet {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bark: Option<ShaderGraph>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leaf: Option<ShaderGraph>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snow: Option<ShaderGraph>,
}

impl ShaderSet {
    pub fn is_empty(&self) -> bool {
        self.bark.is_none() && self.leaf.is_none() && self.snow.is_none()
    }

    pub fn get(&self, target: ShaderTarget) -> Option<&ShaderGraph> {
        match target {
            ShaderTarget::Bark => self.bark.as_ref(),
            ShaderTarget::Leaf => self.leaf.as_ref(),
            ShaderTarget::Snow => self.snow.as_ref(),
        }
    }

    pub fn get_mut(&mut self, target: ShaderTarget) -> Option<&mut ShaderGraph> {
        match target {
            ShaderTarget::Bark => self.bark.as_mut(),
            ShaderTarget::Leaf => self.leaf.as_mut(),
            ShaderTarget::Snow => self.snow.as_mut(),
        }
    }

    /// Store a graph for a target. The graph's own target is set to match.
    pub fn set(&mut self, target: ShaderTarget, mut graph: ShaderGraph) {
        graph.target = target;
        match target {
            ShaderTarget::Bark => self.bark = Some(graph),
            ShaderTarget::Leaf => self.leaf = Some(graph),
            ShaderTarget::Snow => self.snow = Some(graph),
        }
    }

    pub fn clear(&mut self, target: ShaderTarget) {
        match target {
            ShaderTarget::Bark => self.bark = None,
            ShaderTarget::Leaf => self.leaf = None,
            ShaderTarget::Snow => self.snow = None,
        }
    }

    /// The targets that have a graph, in Bark, Leaf, Snow order.
    pub fn targets(&self) -> Vec<ShaderTarget> {
        ShaderTarget::ALL
            .into_iter()
            .filter(|target| self.get(*target).is_some())
            .collect()
    }
}

/// Evaluate a graph for one triangle of a mesh: the sample is the mean
/// position, normal and UV of the triangle, and the height fraction comes
/// from the mesh's lowest point. Previews and billboards share this.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_triangle(
    graph: &ShaderGraph,
    base: [f32; 3],
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    triangle: &[u32],
    min_y: f32,
    span_y: f32,
    snow: f32,
    cache: &mut HashMap<String, Option<image::RgbaImage>>,
) -> ShadeResult {
    let mut position = [0.0f32; 3];
    let mut normal = [0.0f32; 3];
    let mut uv = [0.0f32; 2];
    let mut count = 0.0f32;
    for slot in triangle.iter().take(3) {
        let index = *slot as usize;
        if let Some(p) = positions.get(index) {
            position[0] += p[0];
            position[1] += p[1];
            position[2] += p[2];
        }
        if let Some(n) = normals.get(index) {
            normal[0] += n[0];
            normal[1] += n[1];
            normal[2] += n[2];
        }
        if let Some(t) = uvs.get(index) {
            uv[0] += t[0];
            uv[1] += t[1];
        }
        count += 1.0;
    }
    let count = count.max(1.0);
    let height = if span_y.abs() > 1e-6 {
        ((position[1] / count - min_y) / span_y).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let ctx = ShadeContext {
        uv: [uv[0] / count, uv[1] / count],
        normal: normalize3([normal[0] / count, normal[1] / count, normal[2] / count]),
        height,
        height_m: position[1] / count,
        snow,
        fallback: base,
        ..ShadeContext::default()
    };
    graph.evaluate_cached(&ctx, cache)
}

/// A deterministic per-plant random value in 0..1 from a material seed.
pub fn plant_random(seed: u64) -> f32 {
    let mut x = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    (x >> 40) as f32 / (1u32 << 24) as f32
}

/// The triangle sampler with the Item 1 AO bake and a per-plant random value.
/// Previews and billboards use this so AmbientOcclusion and ObjectRandom read
/// the baked geometry instead of their defaults.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_triangle_with_context(
    graph: &ShaderGraph,
    base: [f32; 3],
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    aos: &[f32],
    triangle: &[u32],
    min_y: f32,
    span_y: f32,
    snow: f32,
    cache: &mut HashMap<String, Option<image::RgbaImage>>,
    random: f32,
) -> ShadeResult {
    let mut ao_sum = 0.0f32;
    let mut ao_count = 0.0f32;
    for slot in triangle.iter().take(3) {
        let index = *slot as usize;
        ao_sum += aos.get(index).copied().unwrap_or(1.0);
        ao_count += 1.0;
    }
    let ao = if ao_count > 0.0 {
        ao_sum / ao_count
    } else {
        1.0
    };
    let mut position = [0.0f32; 3];
    let mut normal = [0.0f32; 3];
    let mut uv = [0.0f32; 2];
    let mut count = 0.0f32;
    for slot in triangle.iter().take(3) {
        let index = *slot as usize;
        if let Some(p) = positions.get(index) {
            position[0] += p[0];
            position[1] += p[1];
            position[2] += p[2];
        }
        if let Some(n) = normals.get(index) {
            normal[0] += n[0];
            normal[1] += n[1];
            normal[2] += n[2];
        }
        if let Some(t) = uvs.get(index) {
            uv[0] += t[0];
            uv[1] += t[1];
        }
        count += 1.0;
    }
    let count = count.max(1.0);
    let height = if span_y.abs() > 1e-6 {
        ((position[1] / count - min_y) / span_y).clamp(0.0, 1.0)
    } else {
        0.5
    };
    let ctx = ShadeContext {
        uv: [uv[0] / count, uv[1] / count],
        normal: normalize3([normal[0] / count, normal[1] / count, normal[2] / count]),
        height,
        height_m: position[1] / count,
        ao: ao.clamp(0.0, 1.0),
        random,
        snow,
        fallback: base,
        ..ShadeContext::default()
    };
    graph.evaluate_cached(&ctx, cache)
}

/// What one surface sample carries when the graph is evaluated.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadeContext {
    pub uv: [f32; 2],
    pub normal: [f32; 3],
    pub view: [f32; 3],
    pub light: [f32; 3],
    /// Height fraction from root to crown, 0 to 1.
    pub height: f32,
    /// Height above the ground in metres, from the baked geometry.
    pub height_m: f32,
    /// Baked per-vertex ambient occlusion, 0 is fully occluded and 1 is open.
    pub ao: f32,
    /// Deterministic per-plant random value in 0 to 1.
    pub random: f32,
    pub front: bool,
    pub snow: f32,
    /// The material's own base colour, used when an input has no link.
    pub fallback: [f32; 3],
}

impl Default for ShadeContext {
    fn default() -> Self {
        Self {
            uv: [0.35, 0.5],
            normal: [0.0, 1.0, 0.0],
            view: normalize3([0.45, 0.25, 0.86]),
            light: normalize3([0.45, 0.82, 0.36]),
            height: 0.5,
            height_m: 5.0,
            ao: 1.0,
            random: 0.0,
            front: true,
            snow: 0.0,
            fallback: [0.5, 0.5, 0.5],
        }
    }
}

/// The evaluated Output of a graph at one surface sample.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ShadeResult {
    pub base_color: [f32; 3],
    pub normal: [f32; 3],
    pub roughness: f32,
    pub translucency: f32,
    pub snow: f32,
    pub snow_color: [f32; 3],
}

impl ShadeResult {
    pub fn fallback(ctx: &ShadeContext) -> Self {
        Self {
            base_color: ctx.fallback.map(|c| clean(c, 0.0, 1.0)),
            normal: normalize3(ctx.normal),
            roughness: 0.75,
            translucency: 0.0,
            snow: 0.0,
            snow_color: crate::tree::season::snow_color(),
        }
    }
}

/// The small look the real-time viewport shader reads for a shader graph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShaderLook {
    pub target: ShaderTarget,
    pub base_color: [f32; 3],
    pub secondary_color: [f32; 3],
    pub noise_strength: f32,
    pub noise_scale: f32,
    pub noise_seed: f32,
    pub noise_kind: f32,
    pub gradient_strength: f32,
    pub gradient_mode: f32,
    pub roughness: f32,
    pub translucency: f32,
    pub normal_strength: f32,
    pub snow_amount: f32,
    pub snow_color: [f32; 3],
    pub has_noise: bool,
    pub has_gradient: bool,
}

#[derive(Clone, Copy)]
enum SocketValue {
    Colour([f32; 4]),
    Float(f32),
    Normal([f32; 3]),
}

fn clean(value: f32, low: f32, high: f32) -> f32 {
    if value.is_finite() {
        value.clamp(low, high)
    } else {
        low
    }
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if !len.is_finite() || len < 1e-6 {
        [0.0, 1.0, 0.0]
    } else {
        [v[0] / len, v[1] / len, v[2] / len]
    }
}

fn normalize_node(kind: &mut ShaderNodeKind) {
    match kind {
        ShaderNodeKind::Colour { color, alpha } => {
            for c in color.iter_mut() {
                *c = clean(*c, 0.0, 1.0);
            }
            *alpha = clean(*alpha, 0.0, 1.0);
        }
        ShaderNodeKind::Texture { tiling, tint, path } => {
            *tiling = clean(*tiling, 0.05, 64.0);
            for c in tint.iter_mut() {
                *c = clean(*c, 0.0, 2.0);
            }
            *path = path.trim().to_owned();
        }
        ShaderNodeKind::Noise { scale, detail, .. } => {
            *scale = clean(*scale, 0.01, 256.0);
            *detail = clean(*detail, 1.0, 8.0);
        }
        ShaderNodeKind::Gradient {
            start,
            end,
            position,
            amount,
            ..
        } => {
            for c in start.iter_mut().chain(end.iter_mut()) {
                *c = clean(*c, 0.0, 1.0);
            }
            *position = clean(*position, 0.0, 1.0);
            *amount = clean(*amount, 0.0, 1.0);
        }
        ShaderNodeKind::Mix { factor, .. } => *factor = clean(*factor, 0.0, 1.0),
        ShaderNodeKind::Fresnel {
            power,
            bias,
            strength,
        } => {
            *power = clean(*power, 0.05, 8.0);
            *bias = clean(*bias, 0.0, 1.0);
            *strength = clean(*strength, 0.0, 1.0);
        }
        ShaderNodeKind::Translucency { strength, warmth } => {
            *strength = clean(*strength, 0.0, 1.0);
            for c in warmth.iter_mut() {
                *c = clean(*c, 0.0, 2.0);
            }
        }
        ShaderNodeKind::Normal {
            strength,
            bump,
            scale,
            map,
        } => {
            *strength = clean(*strength, 0.0, 2.0);
            *bump = clean(*bump, 0.0, 1.0);
            *scale = clean(*scale, 0.05, 64.0);
            *map = map.trim().to_owned();
        }
        ShaderNodeKind::Roughness {
            value,
            variation,
            scale,
        } => {
            *value = clean(*value, 0.02, 1.0);
            *variation = clean(*variation, 0.0, 1.0);
            *scale = clean(*scale, 0.05, 64.0);
        }
        ShaderNodeKind::Snow {
            color,
            amount,
            threshold,
        } => {
            for c in color.iter_mut() {
                *c = clean(*c, 0.0, 1.0);
            }
            *amount = clean(*amount, 0.0, 1.0);
            *threshold = clean(*threshold, 0.0, 0.85);
        }
        ShaderNodeKind::Mapping {
            scale,
            offset,
            rotation,
        } => {
            for c in scale.iter_mut() {
                *c = clean(*c, -64.0, 64.0);
            }
            for c in offset.iter_mut() {
                *c = clean(*c, -64.0, 64.0);
            }
            *rotation = clean(*rotation, -360.0, 360.0);
        }
        ShaderNodeKind::Curvature { radius, strength } => {
            *radius = clean(*radius, 0.25, 16.0);
            *strength = clean(*strength, 0.0, 2.0);
        }
        ShaderNodeKind::AmbientOcclusion { strength } => {
            *strength = clean(*strength, 0.0, 1.0);
        }
        ShaderNodeKind::ObjectRandom { offset } => {
            *offset = clean(*offset, -64.0, 64.0);
        }
        ShaderNodeKind::HeightGradient { min_m, max_m } => {
            *min_m = clean(*min_m, -1000.0, 1000.0);
            *max_m = clean(*max_m, -1000.0, 1000.0);
            if *max_m < *min_m {
                std::mem::swap(min_m, max_m);
            }
        }
        ShaderNodeKind::ColorRamp { stops } => {
            if stops.is_empty() {
                *stops = default_ramp_stops();
            }
            if stops.len() > 32 {
                stops.truncate(32);
            }
            for stop in stops.iter_mut() {
                stop.position = clean(stop.position, 0.0, 1.0);
                for c in stop.color.iter_mut() {
                    *c = clean(*c, 0.0, 1.0);
                }
            }
        }
        ShaderNodeKind::Add { a, b } => {
            *a = clean(*a, 0.0, 8.0);
            *b = clean(*b, 0.0, 8.0);
        }
        ShaderNodeKind::Multiply { a, b } => {
            *a = clean(*a, 0.0, 8.0);
            *b = clean(*b, 0.0, 8.0);
        }
        ShaderNodeKind::Power { base, exponent } => {
            *base = clean(*base, 0.0, 8.0);
            *exponent = clean(*exponent, 0.0, 8.0);
        }
        ShaderNodeKind::Clamp { min, max } => {
            *min = clean(*min, -8.0, 8.0);
            *max = clean(*max, -8.0, 8.0);
            if *max < *min {
                std::mem::swap(min, max);
            }
        }
        ShaderNodeKind::SeparateColor | ShaderNodeKind::CombineColor => {}
        ShaderNodeKind::Bump { strength, distance } => {
            *strength = clean(*strength, 0.0, 2.0);
            *distance = clean(*distance, 0.0, 32.0);
        }
        ShaderNodeKind::Output => {}
    }
}

fn gradient_factor_uv(kind: GradientKind, ctx: &ShadeContext, uv: [f32; 2]) -> f32 {
    match kind {
        GradientKind::Vertical => ctx.height,
        GradientKind::Radial => {
            let dx = uv[0] - 0.5;
            let dy = uv[1] - 0.5;
            ((dx * dx + dy * dy).sqrt() * 2.0).clamp(0.0, 1.0)
        }
        GradientKind::Diagonal => ((uv[0] + uv[1]) * 0.5).clamp(0.0, 1.0),
        GradientKind::NormalUp => (ctx.normal[1] * 0.5 + 0.5).clamp(0.0, 1.0),
    }
}

fn snow_cover_at(normal_y: f32, threshold: f32, amount: f32) -> f32 {
    if !normal_y.is_finite() || !amount.is_finite() || amount <= 0.0 {
        return 0.0;
    }
    let threshold = clean(threshold, 0.0, 0.85);
    let up = normal_y.clamp(0.0, 1.0);
    let t = ((up - threshold) / (1.0 - threshold).max(0.05)).clamp(0.0, 1.0);
    let curve = t * t * (3.0 - 2.0 * t);
    (curve * amount.clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

fn hash2(x: i32, y: i32, seed: u64) -> f32 {
    let mut h = seed
        .wrapping_add((x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add((y as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F));
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    (h >> 40) as f32 / (1u64 << 24) as f32
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn value_noise(x: f32, y: f32, seed: u64) -> f32 {
    let x0 = x.floor();
    let y0 = y.floor();
    let fx = smooth(x - x0);
    let fy = smooth(y - y0);
    let xi = x0 as i32;
    let yi = y0 as i32;
    let a = hash2(xi, yi, seed);
    let b = hash2(xi + 1, yi, seed);
    let c = hash2(xi, yi + 1, seed);
    let d = hash2(xi + 1, yi + 1, seed);
    let top = a + (b - a) * fx;
    let bottom = c + (d - c) * fx;
    (top + (bottom - top) * fy).clamp(0.0, 1.0)
}

/// A deterministic procedural noise value in 0..1, shared by the evaluator
/// and the tests.
pub fn procedural_noise(kind: NoiseKind, uv: [f32; 2], scale: f32, detail: f32, seed: u64) -> f32 {
    let px = uv[0] * scale;
    let py = uv[1] * scale;
    let octaves = clean(detail, 1.0, 6.0).round() as u32;
    match kind {
        NoiseKind::Value => value_noise(px, py, seed),
        NoiseKind::Perlin => {
            let mut sum = 0.0;
            let mut amp = 1.0;
            let mut total = 0.0;
            let mut freq = 1.0;
            for octave in 0..octaves {
                let v = value_noise(px * freq, py * freq, seed.wrapping_add(octave as u64 * 31));
                sum += (v * 2.0 - 1.0) * amp;
                total += amp;
                amp *= 0.5;
                freq *= 2.0;
            }
            (sum / total.max(1e-4) * 0.5 + 0.5).clamp(0.0, 1.0)
        }
        NoiseKind::Ridged => {
            let mut sum = 0.0;
            let mut amp = 1.0;
            let mut total = 0.0;
            let mut freq = 1.0;
            for octave in 0..octaves {
                let v = value_noise(px * freq, py * freq, seed.wrapping_add(octave as u64 * 53));
                let ridge = 1.0 - (v * 2.0 - 1.0).abs();
                sum += ridge * amp;
                total += amp;
                amp *= 0.5;
                freq *= 2.1;
            }
            (sum / total.max(1e-4)).clamp(0.0, 1.0)
        }
        NoiseKind::Cellular => {
            let cx = px.floor() as i32;
            let cy = py.floor() as i32;
            let mut nearest = f32::MAX;
            for oy in -1..=1 {
                for ox in -1..=1 {
                    let gx = cx + ox;
                    let gy = cy + oy;
                    let jx = gx as f32 + hash2(gx, gy, seed);
                    let jy = gy as f32 + hash2(gx + 37, gy + 91, seed);
                    let dx = jx - px;
                    let dy = jy - py;
                    nearest = nearest.min(dx * dx + dy * dy);
                }
            }
            (nearest.sqrt() / 0.9).clamp(0.0, 1.0)
        }
    }
}

fn checker(uv: [f32; 2]) -> ([f32; 3], f32) {
    let x = uv[0].floor() as i32;
    let y = uv[1].floor() as i32;
    let v = if (x + y).rem_euclid(2) == 0 {
        0.62
    } else {
        0.84
    };
    ([v, v, v], 1.0)
}

fn sample_texture(
    path: &str,
    uv: [f32; 2],
    cache: &mut HashMap<String, Option<image::RgbaImage>>,
) -> ([f32; 3], f32) {
    let path = path.trim();
    if path.is_empty() {
        return checker(uv);
    }
    if !cache.contains_key(path) {
        let image = crate::assets::read_bytes(path)
            .ok()
            .and_then(|bytes| image::load_from_memory(&bytes).ok())
            .map(|image| image.to_rgba8());
        cache.insert(path.to_owned(), image);
    }
    match cache.get(path).and_then(|image| image.as_ref()) {
        Some(image) => {
            let width = image.width().max(1);
            let height = image.height().max(1);
            let u = uv[0].rem_euclid(1.0);
            let v = uv[1].rem_euclid(1.0);
            let x = ((u * width as f32) as u32).min(width - 1);
            let y = ((v * height as f32) as u32).min(height - 1);
            let pixel = image.get_pixel(x, y);
            (
                [
                    pixel[0] as f32 / 255.0,
                    pixel[1] as f32 / 255.0,
                    pixel[2] as f32 / 255.0,
                ],
                pixel[3] as f32 / 255.0,
            )
        }
        None => checker(uv),
    }
}
