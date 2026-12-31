//! Custom leaf outlines, built-in leaf textures and the custom leaf library.
//!
//! The leaf-mesh editor draws a closed outline in normalized leaf space: x is
//! width and y is length, both from -0.5 to 0.5. The same points go into
//! `TreeParams.custom_leaf`, into the species and scene files, and into the
//! `grove_leaves/` library on the desktop (browser localStorage in the web
//! build). The generator builds real leaf meshes from that outline for any
//! species.

use crate::model::LeafShapeKind;
use crate::tree::leaf::outline;
use image::{Rgba, RgbaImage};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Folder that keeps saved custom leaf shapes on the desktop.
pub const LEAF_LIBRARY_DIR: &str = "grove_leaves";
/// Version written into each `<slug>.leaf.json` file.
pub const LEAF_LIBRARY_VERSION: u32 = 1;
/// Browser localStorage key for the leaf shape library.
#[cfg(target_arch = "wasm32")]
const STORAGE_KEY: &str = "grove_leaf_shapes_v1";
/// Fewest points a closed outline can have.
pub const MIN_POINTS: usize = 3;
/// Most points the editor and the loader keep.
pub const MAX_POINTS: usize = 96;
/// Smallest area, in normalized leaf space, that makes a usable leaf.
pub const MIN_AREA: f32 = 0.01;

/// How the leaf editor's canvas adds or changes points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LeafDrawMode {
    /// Click to add corner points.
    #[default]
    Point,
    /// Click to add points and smooth the outline into a curve.
    Curve,
    /// Drag a freehand loop around the leaf.
    Lasso,
    /// Drag points to move them, or select a point to delete it.
    Edit,
}

impl LeafDrawMode {
    pub const ALL: [LeafDrawMode; 4] = [
        LeafDrawMode::Point,
        LeafDrawMode::Curve,
        LeafDrawMode::Lasso,
        LeafDrawMode::Edit,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LeafDrawMode::Point => "Point",
            LeafDrawMode::Curve => "Curve",
            LeafDrawMode::Lasso => "Lasso",
            LeafDrawMode::Edit => "Edit",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            LeafDrawMode::Point => "Click around the leaf to add corner points.",
            LeafDrawMode::Curve => {
                "Click around the leaf to add points; the outline is smoothed into a curve."
            }
            LeafDrawMode::Lasso => "Drag a freehand loop around the leaf.",
            LeafDrawMode::Edit => "Drag a point to move it. Click a point, then Delete removes it.",
        }
    }
}

/// One custom leaf outline and the leaf texture picked for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CustomLeafShape {
    /// Name of the shape, kept in the species, the scene and the library.
    pub name: String,
    /// Closed outline points in normalized leaf space: x is width and y is
    /// length, both in -0.5..0.5, in drawing order.
    pub points: Vec<[f32; 2]>,
    /// Smooth the points into a closed curve when the leaf mesh is built.
    pub smooth: bool,
    /// Leaf texture preset id: empty or `species` keeps the plant's material
    /// texture; `classic`, `veined`, `gold` or `frost` picks a built-in one.
    pub texture: String,
}

impl Default for CustomLeafShape {
    fn default() -> Self {
        Self {
            name: "Custom leaf".to_owned(),
            points: outline(LeafShapeKind::Oval),
            smooth: false,
            texture: String::new(),
        }
    }
}

impl CustomLeafShape {
    /// Start a drawing from one of the built-in leaf shapes.
    pub fn from_builtin(kind: LeafShapeKind) -> Self {
        Self {
            name: format!("{} leaf", kind.label()),
            points: outline(kind),
            smooth: false,
            texture: String::new(),
        }
    }

    /// Keep the points finite and inside leaf space, drop repeated points and
    /// clamp the name and texture id. The editor and every loader call this.
    pub fn clamped(mut self) -> Self {
        let mut name: String = self.name.trim().chars().take(48).collect();
        if name.is_empty() {
            name = "Custom leaf".to_owned();
        }
        self.name = name;
        self.texture = texture_preset_by_id(&self.texture)
            .map(|preset| preset.id.to_owned())
            .unwrap_or_else(|| "species".to_owned());
        let mut points: Vec<[f32; 2]> = Vec::new();
        for point in self.points {
            if !point[0].is_finite() || !point[1].is_finite() {
                continue;
            }
            let x = point[0].clamp(-0.5, 0.5);
            let y = point[1].clamp(-0.5, 0.5);
            if let Some(last) = points.last()
                && (last[0] - x).hypot(last[1] - y) < 0.004
            {
                continue;
            }
            if points.len() >= MAX_POINTS {
                break;
            }
            points.push([x, y]);
        }
        if points.len() > 3 {
            let first = points[0];
            let last = *points.last().unwrap_or(&first);
            if (first[0] - last[0]).hypot(first[1] - last[1]) < 0.004 {
                points.pop();
            }
        }
        self.points = points;
        self.smooth = self.smooth && self.points.len() >= MIN_POINTS;
        self
    }

    /// The closed outline the leaf mesh is built from: the stored points, or
    /// a closed Catmull-Rom curve through them when `smooth` is on.
    pub fn outline(&self) -> Vec<[f32; 2]> {
        if self.smooth && self.points.len() >= MIN_POINTS {
            smooth_closed(&self.points)
        } else {
            self.points.clone()
        }
    }

    /// Signed area of the built outline in normalized leaf space.
    pub fn area(&self) -> f32 {
        let points = self.outline();
        if points.len() < MIN_POINTS {
            return 0.0;
        }
        let mut area = 0.0f32;
        for index in 0..points.len() {
            let next = (index + 1) % points.len();
            area += points[index][0] * points[next][1] - points[next][0] * points[index][1];
        }
        area * 0.5
    }

    /// True when the shape can build a leaf mesh: enough points with a real
    /// area between them.
    pub fn is_usable(&self) -> bool {
        self.points.len() >= MIN_POINTS
            && self.outline().len() >= MIN_POINTS
            && self.area().abs() >= MIN_AREA
    }

    /// Number of outline points the built mesh uses.
    pub fn outline_points(&self) -> usize {
        if self.smooth && self.points.len() >= MIN_POINTS {
            self.points.len() * 2
        } else {
            self.points.len()
        }
    }

