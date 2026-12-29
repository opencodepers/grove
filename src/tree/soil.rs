//! Soil and water fields under the forest.
//!
//! A seeded procedural field (or three greyscale image maps) gives every
//! ground point a soil depth, a soil quality and a water table depth. Shallow
//! soil, poor quality and a deep water table slow growth, lower the final
//! height, thin the leaves and can stop a tree almost entirely. Off by default
//! so existing forests look the same.

use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

use super::environment::ScalarMap;
use super::forest::ForestParams;

/// Allowed soil depth, in meters.
pub const DEPTH_RANGE: RangeInclusive<f32> = 0.05..=3.0;
/// Allowed soil quality, 0 (poor) to 1 (rich).
pub const QUALITY_RANGE: RangeInclusive<f32> = 0.0..=1.0;
/// Allowed water table depth below the ground, in meters. 0 is waterlogged.
pub const WATER_RANGE: RangeInclusive<f32> = 0.0..=5.0;
/// Allowed feature size of the procedural field, in meters.
pub const SCALE_RANGE: RangeInclusive<f32> = 4.0..=200.0;
/// Growth speed floor of a stopped tree.
pub const STOP_SPEED: f32 = 0.04;

/// Which field the small preview in the Forest panel draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SoilPreview {
    /// Soil depth, dark is shallow.
    #[default]
    Depth,
    /// Soil quality, dark is poor.
    Quality,
    /// Water table depth, bright is a shallow, wet water table.
    Water,
}

impl SoilPreview {
    pub const ALL: [SoilPreview; 3] =
        [SoilPreview::Depth, SoilPreview::Quality, SoilPreview::Water];

    pub fn label(self) -> &'static str {
        match self {
            SoilPreview::Depth => "Depth",
            SoilPreview::Quality => "Quality",
            SoilPreview::Water => "Water",
        }
    }
}

/// The soil and water settings of a forest. Off by default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoilWater {
    /// Master switch. Off keeps growth and shape unchanged.
    pub on: bool,
    /// Seed of the procedural field. Image maps ignore it.
    pub seed: u64,
    /// Feature size of the procedural field, in meters.
    pub scale: f32,
    /// Shallowest soil depth, in meters.
    pub depth_min: f32,
    /// Deepest soil depth, in meters.
    pub depth_max: f32,
    /// Poorest soil quality, 0 to 1.
    pub quality_min: f32,
    /// Richest soil quality, 0 to 1.
    pub quality_max: f32,
    /// Shallowest water table, in meters below ground.
    pub water_min: f32,
    /// Deepest water table, in meters below ground.
    pub water_max: f32,
    /// Soil depth image map. Empty uses the seeded field.
    pub depth_map: String,
    /// Soil quality image map. Empty uses the seeded field.
    pub quality_map: String,
    /// Water table image map. Empty uses the seeded field.
    pub water_map: String,
    /// Which field the small preview draws.
    pub preview: SoilPreview,
}

impl Default for SoilWater {
    fn default() -> Self {
        Self {
            on: false,
            seed: 7,
            scale: 28.0,
            depth_min: 0.25,
            depth_max: 1.8,
            quality_min: 0.25,
            quality_max: 0.9,
            water_min: 0.35,
            water_max: 2.4,
            depth_map: String::new(),
            quality_map: String::new(),
            water_map: String::new(),
            preview: SoilPreview::Depth,
        }
    }
}

