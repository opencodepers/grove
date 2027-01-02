//! Plant forms other than the classic tree: grass tufts, ferns, bushes and
//! palms. Each form builds its own tubes, ribbons and leaf cards from the same
//! parameters and seed, then turns them into the same `TreeMesh` the rest of
//! Grove uses for LODs, billboards, wind and export.

use crate::mesh::{Bone, Bounds, LeafShape, MeshData, Skeleton, Sway, TreeMesh, safe_normalize};
use crate::model::{LeafShapeKind, PlantForm, TreeParams};
use crate::tree::generator::{GraphKind, GraphNode, GrowthStats, MeshStats, NodeGraph};
use crate::tree::overrides::Cumulative;
use glam::Vec3;
use std::f32::consts::{PI, TAU};

mod engines;
mod forms_extra;
mod species_builder;

/// Leaf densities for LOD 0 to LOD 3. Every LOD keeps a subset of the same
/// leaves, so the shape stays the same while the count falls.
const LEAF_KEEP: [f32; 4] = [1.0, 0.78, 0.55, 0.36];
/// Tube side scale for LOD 0 to LOD 3.
const SIDE_KEEP: [f32; 4] = [1.0, 0.74, 0.52, 0.38];

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        if !low.is_finite() || !high.is_finite() || high <= low {
            return low;
        }
        low + (high - low) * self.unit()
    }
}

struct FormTube {
    spine: Vec<Vec3>,
    radii: Vec<f32>,
    sides: u32,
    cap_start: bool,
    cap_end: bool,
    uv_scale: f32,
    sway: Sway,
    parent: Option<usize>,
}

struct FormRibbon {
    spine: Vec<Vec3>,
    widths: Vec<f32>,
    width_axis: Vec3,
    cell: u32,
    sway: Sway,
    pivot: Vec3,
    parent: usize,
    keep_key: f32,
    tint: [f32; 3],
}

struct FormCard {
    center: Vec3,
    normal: Vec3,
    length: f32,
    width_ratio: f32,
    long_hint: Vec3,
    angle: f32,
    roll: f32,
    pitch: f32,
    sway: f32,
    phase: f32,
    pivot: Vec3,
    parent: usize,
    keep_key: f32,
    tint: [f32; 3],
    cell: u32,
}

/// A solid, non-bark body drawn in the leaf material: a succulent or cactus
/// column, a thick aloe leaf, a cattail head or a moss cushion. Flesh tubes
/// become graph axes like bark tubes, so organ modules and traits attach to
/// them, and they keep the leaf material and season response.
struct FormFlesh {
    spine: Vec<Vec3>,
    radii: Vec<f32>,
    sides: u32,
    sway: Sway,
    parent: Option<usize>,
    tint: [f32; 3],
}

struct FormStructure {
    form: PlantForm,
    tubes: Vec<FormTube>,
    /// Fleshy bodies drawn in the leaf material (succulents, cattails, moss).
    flesh: Vec<FormFlesh>,
    ribbons: Vec<FormRibbon>,
    cards: Vec<FormCard>,
    /// Solid blooms (hibiscus, red ti): cupped petals and a stamen column
    /// appended into the leaf mesh as real geometry.
    blooms: Vec<crate::tree::flower::Bloom>,
    /// How many tubes belong to the main trunk or stems, before collars or
    /// fronds were added. Used by the node graph summary.
    main_tubes: usize,
    /// Root tubes from the form's own root rule: a full system for bushes, a
    /// small fibrous mat for grass and ferns, a shallow spread for the palm.
    roots: Vec<crate::tree::roots::RootTube>,
    /// The real leaf mesh settings. Cards build as real leaf meshes when
    /// `mesh_leaves` is true, so palms, climbers and shrubs can carry the same
    /// leaf shapes as the branching tree.
    leaf_spec: crate::tree::leaf::LeafSpec,
    /// Curl, cup and twist controls for every real leaf mesh of this form.
    leaf_bend: crate::tree::leaf::LeafBend,
    /// Real surface relief: leaf veins and bark displacement, per LOD.
    relief: crate::tree::relief::SurfaceRelief,
    mesh_leaves: bool,
    /// Leaf shape swapped in by a leaf-cluster override, per card. Parallel to
    /// `cards` and kept in step when hidden cards are dropped.
    card_shapes: Vec<Option<LeafShapeKind>>,
    /// Tubes hidden by a branch override. Their indices stay stable.
    hidden_tubes: Vec<bool>,
}

