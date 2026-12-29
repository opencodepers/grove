//! Procedural habit controls: gravity droop, wind-swept lean and clipped forms
//! (pollard, hedgerow cut and topiary shapes).
//!
//! The controls shape the generated structure before the mesher runs, so the
//! viewport, the software render, the billboard bake, glTF/GLB, OBJ/MTL and
//! the skeleton all read the same shaped mesh. The default `Habit` is inert:
//! a plant with no habit set builds exactly as it did before.

use crate::model::TreeParams;
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// The clipped shape the generator cuts a tree into.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClipForm {
    /// No clip: the plant grows as its generator builds it.
    #[default]
    None,
    /// The trunk is cut at the clip height and a head of shoots regrows.
    Pollard,
    /// The whole plant is clipped into a box: clip height tall and clip
    /// radius half wide.
    Hedge,
    /// The crown is clipped into a ball on a bare stem.
    Ball,
    /// The crown is clipped into a cone on a bare stem.
    Cone,
    /// The crown is clipped into a cube on a bare stem.
    Cube,
}

impl ClipForm {
    pub const ALL: [ClipForm; 6] = [
        ClipForm::None,
        ClipForm::Pollard,
        ClipForm::Hedge,
        ClipForm::Ball,
        ClipForm::Cone,
        ClipForm::Cube,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ClipForm::None => "None",
            ClipForm::Pollard => "Pollard",
            ClipForm::Hedge => "Hedge",
            ClipForm::Ball => "Ball",
            ClipForm::Cone => "Cone",
            ClipForm::Cube => "Cube",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            ClipForm::None => "none",
            ClipForm::Pollard => "pollard",
            ClipForm::Hedge => "hedge",
            ClipForm::Ball => "ball",
            ClipForm::Cone => "cone",
            ClipForm::Cube => "cube",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "none" | "off" | "" => Some(ClipForm::None),
            "pollard" | "pollarded" => Some(ClipForm::Pollard),
            "hedge" | "hedgerow" | "hedgerow_cut" | "hedge_cut" => Some(ClipForm::Hedge),
            "ball" | "sphere" | "lollipop" | "topiary_ball" => Some(ClipForm::Ball),
            "cone" | "pyramid" | "topiary_cone" => Some(ClipForm::Cone),
            "cube" | "box" | "topiary_cube" => Some(ClipForm::Cube),
            _ => None,
        }
    }

    /// One line that says what the form does, for the panel hint.
    pub fn hint(self) -> &'static str {
        match self {
            ClipForm::None => "No clipped form. The plant grows as its generator builds it.",
            ClipForm::Pollard => "Cut the trunk here and regrow a head of shoots.",
            ClipForm::Hedge => "Clip into a leafy box: height tall, radius half wide.",
            ClipForm::Ball => "Ball on a bare stem: height is the stem, radius the ball.",
            ClipForm::Cone => "Cone on a bare stem: height is the stem, radius the base.",
            ClipForm::Cube => "Cube on a bare stem: height is the stem, radius the half size.",
        }
    }

    /// True when the form reads the clip height.
    pub fn uses_height(self) -> bool {
        self != ClipForm::None
    }

    /// True when the form reads the clip radius.
    pub fn uses_radius(self) -> bool {
        matches!(
            self,
            ClipForm::Hedge | ClipForm::Ball | ClipForm::Cone | ClipForm::Cube
        )
    }
}

/// Gravity droop, wind-swept lean and the clipped form of a tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Habit {
    /// Gravity droop, 0 to 1: outer branches and their leaves hang down.
    pub gravity_droop: f32,
    /// Wind-swept lean, 0 to 1: the trunk leans and the crown flags downwind.
    pub wind_sweep: f32,
    /// Direction of the wind sweep on the ground plane, in degrees.
    pub wind_direction: f32,
    /// The clipped form the generator cuts the tree into.
    pub clip: ClipForm,
    /// Clip height in metres: hedge height, pollard cut height, or topiary
    /// stem height.
    pub clip_height: f32,
    /// Clip radius in metres: hedge half-width or topiary shape radius.
    pub clip_radius: f32,
}

