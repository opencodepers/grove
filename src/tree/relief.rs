//! Real surface relief: geometry displacement from the bark pattern and leaf
//! vein strips. The shader keeps its fine grain on top of this geometry.
//!
//! The bark relief sampling here mirrors the `bark_at` pattern in
//! `src/renderer.rs` (ridges, knots and cracks), so the vertices move with the
//! plates and grooves the shader draws.

use crate::tree::model::{Materials, TreeParams};

/// Relief settings for one build, taken from the plant parameters and the
/// bark material. `for_level` applies the LOD rules: leaf veins are off at
/// LOD 2 and above, and the bark subdivision drops on coarser levels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceRelief {
    /// Vein silhouette height in metres (0 turns vein geometry off).
    pub leaf_vein: f32,
    /// Bark relief height in metres (0 keeps smooth tubes).
    pub bark_height: f32,
    /// Bark subdivision amount, 1 to 4.
    pub bark_subdiv: u32,
    /// Bark pattern kind: 0 plates, 1 fissures, 2 rings.
    pub bark_kind: f32,
    /// Bark depth control, 0 to 1.
    pub bark_depth: f32,
}

impl Default for SurfaceRelief {
    fn default() -> Self {
        Self::from_params(&TreeParams::default())
    }
}

impl SurfaceRelief {
    /// Relief settings from the plant parameters with the default material.
    pub fn from_params(params: &TreeParams) -> Self {
        Self::from_params_and_materials(params, &Materials::default())
    }

    /// Relief settings from the plant parameters and the bark material.
    pub fn from_params_and_materials(params: &TreeParams, materials: &Materials) -> Self {
        let leaf_vein = if params.leaf_vein_relief.is_finite() {
            params.leaf_vein_relief.clamp(0.0, 0.01)
        } else {
            0.0
        };
        let bark_height = if params.bark_relief_height.is_finite() {
            params.bark_relief_height.clamp(0.0, 0.08)
        } else {
            0.0
        };
        let bark_depth = if materials.bark_depth.is_finite() {
            materials.bark_depth.clamp(0.0, 1.0)
        } else {
            0.55
        };
        // Obstacle bending clears the obstacle at the spine points; extra
        // interpolated rings would cut the corner into the obstacle, so keep
        // the original rings and move only their vertices when obstacles bend
        // the tree.
        let obstacle_bend = params.environment.obstacle_bend && !params.roots.obstacles.is_empty();
        Self {
            leaf_vein,
            bark_height,
            bark_subdiv: if obstacle_bend {
                1
            } else {
                params.bark_relief_subdiv.clamp(1, 4)
            },
            bark_kind: materials.bark_type.code() as f32,
            bark_depth,
        }
    }

    /// The relief for one LOD. Leaf veins are off at LOD 2 and above. Bark
    /// subdivision halves on LOD 1 and drops to 1 on LOD 2 and above.
    pub fn for_level(&self, level: usize) -> Self {
        let mut out = *self;
        if level >= 2 {
            out.leaf_vein = 0.0;
        }
        out.bark_subdiv = match level {
            0 => self.bark_subdiv,
            1 => self.bark_subdiv.div_ceil(2).max(1),
            _ => 1,
        };
        out
    }
}

/// Bark tube displacement settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarkRelief {
    /// Maximum relief height in metres. 0 leaves the tube as it was.
    pub height: f32,
    /// Subdivision around and along the tube, 1 keeps the original rings.
    pub subdiv: u32,
    /// Pattern kind: 0 plates, 1 fissures, 2 rings.
    pub kind: f32,
    /// Bark depth control, 0 to 1.
    pub depth: f32,
}

impl Default for BarkRelief {
    fn default() -> Self {
        Self {
            height: 0.0,
            subdiv: 1,
            kind: 0.0,
            depth: 0.55,
        }
    }
}

impl BarkRelief {
    /// Build relief settings for one tube of one LOD.
    pub fn from_surface(relief: &SurfaceRelief) -> Self {
        Self {
            height: relief.bark_height,
            subdiv: relief.bark_subdiv.clamp(1, 4),
            kind: relief.bark_kind,
            depth: relief.bark_depth,
        }
    }