impl SoilWater {
    /// True when the settings equal the defaults, so they are left out of a
    /// saved forest.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Clamp every value into range and keep each pair ordered.
    pub fn clamped(&self) -> Self {
        let finite = |value: f32, fallback: f32| {
            if value.is_finite() { value } else { fallback }
        };
        let default = Self::default();
        let pair = |min: f32,
                    max: f32,
                    min_fallback: f32,
                    max_fallback: f32,
                    range: RangeInclusive<f32>| {
            let a = finite(min, min_fallback).clamp(*range.start(), *range.end());
            let b = finite(max, max_fallback).clamp(*range.start(), *range.end());
            if a <= b { (a, b) } else { (b, a) }
        };
        let (depth_min, depth_max) = pair(
            self.depth_min,
            self.depth_max,
            default.depth_min,
            default.depth_max,
            DEPTH_RANGE,
        );
        let (quality_min, quality_max) = pair(
            self.quality_min,
            self.quality_max,
            default.quality_min,
            default.quality_max,
            QUALITY_RANGE,
        );
        let (water_min, water_max) = pair(
            self.water_min,
            self.water_max,
            default.water_min,
            default.water_max,
            WATER_RANGE,
        );
        Self {
            on: self.on,
            seed: self.seed,
            scale: finite(self.scale, default.scale)
                .clamp(*SCALE_RANGE.start(), *SCALE_RANGE.end()),
            depth_min,
            depth_max,
            quality_min,
            quality_max,
            water_min,
            water_max,
            depth_map: self.depth_map.trim().to_owned(),
            quality_map: self.quality_map.trim().to_owned(),
            water_map: self.water_map.trim().to_owned(),
            preview: self.preview,
        }
    }
}

/// Soil depth, quality and water table depth at one ground point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoilSample {
    /// Soil depth in meters.
    pub depth: f32,
    /// Soil quality, 0 (poor) to 1 (rich).
    pub quality: f32,
    /// Water table depth below ground in meters.
    pub water_table: f32,
}

/// How much the soil lets a tree grow at one ground point. All factors are 1
/// when the soil is off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoilResponse {
    /// Growth speed factor, `STOP_SPEED` when the ground stops the tree.
    pub speed: f32,
    /// Final height factor, applied to the tree mesh.
    pub height: f32,
    /// Leaf density factor, used to thin the leaf cards.
    pub leaf: f32,
    /// True when the ground stops the tree almost entirely.
    pub stopped: bool,
}

impl SoilResponse {
    pub const NEUTRAL: SoilResponse = SoilResponse {
        speed: 1.0,
        height: 1.0,
        leaf: 1.0,
        stopped: false,
    };
}

/// The soil and water field of one forest, with its image maps loaded.
#[derive(Clone, Debug)]
pub struct SoilField {
    pub settings: SoilWater,
    width: f32,
    depth: f32,
    depth_map: Option<ScalarMap>,
    quality_map: Option<ScalarMap>,
    water_map: Option<ScalarMap>,
}

impl SoilField {
    /// Build the field of a forest. Image maps that cannot be read fall back
    /// to the seeded procedural field.
    pub fn from_forest(forest: &ForestParams) -> SoilField {
        let settings = forest.soil.clamped();
        SoilField {
            width: forest.width.abs().max(0.1),
            depth: forest.depth.abs().max(0.1),
            depth_map: ScalarMap::load(&settings.depth_map),
            quality_map: ScalarMap::load(&settings.quality_map),
            water_map: ScalarMap::load(&settings.water_map),
            settings,
        }
    }

    /// The field of a single uniform sample, for tests and reports.
    pub fn from_settings(settings: SoilWater, width: f32, depth: f32) -> SoilField {
        let settings = settings.clamped();
        SoilField {
            width: width.abs().max(0.1),
            depth: depth.abs().max(0.1),
            depth_map: ScalarMap::load(&settings.depth_map),
            quality_map: ScalarMap::load(&settings.quality_map),
            water_map: ScalarMap::load(&settings.water_map),
            settings,
        }
    }