fn hash01(value: u64) -> f32 {
    let mut z = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// Stable 0..1 key for keeping a leaf on a LOD. The same seed and index always
/// give the same key, so LODs never shuffle their leaves.
fn keep_key(seed: u64, index: usize) -> f32 {
    hash01(seed ^ (index as u64).wrapping_mul(0x51ED_270B_9C4E_6A11))
}

/// Stable phase in radians for one leaf or blade.
fn phase_of(seed: u64, index: usize, position: Vec3) -> f32 {
    let mut hash = seed ^ 0x9E37_79B9_7F4A_7C15;
    for value in [position.x, position.y, position.z] {
        let fixed = (value * 1000.0).round() as i64 as u64;
        hash ^= fixed;
        hash = hash.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        hash ^= hash >> 29;
    }
    hash ^= (index as u64).wrapping_mul(0x94D0_49BB_1331_11EB);
    hash = hash.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    (hash >> 40) as f32 / (1u64 << 24) as f32 * TAU
}

/// A gentle tint around white, from the scene seed.
fn tint_of(seed: u64, index: usize, amount: f32) -> [f32; 3] {
    let amount = amount.clamp(0.0, 0.6);
    [
        1.0 + (keep_key(seed ^ 0x1111, index) * 2.0 - 1.0) * amount,
        1.0 + (keep_key(seed ^ 0x2222, index) * 2.0 - 1.0) * amount * 1.3,
        1.0 + (keep_key(seed ^ 0x3333, index) * 2.0 - 1.0) * amount,
    ]
}

fn push_tube(tubes: &mut Vec<FormTube>, tube: FormTube) -> usize {
    let index = tubes.len();
    tubes.push(tube);
    index
}

fn sample_spine(spine: &[Vec3], t: f32) -> (Vec3, Vec3) {
    if spine.len() < 2 {
        return (spine.first().copied().unwrap_or(Vec3::ZERO), Vec3::Y);
    }
    let t = t.clamp(0.0, 1.0) * (spine.len() - 1) as f32;
    let i0 = (t.floor() as usize).min(spine.len() - 2);
    let f = t - i0 as f32;
    let position = spine[i0].lerp(spine[i0 + 1], f);
    let tangent = safe_normalize(spine[i0 + 1] - spine[i0], Vec3::Y);
    (position, tangent)
}

fn sample_radius(radii: &[f32], t: f32) -> f32 {
    if radii.is_empty() {
        return 0.0;
    }
    let t = t.clamp(0.0, 1.0) * (radii.len() - 1) as f32;
    let i0 = (t.floor() as usize).min(radii.len() - 1);
    let i1 = (i0 + 1).min(radii.len() - 1);
    radii[i0] + (radii[i1] - radii[i0]) * (t - i0 as f32)
}

fn build_struct(params: &TreeParams, rng: &mut Rng) -> FormStructure {
    let relief = crate::tree::relief::SurfaceRelief::from_params(params);
    build_struct_with_relief(params, rng, relief)
}

fn build_struct_with_relief(
    params: &TreeParams,
    rng: &mut Rng,
    relief: crate::tree::relief::SurfaceRelief,
) -> FormStructure {
    let mut tubes = Vec::new();
    let mut ribbons = Vec::new();
    let mut cards = Vec::new();
    let mut flesh = Vec::new();
    let mut blooms = Vec::new();
    let mut main_tubes = 0usize;
    if !species_builder::build_named(
        params,
        rng,
        &mut tubes,
        &mut cards,
        &mut main_tubes,
        &mut blooms,
    ) {
        match params.form {
            PlantForm::Tree => {}
            PlantForm::Grass => {
                engines::tuft::build_grass(
                    params,
                    rng,
                    &mut tubes,
                    &mut ribbons,
                    &mut cards,
                    &mut flesh,
                    &mut blooms,
                    &mut main_tubes,
                );
            }
            PlantForm::Herb => {
                engines::tuft::build_herb(
                    params,
                    rng,
                    &mut tubes,
                    &mut ribbons,
                    &mut cards,
                    &mut flesh,
                    &mut blooms,
                    &mut main_tubes,
                );
            }
            PlantForm::Fern => {
                engines::frond::build(
                    params,
                    rng,
                    &mut tubes,
                    &mut ribbons,
                    &mut cards,
                    &mut flesh,
                    &mut blooms,
                    &mut main_tubes,
                );
            }
            PlantForm::Bush => {
                build_bush(params, rng, &mut tubes, &mut cards, &mut main_tubes);
            }
            PlantForm::Palm => {
                build_palm(params, rng, &mut tubes, &mut cards, &mut main_tubes);
            }
            PlantForm::Shrub => {
                forms_extra::build_shrub(params, rng, &mut tubes, &mut cards, &mut main_tubes);
            }
            PlantForm::Ground => {
                forms_extra::build_ground(
                    params,
                    rng,
                    &mut tubes,
                    &mut ribbons,
                    &mut cards,
                    &mut main_tubes,
                );
            }
            PlantForm::Flower => {
                forms_extra::build_flower(
                    params,
                    rng,
                    &mut tubes,
                    &mut ribbons,
                    &mut cards,
                    &mut main_tubes,
                );
            }
            PlantForm::Climber => {
                engines::vine::build_climber(
                    params,
                    rng,
                    &mut tubes,
                    &mut ribbons,
                    &mut cards,
                    &mut flesh,
                    &mut blooms,
                    &mut main_tubes,
                );
            }
            PlantForm::Rosette => {
                engines::rosette::build(
                    params,
                    rng,
                    &mut tubes,
                    &mut ribbons,
                    &mut cards,
                    &mut flesh,
                    &mut blooms,
                    &mut main_tubes,
                );
            }
            PlantForm::Succulent => {
                engines::succulent::build(
                    params,
                    rng,
                    &mut tubes,
                    &mut ribbons,
                    &mut cards,
                    &mut flesh,
                    &mut blooms,
                    &mut main_tubes,
                );
            }
            PlantForm::Vine => {
                engines::vine::build(
                    params,
                    rng,
                    &mut tubes,
                    &mut ribbons,
                    &mut cards,
                    &mut flesh,
                    &mut blooms,
                    &mut main_tubes,
                );
            }
            PlantForm::Rhizome => {
                engines::rhizome::build(
                    params,
                    rng,
                    &mut tubes,
                    &mut ribbons,
                    &mut cards,
                    &mut flesh,
                    &mut blooms,
                    &mut main_tubes,
                );
            }
            PlantForm::Aquatic => {
                engines::aquatic::build(
                    params,
                    rng,
                    &mut tubes,
                    &mut ribbons,
                    &mut cards,
                    &mut flesh,
                    &mut blooms,
                    &mut main_tubes,
                );
            }
            PlantForm::Colony => {
                engines::colony::build(
                    params,
                    rng,
                    &mut tubes,
                    &mut ribbons,
                    &mut cards,
                    &mut flesh,
                    &mut blooms,
                    &mut main_tubes,
                );
            }
        }
    }
    let mut structure = FormStructure {
        form: params.form,
        tubes,
        flesh,
        ribbons,
        cards,
        blooms,
        main_tubes,
        roots: crate::tree::roots::build(params),
        leaf_spec: {
            let mut spec = params.leaf_spec();
            // Species-builder leaves are solid blades with real thickness, so
            // a leaf seen edge on shows a rolled green rim instead of a line.
            if !params.species_builder.is_empty() && spec.thickness <= 1e-5 {
                spec.thickness = (spec.length * 0.006).clamp(0.0025, 0.012);
            }
            spec
        },
        leaf_bend: crate::tree::leaf::LeafBend::from_params(params),
        relief,
        mesh_leaves: params.leaf_placement == crate::model::LeafPlacement::Mesh
            || params
                .custom_leaf
                .as_ref()
                .is_some_and(crate::tree::leaf_shape::CustomLeafShape::is_usable),
        card_shapes: Vec::new(),
        hidden_tubes: Vec::new(),
    };
    structure.apply_overrides(params);
    structure
}

fn build_grass(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    ribbons: &mut Vec<FormRibbon>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(1.0, 40.0) * 0.62;
    let base_radius = params.base_radius.clamp(0.02, 2.0);
    let lean = params.lean_degrees.to_radians();
    let lean_axis = Vec3::new((params.curve * 1.2).sin(), 0.0, lean.cos());

    // A few short sheaths gather the blades at one point. They give the tuft a
    // tiny solid base and make the seed move the bark as well as the blades.
    let sheath_sides = params.radial_segments.clamp(3, 6);
    for k in 0..3usize {
        let az = TAU * k as f32 / 3.0 + rng.range(-0.5, 0.5);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let length = height * rng.range(0.16, 0.26);
        let spine = vec![
            outward * rng.range(0.0, 0.012) + Vec3::Y * 0.004,
            outward * rng.range(0.012, 0.03) + Vec3::Y * length * 0.55,
            outward * rng.range(0.02, 0.05) + Vec3::Y * length,
        ];
        let radius = (base_radius * rng.range(0.22, 0.36)).max(0.006);
        let radii = vec![radius, radius * 0.8, radius * 0.35];
        let phase = phase_of(params.seed, k, spine[0]);
        let tube = FormTube {
            spine,
            radii,
            sides: sheath_sides,
            cap_start: false,
            cap_end: true,
            uv_scale: 2.0,
            sway: Sway {
                start: 0.0,
                end: 0.1,
                phase_start: phase,
                phase_end: phase,
            },
            parent: None,
        };
        push_tube(tubes, tube);
    }
    *main_tubes = tubes.len().max(1);

    let blades = (6.0 + params.leaf_density.clamp(0.0, 1.0) * 18.0)
        .round()
        .clamp(4.0, 32.0) as usize;
    let segments = params.segments_per_branch.clamp(3, 7) as usize + 1;
    let blade_width = (0.008
        + params.leaf_size.clamp(0.05, 2.0) * params.leaf_aspect.clamp(0.05, 1.0) * 0.16)
        .max(0.006);
    for i in 0..blades {
        let az = TAU * (i as f32 * 0.618_034) + rng.range(-0.5, 0.5);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let start = outward * (rng.range(0.0, 0.025) * base_radius * 12.0) + Vec3::Y * 0.004;
        let tilt = (5.0 + params.spread.clamp(0.0, 1.0) * 32.0 + rng.range(-7.0, 9.0))
            .max(1.0)
            .to_radians();
        let bend = (0.22 + params.branch_droop.clamp(0.0, 1.0) * 0.8 + rng.range(-0.12, 0.22))
            .clamp(0.08, 1.35);
        let length = height * rng.range(0.66, 1.06) * (0.8 + 0.2 * params.leaf_density);
        let width = blade_width * rng.range(0.82, 1.25) * (length / height).sqrt();
        let mut spine = Vec::with_capacity(segments);
        let mut widths = Vec::with_capacity(segments);
        for step in 0..segments {
            let t = step as f32 / (segments - 1) as f32;
            let reach = length * (tilt.sin() * t + bend * 0.2 * t * t);
            let rise = length * (t * 0.92 - bend * 0.22 * t * t * t);
            let wobble = side * (length * 0.055 * (t * PI * 1.4 + i as f32).sin() * t);
            let mut point = start + outward * reach + Vec3::Y * rise.max(0.004) + wobble;
            // The whole tuft leans a little with the lean and curve controls.
            point += lean_axis * (point.y * lean.tan() * 0.6 + params.curve * point.y * 0.12);
            spine.push(point);
            let profile = if t < 0.32 {
                0.55 + (t / 0.32) * 0.45
            } else {
                1.0 - ((t - 0.32) / 0.68).powf(1.2) * 0.94
            };
            widths.push((width * profile).max(0.002));
        }
        let phase = phase_of(params.seed, i, spine[0]);
        let pivot = spine[0];
        ribbons.push(FormRibbon {
            spine,
            widths,
            width_axis: side,
            cell: i as u32 % 4,
            sway: Sway {
                start: 0.0,
                end: 0.72,
                phase_start: phase,
                phase_end: phase,
            },
            pivot,
            parent: 0,
            keep_key: keep_key(params.seed, i),
            tint: tint_of(params.seed, i, 0.18),
        });
    }
}

fn build_fern(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(1.0, 40.0) * 0.95;
    let base_radius = params.base_radius.clamp(0.02, 2.0);
    let fronds = (6.0 + params.leaf_density.clamp(0.0, 1.0) * 9.0)
        .round()
        .clamp(4.0, 14.0) as usize;
    let segments = params.segments_per_branch.clamp(4, 10) as usize;
    let rachis_sides = params.radial_segments.clamp(3, 8);
    let pairs = (9.0 + params.leaf_density.clamp(0.0, 1.0) * 11.0)
        .round()
        .clamp(6.0, 22.0) as usize;
    let mut card_index = 0usize;
    for f in 0..fronds {
        let az = TAU * f as f32 / fronds as f32 + rng.range(-0.32, 0.32);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let root = outward * rng.range(0.005, 0.03);
        let start_angle = (6.0 + params.spread.clamp(0.0, 1.0) * 20.0 + rng.range(-5.0, 8.0))
            .max(3.0)
            .to_radians();
        let arch = (62.0 + params.branch_droop.clamp(0.0, 1.0) * 85.0 + rng.range(-12.0, 16.0))
            .max(28.0)
            .to_radians();
        let length = height * rng.range(0.75, 1.15);
        let mut spine = Vec::with_capacity(segments + 1);
        let mut point = root;
        spine.push(point);
        for step in 1..=segments {
            let t = (step as f32 - 0.5) / segments as f32;
            let angle = start_angle + arch * t.powf(1.9);
            let dir = outward * angle.sin() + Vec3::Y * angle.cos();
            point += dir * (length / segments as f32);
            point.y = point.y.max(0.006);
            spine.push(point);
        }
        let radii: Vec<f32> = (0..=segments)
            .map(|step| {
                let t = step as f32 / segments as f32;
                (base_radius * 0.5 * (1.0 - 0.9 * t)).max(0.003)
            })
            .collect();
        let phase = phase_of(params.seed, f * 31 + 7, root);
        let sway = Sway {
            start: 0.0,
            end: 0.72,
            phase_start: phase,
            phase_end: phase,
        };
        let tube = push_tube(
            tubes,
            FormTube {
                spine: spine.clone(),
                radii,
                sides: rachis_sides,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway,
                parent: None,
            },
        );
        for k in 0..pairs {
            let t = 0.12 + 0.84 * ((k as f32 + 0.5) / pairs as f32);
            let (position, tangent) = sample_spine(&spine, t);
            let profile = (PI * t).sin().max(0.2).powf(0.65);
            let leaflet_length =
                params.leaf_size.clamp(0.05, 2.0) * (0.52 + 0.62 * profile) * rng.range(0.85, 1.12);
            let width_ratio = params.leaf_aspect.clamp(0.05, 1.0);
            for sign in [-1.0f32, 1.0f32] {
                let long_hint = safe_normalize(
                    side * sign + tangent * 0.35 + Vec3::NEG_Y * (0.1 + 0.22 * params.branch_droop),
                    side * sign,
                );
                let normal = safe_normalize(
                    Vec3::Y * 0.72 + tangent * 0.25 + side * sign * 0.16,
                    Vec3::Y,
                );
                let center = position + long_hint * (leaflet_length * 0.44) + Vec3::Y * 0.006;
                let leaf_phase = phase_of(params.seed, card_index, center);
                let leaf_sway = 0.06 + 0.66 * t;
                cards.push(FormCard {
                    center,
                    normal,
                    length: leaflet_length,
                    width_ratio,
                    long_hint,
                    angle: rng.range(-0.25, 0.25),
                    roll: rng.range(-0.2, 0.2),
                    pitch: rng.range(-0.18, 0.18),
                    sway: leaf_sway,
                    phase: leaf_phase,
                    pivot: root,
                    parent: tube,
                    keep_key: keep_key(params.seed, card_index),
                    tint: tint_of(params.seed, card_index, 0.14),
                    cell: card_index as u32 % 4,
                });
                card_index += 1;
            }
        }
    }
    *main_tubes = tubes.len();
}

fn build_bush(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(1.0, 40.0) * 0.85;
    let base_radius = params.base_radius.clamp(0.02, 2.0);
    let stems = (6.0 + params.leaf_density.clamp(0.0, 1.0) * 5.0)
        .round()
        .clamp(4.0, 14.0) as usize;
    let segments = params.segments_per_branch.clamp(3, 8) as usize;
    let stem_sides = params.radial_segments.clamp(3, 8);
    let clusters = (10.0 + params.leaf_density.clamp(0.0, 1.0) * 9.0)
        .round()
        .clamp(8.0, 22.0) as usize;
    let mut card_index = 0usize;
    for s in 0..stems {
        let az = TAU * s as f32 / stems as f32 + rng.range(-0.35, 0.35);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let base = outward * rng.range(0.0, base_radius * 1.6) + Vec3::Y * 0.004;
        let tilt = (params.spread.clamp(0.0, 1.0) * 30.0 + rng.range(-14.0, 10.0))
            .clamp(4.0, 46.0)
            .to_radians();
        let bend = (0.28 + params.branch_droop.clamp(0.0, 1.0) * 0.7 + rng.range(-0.1, 0.2))
            .clamp(0.02, 1.0);
        let length = height * rng.range(0.72, 1.08);
        let phase = phase_of(params.seed, s * 17 + 3, base);
        let mut spine = Vec::with_capacity(segments + 1);
        let mut point = base;
        spine.push(point);
        for step in 1..=segments {
            let t = (step as f32 - 0.5) / segments as f32;
            let angle = tilt + bend * t;
            let wave = params.gnarl * 0.14 * (t * 4.2 + s as f32).sin();
            let dir = safe_normalize(
                outward * angle.sin() + Vec3::Y * angle.cos() + side * wave,
                Vec3::Y,
            );
            point += dir * (length / segments as f32);
            point.y = point.y.max(0.006);
            spine.push(point);
        }
        let base_r = (base_radius * 0.9).max(0.006);
        let radii: Vec<f32> = (0..=segments)
            .map(|step| {
                let t = step as f32 / segments as f32;
                (base_r * (1.0 - 0.88 * t)).max(0.004)
            })
            .collect();
        let sway = Sway {
            start: 0.0,
            end: 0.62,
            phase_start: phase,
            phase_end: phase,
        };
        let tube = push_tube(
            tubes,
            FormTube {
                spine: spine.clone(),
                radii: radii.clone(),
                sides: stem_sides,
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway,
                parent: None,
            },
        );
        for c in 0..clusters {
            let t = 0.08 + 0.9 * ((c as f32 + 0.5) / clusters as f32);
            let (position, tangent) = sample_spine(&spine, t);
            let radius_here = sample_radius(&radii, t);
            let leaf_size = params.leaf_size.clamp(0.05, 2.0)
                * rng.range(0.82, 1.22)
                * (0.8 + 0.2 * (PI * t).sin());
            for j in 0..4usize {
                card_index += 1;
                let leaf_az =
                    TAU * j as f32 / 4.0 + c as f32 * 2.399 + rng.range(-0.7, 0.7) + az * 0.5;
                let leaf_out = Vec3::new(leaf_az.cos(), rng.range(-0.05, 0.6), leaf_az.sin());
                let leaf_dir = safe_normalize(leaf_out + outward * 0.35, outward);
                let offset = radius_here + leaf_size * rng.range(0.2, 0.85);
                let mut center = position + leaf_dir * offset + Vec3::Y * 0.01;
                center.y = center.y.max(0.004);
                let normal = safe_normalize(
                    leaf_dir * 0.7
                        + Vec3::Y * 0.75
                        + tangent * 0.2
                        + Vec3::new(
                            rng.range(-0.3, 0.3),
                            rng.range(-0.15, 0.3),
                            rng.range(-0.3, 0.3),
                        ) * params.spread,
                    Vec3::Y,
                );
                let long_hint = safe_normalize(
                    leaf_dir * rng.range(0.5, 1.0) + tangent * rng.range(-0.3, 0.7),
                    leaf_dir,
                );
                let leaf_phase = phase_of(params.seed, card_index, center);
                cards.push(FormCard {
                    center,
                    normal,
                    length: leaf_size,
                    width_ratio: params.leaf_aspect.clamp(0.05, 1.0),
                    long_hint,
                    angle: rng.range(-0.9, 0.9),
                    roll: rng.range(-0.5, 0.5),
                    pitch: rng.range(-0.35, 0.35),
                    sway: 0.08 + 0.52 * t,
                    phase: leaf_phase,
                    pivot: base,
                    parent: tube,
                    keep_key: keep_key(params.seed, card_index),
                    tint: tint_of(params.seed, card_index, 0.16),
                    cell: card_index as u32 % 4,
                });
            }
        }
    }
    *main_tubes = tubes.len();
}

fn build_palm(
    params: &TreeParams,
    rng: &mut Rng,
    tubes: &mut Vec<FormTube>,
    cards: &mut Vec<FormCard>,
    main_tubes: &mut usize,
) {
    let height = params.trunk_height.clamp(1.0, 40.0);
    let base_radius = params.base_radius.clamp(0.02, 2.0);
    let taper = params.taper.clamp(0.02, 1.0);
    let trunk_sides = params.radial_segments.clamp(6, 14);
    let segments = params.segments_per_branch.clamp(8, 16) as usize;
    let lean = params.lean_degrees.to_radians();
    let seed_sway = (params.seed as f32 % 97.0) / 97.0 - 0.5;

    let mut spine = Vec::with_capacity(segments + 1);
    let mut radii = Vec::with_capacity(segments + 1);
    for step in 0..=segments {
        let t = step as f32 / segments as f32;
        let x = params.curve * height * 0.13 * t * t
            + lean.tan() * height * t * 0.5
            + seed_sway * height * 0.018 * (t * PI).sin();
        let z = params.curve * height * 0.05 * t * t - lean.tan() * height * t * 0.18
            + seed_sway * height * 0.012 * (t * PI * 1.3).sin();
        spine.push(Vec3::new(x, t * height, z));
        let flare = 1.0 + 0.22 * (1.0 - t).powi(3);
        radii.push(base_radius * (taper + (1.0 - taper) * (1.0 - t).powf(0.9)) * flare);
    }
    let trunk_phase = phase_of(params.seed, 1, Vec3::ZERO);
    let trunk_sway = Sway {
        start: 0.0,
        end: 0.2,
        phase_start: trunk_phase,
        phase_end: trunk_phase,
    };
    push_tube(
        tubes,
        FormTube {
            spine: spine.clone(),
            radii: radii.clone(),
            sides: trunk_sides,
            cap_start: true,
            cap_end: true,
            uv_scale: 0.5,
            sway: trunk_sway,
            parent: None,
        },
    );

    // Raised collars along the trunk make the bare ringed stem read clearly.
    let rings = ((height / 0.42).round() as usize).clamp(4, 24);
    let ring_sides = (trunk_sides * 3 / 4).clamp(5, 10);
    for r in 0..rings {
        let t = 0.05 + 0.9 * ((r as f32 + 0.5) / rings as f32);
        let (position, tangent) = sample_spine(&spine, t);
        let radius = sample_radius(&radii, t);
        let collar = vec![
            position - tangent * radius * 0.2,
            position,
            position + tangent * radius * 0.2,
        ];
        let collar_radii = vec![radius * 1.025, radius * 1.16, radius * 1.025];
        let sway_here = trunk_sway.start + (trunk_sway.end - trunk_sway.start) * t;
        push_tube(
            tubes,
            FormTube {
                spine: collar,
                radii: collar_radii,
                sides: ring_sides,
                cap_start: false,
                cap_end: false,
                uv_scale: 1.0,
                sway: Sway {
                    start: sway_here,
                    end: sway_here,
                    phase_start: trunk_phase,
                    phase_end: trunk_phase,
                },
                parent: Some(0),
            },
        );
    }
    *main_tubes = 1;

    let crown = spine[segments];
    let fronds = (9.0 + params.leaf_density.clamp(0.0, 1.0) * 7.0)
        .round()
        .clamp(6.0, 18.0) as usize;
    let frond_segments = params.segments_per_branch.clamp(6, 12) as usize - 2;
    let pairs = (10.0 + params.leaf_density.clamp(0.0, 1.0) * 8.0)
        .round()
        .clamp(8.0, 22.0) as usize;
    let mut card_index = 0usize;
    for f in 0..fronds {
        let az = TAU * f as f32 / fronds as f32 + rng.range(-0.22, 0.22);
        let outward = Vec3::new(az.cos(), 0.0, az.sin());
        let side = Vec3::new(-az.sin(), 0.0, az.cos());
        let start_angle = (26.0 + params.spread.clamp(0.0, 1.0) * 32.0 + rng.range(-6.0, 9.0))
            .max(8.0)
            .to_radians();
        let arch = (35.0 + params.branch_droop.clamp(0.0, 1.0) * 55.0 + rng.range(-8.0, 10.0))
            .max(18.0)
            .to_radians();
        let length = height * (0.33 + params.spread.clamp(0.0, 1.0) * 0.1) * rng.range(0.86, 1.12);
        let root = crown + outward * (base_radius * 0.12) + Vec3::Y * 0.02;
        let mut frond_spine = Vec::with_capacity(frond_segments + 1);
        let mut point = root;
        frond_spine.push(point);
        for step in 1..=frond_segments {
            let t = (step as f32 - 0.5) / frond_segments as f32;
            let angle = start_angle + arch * t.powf(1.25);
            let dir = outward * angle.sin() + Vec3::Y * angle.cos();
            point += dir * (length / frond_segments as f32);
            frond_spine.push(point);
        }
        let frond_radii: Vec<f32> = (0..=frond_segments)
            .map(|step| {
                let t = step as f32 / frond_segments as f32;
                ((0.014 + base_radius * 0.08) * (1.0 - 0.9 * t)).max(0.004)
            })
            .collect();
        let phase = phase_of(params.seed, f * 29 + 11, root);
        let frond_sway = Sway {
            start: 0.16,
            end: 0.92,
            phase_start: phase,
            phase_end: phase,
        };
        let frond_tube = push_tube(
            tubes,
            FormTube {
                spine: frond_spine.clone(),
                radii: frond_radii,
                sides: params.radial_segments.clamp(3, 8),
                cap_start: false,
                cap_end: true,
                uv_scale: 2.0,
                sway: frond_sway,
                parent: Some(0),
            },
        );
        for k in 0..pairs {
            let t = 0.14 + 0.84 * ((k as f32 + 0.5) / pairs as f32);
            let (position, tangent) = sample_spine(&frond_spine, t);
            let profile = (PI * t).max(0.15).sin().powf(0.65);
            let leaflet_length =
                params.leaf_size.clamp(0.05, 2.0) * (0.45 + 0.65 * profile) * rng.range(0.86, 1.14);
            let width_ratio = params.leaf_aspect.clamp(0.05, 1.0);
            for sign in [-1.0f32, 1.0f32] {
                let droop = 0.12 + 0.35 * params.branch_droop;
                let long_hint = safe_normalize(
                    side * sign + tangent * 0.42 + Vec3::NEG_Y * droop,
                    side * sign,
                );
                let normal = safe_normalize(
                    Vec3::Y * 0.68 + tangent * 0.22 + side * sign * 0.16,
                    Vec3::Y,
                );
                let center = position + long_hint * (leaflet_length * 0.43) - Vec3::Y * 0.008;
                let leaf_phase = phase_of(params.seed, card_index, center);
                cards.push(FormCard {
                    center,
                    normal,
                    length: leaflet_length,
                    width_ratio,
                    long_hint,
                    angle: rng.range(-0.18, 0.18),
                    roll: rng.range(-0.22, 0.22),
                    pitch: rng.range(-0.2, 0.2),
                    sway: 0.16 + 0.76 * t,
                    phase: leaf_phase,
                    pivot: root,
                    parent: frond_tube,
                    keep_key: keep_key(params.seed, card_index),
                    tint: tint_of(params.seed, card_index, 0.14),
                    cell: card_index as u32 % 4,
                });
                card_index += 1;
            }
        }
    }
}

fn bake_cell_uv(uvs: &mut [[f32; 2]], cell: u32) {
    let columns = crate::tree::leaf_atlas::ATLAS_COLUMNS.max(1) as f32;
    let rows = crate::tree::leaf_atlas::ATLAS_ROWS.max(1) as f32;
    let column = (cell % crate::tree::leaf_atlas::ATLAS_COLUMNS.max(1)) as f32;
    let row = ((cell / crate::tree::leaf_atlas::ATLAS_COLUMNS.max(1))
        % crate::tree::leaf_atlas::ATLAS_ROWS.max(1)) as f32;
    for uv in uvs {
        uv[0] = (uv[0] + column) / columns;
        uv[1] = (uv[1] + row) / rows;
    }
}

impl FormStructure {
    /// Apply the hand-placed branch and leaf-cluster overrides. Tubes keep
    /// their indices so saved override ids and viewport picking stay stable
    /// when a branch or a leaf cluster is hidden.
    fn apply_overrides(&mut self, params: &TreeParams) {
        self.hidden_tubes.clear();
        self.hidden_tubes.resize(self.tubes.len(), false);
        self.card_shapes.clear();
        self.card_shapes.resize(self.cards.len(), None);
        let overrides = &params.overrides;
        if overrides.is_empty() {
            return;
        }
        let parents: Vec<Option<usize>> = self.tubes.iter().map(|tube| tube.parent).collect();
        let bases: Vec<Vec3> = self
            .tubes
            .iter()
            .map(|tube| tube.spine.first().copied().unwrap_or(Vec3::ZERO))
            .collect();
        let (transforms, hidden) = overrides.resolve(&parents, &bases);
        self.hidden_tubes = hidden;
        for (index, tube) in self.tubes.iter_mut().enumerate() {
            if tube.parent.is_none() || self.hidden_tubes[index] {
                continue;
            }
            let transform = transforms[index];
            if transform.is_identity() {
                continue;
            }
            for point in &mut tube.spine {
                *point = transform.point(*point);
            }
            for radius in &mut tube.radii {
                *radius *= transform.scale;
            }
        }
        // Branch transforms carry their leaves with them.
        for ribbon in &mut self.ribbons {
            let transform = transforms
                .get(ribbon.parent)
                .copied()
                .unwrap_or(Cumulative::identity());
            if transform.is_identity() {
                continue;
            }
            for point in &mut ribbon.spine {
                *point = transform.point(*point);
            }
            ribbon.pivot = transform.point(ribbon.pivot);
            for width in &mut ribbon.widths {
                *width *= transform.scale;
            }
        }
        for card in &mut self.cards {
            let transform = transforms
                .get(card.parent)
                .copied()
                .unwrap_or(Cumulative::identity());
            if transform.is_identity() {
                continue;
            }
            card.center = transform.point(card.center);
            card.pivot = transform.point(card.pivot);
            card.length *= transform.scale;
        }
        // Leaf-cluster overrides act on one tube's leaves about their centre.
        let mut sums = vec![Vec3::ZERO; self.tubes.len()];
        let mut counts = vec![0usize; self.tubes.len()];
        for card in &self.cards {
            if let Some(slot) = sums.get_mut(card.parent) {
                *slot += card.center;
                counts[card.parent] += 1;
            }
        }
        for ribbon in &self.ribbons {
            if let Some(slot) = sums.get_mut(ribbon.parent) {
                for point in &ribbon.spine {
                    *slot += *point;
                    counts[ribbon.parent] += 1;
                }
            }
        }
        let centre_of =
            |tube: usize, sums: &[Vec3], counts: &[usize]| sums[tube] / counts[tube].max(1) as f32;
        let mut card_shapes = vec![None; self.cards.len()];
        let mut keep_cards = vec![true; self.cards.len()];
        for (index, card) in self.cards.iter_mut().enumerate() {
            if self.hidden_tubes.get(card.parent).copied().unwrap_or(false) {
                keep_cards[index] = false;
                continue;
            }
            let Some(entry) = overrides.leaf_cluster(card.parent as u32) else {
                continue;
            };
            if entry.hidden {
                keep_cards[index] = false;
                continue;
            }
            let centre = centre_of(card.parent, &sums, &counts);
            let scale = entry.scale;
            let offset = entry.offset_vec();
            if (scale - 1.0).abs() > 1e-5 || offset.length_squared() > 1e-8 {
                card.center = centre + (card.center - centre) * scale + offset;
                card.pivot = centre + (card.pivot - centre) * scale + offset;
                card.length *= scale;
            }
            card_shapes[index] = entry.leaf_shape;
        }
        let mut keep_ribbons = vec![true; self.ribbons.len()];
        for (index, ribbon) in self.ribbons.iter_mut().enumerate() {
            if self
                .hidden_tubes
                .get(ribbon.parent)
                .copied()
                .unwrap_or(false)
            {
                keep_ribbons[index] = false;
                continue;
            }
            let Some(entry) = overrides.leaf_cluster(ribbon.parent as u32) else {
                continue;
            };
            if entry.hidden {
                keep_ribbons[index] = false;
                continue;
            }
            let centre = centre_of(ribbon.parent, &sums, &counts);
            let scale = entry.scale;
            let offset = entry.offset_vec();
            if (scale - 1.0).abs() > 1e-5 || offset.length_squared() > 1e-8 {
                for point in &mut ribbon.spine {
                    *point = centre + (*point - centre) * scale + offset;
                }
                ribbon.pivot = centre + (ribbon.pivot - centre) * scale + offset;
                for width in &mut ribbon.widths {
                    *width *= scale;
                }
            }
        }
        if keep_cards.iter().any(|keep| !*keep) {
            let mut index = 0;
            self.cards.retain(|_| {
                let keep = keep_cards[index];
                index += 1;
                keep
            });
            let mut index = 0;
            card_shapes.retain(|_| {
                let keep = keep_cards[index];
                index += 1;
                keep
            });
        }
        if keep_ribbons.iter().any(|keep| !*keep) {
            let mut index = 0;
            self.ribbons.retain(|_| {
                let keep = keep_ribbons[index];
                index += 1;
                keep
            });
        }
        self.card_shapes = card_shapes;
    }

    fn mesh_with_stats(&self, level: usize, growth: f32) -> (TreeMesh, MeshStats) {
        let level = level.min(3);
        let mut bark = MeshData::default();
        let mut roots = MeshData::default();
        let mut leaves = MeshData::default();
        let mut skeleton = Skeleton::default();
        let mut bark_tube: Vec<u32> = Vec::new();
        let mut leaf_tube: Vec<u32> = Vec::new();
        let mut tube_bones = vec![usize::MAX; self.tubes.len()];
        let side_scale = SIDE_KEEP[level];
        let relief = self.relief.for_level(level);
        let bark_relief = crate::tree::relief::BarkRelief::from_surface(&relief);
        let mut leaf_bend = self.leaf_bend;
        leaf_bend.vein_relief = relief.leaf_vein;

        for (index, tube) in self.tubes.iter().enumerate() {
            if self.hidden_tubes.get(index).copied().unwrap_or(false) {
                continue;
            }
            let sides = ((tube.sides as f32 * side_scale).round() as u32).max(3);
            let first = bark.positions.len();
            bark.push_tube_relief(
                &tube.spine,
                &tube.radii,
                sides,
                tube.cap_start,
                tube.cap_end,
                tube.uv_scale,
                tube.sway,
                &bark_relief,
            );
            if bark.positions.len() > first {
                bark_tube.resize(
                    bark.positions.len(),
                    if tube.parent.is_some() {
                        index as u32
                    } else {
                        u32::MAX
                    },
                );
                let parent = tube
                    .parent
                    .and_then(|parent| tube_bones.get(parent).copied())
                    .filter(|bone| *bone != usize::MAX);
                let bone = skeleton.bones.len();
                skeleton.bones.push(Bone {
                    head: tube.spine[0].to_array(),
                    tail: tube.spine[tube.spine.len() - 1].to_array(),
                    parent,
                    sway_start: tube.sway.start,
                    sway_end: tube.sway.end,
                    phase_start: tube.sway.phase_start,
                    phase_end: tube.sway.phase_end,
                    trunk_response: 1.0,
                });
                skeleton
                    .bark_joints
                    .resize(bark.positions.len(), bone as u32);
                tube_bones[index] = bone;
            }
        }

        // Roots are real bark tubes of the form, with no skeleton bone so a
        // wind-baked glTF keeps them static while bark and leaves move.
        for root in &self.roots {
            let sides = ((root.sides as f32 * side_scale).round() as u32).max(3);
            roots.push_tube(
                &root.spine,
                &root.radii,
                sides,
                false,
                true,
                root.uv_scale,
                Sway {
                    start: root.sway_start,
                    end: root.sway_end,
                    phase_start: root.phase,
                    phase_end: root.phase,
                },
            );
        }

        let leaf_keep = LEAF_KEEP[level];
        let shape = LeafShape::default();
        let mut leaf_index = 0usize;
        for ribbon in &self.ribbons {
            let index = leaf_index;
            leaf_index += 1;
            if ribbon.keep_key >= leaf_keep && index != 0 {
                continue;
            }
            let start = leaves.positions.len();
            leaves.push_ribbon(
                &ribbon.spine,
                &ribbon.widths,
                ribbon.width_axis,
                ribbon.cell,
                ribbon.sway,
                ribbon.pivot,
            );
            if leaves.positions.len() == start {
                continue;
            }
            leaf_tube.resize(
                leaves.positions.len(),
                if self
                    .tubes
                    .get(ribbon.parent)
                    .is_some_and(|tube| tube.parent.is_some())
                {
                    ribbon.parent as u32
                } else {
                    u32::MAX
                },
            );
            for color in &mut leaves.colors[start..] {
                *color = ribbon.tint;
            }
            let bone = tube_bones
                .get(ribbon.parent)
                .copied()
                .filter(|bone| *bone != usize::MAX)
                .unwrap_or(0) as u32;
            skeleton.leaves_joints.resize(leaves.positions.len(), bone);
        }
        for (card_index, card) in self.cards.iter().enumerate() {
            let index = leaf_index;
            leaf_index += 1;
            if card.keep_key >= leaf_keep && index != 0 {
                continue;
            }
            let start = leaves.positions.len();
            let swapped = self.card_shapes.get(card_index).copied().flatten();
            if self.mesh_leaves || swapped.is_some() {
                let spec = match swapped {
                    Some(kind) => self.leaf_spec.clone().with_shape(kind),
                    None => self.leaf_spec.clone(),
                }
                .with_size(
                    card.length * (1.0 + (level as f32) * 0.02),
                    card.width_ratio,
                );
                let (long, short, normal) = crate::tree::leaf::basis(
                    card.normal,
                    card.long_hint,
                    card.angle,
                    card.roll,
                    card.pitch,
                );
                crate::tree::leaf::append_leaf_with(
                    &mut leaves,
                    &spec,
                    card.center,
                    long,
                    short,
                    normal,
                    card.tint,
                    card.sway,
                    card.phase,
                    card.pivot,
                    leaf_bend,
                );
                bake_cell_uv(&mut leaves.uvs[start..], card.cell);
            } else {
                leaves.push_card(
                    card.center,
                    card.normal,
                    card.length * (1.0 + (level as f32) * 0.02),
                    card.width_ratio,
                    card.long_hint,
                    card.angle,
                    card.sway,
                    card.phase,
                    card.pivot,
                    &shape,
                    card.roll,
                    card.pitch,
                );
                if leaves.positions.len() == start {
                    continue;
                }
                for color in &mut leaves.colors[start..] {
                    *color = card.tint;
                }
                bake_cell_uv(&mut leaves.uvs[start..], card.cell);
            }
            if leaves.positions.len() == start {
                continue;
            }
            leaf_tube.resize(
                leaves.positions.len(),
                if self
                    .tubes
                    .get(card.parent)
                    .is_some_and(|tube| tube.parent.is_some())
                {
                    card.parent as u32
                } else {
                    u32::MAX
                },
            );
            let bone = tube_bones
                .get(card.parent)
                .copied()
                .filter(|bone| *bone != usize::MAX)
                .unwrap_or(0) as u32;
            skeleton.leaves_joints.resize(leaves.positions.len(), bone);
        }
        // Fleshy bodies (cactus columns, thick succulent leaves, cattail
        // heads, a moss cushion) are swept tubes in the leaf mesh with their
        // tint in the vertex colours, so they take the leaf material, the
        // season response and the same LOD scaling as the leaves.
        for body in &self.flesh {
            let start = leaves.positions.len();
            let sides = ((body.sides as f32 * side_scale).round() as u32).max(3);
            leaves.push_tube(&body.spine, &body.radii, sides, false, true, 2.0, body.sway);
            if leaves.positions.len() == start {
                continue;
            }
            if leaves.colors.len() < leaves.positions.len() {
                leaves
                    .colors
                    .resize(leaves.positions.len(), [1.0, 1.0, 1.0]);
            }
            for color in &mut leaves.colors[start..] {
                *color = body.tint;
            }
            leaf_tube.resize(leaves.positions.len(), u32::MAX);
            let bone = body
                .parent
                .and_then(|parent| tube_bones.get(parent).copied())
                .filter(|bone| *bone != usize::MAX)
                .unwrap_or(0) as u32;
            skeleton.leaves_joints.resize(leaves.positions.len(), bone);
        }
        // Solid blooms ride in the leaf mesh at every LOD: they are small, and
        // a flower that vanished on a LOD change would pop.
        for bloom in &self.blooms {
            let start = leaves.positions.len();
            crate::tree::flower::append_bloom(&mut leaves, bloom);
            if leaves.positions.len() == start {
                continue;
            }
            bake_cell_uv(&mut leaves.uvs[start..], bloom.cell);
            leaf_tube.resize(leaves.positions.len(), u32::MAX);
            let bone = skeleton.bones.len().min(1) as u32;
            skeleton.leaves_joints.resize(leaves.positions.len(), bone);
        }

        let mut bounds = Bounds::from_meshes(&[&bark, &roots, &leaves]);
        bark.fill_trunk_weights(&bounds);
        leaves.fill_trunk_weights(&bounds);
        if roots.positions.len() > roots.trunk.len() {
            roots.trunk.resize(roots.positions.len(), 0.0);
        }
        roots.trunk.fill(0.0);

        let growth = growth.clamp(0.0, 1.0);
        if growth < 0.999 {
            let height_scale = 0.3 + 0.7 * growth;
            let width_scale = 0.45 + 0.55 * growth;
            for mesh in [&mut bark, &mut roots, &mut leaves] {
                for index in 0..mesh.positions.len() {
                    let p = Vec3::from_array(mesh.positions[index]);
                    mesh.positions[index] =
                        Vec3::new(p.x * width_scale, p.y * height_scale, p.z * width_scale)
                            .to_array();
                    if let Some(pivot) = mesh.pivots.get_mut(index) {
                        let q = Vec3::from_array(*pivot);
                        *pivot =
                            Vec3::new(q.x * width_scale, q.y * height_scale, q.z * width_scale)
                                .to_array();
                    }
                }
            }
            for bone in &mut skeleton.bones {
                let head = Vec3::from_array(bone.head);
                let tail = Vec3::from_array(bone.tail);
                bone.head = Vec3::new(
                    head.x * width_scale,
                    head.y * height_scale,
                    head.z * width_scale,
                )
                .to_array();
                bone.tail = Vec3::new(
                    tail.x * width_scale,
                    tail.y * height_scale,
                    tail.z * width_scale,
                )
                .to_array();
            }
            bounds = Bounds::from_meshes(&[&bark, &roots, &leaves]);
            bark.fill_trunk_weights(&bounds);
            leaves.fill_trunk_weights(&bounds);
        }

        // Canopy shade for form-built plants: a leaf low on the plant sits in
        // the shade of the crown above it, and a leaf at the top catches the
        // full sun. The leaf shader reads this as the canopy depth (darker,
        // deeper leaves at the foot, younger lighter ones at the tips). Petals
        // keep their negative petal flag.
        if leaves.shade.len() == leaves.positions.len() {
            let mut lo = f32::INFINITY;
            let mut hi = f32::NEG_INFINITY;
            for (index, shade) in leaves.shade.iter().enumerate() {
                if *shade >= 0.0 {
                    let y = leaves.positions[index][1];
                    lo = lo.min(y);
                    hi = hi.max(y);
                }
            }
            let span = (hi - lo).max(0.05);
            for index in 0..leaves.positions.len() {
                if leaves.shade[index] < 0.0 {
                    continue;
                }
                let f = ((leaves.positions[index][1] - lo) / span).clamp(0.0, 1.0);
                leaves.shade[index] = 0.50 + 0.50 * f.sqrt();
            }
        }

        let stats = MeshStats {
            branch_tris: bark.triangle_count(),
            cap_tris: 0,
            frond_tris: 0,
            leaf_tris: leaves.triangle_count(),
            root_tris: roots.triangle_count(),
            bones: skeleton.bones.len(),
        };
        (
            TreeMesh {
                bark,
                roots,
                leaves,
                bounds,
                skeleton,
                bark_tube,
                leaf_tube,
            },
            stats,
        )
    }
}

/// Build the morphology-neutral plant graph for a non-tree form from its
/// structure (tubes, ribbons, cards, blooms and roots), never from its mesh.
pub fn plant_graph_for(params: &TreeParams, growth: f32) -> crate::tree::plant_graph::PlantGraph {
    let params = params.clamped();
    let mut rng = Rng::new(params.seed);
    let structure = build_struct(&params, &mut rng);
    graph_from_structure(&params, &structure, growth)
}

fn project_t(spine: &[Vec3], point: Vec3) -> f32 {
    if spine.len() < 2 {
        return 0.5;
    }
    let mut best = (0.5f32, f32::INFINITY);
    let mut total = 0.0f32;
    let mut lengths = Vec::with_capacity(spine.len() - 1);
    for pair in spine.windows(2) {
        let length = pair[0].distance(pair[1]);
        lengths.push(length);
        total += length;
    }
    let total = total.max(1e-6);
    let mut walked = 0.0f32;
    for (index, pair) in spine.windows(2).enumerate() {
        let segment = pair[1] - pair[0];
        let len_sq = segment.length_squared().max(1e-10);
        let local = ((point - pair[0]).dot(segment) / len_sq).clamp(0.0, 1.0);
        let nearest = pair[0] + segment * local;
        let distance = nearest.distance_squared(point);
        if distance < best.1 {
            best = ((walked + lengths[index] * local) / total, distance);
        }
        walked += lengths[index];
    }
    best.0.clamp(0.0, 1.0)
}

fn graph_from_structure(
    params: &TreeParams,
    structure: &FormStructure,
    growth: f32,
) -> crate::tree::plant_graph::PlantGraph {
    use crate::tree::organs::OrganKind;
    use crate::tree::plant_graph::{AxisKind, AxisSeed, OrganSeed, PlantGraph, growth_state_for};
    let mut tube_map: Vec<Option<usize>> = vec![None; structure.tubes.len()];
    let mut axes = Vec::new();
    for (index, tube) in structure.tubes.iter().enumerate() {
        if structure.hidden_tubes.get(index).copied().unwrap_or(false) || tube.spine.is_empty() {
            continue;
        }
        let parent = tube
            .parent
            .and_then(|parent| tube_map.get(parent).copied().flatten());
        tube_map[index] = Some(axes.len());
        let kind = match structure.form {
            PlantForm::Palm => {
                if index < structure.main_tubes {
                    AxisKind::Trunk
                } else {
                    AxisKind::Frond
                }
            }
            PlantForm::Fern => AxisKind::Frond,
            PlantForm::Tree => {
                if tube.parent.is_none() {
                    AxisKind::Trunk
                } else {
                    AxisKind::Branch
                }
            }
            PlantForm::Rhizome => {
                if index < structure.main_tubes {
                    AxisKind::Runner
                } else {
                    AxisKind::Stem
                }
            }
            PlantForm::Bush
            | PlantForm::Shrub
            | PlantForm::Climber
            | PlantForm::Herb
            | PlantForm::Vine
            | PlantForm::Rosette
            | PlantForm::Succulent
            | PlantForm::Aquatic => {
                if index < structure.main_tubes {
                    AxisKind::Stem
                } else {
                    AxisKind::Branch
                }
            }
            PlantForm::Grass | PlantForm::Ground | PlantForm::Flower | PlantForm::Colony => {
                AxisKind::Stem
            }
        };
        axes.push(AxisSeed {
            kind,
            level: if parent.is_some() { 1 } else { 0 },
            parent,
            spine: tube.spine.clone(),
            radii: tube.radii.clone(),
        });
    }
    // Fleshy bodies are axes too: a cactus column, a thick leaf or a cattail
    // head carries limbs, organs and traits just like a bark tube.
    for body in &structure.flesh {
        if body.spine.len() < 2 {
            continue;
        }
        let parent = body
            .parent
            .and_then(|parent| tube_map.get(parent).copied().flatten());
        let kind = match structure.form {
            PlantForm::Aquatic if body.parent.is_some() => AxisKind::Blade,
            _ if parent.is_some() => AxisKind::Branch,
            _ => AxisKind::Stem,
        };
        axes.push(AxisSeed {
            kind,
            level: if parent.is_some() { 1 } else { 0 },
            parent,
            spine: body.spine.clone(),
            radii: body.radii.clone(),
        });
    }
    for root in &structure.roots {
        if root.spine.is_empty() {
            continue;
        }
        axes.push(AxisSeed {
            kind: AxisKind::Root,
            level: 0,
            parent: None,
            spine: root.spine.clone(),
            radii: root.radii.clone(),
        });
    }
    let mut organ_seeds = Vec::new();
    for ribbon in &structure.ribbons {
        let Some(axis) = tube_map.get(ribbon.parent).copied().flatten() else {
            continue;
        };
        let center = ribbon
            .spine
            .get(ribbon.spine.len() / 2)
            .copied()
            .unwrap_or(Vec3::ZERO);
        let (t, _) = {
            let parent_spine = &axes[axis].spine;
            (project_t(parent_spine, center), center)
        };
        let length: f32 = ribbon
            .spine
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum();
        let width = ribbon.widths.iter().copied().fold(0.0f32, f32::max);
        let direction = ribbon
            .spine
            .windows(2)
            .next()
            .map(|pair| pair[1] - pair[0])
            .unwrap_or(Vec3::Y);
        let (kind, module) = match structure.form {
            PlantForm::Grass => (OrganKind::GrassBlade, "blade.grass"),
            PlantForm::Fern | PlantForm::Palm => (OrganKind::Frond, "frond.pinnate"),
            PlantForm::Colony => (OrganKind::Scale, "scale.overlapping"),
            PlantForm::Herb
            | PlantForm::Rosette
            | PlantForm::Succulent
            | PlantForm::Vine
            | PlantForm::Rhizome
            | PlantForm::Aquatic
            | PlantForm::Climber => (OrganKind::SimpleLeaf, "leaf.simple"),
            _ => {
                if params.leaf_shape_kind == LeafShapeKind::Needle {
                    (OrganKind::Needle, "needle.fascicle")
                } else {
                    (OrganKind::SimpleLeaf, "leaf.simple")
                }
            }
        };
        organ_seeds.push(OrganSeed {
            kind,
            module: module.to_owned(),
            axis,
            t,
            position: center,
            direction,
            size: length.max(0.01),
            width: width.max(0.002),
            material_slot: "leaf".to_owned(),
            color: Some(ribbon.tint),
        });
    }
    for card in &structure.cards {
        let Some(axis) = tube_map.get(card.parent).copied().flatten() else {
            continue;
        };
        let t = project_t(&axes[axis].spine, card.center);
        let (kind, module) = if structure.form == PlantForm::Colony {
            (OrganKind::Scale, "scale.overlapping")
        } else if structure.form == PlantForm::Succulent {
            (OrganKind::SimpleLeaf, "leaf.simple")
        } else if params.leaf_shape_kind == LeafShapeKind::Needle {
            (OrganKind::Needle, "needle.fascicle")
        } else if params.leaf_shape_kind == LeafShapeKind::Frond {
            (OrganKind::Frond, "frond.pinnate")
        } else {
            (OrganKind::SimpleLeaf, "leaf.simple")
        };
        let direction = card.long_hint.try_normalize().unwrap_or(card.normal);
        organ_seeds.push(OrganSeed {
            kind,
            module: module.to_owned(),
            axis,
            t,
            position: card.center,
            direction,
            size: card.length.max(0.01),
            width: (card.length * card.width_ratio).max(0.002),
            material_slot: "leaf".to_owned(),
            color: Some(card.tint),
        });
    }
    for bloom in &structure.blooms {
        let mut best = (0usize, 0.5f32, f32::INFINITY);
        for (axis_index, axis) in axes.iter().enumerate() {
            if axis.spine.is_empty() {
                continue;
            }
            for step in 0..=8 {
                let t = step as f32 / 8.0;
                let scaled = t * (axis.spine.len() - 1) as f32;
                let low = scaled.floor() as usize;
                let high = (low + 1).min(axis.spine.len() - 1);
                let position = axis.spine[low].lerp(axis.spine[high], scaled - low as f32);
                let distance = position.distance_squared(bloom.center);
                if distance < best.2 {
                    best = (axis_index, t, distance);
                }
            }
        }
        if axes.is_empty() {
            continue;
        }
        organ_seeds.push(OrganSeed {
            kind: OrganKind::Flower,
            module: "flower.radial".to_owned(),
            axis: best.0,
            t: best.1,
            position: bloom.center,
            direction: bloom.normal,
            size: (bloom.size * 2.0).max(0.01),
            width: bloom.size.max(0.005),
            material_slot: "petal".to_owned(),
            color: Some(bloom.petal_tint),
        });
    }
    let engine = crate::tree::plant_graph::GraphEngine::for_form(params.form);
    PlantGraph::from_seeds(
        engine,
        params.form,
        params,
        growth_state_for(params, growth),
        &axes,
        &organ_seeds,
    )
}

/// Append the graph's extra organ-module geometry to a form mesh.
fn append_extra_organs(
    mesh: &mut crate::mesh::TreeMesh,
    params: &TreeParams,
    structure: &FormStructure,
    growth: f32,
    level: usize,
) {
    if params.organs.is_empty() {
        return;
    }
    let graph = graph_from_structure(params, structure, growth);
    graph.append_organ_meshes_grown(&mut mesh.leaves, level, growth);
}

/// One level of a plant form. Level 0 is the full plant.
pub fn generate_level(params: &TreeParams, level: usize, growth: f32) -> TreeMesh {
    let relief = crate::tree::relief::SurfaceRelief::from_params(params);
    generate_level_with_relief(params, level, growth, relief)
}

/// One level of a plant form with explicit surface relief settings (the
/// caller has the bark material, so the bark pattern matches the shader).
pub fn generate_level_with_relief(
    params: &TreeParams,
    level: usize,
    growth: f32,
    relief: crate::tree::relief::SurfaceRelief,
) -> TreeMesh {
    let params = params.clamped();
    let mut rng = Rng::new(params.seed);
    let structure = build_struct_with_relief(&params, &mut rng, relief);
    let mut mesh = structure.mesh_with_stats(level, growth).0;
    append_extra_organs(&mut mesh, &params, &structure, growth, level);
    crate::tree::sculpt::apply(&mut mesh, &params.sculpt);
    mesh
}

/// Up to four levels of detail of a plant form, LOD0 first.
pub fn generate_lods(params: &TreeParams, count: u32, growth: f32) -> Vec<TreeMesh> {
    let params = params.clamped();
    let mut rng = Rng::new(params.seed);
    let structure = build_struct(&params, &mut rng);
    let count = count.clamp(1, 4);
    (0..count)
        .map(|level| {
            let mut mesh = structure.mesh_with_stats(level as usize, growth).0;
            append_extra_organs(&mut mesh, &params, &structure, growth, level as usize);
            crate::tree::sculpt::apply(&mut mesh, &params.sculpt);
            mesh
        })
        .collect()
}

/// The three game export LODs for a plant form.
pub fn generate_game_lods(params: &TreeParams, growth: f32, drop: f32) -> Vec<TreeMesh> {
    let params = params.clamped();
    let mut rng = Rng::new(params.seed);
    let structure = build_struct(&params, &mut rng);
    let drop = if drop.is_finite() {
        drop.clamp(0.0, 1.0)
    } else {
        0.0
    };
    (0..3)
        .map(|level| {
            let level = if level == 0 {
                0
            } else if level == 1 {
                if drop > 0.6 { 2 } else { 1 }
            } else {
                3
            };
            let mut mesh = structure.mesh_with_stats(level, growth).0;
            append_extra_organs(&mut mesh, &params, &structure, growth, level);
            crate::tree::sculpt::apply(&mut mesh, &params.sculpt);
            mesh
        })
        .collect()
}

/// Exact triangle counts of one LOD of a plant form.
pub fn mesh_stats(params: &TreeParams, growth: f32, level: usize) -> MeshStats {
    let params = params.clamped();
    let mut rng = Rng::new(params.seed);
    let structure = build_struct(&params, &mut rng);
    structure.mesh_with_stats(level, growth).1
}

/// Branch and leaf counts plus the size of a plant form at one growth value.
pub fn growth_stats(params: &TreeParams, growth: f32) -> GrowthStats {
    let params = params.clamped();
    let mut rng = Rng::new(params.seed);
    let structure = build_struct(&params, &mut rng);
    let (mesh, stats) = structure.mesh_with_stats(0, growth);
    let size = mesh.bounds.size();
    GrowthStats {
        branches: stats.bones,
        leaves: structure.ribbons.len() + structure.cards.len(),
        height: size.y,
        crown: size.x.max(size.z),
    }
}

/// The read-only node graph of a plant form.
pub fn node_graph(params: &TreeParams, growth: f32) -> NodeGraph {
    let params = params.clamped();
    let mut rng = Rng::new(params.seed);
    let structure = build_struct(&params, &mut rng);
    let mut nodes = Vec::new();
    let mut links = Vec::new();
    let leaf_count = structure.ribbons.len() + structure.cards.len();
    match structure.form {
        PlantForm::Tree => {}
        PlantForm::Grass => {
            nodes.push(GraphNode {
                kind: GraphKind::Trunk,
                title: "Base".to_owned(),
                detail: format!("{} sheaths", structure.main_tubes),
                column: 0,
                row: 0,
            });
            nodes.push(GraphNode {
                kind: GraphKind::Fronds,
                title: "Blades".to_owned(),
                detail: format!("{} blades", structure.ribbons.len()),
                column: 1,
                row: 0,
            });
            links.push((0, 1));
        }
        PlantForm::Fern => {
            nodes.push(GraphNode {
                kind: GraphKind::Trunk,
                title: "Root".to_owned(),
                detail: "1 root".to_owned(),
                column: 0,
                row: 0,
            });
            nodes.push(GraphNode {
                kind: GraphKind::Branch,
                title: "Fronds".to_owned(),
                detail: format!("{} fronds", structure.tubes.len()),
                column: 1,
                row: 0,
            });
            nodes.push(GraphNode {
                kind: GraphKind::Fronds,
                title: "Leaflets".to_owned(),
                detail: format!("{} cards", leaf_count),
                column: 2,
                row: 0,
            });
            links.extend_from_slice(&[(0, 1), (1, 2)]);
        }
        PlantForm::Bush => {
            nodes.push(GraphNode {
                kind: GraphKind::Trunk,
                title: "Stems".to_owned(),
                detail: format!("{} stems", structure.main_tubes),
                column: 0,
                row: 0,
            });
            nodes.push(GraphNode {
                kind: GraphKind::Fronds,
                title: "Leaves".to_owned(),
                detail: format!("{} cards", leaf_count),
                column: 1,
                row: 0,
            });
            links.push((0, 1));
        }
        PlantForm::Palm => {
            nodes.push(GraphNode {
                kind: GraphKind::Trunk,
                title: "Trunk".to_owned(),
                detail: format!("1 trunk, {} rings", structure.tubes.len().saturating_sub(1)),
                column: 0,
                row: 0,
            });
            nodes.push(GraphNode {
                kind: GraphKind::Branch,
                title: "Fronds".to_owned(),
                detail: format!("{} fronds", structure.tubes.len().saturating_sub(1)),
                column: 1,
                row: 0,
            });
            nodes.push(GraphNode {
                kind: GraphKind::Fronds,
                title: "Leaflets".to_owned(),
                detail: format!("{} cards", leaf_count),
                column: 2,
                row: 0,
            });
            links.extend_from_slice(&[(0, 1), (1, 2)]);
        }
        PlantForm::Shrub => {
            nodes.push(GraphNode {
                kind: GraphKind::Trunk,
                title: "Stems".to_owned(),
                detail: format!("{} stems", structure.main_tubes),
                column: 0,
                row: 0,
            });
            nodes.push(GraphNode {
                kind: GraphKind::Branch,
                title: "Twigs".to_owned(),
                detail: format!(
                    "{} twigs",
                    structure.tubes.len().saturating_sub(structure.main_tubes)
                ),
                column: 1,
                row: 0,
            });
            nodes.push(GraphNode {
                kind: GraphKind::Fronds,
                title: "Leaves".to_owned(),
                detail: format!("{} cards", leaf_count),
                column: 2,
                row: 0,
            });
            links.extend_from_slice(&[(0, 1), (1, 2)]);
        }
        PlantForm::Ground => {
            nodes.push(GraphNode {
                kind: GraphKind::Trunk,
                title: "Rosette".to_owned(),
                detail: format!("{} leaves", structure.ribbons.len()),
                column: 0,
                row: 0,
            });
            nodes.push(GraphNode {
                kind: GraphKind::Fronds,
                title: "Flowers".to_owned(),
                detail: format!(
                    "{} stalks, {} cards",
                    structure.tubes.len().saturating_sub(1),
                    leaf_count.saturating_sub(structure.ribbons.len())
                ),
                column: 1,
                row: 0,
            });
            links.push((0, 1));
        }
        PlantForm::Flower => {
            nodes.push(GraphNode {
                kind: GraphKind::Trunk,
                title: "Stem".to_owned(),
                detail: "1 flower stem".to_owned(),
                column: 0,
                row: 0,
            });
            nodes.push(GraphNode {
                kind: GraphKind::Fronds,
                title: "Leaves".to_owned(),
                detail: format!("{} ribbons", structure.ribbons.len()),
                column: 1,
                row: 0,
            });
            nodes.push(GraphNode {
                kind: GraphKind::Branch,
                title: "Flowers".to_owned(),
                detail: format!(
                    "{} cards",
                    leaf_count.saturating_sub(structure.ribbons.len())
                ),
                column: 2,
                row: 0,
            });
            links.extend_from_slice(&[(0, 1), (0, 2)]);
        }
        PlantForm::Climber => {
            nodes.push(GraphNode {
                kind: GraphKind::Trunk,
                title: "Vines".to_owned(),
                detail: format!("{} twining stems", structure.main_tubes),
                column: 0,
                row: 0,
            });
            nodes.push(GraphNode {
                kind: GraphKind::Branch,
                title: "Shoots".to_owned(),
                detail: format!(
                    "{} shoots",
                    structure.tubes.len().saturating_sub(structure.main_tubes)
                ),
                column: 1,
                row: 0,
            });
            nodes.push(GraphNode {
                kind: GraphKind::Fronds,
                title: "Leaves".to_owned(),
                detail: format!("{} leaves", leaf_count),
                column: 2,
                row: 0,
            });
            links.extend_from_slice(&[(0, 1), (1, 2)]);
        }
        PlantForm::Herb
        | PlantForm::Rosette
        | PlantForm::Succulent
        | PlantForm::Vine
        | PlantForm::Rhizome
        | PlantForm::Aquatic
        | PlantForm::Colony => {
            nodes.push(GraphNode {
                kind: GraphKind::Trunk,
                title: "Base".to_owned(),
                detail: format!(
                    "{} leading axes, {} fleshy bodies",
                    structure.main_tubes.max(1),
                    structure.flesh.len()
                ),
                column: 0,
                row: 0,
            });
            nodes.push(GraphNode {
                kind: GraphKind::Fronds,
                title: "Organs".to_owned(),
                detail: format!(
                    "{} tubes, {} leaves, {} blooms",
                    structure.tubes.len(),
                    leaf_count,
                    structure.blooms.len()
                ),
                column: 1,
                row: 0,
            });
            links.push((0, 1));
        }
    }
    let _ = growth;
    NodeGraph { nodes, links }
}