    /// One short line for library rows and the editor status.
    pub fn summary(&self) -> String {
        format!(
            "{} points · {} · {}",
            self.points.len(),
            if self.smooth {
                "smooth curve"
            } else {
                "corners"
            },
            texture_label(&self.texture)
        )
    }
}

/// Closed Catmull-Rom curve through `points`, two samples per segment. The
/// curve passes through every drawn point and stays inside leaf space.
pub fn smooth_closed(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let count = points.len();
    if count < MIN_POINTS {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(count * 2);
    for index in 0..count {
        let p0 = points[(index + count - 1) % count];
        let p1 = points[index];
        let p2 = points[(index + 1) % count];
        let p3 = points[(index + 2) % count];
        for step in 0..2 {
            let t = step as f32 * 0.5;
            let point = catmull_rom(p0, p1, p2, p3, t);
            out.push([point[0].clamp(-0.5, 0.5), point[1].clamp(-0.5, 0.5)]);
        }
    }
    out
}

fn catmull_rom(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], t: f32) -> [f32; 2] {
    let t2 = t * t;
    let t3 = t2 * t;
    let mut out = [0.0f32; 2];
    for axis in 0..2 {
        out[axis] = 0.5
            * (2.0 * p1[axis]
                + (-p0[axis] + p2[axis]) * t
                + (2.0 * p0[axis] - 5.0 * p1[axis] + 4.0 * p2[axis] - p3[axis]) * t2
                + (-p0[axis] + 3.0 * p1[axis] - 3.0 * p2[axis] + p3[axis]) * t3);
    }
    out
}

/// Simplify a freehand lasso stroke into outline points: keep points at least
/// `min_step` apart, cap the count and drop a tail that returns to the start.
pub fn simplify_lasso(raw: &[[f32; 2]], min_step: f32) -> Vec<[f32; 2]> {
    let step = min_step.max(0.005);
    let mut kept: Vec<[f32; 2]> = Vec::new();
    for point in raw {
        if !point[0].is_finite() || !point[1].is_finite() {
            continue;
        }
        let clamped = [point[0].clamp(-0.5, 0.5), point[1].clamp(-0.5, 0.5)];
        if let Some(last) = kept.last()
            && (last[0] - clamped[0]).hypot(last[1] - clamped[1]) < step
        {
            continue;
        }
        kept.push(clamped);
        if kept.len() >= MAX_POINTS {
            break;
        }
    }
    if kept.len() > 3 {
        let first = kept[0];
        let last = *kept.last().unwrap_or(&first);
        if (first[0] - last[0]).hypot(first[1] - last[1]) < step {
            kept.pop();
        }
    }
    kept
}

/// A star-lobed leaf drawn for review images and tests, so a custom outline
/// is visible beside the built-in shapes. It is a real custom shape: every
/// point can be edited, saved and replaced.
pub fn review_drawn_shape() -> CustomLeafShape {
    CustomLeafShape {
        name: "Star leaf".to_owned(),
        points: vec![
            [0.0, -0.5],
            [0.14, -0.32],
            [0.42, -0.38],
            [0.27, -0.14],
            [0.5, 0.0],
            [0.27, 0.12],
            [0.36, 0.38],
            [0.12, 0.28],
            [0.0, 0.5],
            [-0.12, 0.28],
            [-0.36, 0.38],
            [-0.27, 0.12],
            [-0.5, 0.0],
            [-0.27, -0.14],
            [-0.42, -0.38],
            [-0.14, -0.32],
        ],
        smooth: true,
        texture: "veined".to_owned(),
    }
}

/// One built-in leaf texture the editor can pick for a custom leaf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeafTexturePreset {
    pub id: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
}

impl LeafTexturePreset {
    /// The asset path the materials page, the atlas, the renderer and the
    /// exporters load this texture from.
    pub fn asset_path(self) -> &'static str {
        match self.id {
            "classic" => "assets/textures/leaf.png",
            "veined" => "builtin:leaf_veined",
            "gold" => "builtin:leaf_gold",
            "frost" => "builtin:leaf_frost",
            _ => "",
        }
    }

    /// The RGBA image of this texture.
    pub fn image(self) -> RgbaImage {
        match self.id {
            "classic" => crate::assets::read_rgba(self.asset_path())
                .unwrap_or_else(|_| procedural_leaf_texture("veined")),
            "gold" => procedural_leaf_texture("gold"),
            "frost" => procedural_leaf_texture("frost"),
            _ => procedural_leaf_texture("veined"),
        }
    }
}

/// Built-in leaf textures offered by the leaf-mesh editor.
pub const TEXTURE_PRESETS: [LeafTexturePreset; 4] = [
    LeafTexturePreset {
        id: "classic",
        label: "Classic leaf",
        hint: "The shipped Grove leaf picture: a green blade with dark veins.",
    },
    LeafTexturePreset {
        id: "veined",
        label: "Veined",
        hint: "A deep green blade with a pale midrib and bright side veins.",
    },
    LeafTexturePreset {
        id: "gold",
        label: "Gold",
        hint: "An amber blade with golden veins, for autumn leaves.",
    },
    LeafTexturePreset {
        id: "frost",
        label: "Frost",
        hint: "A blue-green blade with pale silver veins.",
    },
];

/// Find a texture preset by id or label. `species` and empty mean "keep the
/// species texture" and return `None`.
pub fn texture_preset_by_id(name: &str) -> Option<LeafTexturePreset> {
    let name = name.trim().to_ascii_lowercase();
    if name.is_empty() || name == "species" || name == "species texture" {
        return None;
    }
    TEXTURE_PRESETS.into_iter().find(|preset| {
        preset.id.eq_ignore_ascii_case(&name)
            || preset.label.eq_ignore_ascii_case(&name)
            || (preset.id == "classic" && (name == "leaf" || name == "classic leaf"))
    })
}

/// The asset path of a texture id; `None` keeps the species texture.
pub fn texture_asset_path(name: &str) -> Option<&'static str> {
    texture_preset_by_id(name).map(LeafTexturePreset::asset_path)
}

/// Display label of a texture id, including the species texture choice.
pub fn texture_label(name: &str) -> &'static str {
    match texture_preset_by_id(name) {
        Some(preset) => preset.label,
        None => "Species texture",
    }
}