impl Default for Habit {
    fn default() -> Self {
        Self {
            gravity_droop: 0.0,
            wind_sweep: 0.0,
            wind_direction: 0.0,
            clip: ClipForm::None,
            clip_height: 2.4,
            clip_radius: 1.2,
        }
    }
}

impl Habit {
    /// True for the default, inert habit.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// True when any habit control changes the build.
    pub fn is_active(&self) -> bool {
        self.gravity_droop > 1e-4 || self.wind_sweep > 1e-4 || self.clip != ClipForm::None
    }

    /// Keep every control inside the ranges the panel allows.
    pub fn clamped(mut self) -> Self {
        let finite = |value: f32, fallback: f32| {
            if value.is_finite() { value } else { fallback }
        };
        self.gravity_droop = finite(self.gravity_droop, 0.0).clamp(0.0, 1.0);
        self.wind_sweep = finite(self.wind_sweep, 0.0).clamp(0.0, 1.0);
        self.wind_direction = finite(self.wind_direction, 0.0).rem_euclid(360.0);
        self.clip_height = finite(self.clip_height, 2.4).clamp(0.6, 12.0);
        self.clip_radius = finite(self.clip_radius, 1.2).clamp(0.3, 6.0);
        self
    }

    /// The parameters the builder grows the clipped base from. `None` keeps
    /// the plant parameters as they are. The clip shapes scale the plant so
    /// its branching fills the shape, then the structure clip trims it.
    pub fn shaped_params(&self, params: &TreeParams) -> Option<TreeParams> {
        if self.clip == ClipForm::None {
            return None;
        }
        let mut shaped = params.clone();
        let height = self.clip_height.clamp(0.6, 12.0);
        let radius = self.clip_radius.clamp(0.3, 6.0);
        match self.clip {
            ClipForm::None => return None,
            ClipForm::Pollard => {
                shaped.trunk_height = height;
                shaped.branch_start = 0.74;
                shaped.leaf_density = shaped.leaf_density.max(0.75);
            }
            ClipForm::Hedge => {
                shaped.trunk_height = height;
                shaped.branch_start = 0.05;
                shaped.leaf_density = 1.0;
            }
            ClipForm::Ball | ClipForm::Cone | ClipForm::Cube => {
                let top = (height + 2.0 * radius).max(1.0);
                shaped.trunk_height = top;
                // Main branches start just above the bottom of the shape.
                shaped.branch_start = (height / top * 0.9).clamp(0.05, 0.9);
                shaped.leaf_density = 1.0;
            }
        }
        Some(shaped)
    }

    /// Move one point of the built tree under the droop and the wind sweep.
    /// `height` and `reach` are the tree's height and crown radius.
    pub fn displace(&self, point: Vec3, height: f32, reach: f32) -> Vec3 {
        let mut p = point;
        let height = height.max(0.5);
        let reach = reach.max(0.3);
        if self.gravity_droop > 1e-4 {
            let r = p.x.hypot(p.z);
            let t = (r / reach).clamp(0.0, 1.0);
            let up = (p.y / height).clamp(0.0, 1.0);
            let drop = self.gravity_droop * height * 0.30 * t.powf(1.7) * (0.55 + 0.45 * up);
            p.y -= drop;
        }
        if self.wind_sweep > 1e-4 {
            let angle = self.wind_direction.to_radians();
            let dir = Vec3::new(angle.cos(), 0.0, angle.sin());
            let up = (p.y / height).clamp(0.0, 1.0);
            let r = p.x.hypot(p.z);
            let t = (r / reach).clamp(0.0, 1.0);
            let side = ((p.x * dir.x + p.z * dir.z) / reach).clamp(-1.0, 1.0);
            let lean = height * 0.30 * up.powf(1.8);
            let flag = reach * 0.40 * t.powf(1.3);
            let shift = self.wind_sweep * (lean + flag);
            p.x += dir.x * shift;
            p.z += dir.z * shift;
            p.y += self.wind_sweep * reach * 0.10 * side * t;
        }
        p.y = p.y.max(0.03);
        p
    }
}