    /// One smooth procedural value from 0 to 1 at a ground point. The seed
    /// moves the waves and the scale sets their feature size.
    fn noise(x: f32, z: f32, scale: f32, seed: u64, salt: u64) -> f32 {
        let mixed = seed.wrapping_add(salt.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let phase = |shift: u32| {
            let bits = (mixed.rotate_left(shift) & 0xFFFF) as f32 / 65535.0;
            bits * std::f32::consts::TAU
        };
        let u = x / scale;
        let v = z / scale;
        let a = (u * 1.7 + phase(0) + (v * 0.8 + phase(7)).sin() * 0.6).sin() * 0.5 + 0.5;
        let b = (v * 2.1 + phase(13) + (u * 0.9 + phase(5)).cos() * 0.7).sin() * 0.5 + 0.5;
        let c = ((u + v) * 3.1 + phase(21)).sin() * 0.5 + 0.5;
        let d = ((u * 4.3 - v * 2.6) + phase(27)).sin() * 0.5 + 0.5;
        let raw = (a * 0.42 + b * 0.28 + c * 0.18 + d * 0.12).clamp(0.0, 1.0);
        // Ease the ends so large parts of the field sit near the ranges and
        // the contrast stays readable in the preview.
        let t = ((raw - 0.22) / 0.56).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    fn image_or_noise(
        map: &Option<ScalarMap>,
        x: f32,
        z: f32,
        width: f32,
        depth: f32,
        scale: f32,
        seed: u64,
        salt: u64,
    ) -> f32 {
        match map {
            Some(map) => map.sample(x / width + 0.5, z / depth + 0.5),
            None => Self::noise(x, z, scale, seed, salt),
        }
    }

    /// Sample the soil depth, quality and water table at a ground point.
    /// Outside the forest area an image map clamps to its edge.
    pub fn sample(&self, x: f32, z: f32) -> SoilSample {
        let s = &self.settings;
        let depth_t = Self::image_or_noise(
            &self.depth_map,
            x,
            z,
            self.width,
            self.depth,
            s.scale,
            s.seed,
            1,
        );
        let quality_t = Self::image_or_noise(
            &self.quality_map,
            x,
            z,
            self.width,
            self.depth,
            s.scale,
            s.seed,
            2,
        );
        let water_t = Self::image_or_noise(
            &self.water_map,
            x,
            z,
            self.width,
            self.depth,
            s.scale,
            s.seed,
            3,
        );
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t.clamp(0.0, 1.0);
        SoilSample {
            depth: lerp(s.depth_min, s.depth_max, depth_t),
            quality: lerp(s.quality_min, s.quality_max, quality_t),
            water_table: lerp(s.water_min, s.water_max, water_t),
        }
    }

    /// The growth response at a ground point. Identity when soil is off.
    pub fn response(&self, x: f32, z: f32) -> SoilResponse {
        if !self.settings.on {
            return SoilResponse::NEUTRAL;
        }
        response_for(self.sample(x, z))
    }

    /// A preview value from 0 to 1 for the chosen field at a ground point.
    pub fn preview_value(&self, x: f32, z: f32, preview: SoilPreview) -> f32 {
        let s = &self.settings;
        let sample = self.sample(x, z);
        let span = |value: f32, min: f32, max: f32| {
            if (max - min).abs() < 1e-5 {
                0.5
            } else {
                ((value - min) / (max - min)).clamp(0.0, 1.0)
            }
        };
        match preview {
            SoilPreview::Depth => span(sample.depth, s.depth_min, s.depth_max),
            SoilPreview::Quality => span(sample.quality, s.quality_min, s.quality_max),
            // Bright means a shallow, wet water table.
            SoilPreview::Water => 1.0 - span(sample.water_table, s.water_min, s.water_max),
        }
    }
}

/// Growth response from one soil sample. The rules are shared by the
/// forest, the exports and the tests:
/// - depth below 0.25 m slows growth and below 0.08 m stops it;
/// - poor quality scales growth and height down to about half;
/// - a water table deeper than 0.6 m dries the site out and past 2.5 m it
///   stops the tree;
/// - a stopped tree keeps a third of its height and a quarter of its leaves.
pub fn response_for(sample: SoilSample) -> SoilResponse {
    let depth = if sample.depth.is_finite() {
        sample.depth
    } else {
        1.8
    };
    let quality = if sample.quality.is_finite() {
        sample.quality
    } else {
        0.9
    };
    let water = if sample.water_table.is_finite() {
        sample.water_table
    } else {
        0.35
    };
    let stopped = depth <= 0.08 || water >= 2.5;
    let depth_f = ((depth - 0.06) / 0.94).clamp(0.0, 1.0);
    let quality_f = 0.35 + 0.65 * quality.clamp(0.0, 1.0);
    let water_f = if water <= 0.6 {
        1.0
    } else {
        (1.0 - (water - 0.6) / 2.2).clamp(0.0, 1.0)
    };
    let raw_speed = (depth_f * quality_f * water_f).clamp(0.0, 1.0);
    let speed = if stopped {
        STOP_SPEED
    } else {
        raw_speed.clamp(0.12, 1.0)
    };
    let size = if stopped {
        0.3
    } else {
        (0.55 + 0.45 * raw_speed).clamp(0.55, 1.0)
    };
    let leaf = if stopped {
        0.25
    } else {
        (0.5 + 0.5 * raw_speed).clamp(0.5, 1.0)
    };
    SoilResponse {
        speed,
        height: if stopped { 0.3 } else { size },
        leaf: if stopped { 0.25 } else { leaf },
        stopped,
    }
}

/// JSON smoke report for the soil and water fields. Shared by the wasm
/// browser smoke test and the desktop proof: the field is deterministic,
/// shallow/dry ground stops or shrinks trees and thins leaves, the software
/// preview and GLB differ from soil off, and forest.json carries per-tree
/// soil values.
pub fn smoke_report() -> String {
    use crate::model::Materials;
    use crate::tree::forest::{ForestScene, instances};

    let mut failures: Vec<String> = Vec::new();
    let params = crate::presets::find_builtin("oak")
        .map(|preset| preset.params.clone())
        .unwrap_or_default();
    let materials = Materials::default();
    let soil = SoilWater {
        on: true,
        seed: 41,
        scale: 12.0,
        depth_min: 0.05,
        depth_max: 0.9,
        quality_min: 0.1,
        quality_max: 0.6,
        water_min: 0.3,
        water_max: 2.9,
        ..SoilWater::default()
    };
    let forest = ForestParams {
        count: 10,
        width: 20.0,
        depth: 20.0,
        spacing: 0.8,
        jitter: 0.7,
        seed: 41,
        lifespan: 80.0,
        soil: soil.clamped(),
        ..ForestParams::default()
    }
    .clamped();
    let field = SoilField::from_forest(&forest);
    let field_again = SoilField::from_forest(&forest);
    let list = instances(&forest);
    let mut reduced = 0usize;
    let mut stopped = 0usize;
    let mut leaf_sum = 0.0f32;
    let mut deterministic = true;
    for tree in &list {
        let response = field.response(tree.position[0], tree.position[1]);
        let again = field_again.response(tree.position[0], tree.position[1]);
        if response != again {
            deterministic = false;
        }
        if response.height < 0.999 || response.leaf < 0.999 {
            reduced += 1;
        }
        if response.stopped {
            stopped += 1;
        }
        leaf_sum += response.leaf;
    }
    let count = list.len().max(1);
    let leaf_mean = leaf_sum / count as f32;
    if !deterministic {
        failures.push("same seed and field gave different soil values".to_owned());
    }
    if reduced == 0 {
        failures.push("soil field did not reduce any tree".to_owned());
    }
    if stopped == 0 {
        failures.push("shallow/dry field did not stop any tree".to_owned());
    }
    if leaf_mean >= 0.95 {
        failures.push(format!("leaf density did not drop: {leaf_mean:.3}"));
    }
    let mut off = forest.clone();
    off.soil.on = false;
    let off_field = SoilField::from_forest(&off);
    let off_list = instances(&off);
    let off_identity = off_list.iter().all(|tree| {
        tree.soil_height == 1.0
            && tree.soil_leaf == 1.0
            && off_field.response(tree.position[0], tree.position[1]) == SoilResponse::NEUTRAL
    });
    if !off_identity {
        failures.push("soil off changed tree height, leaves or growth".to_owned());
    }
    let scene = ForestScene::build_export(&params, &forest, 1.0);
    let off_scene = ForestScene::build_export(&params, &off, 1.0);
    let leaf_thin = scene.trees.iter().any(|tree| {
        off_scene
            .trees
            .iter()
            .find(|other| other.instance.index == tree.instance.index)
            .is_some_and(|old| tree.mesh.leaves.indices.len() < old.mesh.leaves.indices.len())
    });
    if !leaf_thin {
        failures.push("soil did not thin any tree's leaf mesh".to_owned());
    }
    let (doc_a, bin_a) = crate::export::forest::build_forest_gltf(&scene.trees, &materials)
        .unwrap_or((serde_json::Value::Null, Vec::new()));
    let (doc_b, bin_b) = crate::export::forest::build_forest_gltf(&off_scene.trees, &materials)
        .unwrap_or((serde_json::Value::Null, Vec::new()));
    let glb_differs = doc_a != doc_b || bin_a != bin_b;
    if !glb_differs {
        failures.push("forest GLB did not change with soil on".to_owned());
    }
    let json =
        crate::export::forest::forest_json_text_with(&forest, &scene.trees).unwrap_or_default();
    let json_roundtrip = serde_json::from_str::<serde_json::Value>(&json)
        .map(|value| {
            value["soil"]["on"] == serde_json::json!(true)
                && value["trees"]
                    .as_array()
                    .map(|trees| {
                        trees.len() == list.len()
                            && trees.iter().all(|tree| {
                                tree.get("soil").is_some_and(|soil| {
                                    soil.get("depth").is_some()
                                        && soil.get("height_factor").is_some()
                                        && soil.get("leaf_density").is_some()
                                })
                            })
                    })
                    .unwrap_or(false)
        })
        .unwrap_or(false);
    if !json_roundtrip {
        failures.push("forest.json is missing per-tree soil values".to_owned());
    }
    let mut still_a = crate::tree::mesh::TreeMesh::default();
    scene.compose_still(&mut still_a);
    let mut still_b = crate::tree::mesh::TreeMesh::default();
    off_scene.compose_still(&mut still_b);
    let image_a =
        crate::preview::render_tree_materials(&still_a, &materials, 160, 120, still_a.bounds);
    let image_b =
        crate::preview::render_tree_materials(&still_b, &materials, 160, 120, still_b.bounds);
    let render_pixels = image_a
        .as_raw()
        .chunks_exact(3)
        .zip(image_b.as_raw().chunks_exact(3))
        .filter(|(a, b)| a != b)
        .count();
    if render_pixels == 0 {
        failures.push("software preview did not change".to_owned());
    }
    serde_json::json!({
        "ok": failures.is_empty(),
        "failed": failures,
        "trees": list.len(),
        "reduced": reduced,
        "stopped": stopped,
        "leaf_mean": leaf_mean,
        "deterministic": deterministic,
        "off_identity": off_identity,
        "leaf_thin": leaf_thin,
        "render_pixels": render_pixels,
        "glb_bytes": bin_a.len(),
        "glb_differs": glb_differs,
        "json_roundtrip": json_roundtrip,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soil_is_off_by_default_and_identity_when_off() {
        let soil = SoilWater::default();
        assert!(!soil.on);
        assert!(soil.is_default());
        let field = SoilField::from_settings(soil, 20.0, 20.0);
        assert_eq!(field.response(3.0, -4.0), SoilResponse::NEUTRAL);
        assert_eq!(field.response(0.0, 0.0).height, 1.0);
    }

    #[test]
    fn shallow_and_dry_ground_stops_the_tree() {
        let shallow = response_for(SoilSample {
            depth: 0.05,
            quality: 0.9,
            water_table: 0.3,
        });
        assert!(shallow.stopped);
        assert!(shallow.speed <= 0.1);
        assert!(shallow.height <= 0.35);
        assert!(shallow.leaf <= 0.3);
        let dry = response_for(SoilSample {
            depth: 1.8,
            quality: 0.9,
            water_table: 3.0,
        });
        assert!(dry.stopped);
        assert!(dry.speed <= 0.1);
        let good = response_for(SoilSample {
            depth: 1.8,
            quality: 0.9,
            water_table: 0.4,
        });
        assert!(!good.stopped);
        assert!(good.speed > 0.9);
        assert!(good.height > 0.95);
        let poor = response_for(SoilSample {
            depth: 0.3,
            quality: 0.2,
            water_table: 1.8,
        });
        assert!(!poor.stopped);
        assert!(poor.height < good.height);
        assert!(poor.leaf < good.leaf);
    }

    #[test]
    fn procedural_field_is_stable_and_seed_changes_it() {
        let base = SoilWater {
            on: true,
            ..SoilWater::default()
        };
        let field = SoilField::from_settings(base.clone(), 30.0, 30.0);
        let again = SoilField::from_settings(base.clone(), 30.0, 30.0);
        let a = field.sample(2.5, -1.5);
        assert_eq!(a, again.sample(2.5, -1.5));
        let other = SoilField::from_settings(
            SoilWater {
                seed: base.seed + 17,
                ..base.clone()
            },
            30.0,
            30.0,
        );
        let mut differs = false;
        for i in 0..8 {
            let x = -12.0 + i as f32 * 3.0;
            if (field.sample(x, x * 0.4).depth - other.sample(x, x * 0.4).depth).abs() > 0.01 {
                differs = true;
            }
        }
        assert!(differs, "a different soil seed must change the field");
        let coarse = SoilField::from_settings(
            SoilWater {
                scale: 80.0,
                ..base
            },
            30.0,
            30.0,
        );
        let mut scale_differs = false;
        for i in 0..8 {
            let x = -12.0 + i as f32 * 3.0;
            if (field.sample(x, 0.0).quality - coarse.sample(x, 0.0).quality).abs() > 0.01 {
                scale_differs = true;
            }
        }
        assert!(
            scale_differs,
            "a different soil scale must change the field"
        );
    }

    #[test]
    fn image_maps_drive_the_sample() {
        let some = SoilWater {
            on: true,
            ..SoilWater::default()
        };
        let field = SoilField {
            settings: some,
            width: 20.0,
            depth: 20.0,
            depth_map: Some(ScalarMap::from_values(1, 1, vec![0.0])),
            quality_map: Some(ScalarMap::from_values(1, 1, vec![1.0])),
            water_map: Some(ScalarMap::from_values(1, 1, vec![0.0])),
        };
        let sample = field.sample(0.0, 0.0);
        assert!((sample.depth - field.settings.depth_min).abs() < 1e-4);
        assert!((sample.quality - field.settings.quality_max).abs() < 1e-4);
        assert!((sample.water_table - field.settings.water_min).abs() < 1e-4);
        assert!(!field.response(0.0, 0.0).stopped || sample.depth > 0.08);
    }

    #[test]
    fn clamping_keeps_pairs_ordered_and_in_range() {
        let soil = SoilWater {
            scale: -5.0,
            depth_min: 9.0,
            depth_max: 0.01,
            quality_min: 2.0,
            quality_max: -1.0,
            water_min: f32::NAN,
            water_max: 99.0,
            depth_map: "  a.png ".into(),
            ..SoilWater::default()
        }
        .clamped();
        assert!(soil.scale >= *SCALE_RANGE.start());
        assert!(soil.depth_min <= soil.depth_max);
        assert!(soil.quality_min <= soil.quality_max);
        assert!(soil.water_min <= soil.water_max);
        assert!(soil.water_min.is_finite());
        assert_eq!(soil.depth_map, "a.png");
    }
}
