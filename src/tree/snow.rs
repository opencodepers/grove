//! Snow load: snow gathers on upward-facing branches and leaf cards and bends
//! them down under its weight. Heavy snow droops the crown and thins the outer
//! leaves. The effective weight is the season's snow amount times the snow
//! load slider, so it is zero in summer and zero when the load is off.
//!
//! The deformation is real geometry, applied to the generated mesh before the
//! viewport, software preview, billboards and exports read it.

use crate::tree::mesh::{Bounds, TreeMesh};

/// Snow load settings. Saved with the plant; off by default.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SnowLoad {
    /// Master switch. Off keeps the old geometry even in winter.
    pub on: bool,
    /// How much of the season's snow becomes load, 0 to 1.
    pub load: f32,
}

impl Default for SnowLoad {
    fn default() -> Self {
        Self {
            on: false,
            load: 0.6,
        }
    }
}

impl SnowLoad {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn clamped(&self) -> Self {
        Self {
            on: self.on,
            load: if self.load.is_finite() {
                self.load.clamp(0.0, 1.0)
            } else {
                0.6
            },
        }
    }

    /// The snow weight used for geometry at a season and blend amount: the
    /// season's snow amount (0 in summer) times the load slider. Zero when
    /// the load is off.
    pub fn weight(&self, season: crate::tree::season::Season, amount: f32) -> f32 {
        if !self.on {
            return 0.0;
        }
        let snow = crate::tree::season::seasonal_snow(season, amount);
        (snow * self.load.clamp(0.0, 1.0)).clamp(0.0, 1.0)
    }
}

/// A stable pseudo random value in `[0, 1)` from a vertex or cluster key.
fn roll(key: u64, salt: u64) -> f32 {
    let mut hash = key
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(salt.wrapping_mul(0xBF58_476D_1CE4_E5B9));
    hash ^= hash >> 30;
    hash = hash.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    hash ^= hash >> 27;
    hash = hash.wrapping_mul(0x94D0_49BB_1331_11EB);
    hash ^= hash >> 31;
    (hash >> 40) as f32 / 16_777_216.0
}

/// Apply snow load geometry to one built tree. A weight of 0 leaves the mesh
/// untouched. The deformation is deterministic: the same mesh and weight give
/// the same result.
///
/// - Bark and leaves droop down proportional to height and snow weight; the
///   crown splays out slightly as the branches sag, and upward-facing leaf
///   cards (normal Y above zero) sag an extra amount.
/// - Outer leaf clusters thin out proportional to weight, up to about half of
///   the outermost leaves at full weight. A tree never loses all its leaves.
/// - Roots stay as they were.
pub fn apply_snow_load(mesh: &mut TreeMesh, weight: f32) {
    if !weight.is_finite() || weight <= 0.001 {
        return;
    }
    let weight = weight.clamp(0.0, 1.0);
    if mesh.bark.is_empty() && mesh.leaves.is_empty() {
        return;
    }
    let height = mesh
        .bark
        .positions
        .iter()
        .chain(mesh.leaves.positions.iter())
        .map(|p| p[1])
        .fold(0.0f32, f32::max)
        .max(0.5);
    // The trunk base stays fixed where it meets the ground.
    let base = mesh
        .bark
        .positions
        .iter()
        .map(|p| p[1])
        .fold(f32::MAX, f32::min);
    let base = if base.is_finite() { base } else { 0.0 };
    let crown_radius = mesh
        .leaves
        .positions
        .iter()
        .map(|p| (p[0] * p[0] + p[2] * p[2]).sqrt())
        .fold(0.0f32, f32::max)
        .max(0.25);

    // Thin the outer leaf clusters under heavy snow; light loads only bend.
    let thin = ((weight - 0.5) / 0.5).clamp(0.0, 1.0);
    if thin > 0.0 && mesh.leaves.indices.len() >= 12 {
        let tubes_empty = mesh.leaf_tube.is_empty();
        let mut kept = Vec::with_capacity(mesh.leaves.indices.len());
        for (triangle, tri) in mesh.leaves.indices.chunks_exact(3).enumerate() {
            let first = tri[0] as usize;
            let position = mesh
                .leaves
                .positions
                .get(first)
                .copied()
                .unwrap_or([0.0; 3]);
            let radius = ((position[0] * position[0] + position[2] * position[2]).sqrt()
                / crown_radius)
                .clamp(0.0, 1.0);
            let outside = ((radius - 0.5) / 0.5).clamp(0.0, 1.0);
            let cluster = if tubes_empty {
                triangle as u64
            } else {
                mesh.leaf_tube
                    .get(first)
                    .copied()
                    .unwrap_or(triangle as u32) as u64
            };
            let remove = thin * 0.85 * outside.powf(1.3);
            if roll(cluster, triangle as u64 & 0xFFFF) >= remove {
                kept.extend_from_slice(tri);
            }
        }
        if kept.len() >= 6 {
            mesh.leaves.indices = kept;
        }
    }

    // Bend the above-ground bark and leaves down.
    for part in [&mut mesh.bark, &mut mesh.leaves] {
        for (index, point) in part.positions.iter_mut().enumerate() {
            let lifted = ((point[1] - base) / height).clamp(0.0, 1.4);
            let droop = weight * 0.16 * height * lifted.powf(1.7);
            let splay = 1.0 + weight * 0.08 * lifted;
            let up_facing = part
                .normals
                .get(index)
                .map(|n| n[1].clamp(0.0, 1.0))
                .unwrap_or(0.0);
            let card_sag = weight * 0.05 * height * lifted.powf(1.2) * up_facing;
            point[0] *= splay;
            point[2] *= splay;
            point[1] -= droop + card_sag;
        }
        // Move the wind pivot points down with their branches, so wind keeps
        // bending about the loaded branch base.
        for pivot in &mut part.pivots {
            let lifted = ((pivot[1] - base) / height).clamp(0.0, 1.4);
            pivot[1] -= weight * 0.16 * height * lifted.powf(1.7);
        }
    }
    mesh.bounds = Bounds::from_meshes(&[&mesh.bark, &mesh.roots, &mesh.leaves]);
}