/// The clipped volume for the hedge and the topiary shapes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ClipVolume {
    Hedge {
        half: f32,
        top: f32,
    },
    Ball {
        center_y: f32,
        radius: f32,
    },
    Cone {
        base_y: f32,
        radius: f32,
        height: f32,
    },
    Cube {
        center_y: f32,
        half: f32,
    },
}

impl ClipVolume {
    pub fn new(form: ClipForm, clip_height: f32, clip_radius: f32) -> Option<Self> {
        let height = clip_height.max(0.1);
        let radius = clip_radius.max(0.05);
        match form {
            ClipForm::Hedge => Some(ClipVolume::Hedge {
                half: radius,
                top: height,
            }),
            ClipForm::Ball => Some(ClipVolume::Ball {
                center_y: height + radius,
                radius,
            }),
            ClipForm::Cone => Some(ClipVolume::Cone {
                base_y: height,
                radius,
                height: 2.0 * radius,
            }),
            ClipForm::Cube => Some(ClipVolume::Cube {
                center_y: height + radius,
                half: radius,
            }),
            ClipForm::None | ClipForm::Pollard => None,
        }
    }

    /// The lowest point of the clipped crown. Stem wood below it stays.
    pub fn bottom(&self) -> f32 {
        match *self {
            ClipVolume::Hedge { .. } => 0.0,
            ClipVolume::Ball { center_y, radius } => center_y - radius,
            ClipVolume::Cone { base_y, .. } => base_y,
            ClipVolume::Cube { center_y, half } => center_y - half,
        }
    }

    /// Move one point inside the volume, keeping `inset` metres clear of the
    /// surface, so a tube of that radius stays inside the clip.
    pub fn project_inset(&self, point: Vec3, inset: f32) -> Vec3 {
        let inset = inset.max(0.0);
        match *self {
            ClipVolume::Hedge { half, top } => {
                let half = (half - inset).max(0.02);
                Vec3::new(
                    point.x.clamp(-half, half),
                    point.y.clamp(0.0, (top - inset).max(0.02)),
                    point.z.clamp(-half, half),
                )
            }
            ClipVolume::Ball { center_y, radius } => {
                let center = Vec3::new(0.0, center_y, 0.0);
                let radius = (radius - inset).max(0.02);
                let delta = point - center;
                let length = delta.length();
                if length > radius && length > 1e-6 {
                    center + delta * (radius / length)
                } else {
                    point
                }
            }
            ClipVolume::Cone {
                base_y,
                radius,
                height,
            } => {
                let top = base_y + height;
                let y = point.y.clamp(base_y, top - inset.min(height * 0.4));
                let base_limit = radius * ((top - y) / height).clamp(0.0, 1.0);
                let limit = (base_limit - inset).max(0.0);
                let r = point.x.hypot(point.z);
                let (x, z) = if r > limit && r > 1e-6 {
                    (point.x * limit / r, point.z * limit / r)
                } else {
                    (point.x, point.z)
                };
                Vec3::new(x, y, z)
            }
            ClipVolume::Cube { center_y, half } => {
                let half = (half - inset).max(0.02);
                Vec3::new(
                    point.x.clamp(-half, half),
                    point.y.clamp(center_y - half, center_y + half),
                    point.z.clamp(-half, half),
                )
            }
        }
    }

    /// The largest tube radius that fits at `point` without leaving the
    /// volume. Used to thin clipped branch tips that end on the surface.
    pub fn clearance(&self, point: Vec3) -> f32 {
        match *self {
            ClipVolume::Hedge { half, top } => (half - point.x.abs())
                .min(half - point.z.abs())
                .min(top - point.y)
                .max(0.0),
            ClipVolume::Ball { center_y, radius } => {
                let center = Vec3::new(0.0, center_y, 0.0);
                (radius - (point - center).length()).max(0.0)
            }
            ClipVolume::Cone {
                base_y,
                radius,
                height,
            } => {
                let top = base_y + height;
                let y = point.y.clamp(base_y, top);
                let limit = radius * ((top - y) / height).clamp(0.0, 1.0);
                (limit - point.x.hypot(point.z)).max(0.0)
            }
            ClipVolume::Cube { center_y, half } => (half - point.x.abs())
                .min(half - point.z.abs())
                .min(half - (point.y - center_y).abs())
                .max(0.0),
        }
    }