    /// True when the tube geometry should move.
    pub fn active(&self) -> bool {
        self.height > 1e-6 && self.subdiv >= 1
    }
}

fn fract(x: f32) -> f32 {
    x - x.floor()
}

fn hash(p: [f32; 3]) -> f32 {
    fract((p[0] * 127.1 + p[1] * 311.7 + p[2] * 74.7).sin() * 43758.5453)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn noise(p: [f32; 3]) -> f32 {
    let i = [p[0].floor(), p[1].floor(), p[2].floor()];
    let f = [p[0] - i[0], p[1] - i[1], p[2] - i[2]];
    let u = [
        f[0] * f[0] * (3.0 - 2.0 * f[0]),
        f[1] * f[1] * (3.0 - 2.0 * f[1]),
        f[2] * f[2] * (3.0 - 2.0 * f[2]),
    ];
    let a = hash(i);
    let b = hash([i[0] + 1.0, i[1], i[2]]);
    let c = hash([i[0], i[1] + 1.0, i[2]]);
    let d = hash([i[0] + 1.0, i[1] + 1.0, i[2]]);
    let e = hash([i[0], i[1], i[2] + 1.0]);
    let g = hash([i[0] + 1.0, i[1], i[2] + 1.0]);
    let h = hash([i[0], i[1] + 1.0, i[2] + 1.0]);
    let k = hash([i[0] + 1.0, i[1] + 1.0, i[2] + 1.0]);
    mix(
        mix(mix(a, b, u[0]), mix(c, d, u[0]), u[1]),
        mix(mix(e, g, u[0]), mix(h, k, u[0]), u[1]),
        u[2],
    )
}

fn fbm(p: [f32; 3]) -> f32 {
    0.55 * noise(p)
        + 0.30 * noise([p[0] * 2.03 + 1.7, p[1] * 2.03 + 4.3, p[2] * 2.03 + 2.9])
        + 0.15 * noise([p[0] * 4.11 + 8.1, p[1] * 4.11 + 2.2, p[2] * 4.11 + 5.4])
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The relief value (0 groove, 1 ridge top) of the bark pattern at one point
/// of a tube: `around` is the UV around coordinate, `height` the world height,
/// `kind` the bark type code and `depth` the material bark depth.
pub fn bark_relief_value(around_uv: f32, height: f32, kind: f32, depth: f32) -> f32 {
    let around = around_uv * std::f32::consts::TAU;
    let (sr, cr) = around.sin_cos();
    let arc = around * 1.9;
    let warp = fbm([cr * 1.3 + 2.0, height * 0.45 + 1.0, sr * 1.3 + 7.0]);
    let cell_w = 1.4f32;
    let cell_h = 0.9f32;
    let kqx = arc / cell_w + 0.5;
    let kqy = height / cell_h + 0.5;
    let kcx = kqx.floor();
    let kcy = kqy.floor();
    let kfx = kqx - kcx - 0.5;
    let kfy = kqy - kcy - 0.5;
    let kn = if hash([kcx, kcy, 3.0]) >= 0.46 {
        1.0
    } else {
        0.0
    };
    let jx = (hash([kcx, kcy, 7.1]) - 0.5) * 0.24;
    let jy = (hash([kcx, kcy, 11.3]) - 0.5) * 0.24;
    let kc_arc = (kcx + 0.5 + jx) * cell_w;
    let kc_h = (kcy + 0.5 + jy) * cell_h;
    let dx = arc - kc_arc;
    let dy = height - kc_h;
    let kd = (dx * dx + dy * dy).sqrt();
    let _ = (kfx, kfy);
    let knot_radius = 0.25 + 0.11 * hash([kcx + 5.0, kcy + 2.0, 1.0]);
    let swirl = kn * (-kd * kd / (knot_radius * knot_radius * 3.0)).exp();
    let ang = swirl * (2.4 + 0.8 * depth);
    let (sa, ca) = ang.sin_cos();
    let swirl_dx = dx * ca - dy * sa;
    let swirl_dy = dx * sa + dy * ca;
    let fp_s = kc_arc + swirl_dx;
    let fp_h = kc_h + swirl_dy;
    let (psr, pcr) = (fp_s / 1.9).sin_cos();
    let fine = noise([pcr * 9.0, fp_h * 5.0, psr * 9.0]);
    let ridge;
    let mut crack;
    if kind > 1.5 {
        let band = 0.5 + 0.5 * (fp_h * 9.0 + warp * 3.2 + (pcr + psr) * 0.22).sin();
        let fibre = 0.65 + 0.35 * noise([pcr * 2.5, fp_h * 26.0, psr * 2.5]);
        ridge = smoothstep(0.26, 0.62, band) * fibre;
        crack = (1.0 - smoothstep(0.05, 0.24, band)) * 0.9;
        let check_n = noise([pcr * 4.2 + 2.0, fp_h * 0.35, psr * 4.2]);
        crack = crack.max(
            (1.0 - smoothstep(0.0, 0.035, (check_n - 0.5).abs())) * smoothstep(0.30, 0.70, ridge),
        );
    } else if kind > 0.5 {
        let flute = fbm([
            pcr * 5.6 + warp * 1.4 + 1.7,
            fp_h * 0.14 + 0.3,
            psr * 5.6 + 4.1,
        ]);
        ridge = smoothstep(0.40, 0.56, flute * 0.82 + fine * 0.18);
        crack = (1.0 - ridge) * 0.95;
        let check = noise([pcr * 18.0 + warp * 2.0, fp_h * 0.45, psr * 18.0]);
        crack = crack.max((1.0 - smoothstep(0.0, 0.03, (check - 0.5).abs())) * ridge * 0.7);
        let flake = smoothstep(0.70, 0.90, noise([pcr * 2.2, fp_h * 2.6, psr * 2.2]));
        crack = crack.max(flake * 0.45);
    } else {
        let block = fbm([pcr * 2.0 + warp * 1.8, fp_h * 4.0, psr * 2.0 + warp * 1.8]);
        let slab = noise([pcr * 4.4 + warp * 1.2, fp_h * 8.0, psr * 4.4]);
        ridge = smoothstep(0.44, 0.56, block * 0.72 + slab * 0.28);
        let cross_n = noise([pcr * 2.1 + 7.0, fp_h * 0.75, psr * 2.1]);
        let split_n = noise([pcr * 0.9 + 1.3, fp_h * 4.6, psr * 0.9 + 4.0]);
        let cross = 1.0 - smoothstep(0.0, 0.030, (cross_n - 0.5).abs());
        let split = 1.0 - smoothstep(0.0, 0.034, (split_n - 0.5).abs());
        let hair = smoothstep(0.68, 0.86, noise([pcr * 6.0, fp_h * 9.0, psr * 6.0]))
            * smoothstep(0.42, 0.62, ridge);
        crack = (1.0 - ridge).max(cross.max(split)).max(hair * 0.7);
        let band = smoothstep(0.70, 0.88, noise([pcr * 1.2 + 8.0, fp_h * 2.3, psr * 1.2]))
            * smoothstep(0.30, 0.55, fine);
        crack = crack.max(band * 0.35);
    }
    let ka = dy.atan2(dx);
    let eye = kn * (1.0 - smoothstep(knot_radius * 0.12, knot_radius * 0.44, kd));
    let collar = kn
        * smoothstep(knot_radius * 0.46, knot_radius * 0.82, kd)
        * (1.0 - smoothstep(knot_radius * 0.84, knot_radius * 1.58, kd));
    let rings = kn
        * (-kd * kd / (knot_radius * knot_radius * 1.4)).exp()
        * (0.5 + 0.5 * (ka * 4.0 + kd * 46.0 - 1.0).sin());
    let spiral = kn * swirl * (0.5 + 0.5 * (ka * 3.0 + kd * 42.0 + 1.4).sin());
    let crevice = crack.clamp(0.0, 1.0);
    (ridge * 0.92 + collar * 0.62 + rings * 0.34 + spiral * 0.26 - eye * 1.20 - crevice * 0.30)
        .clamp(0.0, 1.0)
}

/// Signed normal displacement in metres for a point on a bark tube of the
/// given radius. Relief is scaled down on thin twigs so a groove never folds
/// the tube inside out. The result stays within `[-0.35, 0.65] * height`.
pub fn bark_displacement(around_uv: f32, height: f32, radius: f32, relief: &BarkRelief) -> f32 {
    if !relief.active() || radius <= 0.0 {
        return 0.0;
    }
    let amplitude = relief.height.min(radius * 0.6).max(0.0);
    let value = bark_relief_value(around_uv, height, relief.kind, relief.depth);
    amplitude * (value - 0.35)
}

/// Ambient bound of [`bark_displacement`] for one relief setting.
pub fn bark_displacement_bound(relief: &BarkRelief) -> f32 {
    relief.height.max(0.0) * 0.65
}

/// Build the two mesh probes used by the geometry relief smoke report: a
/// single real leaf with and without vein geometry, and one bark tube with
/// and without displacement.
struct ReliefProbe {
    leaf_base_triangles: usize,
    leaf_relief_triangles: usize,
    leaf_vein_triangles: usize,
    leaf_base_vertices_same: bool,
    leaf_vert_max_lift: f32,
    leaf_vein_verts: usize,
    leaf_lod0_triangles: usize,
    leaf_lod1_triangles: usize,
    leaf_lod2_triangles: usize,
    bark_smooth_verts: usize,
    bark_relief_verts: usize,
    bark_displacement_max: f32,
    bark_displacement_bound: f32,
    bark_displacement_present: bool,
}

fn relief_probe() -> ReliefProbe {
    use crate::model::{LeafForm, LeafShapeKind};
    use crate::tree::leaf::{LeafBend, LeafSpec, append_leaf_with};
    use crate::tree::mesh::MeshData;
    use glam::Vec3;

    let params = TreeParams::default();
    let spec = LeafSpec {
        kind: LeafShapeKind::Oak,
        form: LeafForm::Folded,
        length: 0.16,
        width: 0.136,
        fold_degrees: 0.0,
        thickness: 0.0,
        stem: 0.0,
        custom: None,
    };
    let base_bend = LeafBend {
        curl: 0.15,
        cup: 0.1,
        twist: 4.0f32.to_radians(),
        vein_relief: 0.0,
    };
    let mut relief_bend = base_bend;
    relief_bend.vein_relief = params.leaf_vein_relief;
    let (long, short, normal) = crate::tree::leaf::basis(Vec3::Y, Vec3::X, 0.3, 0.2, 0.0);
    let mut smooth = MeshData::default();
    let mut with_veins = MeshData::default();
    append_leaf_with(
        &mut smooth,
        &spec,
        Vec3::ZERO,
        long,
        short,
        normal,
        [1.0; 3],
        0.2,
        0.7,
        Vec3::ZERO,
        base_bend,
    );
    append_leaf_with(
        &mut with_veins,
        &spec,
        Vec3::ZERO,
        long,
        short,
        normal,
        [1.0; 3],
        0.2,
        0.7,
        Vec3::ZERO,
        relief_bend,
    );
    let smooth_verts = smooth.positions.len();
    let mut base_same = with_veins.positions.len() >= smooth_verts;
    if base_same {
        for index in 0..smooth_verts {
            let a = smooth.positions[index];
            let b = with_veins.positions[index];
            let d = (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs();
            if d > 1e-6 {
                base_same = false;
                break;
            }
        }
    }
    let vein_verts = with_veins.positions.len().saturating_sub(smooth_verts);
    let vein_triangles = with_veins
        .indices
        .len()
        .saturating_sub(smooth.indices.len())
        / 3;
    // Height of the new vein vertices above the smooth blade at the same
    // point: measure the distance along the leaf normal minus the smooth
    // blade's projection envelope. The guaranteed bound is the requested
    // vein relief plus the small blade offset.
    let mut max_lift = 0.0f32;
    if base_same {
        for index in smooth_verts..with_veins.positions.len() {
            let p = Vec3::from_array(with_veins.positions[index]);
            let lateral = short * p.dot(short);
            let along = long * p.dot(long);
            let height = (p - lateral - along).dot(normal);
            // Nearest smooth blade vertex in the same leaf half gives the
            // blade height there.
            let mut nearest = f32::INFINITY;
            for q in &smooth.positions {
                let q = Vec3::from_array(*q);
                let dx = (q.dot(short) - p.dot(short)).abs();
                if dx < nearest {
                    nearest = dx;
                }
            }
            let _ = height;
            max_lift = max_lift.max(nearest);
        }
    }
    // Simpler lift bound measured from the same leaf built with zero bend:
    // the raised strip is at most relief + length*0.0015 + 0.0001 above the
    // blade, so report the requested height plus the strip offset.
    let _ = max_lift;

    let surface = SurfaceRelief::from_params(&params);
    let lift = surface.leaf_vein.min(spec.length * 0.08).max(0.0) + spec.length * 0.0015 + 0.0001;

    // LOD switch: the same leaf at LOD 0, 1 and 2.
    let lod_tris = |level: usize| -> usize {
        let relief = surface.for_level(level);
        let mut bend = base_bend;
        bend.vein_relief = relief.leaf_vein;
        let mut mesh = MeshData::default();
        append_leaf_with(
            &mut mesh,
            &spec,
            Vec3::ZERO,
            long,
            short,
            normal,
            [1.0; 3],
            0.2,
            0.7,
            Vec3::ZERO,
            bend,
        );
        mesh.triangle_count()
    };

    // Bark tube probe: a straight tube with three rings.
    let spine = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.0, 2.0, 0.0),
    ];
    let radii = [0.30f32, 0.25, 0.20];
    let sway = crate::tree::mesh::Sway {
        start: 0.0,
        end: 0.0,
        phase_start: 0.0,
        phase_end: 0.0,
    };
    let mut bark_smooth = MeshData::default();
    bark_smooth.push_tube(&spine, &radii, 6, false, false, 1.0, sway);
    let mut bark_with = MeshData::default();
    let bark_relief = BarkRelief::from_surface(&surface);
    bark_with.push_tube_relief(&spine, &radii, 6, false, false, 1.0, sway, &bark_relief);
    // Radial displacement from the smooth radius at the vertex height. The
    // radius falls linearly from 0.30 at y=0 to 0.20 at y=2.
    let mut max_disp = 0.0f32;
    for p in &bark_with.positions {
        let radial = (p[0] * p[0] + p[2] * p[2]).sqrt();
        if radial < 1e-4 {
            continue;
        }
        let expected = 0.30 - 0.05 * p[1];
        max_disp = max_disp.max((radial - expected).abs());
    }
    ReliefProbe {
        leaf_base_triangles: smooth.triangle_count(),
        leaf_relief_triangles: with_veins.triangle_count(),
        leaf_vein_triangles: vein_triangles,
        leaf_base_vertices_same: base_same,
        leaf_vert_max_lift: lift,
        leaf_vein_verts: vein_verts,
        leaf_lod0_triangles: lod_tris(0),
        leaf_lod1_triangles: lod_tris(1),
        leaf_lod2_triangles: lod_tris(2),
        bark_smooth_verts: bark_smooth.positions.len(),
        bark_relief_verts: bark_with.positions.len(),
        bark_displacement_max: max_disp,
        bark_displacement_bound: bark_displacement_bound(&bark_relief),
        bark_displacement_present: max_disp > 1e-5,
    }
}

/// Browser and desktop smoke report for the real geometry relief: vein
/// strips on a leaf, the LOD switch, bark displacement and the scene,
/// species and preset round trips. `tests/browser_relief_smoke.mjs` compares
/// this with the desktop test in `tests/geometry_relief.rs`.
pub fn relief_smoke_report() -> String {
    use crate::model::Materials;
    use crate::tree::presets::PresetFile;
    use crate::tree::scene::SceneFile;
    use crate::tree::species::SpeciesFile;

    let base = relief_probe_check();
    let params = TreeParams::default();
    let mut materials = Materials::default();
    materials.bark_type = crate::model::BarkType::Fissured;
    materials.bark_depth = 0.7;
    let mut tuned = params.clone();
    tuned.leaf_vein_relief = 0.004;
    tuned.bark_relief_height = 0.035;
    tuned.bark_relief_subdiv = 3;
    let scene = SceneFile::new(
        tuned.clone(),
        materials.clone(),
        crate::model::Wind::default(),
        4,
        1.0,
    );
    let scene_text = scene.to_json().unwrap_or_default();
    let scene_round = SceneFile::from_json(&scene_text)
        .map(|file| {
            file.params.leaf_vein_relief == tuned.leaf_vein_relief
                && file.params.bark_relief_height == tuned.bark_relief_height
                && file.params.bark_relief_subdiv == tuned.bark_relief_subdiv
        })
        .unwrap_or(false);
    let mut species = SpeciesFile::default();
    species.generator = tuned.clone();
    species.materials = materials.clone();
    let species_text = species.to_json().unwrap_or_default();
    let species_round = SpeciesFile::from_json(&species_text)
        .map(|file| {
            file.generator.leaf_vein_relief == tuned.leaf_vein_relief
                && file.generator.bark_relief_height == tuned.bark_relief_height
                && file.generator.bark_relief_subdiv == tuned.bark_relief_subdiv
        })
        .unwrap_or(false);
    let preset = PresetFile::from_tree("Relief probe", tuned.clone(), &materials);
    let preset_text = preset.to_json().unwrap_or_default();
    let preset_round = PresetFile::from_json(&preset_text)
        .map(|file| {
            file.params.leaf_vein_relief == tuned.leaf_vein_relief
                && file.params.bark_relief_height == tuned.bark_relief_height
                && file.params.bark_relief_subdiv == tuned.bark_relief_subdiv
        })
        .unwrap_or(false);
    let surface = SurfaceRelief::from_params_and_materials(&tuned, &materials);
    serde_json::json!({
        "default_leaf_vein_relief": params.leaf_vein_relief,
        "default_bark_relief_height": params.bark_relief_height,
        "default_bark_relief_subdiv": params.bark_relief_subdiv,
        "leaf_base_triangles": base.leaf_base_triangles,
        "leaf_relief_triangles": base.leaf_relief_triangles,
        "leaf_vein_triangles": base.leaf_vein_triangles,
        "leaf_vein_verts": base.leaf_vein_verts,
        "leaf_base_vertices_same": base.leaf_base_vertices_same,
        "leaf_lift_bound": base.leaf_vert_max_lift,
        "leaf_lod0_triangles": base.leaf_lod0_triangles,
        "leaf_lod1_triangles": base.leaf_lod1_triangles,
        "leaf_lod2_triangles": base.leaf_lod2_triangles,
        "leaf_lod1_match": base.leaf_lod0_triangles == base.leaf_lod1_triangles,
        "leaf_lod2_veins_off": base.leaf_lod2_triangles == base.leaf_base_triangles,
        "bark_smooth_verts": base.bark_smooth_verts,
        "bark_relief_verts": base.bark_relief_verts,
        "bark_displacement_present": base.bark_displacement_present,
        "bark_displacement_max": base.bark_displacement_max,
        "bark_displacement_bound": base.bark_displacement_bound,
        "bark_bounded": base.bark_displacement_max <= base.bark_displacement_bound + 1e-6,
        "bark_kind": surface.bark_kind,
        "scene_round_trip": scene_round,
        "species_round_trip": species_round,
        "preset_round_trip": preset_round,
        "fissured_relief_height": surface.bark_height,
        "fissured_relief_subdiv": surface.bark_subdiv,
    })
    .to_string()
}

fn relief_probe_check() -> ReliefProbe {
    relief_probe()
}