/// Images for the built-in generated textures, by their `builtin:` path.
pub fn builtin_texture_image(path: &str) -> Option<RgbaImage> {
    match path.trim() {
        "builtin:leaf_veined" => Some(procedural_leaf_texture("veined")),
        "builtin:leaf_gold" => Some(procedural_leaf_texture("gold")),
        "builtin:leaf_frost" => Some(procedural_leaf_texture("frost")),
        other => species_leaf_picture(other),
    }
}

/// The built-in leaf picture a leaf shape uses when a species does not name
/// its own. Every shape maps to a picture whose alpha cutout follows the same
/// silhouette, so a leaf reads as a leaf in the viewport, the previews and
/// the exports.
pub fn default_leaf_texture_path(kind: LeafShapeKind) -> &'static str {
    match kind {
        LeafShapeKind::Split => "builtin:leaf_monstera",
        LeafShapeKind::Broad => "builtin:leaf_broadleaf",
        LeafShapeKind::Palm => "builtin:leaf_areca",
        LeafShapeKind::Frond => "builtin:leaf_fern",
        LeafShapeKind::Heart | LeafShapeKind::Oval => "builtin:leaf_broadleaf",
        LeafShapeKind::Needle => "builtin:leaf_needle",
        LeafShapeKind::Oak
        | LeafShapeKind::Maple
        | LeafShapeKind::Fan
        | LeafShapeKind::Lance
        | LeafShapeKind::Sawtooth => "builtin:leaf_veined",
    }
}

/// The species leaf pictures: one RGBA image per plant with the blade
/// silhouette in the alpha channel and glossy colour, midribs and veins in
/// RGB. Image top is the leaf base (v = 0) and image bottom is the tip
/// (v = 1), matching the leaf mesh UVs. `u` runs 0 at the midrib to 1 at the
/// blade edge.
fn species_leaf_picture(path: &str) -> Option<RgbaImage> {
    let id = path.trim().strip_prefix("builtin:leaf_")?;
    let plot: fn(f32, f32) -> ([f32; 3], f32) = match id {
        "monstera" => monstera_picture,
        "broadleaf" => broadleaf_picture,
        "banana" => banana_picture,
        "areca" => areca_picture,
        "fern" => fern_picture,
        "calathea" => calathea_picture,
        "red_ti" => red_ti_picture,
        "clover" => clover_picture,
        "needle" => needle_picture,
        _ => return None,
    };
    let size: u32 = 256;
    let half = size as f32 * 0.5;
    let mut image = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 0]));
    for y in 0..size {
        for x in 0..size {
            let lx = (x as f32 + 0.5 - half) / half;
            // Top row is the leaf base (t = 0), bottom row the tip (t = 1).
            let t = ((y as f32 + 0.5) / size as f32).clamp(0.0, 1.0);
            let (colour, alpha) = plot(lx.abs(), t);
            let alpha = alpha.clamp(0.0, 1.0);
            if alpha <= 0.004 {
                continue;
            }
            let mottle = (((x * 73 + y * 151) % 29) as f32 / 28.0 - 0.5) * 10.0;
            image.put_pixel(
                x,
                y,
                Rgba([
                    (colour[0] + mottle).clamp(0.0, 255.0).round() as u8,
                    (colour[1] + mottle).clamp(0.0, 255.0).round() as u8,
                    (colour[2] + mottle * 0.6).clamp(0.0, 255.0).round() as u8,
                    (alpha * 255.0).round() as u8,
                ]),
            );
        }
    }
    Some(image)
}