    /// True when `point` is inside the volume, within `margin` metres.
    pub fn contains(&self, point: Vec3, margin: f32) -> bool {
        match *self {
            ClipVolume::Hedge { half, top } => {
                point.x.abs() <= half + margin
                    && point.z.abs() <= half + margin
                    && point.y <= top + margin
                    && point.y >= -margin
            }
            ClipVolume::Ball { center_y, radius } => {
                let center = Vec3::new(0.0, center_y, 0.0);
                (point - center).length() <= radius + margin
            }
            ClipVolume::Cone {
                base_y,
                radius,
                height,
            } => {
                let y = point.y;
                if y < base_y - margin || y > base_y + height + margin {
                    return false;
                }
                let limit = radius * ((base_y + height - y) / height).clamp(0.0, 1.0);
                point.x.hypot(point.z) <= limit + margin
            }
            ClipVolume::Cube { center_y, half } => {
                point.x.abs() <= half + margin
                    && point.z.abs() <= half + margin
                    && (point.y - center_y).abs() <= half + margin
            }
        }
    }
}

/// Build, shape and check the habit controls with no window. Returns one JSON
/// line with the checks and counts. The desktop test and the wasm export call
/// the same function.
pub fn smoke_report() -> String {
    use crate::export::growth_bake::{GrowthAge, GrowthBake};
    use crate::export::wind_bake::WindBake;
    use crate::model::Wind;
    use crate::tree::mesh::TreeMesh;

    let mut failed: Vec<String> = Vec::new();
    let mut base_tris = 0usize;
    let mut droop_outer_drop = 0.0f32;
    let mut wind_shift_mean = 0.0f32;
    let mut clips_checked = 0usize;
    let mut pollard_max_y = 0.0f32;
    let mut hedge_max_y = 0.0f32;
    let mut hedge_max_radius = 0.0f32;
    let mut ball_max_radius = 0.0f32;
    let mut cone_max_radius = 0.0f32;
    let mut cube_max_radius = 0.0f32;
    let mut json_roundtrip = false;
    let mut render_pixels = 0usize;
    let mut glb_bytes = 0usize;
    let mut glb_differs = false;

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

    if let Some(entry) = crate::tree::library::find("oak") {
        let species = entry.species();
        let mut params = species.individual_params(0);
        params.forces = Default::default();
        params.custom_leaf = None;
        params.overrides = Default::default();
        params.prune = Default::default();
        params.habit = Habit::default();
        let materials = species.materials.clone();
        let base = crate::generator::generate_level(&params, 0, 1.0);
        base_tris = base.bark.triangle_count() + base.leaves.triangle_count();
        if base_tris == 0 {
            failed.push("the oak base mesh is empty".to_owned());
        }

        // Gravity droop: outer leaves hang lower than the default crown.
        let mut droop = params.clone();
        droop.habit.gravity_droop = 0.85;
        let droop_mesh = crate::generator::generate_level(&droop, 0, 1.0);
        let reach = base
            .leaves
            .positions
            .iter()
            .map(|p| p[0].hypot(p[2]))
            .fold(0.0f32, f32::max);
        let mut base_sum = 0.0f32;
        let mut dropped_sum = 0.0f32;
        let mut count = 0usize;
        if droop_mesh.leaves.positions.len() == base.leaves.positions.len() {
            for (a, b) in base
                .leaves
                .positions
                .iter()
                .zip(&droop_mesh.leaves.positions)
            {
                if a[0].hypot(a[2]) >= reach * 0.45 {
                    base_sum += a[1];
                    dropped_sum += b[1];
                    count += 1;
                }
            }
        }
        if count > 0 {
            droop_outer_drop = (base_sum - dropped_sum) / count as f32;
        }
        if droop_outer_drop.is_nan() || droop_outer_drop <= 0.25 {
            failed.push(format!(
                "gravity droop did not lower the outer crown: {droop_outer_drop:.3} m"
            ));
        }
        if droop_mesh.bark.positions != base.bark.positions {
            // The droop also moves the outer wood; the trunk base must stay.
            let base_moved = droop_mesh
                .bark
                .positions
                .iter()
                .take(8)
                .zip(base.bark.positions.iter().take(8))
                .any(|(a, b)| a[1] > b[1] + 0.05);
            if base_moved {
                failed.push("gravity droop lifted the trunk base".to_owned());
            }
        }

        // Wind-swept lean: the crown shifts along the wind direction.
        let mut wind_params = params.clone();
        wind_params.habit.wind_sweep = 0.8;
        wind_params.habit.wind_direction = 30.0;
        let wind_mesh = crate::generator::generate_level(&wind_params, 0, 1.0);
        if wind_mesh.leaves.positions.len() == base.leaves.positions.len() {
            let dir = Vec3::new(30.0f32.to_radians().cos(), 0.0, 30.0f32.to_radians().sin());
            let mut sum = 0.0f32;
            for (a, b) in base
                .leaves
                .positions
                .iter()
                .zip(&wind_mesh.leaves.positions)
            {
                let delta = Vec3::from_array(*b) - Vec3::from_array(*a);
                sum += delta.dot(dir);
            }
            wind_shift_mean = sum / base.leaves.positions.len() as f32;
        }
        if wind_shift_mean.is_nan() || wind_shift_mean <= 0.15 {
            failed.push(format!(
                "wind-swept lean did not move the crown downwind: {wind_shift_mean:.3} m"
            ));
        }

        // JSON round trip: the habit is part of the parameters.
        let mut json_params = params.clone();
        json_params.habit = Habit {
            gravity_droop: 0.6,
            wind_sweep: 0.4,
            wind_direction: 120.0,
            clip: ClipForm::Ball,
            clip_height: 1.2,
            clip_radius: 1.4,
        };
        json_roundtrip = serde_json::to_string(&json_params)
            .ok()
            .and_then(|text| serde_json::from_str::<TreeParams>(&text).ok())
            .is_some_and(|loaded| loaded.habit == json_params.habit);

        // Software render and GLB: a shaped tree reaches both.
        let shaped = crate::generator::generate_level(&wind_params, 0, 1.0);
        let base_image =
            crate::preview::render_tree_materials(&base, &materials, 96, 72, base.bounds);
        let shaped_image =
            crate::preview::render_tree_materials(&shaped, &materials, 96, 72, shaped.bounds);
        render_pixels = base_image
            .as_raw()
            .chunks_exact(3)
            .zip(shaped_image.as_raw().chunks_exact(3))
            .filter(|(a, b)| a != b)
            .count();
        if render_pixels < 100 {
            failed.push(format!(
                "the software render ignored the habit: {render_pixels} pixels changed"
            ));
        }
        match (build_glb(&base, &materials), build_glb(&shaped, &materials)) {
            (Ok(base_glb), Ok(shaped_glb)) => {
                glb_bytes = shaped_glb.len();
                glb_differs = shaped_glb != base_glb;
            }
            (Err(error), _) | (_, Err(error)) => {
                failed.push(format!("GLB export failed: {error}"));
            }
        }
        if !glb_differs {
            failed.push("the GLB export ignored the habit".to_owned());
        }

        // The clipped forms: each one builds a real mesh inside its volume.
        let clip_cases = [
            (ClipForm::Pollard, 2.4, 1.2),
            (ClipForm::Hedge, 2.6, 1.8),
            (ClipForm::Ball, 1.2, 1.4),
            (ClipForm::Cone, 1.2, 1.4),
            (ClipForm::Cube, 1.2, 1.2),
        ];
        for (form, height, radius) in clip_cases {
            let mut clipped = params.clone();
            clipped.habit.clip = form;
            clipped.habit.clip_height = height;
            clipped.habit.clip_radius = radius;
            let mesh = crate::generator::generate_level(&clipped, 0, 1.0);
            let bark_tris = mesh.bark.triangle_count();
            let leaf_tris = mesh.leaves.triangle_count();
            if bark_tris == 0 || leaf_tris == 0 {
                failed.push(format!(
                    "{} clip is empty: {bark_tris} bark and {leaf_tris} leaf triangles",
                    form.label()
                ));
                continue;
            }
            let points = || {
                mesh.bark
                    .positions
                    .iter()
                    .chain(&mesh.leaves.positions)
                    .map(|p| Vec3::from_array(*p))
            };
            let max_radius = points().map(|p| p.x.hypot(p.z)).fold(0.0f32, f32::max);
            let max_y = points().map(|p| p.y).fold(0.0f32, f32::max);
            let fit = match form {
                ClipForm::Pollard => {
                    pollard_max_y = max_y;
                    // The cut trunk holds the shoots: the tree is no taller
                    // than a pollard head and has fewer leaves than the full oak.
                    max_y <= height + radius * 3.0 + 0.06
                        && leaf_tris < base.leaves.triangle_count()
                }
                ClipForm::Hedge => {
                    hedge_max_y = max_y;
                    hedge_max_radius = points()
                        .map(|p| p.x.abs().max(p.z.abs()))
                        .fold(0.0f32, f32::max);
                    max_y <= height + 0.06 && hedge_max_radius <= radius + 0.06
                }
                ClipForm::Ball => {
                    ball_max_radius = max_radius;
                    let center_y = height + radius;
                    points().all(|p| {
                        p.y < center_y - radius - 0.02
                            || (p - Vec3::new(0.0, center_y, 0.0)).length() <= radius + 0.06
                    }) && max_y <= center_y + radius + 0.06
                }
                ClipForm::Cone => {
                    cone_max_radius = max_radius;
                    let top = height + 2.0 * radius;
                    max_y <= top + 0.06
                        && points().all(|p| {
                            p.y < height - 0.02
                                || p.x.hypot(p.z)
                                    <= radius * ((top - p.y) / (2.0 * radius)).clamp(0.0, 1.0)
                                        + 0.06
                        })
                }
                ClipForm::Cube => {
                    cube_max_radius = max_radius;
                    let center_y = height + radius;
                    max_radius <= radius * 1.42 + 0.06
                        && max_y <= center_y + radius + 0.06
                        && points().all(|p| {
                            p.y < height - 0.02
                                || (p.x.abs() <= radius + 0.06
                                    && p.z.abs() <= radius + 0.06
                                    && (p.y - center_y).abs() <= radius + 0.06)
                        })
                }
                ClipForm::None => true,
            };
            if !fit {
                failed.push(format!(
                    "{} clip left its volume: max y {max_y:.2} m, max radius {max_radius:.2} m",
                    form.label()
                ));
                continue;
            }
            let glb_ok = build_glb(&mesh, &materials)
                .map(|bytes| bytes.len() > 44)
                .unwrap_or(false);
            if !glb_ok {
                failed.push(format!("{} clip did not export", form.label()));
                continue;
            }
            clips_checked += 1;
        }
        if clips_checked != 5 {
            failed.push(format!("only {clips_checked} of 5 clipped forms built"));
        }
    } else {
        failed.push("the oak species is missing from the library".to_owned());
    }

    let ok = failed.is_empty()
        && clips_checked == 5
        && json_roundtrip
        && glb_differs
        && render_pixels > 0
        && droop_outer_drop > 0.25
        && wind_shift_mean > 0.15;
    serde_json::json!({
        "ok": ok,
        "base_tris": base_tris,
        "droop_outer_drop": droop_outer_drop,
        "wind_shift_mean": wind_shift_mean,
        "clips_checked": clips_checked,
        "pollard_max_y": pollard_max_y,
        "hedge_max_y": hedge_max_y,
        "hedge_max_radius": hedge_max_radius,
        "ball_max_radius": ball_max_radius,
        "cone_max_radius": cone_max_radius,
        "cube_max_radius": cube_max_radius,
        "json_roundtrip": json_roundtrip,
        "render_pixels": render_pixels,
        "glb_bytes": glb_bytes,
        "glb_differs": glb_differs,
        "failed": failed,
    })
    .to_string()
}