/// JSON smoke report for snow load, shared by the wasm browser smoke test and
/// the desktop proof.
pub fn smoke_report() -> String {
    use crate::model::Materials;
    use crate::tree::generator;
    use crate::tree::scene::SceneFile;
    use crate::tree::season::{Season, seasonal_params};
    use crate::tree::zones::Forces;

    let mut failures: Vec<String> = Vec::new();
    let mut params = crate::presets::find_builtin("oak")
        .map(|preset| preset.params.clone())
        .unwrap_or_default();
    params.forces = Forces::default();
    params.custom_leaf = None;
    params.overrides = Default::default();
    params.prune = Default::default();
    params.roots = Default::default();
    params.snow = SnowLoad {
        on: true,
        load: 1.0,
    };
    let winter = seasonal_params(&params, Season::Winter, 1.0);
    let summer = seasonal_params(&params, Season::Summer, 1.0);
    let zero_amount = seasonal_params(&params, Season::Winter, 0.0);
    let off_params = seasonal_params(
        &crate::model::TreeParams {
            snow: SnowLoad {
                on: false,
                ..SnowLoad::default()
            },
            ..params.clone()
        },
        Season::Winter,
        1.0,
    );
    let winter_weight = winter.snow_weight;
    let summer_zero = summer.snow_weight == 0.0;
    let amount_zero = zero_amount.snow_weight == 0.0;
    if winter_weight <= 0.0 {
        failures.push("winter snow load weight is zero".to_owned());
    }
    if !summer_zero || !amount_zero {
        failures.push("snow weight was not zero in summer or at amount 0".to_owned());
    }
    let loaded = generator::generate_level(&winter, 0, 1.0);
    let plain = generator::generate_level(&off_params, 0, 1.0);
    let height_loaded = loaded.bounds.max.y;
    let height_plain = plain.bounds.max.y;
    let droop = height_loaded < height_plain - 0.02;
    let leaf_thin = loaded.leaves.indices.len() < plain.leaves.indices.len();
    if !droop {
        failures.push(format!(
            "snow did not droop the crown ({height_loaded:.3} vs {height_plain:.3})"
        ));
    }
    if !leaf_thin {
        failures.push("heavy snow did not thin the outer leaves".to_owned());
    }
    let materials = Materials::default();
    let image_a =
        crate::preview::render_tree_materials(&loaded, &materials, 160, 120, plain.bounds);
    let image_b = crate::preview::render_tree_materials(&plain, &materials, 160, 120, plain.bounds);
    let render_pixels = image_a
        .as_raw()
        .chunks_exact(3)
        .zip(image_b.as_raw().chunks_exact(3))
        .filter(|(a, b)| a != b)
        .count();
    if render_pixels == 0 {
        failures.push("software preview did not change".to_owned());
    }
    let mut scene = SceneFile::new(
        params.clone(),
        Materials::default(),
        Default::default(),
        2,
        1.0,
    );
    scene.season = Season::Winter;
    scene.season_amount = 1.0;
    let scene_materials = scene.seasonal_materials();
    let glb_extras = crate::export::gltf::build_gltf(&loaded, &scene_materials, None, "Tree")
        .ok()
        .and_then(|(document, _)| {
            document["extras"]["grove"]["snow_weight"]
                .as_f64()
                .filter(|value| *value > 0.0)
        })
        .is_some();
    if !glb_extras {
        failures.push("GLB extras are missing the snow weight".to_owned());
    }
    let obj = crate::export::obj::obj_text_scene_with_snow_load(
        &loaded,
        None,
        "Tree.mtl",
        scene_materials.snow,
        scene_materials.snow_weight,
    );
    let obj_comment = obj.contains("# grove_snow_weight ");
    if !obj_comment {
        failures.push("OBJ is missing the snow weight comment".to_owned());
    }
    serde_json::json!({
        "ok": failures.is_empty(),
        "failed": failures,
        "weight": winter_weight,
        "height_plain": height_plain,
        "height_loaded": height_loaded,
        "droop": droop,
        "leaf_thin": leaf_thin,
        "render_pixels": render_pixels,
        "glb_extras": glb_extras,
        "obj_comment": obj_comment,
        "summer_zero": summer_zero,
        "amount_zero": amount_zero,
    })
    .to_string()
}