fn leaf_sm(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < 1e-9 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let value = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

fn leaf_mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn leaf_pi() -> f32 {
    std::f32::consts::PI
}

/// Monstera: a glossy deep-green heart with deep edge splits sweeping toward
/// the midrib and oval fenestrations beside it.
fn monstera_picture(u: f32, t: f32) -> ([f32; 3], f32) {
    let pi = leaf_pi();
    let body = (pi * t.powf(0.82)).sin().max(0.0).powf(0.60);
    let lobe = 0.30 * (-((t - 0.085) / 0.105).powi(2)).exp() * leaf_sm(0.0, 0.05, t);
    let w = 0.80 * body + lobe;
    if w <= 0.004 || t >= 0.99 {
        return ([0.0; 3], 0.0);
    }
    let mut alpha = leaf_sm(w + 0.012, w - 0.022, u) * leaf_sm(0.0, 0.03, t);
    // The heart notch at the base.
    let notch = (-(u / 0.085).powi(2)).exp() * leaf_sm(0.135, 0.03, t);
    alpha *= 1.0 - notch;
    if u > 0.10 && u < w + 0.02 {
        for i in 0..6 {
            let ti = 0.20 + 0.108 * i as f32;
            let wi = 0.80 * (pi * ti.powf(0.82)).sin().max(0.0).powf(0.60);
            let line = ti + 0.62 * (wi - u);
            let half_w = 0.010 + 0.030 * (u / wi.max(0.01)).clamp(0.0, 1.0);
            let d = (t - line).abs() / half_w;
            let reach = leaf_sm(0.105, 0.150, u) * leaf_sm(wi * 1.06, wi * 0.86, u);
            alpha *= 1.0 - (1.0 - leaf_sm(0.85, 1.10, d)) * reach;
        }
        for &(hu, ht, rx, ry) in &[
            (0.27f32, 0.34f32, 0.055f32, 0.050f32),
            (0.31, 0.49, 0.060, 0.052),
            (0.27, 0.63, 0.050, 0.045),
        ] {
            let du = (u - hu) / rx;
            let dt = (t - ht) / ry;
            let h = (du * du + dt * dt).sqrt();
            alpha *= leaf_sm(0.82, 1.18, h);
        }
    }
    let inner = [122.0, 196.0, 112.0];
    let edge = [64.0, 132.0, 74.0];
    let mut colour = leaf_mix(edge, inner, leaf_sm(1.0, 0.15, u / w.max(0.01)));
    // Glossy sheen bands that catch the light across the blade.
    let sheen = (t * 9.0 + u * 3.0).sin() * 0.5 + 0.5;
    colour = leaf_mix(colour, [160.0, 218.0, 136.0], sheen * 0.12);
    let rib = 0.030 * (1.0 - 0.55 * t);
    colour = leaf_mix(
        colour,
        [206.0, 228.0, 156.0],
        leaf_sm(rib + 0.010, rib * 0.5, u) * 0.9,
    );
    (colour, alpha)
}

/// A broad ovate jungle leaf with a fine toothed edge (hibiscus, elephant
/// ear and the generic broad leaf).
fn broadleaf_picture(u: f32, t: f32) -> ([f32; 3], f32) {
    let base = (t.powf(0.52) * (1.0 - t).powf(0.72) * 2.16).min(1.08);
    let w = 0.76 * base * (1.0 + 0.022 * (t * 44.0).sin());
    if w <= 0.004 {
        return ([0.0; 3], 0.0);
    }
    let alpha = leaf_sm(w + 0.012, w - 0.022, u);
    let edge = [58.0, 128.0, 56.0];
    let inner = [126.0, 198.0, 104.0];
    let mut colour = leaf_mix(edge, inner, leaf_sm(1.0, 0.10, u / w.max(0.01)));
    colour = leaf_mix(colour, [166.0, 220.0, 128.0], leaf_sm(0.2, 0.9, t) * 0.14);
    // Side veins sweep from the midrib toward the tip.
    let phase = (t - 0.50 * u) * 15.0;
    let vein = (phase - phase.round()).abs();
    let vein = leaf_sm(0.10, 0.02, vein) * leaf_sm(0.04, 0.12, u) * leaf_sm(0.96, 0.78, u / w.max(0.01));
    colour = leaf_mix(colour, [190.0, 226.0, 150.0], vein * 0.55);
    let rib = 0.034 * (1.0 - 0.55 * t);
    colour = leaf_mix(
        colour,
        [210.0, 232.0, 160.0],
        leaf_sm(rib + 0.012, rib * 0.5, u) * 0.9,
    );
    (colour, alpha)
}

/// Banana: a huge paddle blade with a pale midrib, fine parallel side veins
/// and wind tears along the edge.
fn banana_picture(u: f32, t: f32) -> ([f32; 3], f32) {
    let w = 0.70 * (leaf_pi() * t).sin().max(0.0).powf(0.46);
    if w <= 0.004 {
        return ([0.0; 3], 0.0);
    }
    let mut alpha = leaf_sm(w + 0.012, w - 0.020, u) * leaf_sm(0.0, 0.025, t) * leaf_sm(1.0, 0.975, t);
    if u > 0.06 && u < w + 0.02 {
        for i in 0..11 {
            let ti = 0.10 + 0.074 * i as f32;
            let reach = if i % 3 == 1 { 0.30 } else { 0.09 };
            let line = ti + 0.14 * (w - u);
            let hw = 0.0040 + 0.0060 * (u / w.max(0.01));
            let d = (t - line).abs() / hw;
            let region = leaf_sm(reach * 0.75, reach * 1.2, u) * leaf_sm(w * 1.06, w * 0.90, u);
            alpha *= 1.0 - (1.0 - leaf_sm(0.7, 1.2, d)) * region;
        }
    }
    let mut colour = leaf_mix([60.0, 132.0, 48.0], [150.0, 206.0, 90.0], leaf_sm(1.0, 0.0, u / w.max(0.01)));
    let phase = (t - 0.20 * u) * 30.0;
    let vein = (phase - phase.round()).abs();
    let vein = leaf_sm(0.15, 0.02, vein) * leaf_sm(0.02, 0.06, u) * 0.50;
    colour = leaf_mix(colour, [200.0, 228.0, 146.0], vein);
    let rib = 0.040 * (1.0 - 0.5 * t);
    colour = leaf_mix(colour, [216.0, 234.0, 160.0], leaf_sm(rib + 0.014, rib * 0.55, u) * 0.92);
    (colour, alpha)
}

/// Areca palm: one frond of paired narrow pinnae sweeping toward the tip.
fn areca_picture(u: f32, t: f32) -> ([f32; 3], f32) {
    let rach = 0.030 * (1.0 - 0.62 * t) + 0.010;
    let mut alpha = leaf_sm(rach + 0.010, rach * 0.6, u) * leaf_sm(-0.005, 0.008, t) * leaf_sm(1.0, 0.985, t);
    let mut blade = 0.0f32;
    let mut vein = 0.0f32;
    let pairs = 17;
    for i in 0..pairs {
        let ti = 0.05 + 0.86 * i as f32 / (pairs as f32 - 1.0);
        let span = (leaf_pi() * (0.08 + 0.84 * ti)).sin().max(0.0).powf(0.75);
        let len = 0.10 + 0.86 * span;
        if u >= len {
            continue;
        }
        let sweep = 0.10 + 0.17 * len;
        let line = ti + sweep * (u / len);
        let taper = (1.0 - (u / len).powf(1.7)).max(0.0).sqrt();
        let hw = (0.030 + 0.014 * (1.0 - ti)) * taper + 0.003;
        let d = (t - line).abs() / hw;
        let mask = leaf_sm(1.12, 0.80, d);
        if mask > 0.0 {
            blade = blade.max(mask);
            vein = vein.max(mask * leaf_sm(0.22, 0.02, d * 0.5));
        }
    }
    alpha = alpha.max(blade * leaf_sm(1.0, 0.985, t));
    let colour = leaf_mix([54.0, 124.0, 40.0], [142.0, 198.0, 86.0], vein * 0.7);
    let colour = leaf_mix(colour, [190.0, 190.0, 112.0], leaf_sm(rach + 0.006, rach * 0.5, u) * 0.85);
    (colour, alpha)
}

/// Tree fern: a feathery compound frond with many toothed pinnae on a
/// brown-green rachis.
fn fern_picture(u: f32, t: f32) -> ([f32; 3], f32) {
    let rach = 0.024 * (1.0 - 0.6 * t) + 0.008;
    let mut alpha = leaf_sm(rach + 0.010, rach * 0.6, u) * leaf_sm(-0.005, 0.008, t) * leaf_sm(1.0, 0.985, t);
    let mut blade = 0.0f32;
    let mut vein = 0.0f32;
    let pairs = 22;
    for i in 0..pairs {
        let ti = 0.04 + 0.88 * i as f32 / (pairs as f32 - 1.0);
        let span = (leaf_pi() * (0.10 + 0.82 * ti)).sin().max(0.0).powf(0.80);
        let len = 0.07 + 0.88 * span;
        if u >= len {
            continue;
        }
        let sweep = 0.06 + 0.13 * len;
        let line = ti + sweep * (u / len);
        let taper = (1.0 - (u / len).powf(1.4)).max(0.0).sqrt();
        let teeth = 0.82 + 0.18 * (u * 96.0).sin();
        let hw = 0.023 * taper * teeth + 0.002;
        let d = (t - line).abs() / hw;
        let mask = leaf_sm(1.15, 0.82, d);
        if mask > 0.0 {
            blade = blade.max(mask);
            vein = vein.max(mask * leaf_sm(0.24, 0.02, d * 0.5));
        }
    }
    alpha = alpha.max(blade * leaf_sm(1.0, 0.985, t));
    let colour = leaf_mix([92.0, 156.0, 64.0], [176.0, 214.0, 112.0], vein * 0.65);
    let colour = leaf_mix(colour, [164.0, 150.0, 92.0], leaf_sm(rach + 0.006, rach * 0.5, u) * 0.85);
    (colour, alpha)
}

/// Calathea: an oval wavy leaf with silver-green feather bands along the side
/// veins and a dark green margin.
fn calathea_picture(u: f32, t: f32) -> ([f32; 3], f32) {
    let w = 0.72 * (leaf_pi() * t.powf(0.86)).sin().max(0.0).powf(0.52) * (1.0 + 0.035 * (t * 54.0).sin());
    if w <= 0.004 {
        return ([0.0; 3], 0.0);
    }
    let alpha = leaf_sm(w + 0.012, w - 0.022, u);
    let ratio = u / w.max(0.01);
    let mut colour = leaf_mix([44.0, 108.0, 60.0], [98.0, 158.0, 90.0], leaf_sm(0.0, 0.9, t));
    let band = ((t - 0.60 * u) * 34.0).sin().max(0.0).powf(2.2);
    colour = leaf_mix(colour, [164.0, 200.0, 158.0], band * 0.52 * (1.0 - leaf_sm(0.70, 0.98, ratio) * 0.7));
    colour = leaf_mix(colour, [26.0, 70.0, 42.0], leaf_sm(0.72, 1.0, ratio) * 0.75);
    let rib = 0.032 * (1.0 - 0.5 * t);
    colour = leaf_mix(colour, [196.0, 214.0, 178.0], leaf_sm(rib + 0.010, rib * 0.5, u) * 0.88);
    (colour, alpha)
}

/// Red ti: a long crimson-burgundy blade with hot pink midrib and veins.
fn red_ti_picture(u: f32, t: f32) -> ([f32; 3], f32) {
    let w = 0.62 * (leaf_pi() * t.powf(0.86)).sin().max(0.0).powf(0.58);
    if w <= 0.004 {
        return ([0.0; 3], 0.0);
    }
    let alpha = leaf_sm(w + 0.012, w - 0.022, u);
    let ratio = u / w.max(0.01);
    let mut colour = leaf_mix([92.0, 18.0, 40.0], [182.0, 40.0, 68.0], leaf_sm(1.0, 0.05, ratio));
    let streak = ((t - 0.45 * u) * 40.0).sin().max(0.0).powf(3.0);
    colour = leaf_mix(colour, [224.0, 96.0, 116.0], streak * 0.36 * leaf_sm(0.95, 0.15, ratio));
    let rib = 0.030 * (1.0 - 0.5 * t);
    colour = leaf_mix(colour, [246.0, 144.0, 160.0], leaf_sm(rib + 0.010, rib * 0.5, u) * 0.9);
    (colour, alpha)
}

/// Clover: a fresh green heart leaflet with the pale chevron mark.
fn clover_picture(u: f32, t: f32) -> ([f32; 3], f32) {
    let pi = leaf_pi();
    let body = (pi * t.powf(0.88)).sin().max(0.0).powf(0.55);
    let lobe = 0.22 * (-((t - 0.10) / 0.12).powi(2)).exp() * leaf_sm(0.0, 0.05, t);
    let w = 0.84 * body + lobe;
    if w <= 0.004 || t >= 0.99 {
        return ([0.0; 3], 0.0);
    }
    let mut alpha = leaf_sm(w + 0.012, w - 0.022, u) * leaf_sm(0.0, 0.03, t);
    let notch = (-(u / 0.13).powi(2)).exp() * leaf_sm(0.15, 0.0, t);
    alpha *= 1.0 - notch;
    let ratio = u / w.max(0.01);
    let mut colour = leaf_mix([52.0, 126.0, 48.0], [122.0, 186.0, 86.0], leaf_sm(1.0, 0.1, ratio));
    let chevron = (t - 0.48 + 0.34 * u).abs();
    colour = leaf_mix(colour, [190.0, 218.0, 160.0], leaf_sm(0.055, 0.0, chevron) * 0.55);
    let rib = 0.030 * (1.0 - 0.5 * t);
    colour = leaf_mix(colour, [204.0, 228.0, 160.0], leaf_sm(rib + 0.010, rib * 0.5, u) * 0.85);
    (colour, alpha)
}

/// Needle: a slim dark conifer needle.
fn needle_picture(u: f32, t: f32) -> ([f32; 3], f32) {
    let w = 0.11 * (leaf_pi() * t).sin().max(0.0).powf(0.35);
    if w <= 0.002 {
        return ([0.0; 3], 0.0);
    }
    let alpha = leaf_sm(w + 0.012, w - 0.018, u);
    let colour = leaf_mix([30.0, 88.0, 42.0], [104.0, 160.0, 74.0], leaf_sm(1.0, 0.0, u / w.max(0.01)));
    let colour = leaf_mix(colour, [176.0, 204.0, 128.0], leaf_sm(0.030, 0.010, u) * 0.7);
    (colour, alpha)
}

/// PNG bytes for a built-in generated texture, for exporters that embed or
/// copy the leaf image.
pub fn builtin_texture_png(path: &str) -> Option<Vec<u8>> {
    let image = builtin_texture_image(path)?;
    let mut cursor = std::io::Cursor::new(Vec::new());
    image.write_to(&mut cursor, image::ImageFormat::Png).ok()?;
    Some(cursor.into_inner())
}

/// The texture preset id used by a material texture path, when it is one of
/// the built-in presets.
pub fn preset_id_for_asset(path: &str) -> Option<&'static str> {
    let path = path.trim();
    TEXTURE_PRESETS
        .iter()
        .find(|preset| preset.asset_path().eq_ignore_ascii_case(path))
        .map(|preset| preset.id)
}

