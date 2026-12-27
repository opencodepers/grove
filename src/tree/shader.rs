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
    /// The material output. Its four inputs are the material channels.
    Output,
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

const IN_FACTOR: &[Socket] = &[Socket {
    name: "Factor",
    kind: SocketKind::Float,
}];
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
    pub const ALL: [ShaderNodeKind; 11] = [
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
            ShaderNodeKind::Output => "Output",
        }
    }

    /// The input sockets of the node, top to bottom.
    pub fn inputs(&self) -> &'static [Socket] {
        match self {
            ShaderNodeKind::Colour { .. }
            | ShaderNodeKind::Texture { .. }
            | ShaderNodeKind::Noise { .. } => NO_SOCKETS,
            ShaderNodeKind::Gradient { .. } => IN_FACTOR,
            ShaderNodeKind::Mix { .. } => IN_MIX,
            ShaderNodeKind::Fresnel { .. } => IN_NORMAL,
            ShaderNodeKind::Translucency { .. } => IN_TRANSLUCENCY,
            ShaderNodeKind::Normal { .. } => IN_NORMAL,
            ShaderNodeKind::Roughness { .. } => IN_ROUGHNESS,
            ShaderNodeKind::Snow { .. } => IN_SNOW,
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
                let uv = [ctx.uv[0] * tiling, ctx.uv[1] * tiling];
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
                let value = procedural_noise(
                    *kind,
                    ctx.uv,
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
                let factor = float_input(0, gradient_factor(*kind, ctx));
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
            return self.finish_report(fallback, evaluated, base_color, roughness, dropped);
        };
        // Base Colour: a Colour node strays straight into baseColorFactor.
        match self.input_source(output.id, 0) {
            Some((node_id, _)) => {
                if let Some(node) = self.node(node_id) {
                    if let ShaderNodeKind::Colour { color, .. } = &node.kind {
                        base_color = color.map(|c| clean(c, 0.0, 1.0));
                        exported.insert(node_id);
                    }
                }
            }
            None => {
                base_color = fallback;
            }
        }
        // Roughness: a constant Roughness node goes straight into roughnessFactor.
        match self.input_source(output.id, 2) {
            Some((node_id, _)) => {
                if let Some(node) = self.node(node_id) {
                    if let ShaderNodeKind::Roughness {
                        value, variation, ..
                    } = &node.kind
                    {
                        if clean(*variation, 0.0, 1.0) <= 1e-6 {
                            roughness = clean(*value, 0.02, 1.0);
                            exported.insert(node_id);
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
                }
            }
            None => {}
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
            && !dropped.iter().any(|drop| drop.node == "normal")
            && let Some(node) = self.node(node_id)
        {
            dropped.push(ShaderDrop {
                node: node.kind.node_name(),
                label: node.kind.label().to_owned(),
                reason: "normal link is not exported as normalTexture; bump is baked into previews and extras"
                    .to_owned(),
            });
        }
        self.finish_report(fallback, evaluated, base_color, roughness, dropped)
    }

    fn finish_report(
        &self,
        _fallback: [f32; 3],
        evaluated: ShadeResult,
        base_color: [f32; 3],
        roughness: f32,
        dropped: Vec<ShaderDrop>,
    ) -> ShaderExportReport {
        let exportable = dropped.is_empty();
        let hex = format!(
            "#{:02x}{:02x}{:02x}",
            (base_color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (base_color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (base_color[2].clamp(0.0, 1.0) * 255.0).round() as u8
        );
        let summary = if exportable {
            format!(
                "Shader graph ({}): glTF exact, base {}, roughness {:.2}",
                self.target.id(),
                hex,
                roughness
            )
        } else {
            let mut names: Vec<String> = dropped.iter().map(|drop| drop.label.clone()).collect();
            names.sort();
            names.dedup();
            format!(
                "Shader graph ({}): baked for glTF, base {}, roughness {:.2}, translucency {:.2} ({} dropped: {})",
                self.target.id(),
                hex,
                roughness,
                evaluated.translucency,
                dropped.len(),
                names.join(", ")
            )
        };
        ShaderExportReport {
            target: self.target,
            exportable,
            baked: !exportable,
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
        ShaderNodeKind::Output => {}
    }
}

fn gradient_factor(kind: GradientKind, ctx: &ShadeContext) -> f32 {
    match kind {
        GradientKind::Vertical => ctx.height,
        GradientKind::Radial => {
            let dx = ctx.uv[0] - 0.5;
            let dy = ctx.uv[1] - 0.5;
            ((dx * dx + dy * dy).sqrt() * 2.0).clamp(0.0, 1.0)
        }
        GradientKind::Diagonal => ((ctx.uv[0] + ctx.uv[1]) * 0.5).clamp(0.0, 1.0),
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