/// True when `path` names a generated built-in leaf texture.
pub fn is_builtin_texture(path: &str) -> bool {
    path.trim().starts_with("builtin:leaf_")
}

fn procedural_leaf_texture(id: &str) -> RgbaImage {
    let size: u32 = 128;
    // Blade gradient: inner, edge and vein colours (sRGB bytes).
    let (inner, edge, vein) = match id {
        "gold" => ([204, 150, 42], [142, 86, 18], [250, 224, 132]),
        "frost" => ([58, 120, 118], [30, 70, 86], [196, 234, 232]),
        _ => ([38, 104, 44], [22, 64, 30], [158, 204, 108]),
    };
    let mut image = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 0]));
    let half = size as f32 * 0.5;
    for y in 0..size {
        for x in 0..size {
            // Leaf space: x across, y up, both -1..1.
            let lx = (x as f32 + 0.5 - half) / half;
            let ly = (half - (y as f32 + 0.5)) / half;
            let span = (1.0 - ly * ly).max(0.0).sqrt();
            let width = 0.72 * span * (1.0 - 0.22 * ly);
            if width <= 0.001 || lx.abs() > width + 0.06 {
                continue;
            }
            let edge_mix = (lx.abs() / width.max(0.001)).clamp(0.0, 1.0).powf(1.6);
            let mut colour = [
                inner[0] as f32 + (edge[0] as f32 - inner[0] as f32) * edge_mix,
                inner[1] as f32 + (edge[1] as f32 - inner[1] as f32) * edge_mix,
                inner[2] as f32 + (edge[2] as f32 - inner[2] as f32) * edge_mix,
            ];
            // Midrib and side veins.
            let rib = 0.045 * (1.0 - 0.55 * ly.abs());
            let mut vein_mix = if lx.abs() < rib {
                1.0 - (lx.abs() / rib).powi(2)
            } else {
                0.0
            };
            for branch in -3..=3 {
                let base = branch as f32 * 0.24;
                let line = ly - (base + lx.abs() * 0.62);
                let band = 0.03 * (1.0 - 0.5 * lx.abs()).max(0.25);
                if line.abs() < band && lx.abs() < width * 0.92 {
                    vein_mix = vein_mix.max(0.72 * (1.0 - line.abs() / band));
                }
            }
            for channel in 0..3 {
                colour[channel] +=
                    (vein[channel] as f32 - colour[channel]) * vein_mix.clamp(0.0, 1.0);
            }
            // Small deterministic mottling so large leaves do not look flat.
            let mottle = (((x * 73 + y * 151) % 29) as f32 / 28.0 - 0.5) * 14.0;
            for channel in 0..3 {
                colour[channel] = (colour[channel] + mottle).clamp(0.0, 255.0);
            }
            // Soft edge, so the outline is clean when sampled.
            let edge_px = (width - lx.abs()) * half;
            let alpha = (edge_px / 1.6).clamp(0.0, 1.0);
            image.put_pixel(
                x,
                y,
                Rgba([
                    colour[0].round() as u8,
                    colour[1].round() as u8,
                    colour[2].round() as u8,
                    (alpha * 255.0).round() as u8,
                ]),
            );
        }
    }
    image
}

/// A slug for a library file name: lowercase letters, digits and dashes.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_owned();
    if trimmed.is_empty() {
        "leaf".to_owned()
    } else {
        trimmed
    }
}

/// One saved custom leaf shape file.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct LeafShapeFile {
    version: u32,
    shape: CustomLeafShape,
}

/// Folder that keeps the desktop leaf shape library, beside the working
/// folder like `grove_individuals/`.
pub fn library_dir() -> PathBuf {
    PathBuf::from(LEAF_LIBRARY_DIR)
}

/// List saved custom leaf shapes in `dir`, sorted by name. Missing folders
/// list as empty.
pub fn list_library_in(dir: &Path) -> Vec<CustomLeafShape> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut shapes: Vec<CustomLeafShape> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(file) = serde_json::from_str::<LeafShapeFile>(&text) else {
            continue;
        };
        if file.version == 0 || file.version > LEAF_LIBRARY_VERSION {
            continue;
        }
        let shape = file.shape.clamped();
        if shape.is_usable() {
            shapes.push(shape);
        }
    }
    shapes.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    shapes.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    shapes
}

/// Save one shape as `<slug>.leaf.json` in `dir`. A shape with the same name
/// replaces its file.
pub fn save_library_in(dir: &Path, shape: &CustomLeafShape) -> Result<PathBuf, String> {
    let shape = shape.clone().clamped();
    if !shape.is_usable() {
        return Err("The leaf outline needs at least 3 points around a real area.".to_owned());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let path = dir.join(format!("{}.leaf.json", slug(&shape.name)));
    let file = LeafShapeFile {
        version: LEAF_LIBRARY_VERSION,
        shape,
    };
    let text = serde_json::to_string_pretty(&file)
        .map_err(|e| format!("Cannot write the leaf shape: {e}"))?;
    std::fs::write(&path, text).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    Ok(path)
}

/// Delete a saved shape by name or slug from `dir`.
pub fn delete_library_in(dir: &Path, name: &str) -> Result<(), String> {
    let target = slug(name);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Err(format!("No saved leaf shape named “{}”.", name.trim()));
    };
    let mut removed = false;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let stem_matches = path.file_stem().and_then(|stem| stem.to_str()) == Some(target.as_str());
        let name_matches = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<LeafShapeFile>(&text).ok())
            .is_some_and(|file| file.shape.name.eq_ignore_ascii_case(name.trim()));
        if stem_matches || name_matches {
            std::fs::remove_file(&path)
                .map_err(|e| format!("Cannot delete {}: {e}", path.display()))?;
            removed = true;
        }
    }
    if removed {
        Ok(())
    } else {
        Err(format!("No saved leaf shape named “{}”.", name.trim()))
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn list_library() -> Vec<CustomLeafShape> {
    list_library_in(&library_dir())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_library(shape: &CustomLeafShape) -> Result<String, String> {
    let path = save_library_in(&library_dir(), shape)?;
    Ok(format!("Saved in {}", path.display()))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn delete_library(name: &str) -> Result<(), String> {
    delete_library_in(&library_dir(), name)
}

#[cfg(target_arch = "wasm32")]
fn browser_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(target_arch = "wasm32")]
fn stored_shapes(store: &web_sys::Storage) -> Vec<CustomLeafShape> {
    store
        .get_item(STORAGE_KEY)
        .ok()
        .flatten()
        .and_then(|text| serde_json::from_str::<Vec<CustomLeafShape>>(&text).ok())
        .unwrap_or_default()
        .into_iter()
        .map(CustomLeafShape::clamped)
        .filter(CustomLeafShape::is_usable)
        .collect()
}

#[cfg(target_arch = "wasm32")]
pub fn list_library() -> Vec<CustomLeafShape> {
    let Some(store) = browser_storage() else {
        return Vec::new();
    };
    let mut shapes = stored_shapes(&store);
    shapes.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    shapes
}

#[cfg(target_arch = "wasm32")]
pub fn save_library(shape: &CustomLeafShape) -> Result<String, String> {
    let shape = shape.clone().clamped();
    if !shape.is_usable() {
        return Err("The leaf outline needs at least 3 points around a real area.".to_owned());
    }
    let store =
        browser_storage().ok_or_else(|| "Browser localStorage is not available.".to_owned())?;
    let mut shapes = stored_shapes(&store);
    shapes.retain(|entry| !entry.name.eq_ignore_ascii_case(&shape.name));
    shapes.push(shape);
    let text =
        serde_json::to_string(&shapes).map_err(|e| format!("Cannot write the leaf shape: {e}"))?;
    store
        .set_item(STORAGE_KEY, &text)
        .map_err(|_| "Cannot write browser localStorage.".to_owned())?;
    Ok(format!("Saved in browser storage ({STORAGE_KEY})"))
}

#[cfg(target_arch = "wasm32")]
pub fn delete_library(name: &str) -> Result<(), String> {
    let Some(store) = browser_storage() else {
        return Ok(());
    };
    let mut shapes = stored_shapes(&store);
    let before = shapes.len();
    shapes.retain(|entry| !entry.name.eq_ignore_ascii_case(name.trim()));
    if shapes.len() == before {
        return Err(format!("No saved leaf shape named “{}”.", name.trim()));
    }
    let text =
        serde_json::to_string(&shapes).map_err(|e| format!("Cannot write the leaf shape: {e}"))?;
    store
        .set_item(STORAGE_KEY, &text)
        .map_err(|_| "Cannot write browser localStorage.".to_owned())
}

/// Build, apply and check a custom leaf with no window. The desktop tests
/// pass a temporary directory to `smoke_report_in` for the library round
/// trip; the browser export calls `smoke_report`, which uses browser storage.
/// Returns one JSON line with the checks and counts.
pub fn smoke_report() -> String {
    smoke_report_in(None)
}

/// The shared body of the custom leaf proof.
pub fn smoke_report_in(dir: Option<&std::path::Path>) -> String {
    use crate::export::growth_bake::{GrowthAge, GrowthBake};
    use crate::export::wind_bake::WindBake;
    use crate::model::Wind;
    use crate::tree::mesh::TreeMesh;

    let mut failed: Vec<String> = Vec::new();
    let mut base_leaf_tris: usize = 0;
    let mut custom_leaf_tris: usize = 0;
    let mut leaf_positions_changed = false;
    let mut forms_checked: usize = 0;
    let mut form_tri_deltas: Vec<i64> = Vec::new();
    let mut json_roundtrip = false;
    let mut render_pixels: usize = 0;
    let mut glb_bytes: usize = 0;
    let mut glb_differs = false;
    let mut texture_pixels: usize = 0;
    let mut texture_atlas_ok = false;
    let mut library_roundtrip = false;

    let build_glb =
        |mesh: &TreeMesh, materials: &crate::model::Materials| -> Result<Vec<u8>, String> {
            let wind = Wind::default();
            crate::export::gltf::build_gltf_scene_with_animations_and_age(
                mesh,
                None,
                materials,
                None,
                "LOD0",
                &wind,
                &WindBake::default(),
                0,
                &GrowthBake::default(),
                &GrowthAge::default(),
            )
            .and_then(|(document, bin)| crate::export::gltf::to_glb(&document, &bin))
        };

    let review = review_drawn_shape();
    let outline_points = review.outline_points();
    if let Some(entry) = crate::tree::library::find("oak") {
        let species = entry.species();
        let mut params = species.individual_params(0);
        params.forces = Default::default();
        let base = crate::generator::generate_level(&params, 0, 1.0);
        base_leaf_tris = base.leaves.triangle_count();

        let mut materials = species.materials.clone();
        if let Some(path) = texture_asset_path(&review.texture) {
            materials.leaf_texture = path.to_owned();
        }
        let mut edited_params = params.clone();
        edited_params.custom_leaf = Some(review.clone());
        let edited = crate::generator::generate_level(&edited_params, 0, 1.0);
        custom_leaf_tris = edited.leaves.triangle_count();
        leaf_positions_changed = edited.leaves.positions != base.leaves.positions
            && edited.leaves.positions.len() != base.leaves.positions.len();

        let json = serde_json::to_string(&edited_params).unwrap_or_default();
        json_roundtrip = serde_json::from_str::<crate::model::TreeParams>(&json)
            .is_ok_and(|loaded| loaded.custom_leaf == edited_params.custom_leaf);

        let base_image =
            crate::preview::render_tree_materials(&base, &species.materials, 64, 48, base.bounds);
        let edited_image =
            crate::preview::render_tree_materials(&edited, &materials, 64, 48, edited.bounds);
        render_pixels = base_image
            .as_raw()
            .chunks_exact(3)
            .zip(edited_image.as_raw().chunks_exact(3))
            .filter(|(a, b)| a != b)
            .count();

        match (
            build_glb(&base, &species.materials),
            build_glb(&edited, &materials),
        ) {
            (Ok(base_glb), Ok(edited_glb)) => {
                glb_bytes = edited_glb.len();
                glb_differs = base_glb != edited_glb && edited_glb.starts_with(b"glTF");
            }
            _ => failed.push("GLB export failed".to_owned()),
        }

        // The built-in gold texture resolves on desktop and in the browser
        // build, and differs from the shipped classic leaf picture.
        match (
            crate::tree::leaf_atlas::LeafAtlas::from_path("assets/textures/leaf.png"),
            crate::tree::leaf_atlas::LeafAtlas::from_path("builtin:leaf_gold"),
        ) {
            (Ok(classic), Ok(gold)) => {
                texture_pixels = classic
                    .image
                    .as_raw()
                    .chunks_exact(4)
                    .zip(gold.image.as_raw().chunks_exact(4))
                    .filter(|(a, b)| a != b)
                    .count();
                texture_atlas_ok = gold.width > 0 && gold.height > 0 && texture_pixels > 1000;
            }
            _ => failed.push("built-in leaf texture atlas failed to load".to_owned()),
        }

        if custom_leaf_tris <= base_leaf_tris {
            failed.push(format!(
                "the custom leaf did not change the leaf mesh: {base_leaf_tris} -> {custom_leaf_tris}"
            ));
        }
        if !leaf_positions_changed {
            failed.push("the custom leaf did not change the leaf mesh".to_owned());
        }
        if !json_roundtrip {
            failed.push("the custom leaf did not survive JSON".to_owned());
        }
        if render_pixels == 0 {
            failed.push("the software render ignored the custom leaf".to_owned());
        }
        if !glb_differs {
            failed.push("the GLB export ignored the custom leaf".to_owned());
        }
        if !texture_atlas_ok {
            failed.push("the built-in leaf texture did not reach the atlas".to_owned());
        }
    } else {
        failed.push("oak is not in the library".to_owned());
    }

    // Apply the same outline to a palm, a grass and a flower: any species
    // takes the custom leaf mesh.
    for id in ["windmill_palm", "bamboo", "bluebell"] {
        if let Some(entry) = crate::tree::library::find(id) {
            let species = entry.species();
            let params = species.individual_params(0);
            let base = crate::generator::generate_level(&params, 0, 1.0);
            let mut edited_params = params.clone();
            edited_params.custom_leaf = Some(review.clone());
            let edited = crate::generator::generate_level(&edited_params, 0, 1.0);
            let delta = edited.leaves.triangle_count() as i64 - base.leaves.triangle_count() as i64;
            form_tri_deltas.push(delta);
            forms_checked += 1;
            if delta == 0 || edited.leaves.triangle_count() == 0 {
                failed.push(format!("the custom leaf did not reach {id}"));
            }
        } else {
            failed.push(format!("{id} is not in the library"));
        }
    }

    // Library round trip: save, list, verify and delete.
    let mut shape = review.clone();
    shape.name = "Smoke leaf".to_owned();
    shape.texture = "gold".to_owned();
    let saved = match dir {
        Some(dir) => save_library_in(dir, &shape).map(|path| path.display().to_string()),
        None => save_library(&shape),
    };
    match saved {
        Ok(_) => {
            let listed = match dir {
                Some(dir) => list_library_in(dir),
                None => list_library(),
            };
            library_roundtrip = listed.iter().any(|entry| {
                entry.name == shape.name
                    && entry.points == shape.points
                    && entry.smooth == shape.smooth
                    && entry.texture == "gold"
            });
            let _ = match dir {
                Some(dir) => delete_library_in(dir, &shape.name),
                None => delete_library(&shape.name),
            };
        }
        Err(error) => failed.push(format!("leaf library save failed: {error}")),
    }
    if !library_roundtrip {
        failed.push("the leaf library did not return the saved shape".to_owned());
    }

    let ok = failed.is_empty()
        && custom_leaf_tris > base_leaf_tris
        && json_roundtrip
        && render_pixels > 0
        && glb_differs
        && texture_atlas_ok
        && library_roundtrip
        && forms_checked == 3;
    serde_json::json!({
        "ok": ok,
        "base_leaf_tris": base_leaf_tris,
        "custom_leaf_tris": custom_leaf_tris,
        "outline_points": outline_points,
        "leaf_positions_changed": leaf_positions_changed,
        "forms_checked": forms_checked,
        "form_tri_deltas": form_tri_deltas,
        "json_roundtrip": json_roundtrip,
        "render_pixels": render_pixels,
        "glb_bytes": glb_bytes,
        "glb_differs": glb_differs,
        "texture_pixels": texture_pixels,
        "texture_atlas_ok": texture_atlas_ok,
        "library_roundtrip": library_roundtrip,
        "failed": failed,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothing_passes_through_the_drawn_points_and_stays_in_leaf_space() {
        let shape = CustomLeafShape {
            points: vec![
                [0.0, -0.5],
                [0.4, -0.1],
                [0.2, 0.4],
                [-0.2, 0.4],
                [-0.4, -0.1],
            ],
            smooth: true,
            ..CustomLeafShape::default()
        };
        let smoothed = shape.outline();
        assert_eq!(smoothed.len(), shape.points.len() * 2);
        for point in &smoothed {
            assert!(point[0].abs() <= 0.5 && point[1].abs() <= 0.5);
        }
        for drawn in &shape.points {
            assert!(
                smoothed
                    .iter()
                    .any(|point| (point[0] - drawn[0]).abs() < 1e-5
                        && (point[1] - drawn[1]).abs() < 1e-5)
            );
        }
    }

    #[test]
    fn clamping_drops_bad_points_and_unknown_textures() {
        let shape = CustomLeafShape {
            name: "  ".to_owned(),
            points: vec![
                [0.0, 0.0],
                [f32::NAN, 0.2],
                [0.5, -0.5],
                [0.5, -0.5],
                [1.5, 0.2],
                [-0.2, -0.2],
            ],
            smooth: true,
            texture: "no-such-texture".to_owned(),
        }
        .clamped();
        assert_eq!(shape.name, "Custom leaf");
        assert_eq!(
            shape.points,
            vec![[0.0, 0.0], [0.5, -0.5], [0.5, 0.2], [-0.2, -0.2]]
        );
        assert_eq!(shape.texture, "species");
    }

    #[test]
    fn lasso_simplify_keeps_spacing_and_caps_points() {
        let raw: Vec<[f32; 2]> = (0..400)
            .map(|i| {
                let angle = i as f32 / 400.0 * std::f32::consts::TAU;
                [0.4 * angle.cos(), 0.4 * angle.sin()]
            })
            .collect();
        let kept = simplify_lasso(&raw, 0.035);
        assert!(kept.len() >= 3 && kept.len() <= MAX_POINTS);
        for pair in kept.windows(2) {
            assert!((pair[0][0] - pair[1][0]).hypot(pair[0][1] - pair[1][1]) >= 0.0349);
        }
    }
}
