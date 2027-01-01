//! Real leaf meshes built from a small shape library.
//!
//! A leaf is a closed surface when it has thickness, and a single surface when
//! it is flat. The stem is a small closed box, so a solid leaf is a closed mesh
//! even with a stem. The same seed gives the same variation.

use crate::mesh::{MeshData, rotate_axis, safe_normalize};
use crate::model::{LeafForm, LeafShapeKind};
use crate::tree::leaf_shape::CustomLeafShape;
use glam::Vec3;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

thread_local! {
    /// One unit-sized leaf mesh per outline and finish. Every leaf of a crown
    /// is the same shape at a different size, so the outline, triangulation
    /// and normals are built once and only scaled per leaf. A drawn outline
    /// keys on a hash of its points, so editing it builds a fresh mesh.
    static LEAF_MESH_CACHE: RefCell<HashMap<LeafCacheKey, MeshData>> =
        RefCell::new(HashMap::new());
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum LeafCacheKey {
    Builtin {
        kind: u8,
        form: u8,
        fold: u32,
        thickness: u32,
        stem: u32,
        aspect: u32,
    },
    Custom {
        hash: u64,
        form: u8,
        fold: u32,
        thickness: u32,
        stem: u32,
        aspect: u32,
    },
}

/// FNV-1a over a drawn outline's points and smoothing flag.
fn custom_outline_hash(custom: &CustomLeafShape) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut mix = |value: u64| {
        hash ^= value;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    mix(custom.points.len() as u64);
    mix(u64::from(custom.smooth));
    for point in &custom.points {
        mix(u64::from(point[0].to_bits()));
        mix(u64::from(point[1].to_bits()));
    }
    hash
}

/// The leaf mesh at unit length, cached by outline and finish. Scale the
/// result by the leaf length to get the real mesh.
fn unit_leaf_mesh(spec: &LeafSpec) -> MeshData {
    let length = spec.length.max(1e-6);
    let aspect = (spec.width / length).clamp(0.01, 1.0);
    let key = match spec.custom.as_deref().filter(|custom| custom.is_usable()) {
        Some(custom) => LeafCacheKey::Custom {
            hash: custom_outline_hash(custom),
            form: spec.form as u8,
            fold: spec.fold_degrees.to_bits(),
            thickness: spec.thickness.to_bits(),
            stem: spec.stem.to_bits(),
            aspect: aspect.to_bits(),
        },
        None => LeafCacheKey::Builtin {
            kind: spec.kind as u8,
            form: spec.form as u8,
            fold: spec.fold_degrees.to_bits(),
            thickness: spec.thickness.to_bits(),
            stem: spec.stem.to_bits(),
            aspect: aspect.to_bits(),
        },
    };
    LEAF_MESH_CACHE.with(|cache| {
        if let Some(mesh) = cache.borrow().get(&key) {
            return mesh.clone();
        }
        let unit = LeafSpec {
            length: 1.0,
            width: aspect,
            ..spec.clone()
        };
        let mesh = leaf_mesh(&unit);
        cache.borrow_mut().insert(key, mesh.clone());
        mesh
    })
}

/// Everything one leaf mesh needs, in metres and degrees.
#[derive(Clone, Debug, PartialEq)]
pub struct LeafSpec {
    pub kind: LeafShapeKind,
    pub form: LeafForm,
    /// Tip-to-base length, in metres.
    pub length: f32,
    /// Widest part of the leaf, in metres.
    pub width: f32,
    /// Fold along the midrib, in degrees. Only the Folded form uses it.
    pub fold_degrees: f32,
    /// Front-to-back thickness, in metres. 0 writes one surface.
    pub thickness: f32,
    /// Stem length as a fraction of the leaf length. 0 writes no stem.
    pub stem: f32,
    /// A drawn outline from the leaf-mesh editor. When present and usable it
    /// replaces the built-in silhouette; `kind` stays the species shape so
    /// removing the custom leaf returns to it.
    pub custom: Option<Arc<CustomLeafShape>>,
}

impl LeafSpec {
    /// The same leaf in another built-in outline. A hand-placed leaf-cluster
    /// override uses this to swap the leaf mesh; it drops a custom outline so
    /// the swapped shape is the one that shows.
    pub fn with_shape(mut self, kind: LeafShapeKind) -> Self {
        self.kind = kind;
        self.custom = None;
        self
    }

    /// The same shape at another size. `width_ratio` is width / length.
    pub fn with_size(mut self, length: f32, width_ratio: f32) -> Self {
        self.length = length;
        self.width = length * width_ratio.clamp(0.01, 1.0);
        self
    }

    /// True when a usable drawn outline replaces the built-in shape.
    pub fn has_custom_shape(&self) -> bool {
        self.custom
            .as_deref()
            .is_some_and(CustomLeafShape::is_usable)
    }

    /// The outline points the mesh is built from: the drawn outline when it
    /// is usable, otherwise the built-in shape.
    pub fn outline_points(&self) -> Vec<[f32; 2]> {
        match self.custom.as_deref().filter(|custom| custom.is_usable()) {
            Some(custom) => custom.outline(),
            None => outline(self.kind),
        }
    }

    /// Triangles one leaf mesh writes. The generator and the panel both use
    /// this, so the counts always match the mesh.
    pub fn triangles(&self) -> usize {
        if self.is_frond() {
            return frond_counts().0;
        }
        let points = self.outline_points().len();
        let solid = self.thickness > 1e-5;
        let mut count = points.saturating_sub(2);
        if solid {
            count *= 2;
            count += points * 2;
        }
        if self.stem > 0.0 {
            count += 12;
        }
        count
    }

    /// Vertices one leaf mesh writes.
    pub fn vertices(&self) -> usize {
        if self.is_frond() {
            return frond_counts().1;
        }
        let points = self.outline_points().len();
        let solid = self.thickness > 1e-5;
        let mut count = points;
        if solid {
            count += points;
        }
        if self.stem > 0.0 {
            count += 8;
        }
        count
    }

    /// True when the leaf is the compound fern frond mesh: the Frond shape
    /// with no drawn outline replacing it.
    pub fn is_frond(&self) -> bool {
        self.kind == LeafShapeKind::Frond && !self.has_custom_shape()
    }
}

/// A seeded per-leaf variation. Angles are radians; the tint multiplies the
/// leaf material colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafVariation {
    pub roll: f32,
    pub pitch: f32,
    pub scale: f32,
    pub tint: [f32; 3],
}

impl LeafVariation {
    /// Draw one variation from `seed`. Every amount is the half-range: a roll
    /// amount of 30 gives -30..30 degrees, and a scale amount of 0.2 gives
    /// 0.8..1.2.
    pub fn from_seed(
        seed: u64,
        roll_degrees: f32,
        pitch_degrees: f32,
        scale_amount: f32,
        tint_amount: f32,
    ) -> Self {
        let mut state = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let roll = range(&mut state, -roll_degrees.abs(), roll_degrees.abs()).to_radians();
        let pitch = range(&mut state, -pitch_degrees.abs(), pitch_degrees.abs()).to_radians();
        let scale = 1.0 + range(&mut state, -scale_amount.abs(), scale_amount.abs());
        let tint = [
            1.0 + range(&mut state, -tint_amount.abs(), tint_amount.abs()) * 0.8,
            1.0 + range(&mut state, -tint_amount.abs(), tint_amount.abs()),
            1.0 + range(&mut state, -tint_amount.abs(), tint_amount.abs()) * 0.6,
        ];
        Self {
            roll,
            pitch,
            scale,
            tint,
        }
    }
}

/// The outline of one shape, in normalized leaf space: x is width (-0.5..0.5)
/// and y is length (-0.5..0.5). The points run around the leaf once.
pub fn outline(kind: LeafShapeKind) -> Vec<[f32; 2]> {
    let right: Vec<[f32; 2]> = match kind {
        LeafShapeKind::Oval => {
            let steps = 12;
            (0..=steps)
                .map(|index| {
                    let t = index as f32 / steps as f32;
                    let x = 0.5 * (std::f32::consts::PI * t).sin().max(0.0).powf(0.85);
                    [x, -0.5 + t]
                })
                .collect()
        }
        LeafShapeKind::Heart => vec![
            [0.0, -0.38],
            [0.18, -0.48],
            [0.36, -0.38],
            [0.48, -0.18],
            [0.50, 0.04],
            [0.42, 0.22],
            [0.26, 0.38],
            [0.10, 0.48],
            [0.0, 0.5],
        ],
        LeafShapeKind::Maple => vec![
            [0.0, -0.5],
            [0.10, -0.34],
            [0.30, -0.40],
            [0.24, -0.20],
            [0.48, -0.12],
            [0.30, 0.02],
            [0.44, 0.22],
            [0.20, 0.18],
            [0.08, 0.46],
            [0.0, 0.5],
        ],
        LeafShapeKind::Needle => vec![
            [0.0, -0.5],
            [0.05, -0.38],
            [0.07, -0.10],
            [0.06, 0.20],
            [0.03, 0.42],
            [0.0, 0.5],
        ],
        LeafShapeKind::Fan => vec![
            [0.0, -0.5],
            [0.05, -0.34],
            [0.18, -0.16],
            [0.36, 0.02],
            [0.52, 0.22],
            [0.48, 0.40],
            [0.32, 0.34],
            [0.20, 0.46],
            [0.08, 0.36],
            [0.0, 0.5],
        ],
        // A compact lobed oak blade: base, lower lobe, sinus, broad middle
        // lobe, sinus, upper lobe, tip. The mirror makes 12 outline points, so
        // each flat leaf is 10 triangles.
        LeafShapeKind::Oak => vec![
            [0.0, -0.5],
            [0.28, -0.40],
            [0.13, -0.23],
            [0.50, -0.02],
            [0.14, 0.18],
            [0.31, 0.34],
            [0.0, 0.5],
        ],
        // A long pointed lance blade: widest below the middle, drawn out to a
        // fine tip. Olive, willow and bamboo leaves use it.
        LeafShapeKind::Lance => vec![
            [0.0, -0.5],
            [0.16, -0.38],
            [0.24, -0.16],
            [0.20, 0.10],
            [0.11, 0.32],
            [0.0, 0.5],
        ],
        // A broad blade with a toothed edge: elm and bramble leaves use it.
        LeafShapeKind::Sawtooth => vec![
            [0.0, -0.5],
            [0.24, -0.44],
            [0.18, -0.34],
            [0.40, -0.26],
            [0.30, -0.16],
            [0.50, -0.04],
            [0.36, 0.06],
            [0.46, 0.20],
            [0.28, 0.22],
            [0.22, 0.38],
            [0.10, 0.36],
            [0.0, 0.5],
        ],
        // A broad tropical blade: wide belly, wavy edge and a drawn-out tip.
        // Banana, calathea and elephant ear leaves use it.
        LeafShapeKind::Broad => vec![
            [0.0, -0.5],
            [0.12, -0.44],
            [0.30, -0.40],
            [0.42, -0.33],
            [0.48, -0.24],
            [0.44, -0.14],
            [0.50, -0.05],
            [0.46, 0.06],
            [0.48, 0.16],
            [0.38, 0.25],
            [0.26, 0.32],
            [0.12, 0.41],
            [0.0, 0.5],
        ],
        // A split monstera blade: deep notches cut from both edges toward the
        // midrib, so the outline zigzags in and out on the way to the tip.
        LeafShapeKind::Split => vec![
            [0.0, -0.5],
            [0.20, -0.46],
            [0.44, -0.42],
            [0.20, -0.32],
            [0.50, -0.24],
            [0.18, -0.13],
            [0.50, -0.04],
            [0.17, 0.08],
            [0.46, 0.18],
            [0.16, 0.26],
            [0.34, 0.36],
            [0.12, 0.35],
            [0.0, 0.5],
        ],
        // A long palm blade: parallel sides, strong midrib line and a split,
        // notched tip.
        LeafShapeKind::Palm => vec![
            [0.0, -0.5],
            [0.16, -0.47],
            [0.34, -0.42],
            [0.42, -0.32],
            [0.40, -0.14],
            [0.40, 0.06],
            [0.36, 0.24],
            [0.26, 0.38],
            [0.16, 0.34],
            [0.12, 0.46],
            [0.0, 0.5],
        ],
        // The frond is built as its own compound mesh in `leaf_mesh`; this
        // outline is only used when a drawn outline replaces it.
        LeafShapeKind::Frond => vec![
            [0.0, -0.5],
            [0.10, -0.38],
            [0.30, -0.24],
            [0.46, -0.08],
            [0.34, 0.06],
            [0.42, 0.22],
            [0.22, 0.30],
            [0.10, 0.44],
            [0.0, 0.5],
        ],
    };
    let mut points = right.clone();
    for point in right
        .iter()
        .rev()
        .skip(1)
        .take(right.len().saturating_sub(2))
    {
        points.push([-point[0], point[1]]);
    }
    points
}

/// One leaf mesh in local space: x is width, y is length and z is the normal.
/// The mesh is centred on the leaf, with the stem below the base.
pub fn leaf_mesh(spec: &LeafSpec) -> MeshData {
    if spec.is_frond() {
        return frond_mesh(spec);
    }
    let points = spec.outline_points();
    // The blade keeps its ear-clipped outline, so scaling a branch never
    // changes the triangle count; the per-leaf bend comes from the vertex
    // displacement and the exact slope normal in `append_leaf`.
    let blade = points.clone();
    let triangles = triangulate(&points);
    let solid = spec.thickness > 1e-5;
    let half_thickness = spec.thickness.max(0.0) * 0.5;
    let fold = if spec.form == LeafForm::Folded {
        spec.fold_degrees.clamp(-80.0, 80.0).to_radians() * 0.5
    } else {
        0.0
    };
    let fold_slope = fold.tan();
    let mut mesh = MeshData::default();
    let mut front = Vec::with_capacity(blade.len());
    let mut back = Vec::with_capacity(blade.len());

    for point in &blade {
        let x = point[0] * spec.width;
        let y = point[1] * spec.length;
        let z = x.abs() * fold_slope;
        front.push(push_raw(
            &mut mesh,
            Vec3::new(x, y, z + half_thickness),
            [point[0] + 0.5, point[1] + 0.5],
        ));
    }
    if solid {
        for point in &blade {
            let x = point[0] * spec.width;
            let y = point[1] * spec.length;
            let z = x.abs() * fold_slope;
            back.push(push_raw(
                &mut mesh,
                Vec3::new(x, y, z - half_thickness),
                [point[0] + 0.5, point[1] + 0.5],
            ));
        }
    }

    for triangle in &triangles {
        mesh.indices.extend_from_slice(&[
            front[triangle[0]],
            front[triangle[1]],
            front[triangle[2]],
        ]);
    }
    if solid {
        for triangle in &triangles {
            mesh.indices.extend_from_slice(&[
                back[triangle[2]],
                back[triangle[1]],
                back[triangle[0]],
            ]);
        }
        for index in 0..points.len() {
            let next = (index + 1) % points.len();
            mesh.indices.extend_from_slice(&[
                front[index],
                back[index],
                back[next],
                front[index],
                back[next],
                front[next],
            ]);
        }
    }
    if spec.stem > 0.0 {
        push_stem(&mut mesh, spec);
    }
    compute_normals(&mut mesh);
    mesh
}

/// Pinna pairs along one fern frond, on each side of the midrib.
pub const FROND_PAIRS: usize = 10;
/// Segments along the frond midrib strip.
const FROND_RACHIS_SEGMENTS: usize = 8;

/// Triangles and vertices one fern frond mesh writes: a rachis strip, two
/// folded pinnae per pair and one terminal leaflet.
const fn frond_counts() -> (usize, usize) {
    let triangles = FROND_RACHIS_SEGMENTS * 2 + FROND_PAIRS * 2 * 4 + 4;
    let vertices = (FROND_RACHIS_SEGMENTS + 1) * 2 + FROND_PAIRS * 2 * 5 + 5;
    (triangles, vertices)
}

/// The compound fern frond mesh: a tapered midrib strip with paired pinnae
/// leaflets swept toward the tip, each a small folded kite raised along its
/// ridge. Unit length, `spec.width` wide.
fn frond_mesh(spec: &LeafSpec) -> MeshData {
    let mut mesh = MeshData::default();
    let width = spec.width.max(1e-4);
    let half_width = width * 0.5;
    // The midrib strip, slightly raised so it reads as a rounded rib.
    let mut spine = Vec::with_capacity((FROND_RACHIS_SEGMENTS + 1) * 2);
    for step in 0..=FROND_RACHIS_SEGMENTS {
        let t = step as f32 / FROND_RACHIS_SEGMENTS as f32;
        let y = -0.5 + t;
        let rib = width * 0.035 * (1.0 - 0.6 * t) + width * 0.01;
        let z = width * 0.04 * (1.0 - t);
        spine.push(push_raw(&mut mesh, Vec3::new(-rib, y, z), [0.45, t]));
        spine.push(push_raw(&mut mesh, Vec3::new(rib, y, z), [0.55, t]));
    }
    for step in 0..FROND_RACHIS_SEGMENTS {
        let a = spine[step * 2];
        let b = spine[step * 2 + 1];
        let c = spine[(step + 1) * 2];
        let d = spine[(step + 1) * 2 + 1];
        mesh.indices.extend_from_slice(&[a, b, d, a, d, c]);
    }
    // Paired pinnae: widest in the middle of the frond, shorter toward the
    // tip, swept forward and folded into a shallow V along their own ridge.
    for pair in 0..FROND_PAIRS {
        let t = 0.10 + 0.78 * pair as f32 / (FROND_PAIRS - 1) as f32;
        let y = -0.5 + t;
        let reach = half_width * (0.35 + 0.65 * (std::f32::consts::PI * t).sin().powf(0.7));
        let sweep = reach * 0.55;
        let blade = reach * 0.30;
        for side in [-1.0f32, 1.0] {
            let base = push_raw(
                &mut mesh,
                Vec3::new(side * half_width * 0.04, y, width * 0.02),
                [0.5 + side * 0.04, t],
            );
            let lead = push_raw(
                &mut mesh,
                Vec3::new(side * reach * 0.42, y + sweep * 0.45 + blade, width * 0.01),
                [0.5 + side * 0.20, (t + 0.06).min(1.0)],
            );
            let tip = push_raw(
                &mut mesh,
                Vec3::new(side * reach, y + sweep, 0.0),
                [0.5 + side * 0.45, (t + 0.10).min(1.0)],
            );
            let trail = push_raw(
                &mut mesh,
                Vec3::new(side * reach * 0.42, y + sweep * 0.45 - blade, width * 0.01),
                [0.5 + side * 0.20, (t + 0.02).max(0.0)],
            );
            let ridge = push_raw(
                &mut mesh,
                Vec3::new(side * reach * 0.46, y + sweep * 0.48, width * 0.09),
                [0.5 + side * 0.24, (t + 0.04).clamp(0.0, 1.0)],
            );
            mesh.indices.extend_from_slice(&[
                base, lead, ridge, lead, tip, ridge, tip, trail, ridge, trail, base, ridge,
            ]);
        }
    }
    // The terminal leaflet closes the frond at the tip.
    let t_base = push_raw(&mut mesh, Vec3::new(0.0, 0.455, width * 0.02), [0.5, 0.955]);
    let t_lead = push_raw(
        &mut mesh,
        Vec3::new(width * 0.22, 0.475, 0.0),
        [0.60, 0.975],
    );
    let t_tip = push_raw(&mut mesh, Vec3::new(0.0, 0.5, 0.0), [0.5, 1.0]);
    let t_trail = push_raw(
        &mut mesh,
        Vec3::new(-width * 0.22, 0.475, 0.0),
        [0.40, 0.975],
    );
    let t_ridge = push_raw(&mut mesh, Vec3::new(0.0, 0.478, width * 0.06), [0.5, 0.978]);
    mesh.indices.extend_from_slice(&[
        t_base, t_lead, t_ridge, t_lead, t_tip, t_ridge, t_tip, t_trail, t_ridge, t_trail, t_base,
        t_ridge,
    ]);
    compute_normals(&mut mesh);
    mesh
}

/// Append one leaf to `target`, with its basis, tint and wind values.
#[allow(clippy::too_many_arguments)]
/// Bend, cup and twist of one plant's leaves, from the generation controls.
/// `twist` is the twist half-range in radians about the midrib; every leaf
/// draws its own seeded share of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafBend {
    /// Curl along the midrib, 0 to 1.
    pub curl: f32,
    /// Cup across the blade, 0 to 1.
    pub cup: f32,
    /// Twist half-range about the midrib, in radians.
    pub twist: f32,
    /// Real vein geometry height in metres: the raised midrib ridge and
    /// secondary vein strips stand this high above the blade. 0 turns the
    /// vein geometry off.
    pub vein_relief: f32,
}

impl Default for LeafBend {
    fn default() -> Self {
        Self {
            curl: 0.5,
            cup: 0.35,
            twist: 16.0f32.to_radians(),
            vein_relief: 0.0,
        }
    }
}

impl LeafBend {
    /// The bend controls of one plant's parameters.
    pub fn from_params(params: &crate::model::TreeParams) -> Self {
        Self {
            curl: params.leaf_curl.clamp(0.0, 1.0),
            cup: params.leaf_cup.clamp(0.0, 1.0),
            twist: params.leaf_twist_degrees.clamp(0.0, 90.0).to_radians(),
            vein_relief: if params.leaf_vein_relief.is_finite() {
                params.leaf_vein_relief.clamp(0.0, 0.01)
            } else {
                0.0
            },
        }
    }

    /// Triangles the vein geometry adds to one leaf mesh at this bend.
    pub fn vein_triangles(&self, spec: &LeafSpec) -> usize {
        if self.vein_relief <= 1e-6 || spec.is_frond() || spec.width <= 1e-5 {
            0
        } else {
            VEIN_TRIANGLES
        }
    }
}

/// Triangles the vein strips add to one leaf: a raised midrib ridge (two
/// segments, eight triangles) and two secondary vein pairs (four strips, four
/// triangles each). The strips stay lean so a full crown keeps its real vein
/// geometry in the browser as well as on the desktop.
pub const VEIN_TRIANGLES: usize = 24;
/// Vertices the vein strips add to one leaf: midrib 9 and four secondary vein
/// strips of 6.
pub const VEIN_VERTICES: usize = 33;

pub fn append_leaf(
    target: &mut MeshData,
    spec: &LeafSpec,
    center: Vec3,
    long: Vec3,
    short: Vec3,
    normal: Vec3,
    tint: [f32; 3],
    sway: f32,
    phase: f32,
    pivot: Vec3,
) {
    append_leaf_with(
        target,
        spec,
        center,
        long,
        short,
        normal,
        tint,
        sway,
        phase,
        pivot,
        LeafBend::default(),
    );
}

/// Append one real leaf mesh with the plant's bend, cup and twist controls.
/// Each leaf takes a seeded share of every control from its own wind phase.
#[allow(clippy::too_many_arguments)]
pub fn append_leaf_with(
    target: &mut MeshData,
    spec: &LeafSpec,
    center: Vec3,
    long: Vec3,
    short: Vec3,
    normal: Vec3,
    tint: [f32; 3],
    sway: f32,
    phase: f32,
    pivot: Vec3,
    bend: LeafBend,
) {
    let local = unit_leaf_mesh(spec);
    let scale = spec.length.max(0.0);
    let base = target.positions.len() as u32;
    // A per-leaf bend, curl, cup and twist, from the leaf's own wind phase so
    // the same leaf always bends the same way, scaled by the plant's curl, cup
    // and twist controls. The midrib droops and the tip curls further down
    // along the normal, the blade cups across its width, and the whole blade
    // rolls about its midrib toward the tip, so no leaf is a flat plane and a
    // leaf seen edge on shows a curved rim.
    let curl_control = if bend.curl.is_finite() {
        bend.curl.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let cup_control = if bend.cup.is_finite() {
        bend.cup.clamp(0.0, 1.0)
    } else {
        0.35
    };
    let twist_control = if bend.twist.is_finite() {
        bend.twist.clamp(0.0, 90.0f32.to_radians())
    } else {
        16.0f32.to_radians()
    };
    let droop = 0.06 + 0.14 * curl_control + 0.05 * (phase * 1.3 + 0.4).sin();
    let curl = curl_control * (0.38 + 0.16 * (phase * 1.7 + 2.1).sin());
    let cup = cup_control * 0.26 * (0.55 + 0.45 * (phase * 0.9 + 1.3).sin());
    // A fold along the midrib: the two blade halves turn up from the rib, so
    // the shading turns across the leaf and the midrib stays a crease.
    let fold = 0.08 + 0.16 * (phase * 1.3 + 0.7).sin();
    let twist = twist_control * (phase * 2.1 + 0.7).sin();
    // Per-leaf colour: one plant carries deep and bright leaves, with a small
    // warm or cool shift from leaf to leaf.
    let value = 1.0 + 0.18 * (phase * 2.3 + 0.9).sin();
    let hue = 0.10 * (phase * 1.7 + 0.2).sin();
    let leaf_tone = [
        value * (1.0 + hue),
        value * (1.0 + 0.3 * hue),
        value * (1.0 - 0.5 * hue),
    ];
    // A per-leaf normal tilt drawn from the leaf's own phase, so two leaves at
    // the same angle still catch the sun and the gloss highlight differently.
    let tilt_short = (phase * 2.3 + 0.4).sin() * 0.12;
    let tilt_long = (phase * 1.37 + 1.9).cos() * 0.08;
    // Keep the normal's length so the tilt turns the leaf normal sideways
    // without lowering its upward part (snow sits on the same upward faces).
    let tilt_len = (1.0 + tilt_short * tilt_short + tilt_long * tilt_long).sqrt();
    let length = spec.length.max(1e-5);
    // Place one local point (metres, in the flat leaf frame) into the world
    // with the bend, and return its world position and exact slope normal.
    let place = |point: Vec3| -> (Vec3, Vec3) {
        let yn = (point.y / length + 0.5).clamp(0.0, 1.0);
        let xn = (point.x / length).clamp(-1.0, 1.0);
        // Droop and tip curl pull the midrib down along the leaf normal; the
        // fold along the midrib turns the two blade halves up from the rib and
        // the cup rounds each half.
        let drop = length * (droop * yn * yn + curl * yn * yn * yn);
        let lift = point.z - drop + length * (cup * xn * xn + fold * xn.abs());
        let (sin_a, cos_a) = (twist * yn).sin_cos();
        let lateral = point.x * cos_a - lift * sin_a;
        let lift = point.x * sin_a + lift * cos_a;
        let position = center + short * lateral + long * point.y + normal * lift;
        // The exact slope of the bent blade at this point: the cup and the
        // fold across the width, the droop and curl along the length. The
        // shading turns steadily across the blade instead of jumping from
        // facet to facet.
        let slope_x = 2.0 * cup * xn + fold * if xn >= 0.0 { 1.0 } else { -1.0 };
        let slope_y = 2.0 * droop * yn + 3.0 * curl * yn * yn;
        let norm = 1.0 / (slope_x * slope_x + slope_y * slope_y + 1.0).sqrt();
        let (nx, ny, nz) = (-slope_x * norm, slope_y * norm, norm);
        // The normal turns with the twist about the midrib.
        let n_lateral = nx * cos_a - nz * sin_a;
        let n_lift = nx * sin_a + nz * cos_a;
        let world_normal = short * (n_lateral + tilt_short * n_lift)
            + long * (ny + tilt_long * n_lift)
            + normal * (n_lift * tilt_len);
        (position, safe_normalize(world_normal, normal))
    };
    for index in 0..local.positions.len() {
        let point = Vec3::from_array(local.positions[index]) * scale;
        let (position, world_normal) = place(point);
        target.positions.push(position.to_array());
        target.normals.push(world_normal.to_array());
        target.uvs.push(local.uvs[index]);
        let color = local.colors.get(index).copied().unwrap_or([1.0; 3]);
        // Keep every channel inside the tint range the rest of the pipeline
        // (and the leaf tests) assume: 0.7 to 1.3 of the base leaf colour.
        target.colors.push([
            (color[0] * tint[0] * leaf_tone[0]).clamp(0.7, 1.3),
            (color[1] * tint[1] * leaf_tone[1]).clamp(0.7, 1.3),
            (color[2] * tint[2] * leaf_tone[2]).clamp(0.7, 1.3),
        ]);
        target.sway.push(sway);
        target.phase.push(phase.rem_euclid(std::f32::consts::TAU));
        target.pivots.push(pivot.to_array());
        target.trunk.push(0.0);
        target.sway_response.push(1.0);
        target.flutter_response.push(1.0);
        target.shade.push(1.0);
        target.ao.push(1.0);
    }
    for index in local.indices {
        target.indices.push(base + index);
    }
    let vein_relief = if bend.vein_relief.is_finite() {
        bend.vein_relief.clamp(0.0, 0.01)
    } else {
        0.0
    };
    let half_thickness = spec.thickness.max(0.0) * 0.5;
    let fold = if spec.form == LeafForm::Folded {
        spec.fold_degrees.clamp(-80.0, 80.0).to_radians() * 0.5
    } else {
        0.0
    };
    let fold_slope = fold.tan();
    if vein_relief > 1e-6 && !spec.is_frond() && spec.width > 1e-5 {
        let base_color = local.colors.first().copied().unwrap_or([1.0; 3]);
        let mut push_leaf_vertex =
            |target: &mut MeshData, position: Vec3, normal: Vec3, uv: [f32; 2]| {
                target.positions.push(position.to_array());
                target.normals.push(normal.to_array());
                target.uvs.push(uv);
                let color = base_color;
                // Keep every channel inside the tint range the rest of the pipeline
                // (and the leaf tests) assume: 0.7 to 1.3 of the base leaf colour.
                target.colors.push([
                    (color[0] * tint[0] * leaf_tone[0]).clamp(0.7, 1.3),
                    (color[1] * tint[1] * leaf_tone[1]).clamp(0.7, 1.3),
                    (color[2] * tint[2] * leaf_tone[2]).clamp(0.7, 1.3),
                ]);
                target.sway.push(sway);
                target.phase.push(phase.rem_euclid(std::f32::consts::TAU));
                target.pivots.push(pivot.to_array());
                target.trunk.push(0.0);
                target.sway_response.push(1.0);
                target.flutter_response.push(1.0);
                target.shade.push(1.0);
                target.ao.push(1.0);
            };
        append_vein_geometry(
            target,
            spec,
            &place,
            &mut push_leaf_vertex,
            vein_relief,
            half_thickness,
            fold_slope,
        );
    }
}

/// Half of the leaf width at fractional length `t` (0 base, 1 tip), in metres,
/// from the outline polygon. A horizontal line at the height cuts the outline
/// at the blade edge, so the secondary veins end inside the real silhouette.
fn blade_half_width(points: &[[f32; 2]], t: f32, length: f32, width: f32) -> f32 {
    let y = (-0.5 + t.clamp(0.0, 1.0)) * length;
    let mut best: f32 = 0.0;
    for index in 0..points.len() {
        let a = points[index];
        let b = points[(index + 1) % points.len()];
        let ay = a[1] * length;
        let by = b[1] * length;
        if (ay - y) * (by - y) <= 0.0 && (ay - by).abs() > 1e-9 {
            let f = (y - ay) / (by - ay);
            let x = (a[0] + (b[0] - a[0]) * f) * width;
            if x.abs() > best {
                best = x.abs();
            }
        }
    }
    if best > 1e-6 {
        best
    } else {
        width * 0.35 * (std::f32::consts::PI * t.clamp(0.0, 1.0)).sin().max(0.0)
    }
}

/// Append the raised vein strips to one leaf: the midrib ridge and the
/// secondary vein pairs. Every strip is a small tent with a centre ridge, so
/// it stands above the blade and shows in the silhouette from a low angle.
/// UVs and colours match the blade; normals are rebuilt from the strip faces.
#[allow(clippy::too_many_arguments)]
fn append_vein_geometry<F, G>(
    target: &mut MeshData,
    spec: &LeafSpec,
    place: &F,
    push_vertex: &mut G,
    relief: f32,
    half_thickness: f32,
    fold_slope: f32,
) where
    F: Fn(Vec3) -> (Vec3, Vec3),
    G: FnMut(&mut MeshData, Vec3, Vec3, [f32; 2]),
{
    let length = spec.length.max(1e-5);
    let width = spec.width.max(1e-5);
    let points = spec.outline_points();
    let height = relief.min(length * 0.08).max(0.0);
    if height <= 1e-7 {
        return;
    }
    let eps = length * 0.0015 + 0.0001;
    let vein_base = target.positions.len() as u32;
    let uv_for = |x: f32, y: f32| {
        [
            (x / width + 0.5).clamp(0.0, 1.0),
            (y / length + 0.5).clamp(0.0, 1.0),
        ]
    };
    let blade_z = |x: f32| x.abs() * fold_slope + half_thickness;
    let mut triangle_list: Vec<[u32; 3]> = Vec::new();

    // One tent strip between two stations. Each station has left base, centre
    // ridge and right base vertices. `stations` holds (x, y, raise, half_width).
    let mut push_tent = |stations: &[(f32, f32, f32, f32)], triangles: &mut Vec<[u32; 3]>| {
        let first = target.positions.len() as u32;
        for &(x, y, raise, half_w) in stations {
            let base_z = blade_z(x) + eps;
            for (offset, z) in [(-half_w, base_z), (0.0, base_z + raise), (half_w, base_z)] {
                let lx = x + offset;
                let local = Vec3::new(lx, y, z);
                let (position, normal) = place(local);
                push_vertex(target, position, normal, uv_for(lx, y));
            }
        }
        for i in 0..stations.len() - 1 {
            let a = first + (i as u32) * 3;
            let b = a + 3;
            // Left slope, then right slope.
            triangles.push([a, a + 1, b]);
            triangles.push([a + 1, b + 1, b]);
            triangles.push([a + 1, a + 2, b + 1]);
            triangles.push([a + 2, b + 2, b + 1]);
        }
    };

    // Midrib ridge from near the base to near the tip.
    let mid_t = [0.07f32, 0.50, 0.93];
    let midrib: Vec<(f32, f32, f32, f32)> = mid_t
        .iter()
        .map(|&t| {
            let y = (-0.5 + t) * length;
            let hw = (length * 0.032 * (1.0 - 0.72 * t)).max(length * 0.005);
            (0.0, y, height * (1.0 - 0.55 * t), hw)
        })
        .collect();
    push_tent(&midrib, &mut triangle_list);

    // Secondary vein pairs: two pairs from near the midrib toward the edge.
    for &t0 in &[0.22f32, 0.52] {
        let t1 = (t0 + 0.16).min(0.93);
        for side in [-1.0f32, 1.0] {
            let y0 = (-0.5 + t0) * length;
            let y1 = (-0.5 + t1) * length;
            let w0 = blade_half_width(&points, t0, length, width);
            let w1 = blade_half_width(&points, t1, length, width);
            let x0 = side * w0 * 0.22;
            let x1 = side * w1 * 0.86;
            let hw0 = (length * 0.0075 * (1.0 - 0.45 * t0)).max(length * 0.0012);
            let hw1 = hw0 * 0.7;
            let raise0 = height * 0.70;
            let raise1 = height * 0.28;
            let station0 = (x0, y0, raise0, hw0);
            let station1 = (x1, y1, raise1, hw1);
            push_tent(&[station0, station1], &mut triangle_list);
        }
    }

    // Rebuild normals on the new strips from their own faces, oriented like
    // the blade normal each vertex started with, so the slopes catch light.
    let mut accumulated: Vec<Vec3> = vec![Vec3::ZERO; target.positions.len() - vein_base as usize];
    for tri in &triangle_list {
        let a = Vec3::from_array(target.positions[tri[0] as usize]);
        let b = Vec3::from_array(target.positions[tri[1] as usize]);
        let c = Vec3::from_array(target.positions[tri[2] as usize]);
        let mut face = (b - a).cross(c - a);
        if face.length_squared() <= 1e-16 {
            continue;
        }
        let hint = Vec3::from_array(target.normals[tri[0] as usize]);
        if face.dot(hint) < 0.0 {
            face = -face;
        }
        for &index in tri {
            accumulated[(index - vein_base) as usize] += face;
        }
    }
    for (offset, sum) in accumulated.iter().enumerate() {
        let index = vein_base as usize + offset;
        if sum.length_squared() > 1e-16 {
            let hint = Vec3::from_array(target.normals[index]);
            target.normals[index] = safe_normalize(*sum, hint).to_array();
        }
    }
    for tri in triangle_list {
        target.indices.push(tri[0]);
        target.indices.push(tri[1]);
        target.indices.push(tri[2]);
    }
}

/// The long, short and normal axes of one leaf after its angle, roll and pitch.
pub fn basis(
    normal: Vec3,
    long_hint: Vec3,
    angle: f32,
    roll: f32,
    pitch: f32,
) -> (Vec3, Vec3, Vec3) {
    let normal = safe_normalize(normal, Vec3::Y);
    let projected = long_hint - normal * long_hint.dot(normal);
    let hint = if projected.length_squared() > 1e-8 {
        projected.normalize()
    } else {
        perpendicular(normal)
    };
    let (sin, cos) = angle.sin_cos();
    let mut long = hint * cos + normal.cross(hint) * sin;
    let mut normal = rotate_axis(normal, long, roll);
    let mut short = normal.cross(long);
    long = rotate_axis(long, short, pitch);
    normal = rotate_axis(normal, short, pitch);
    short = normal.cross(long);
    (
        safe_normalize(long, hint),
        safe_normalize(short, Vec3::X),
        safe_normalize(normal, Vec3::Y),
    )
}

fn push_raw(mesh: &mut MeshData, position: Vec3, uv: [f32; 2]) -> u32 {
    let index = mesh.positions.len() as u32;
    mesh.positions.push(position.to_array());
    mesh.normals.push([0.0, 0.0, 1.0]);
    mesh.uvs.push(uv);
    mesh.colors.push([1.0, 1.0, 1.0]);
    mesh.sway.push(0.0);
    mesh.phase.push(0.0);
    mesh.pivots.push([0.0, 0.0, 0.0]);
    mesh.trunk.push(0.0);
    mesh.sway_response.push(1.0);
    mesh.flutter_response.push(1.0);
    mesh.shade.push(1.0);
    mesh.ao.push(1.0);
    index
}

fn push_stem(mesh: &mut MeshData, spec: &LeafSpec) {
    let half_width = (spec.width * 0.06).max(0.002);
    let half_depth = (spec.thickness * 0.5).max(0.001);
    let top = -spec.length * 0.5;
    let bottom = top - spec.length * spec.stem.max(0.0);
    let corners = [
        (-half_width, top, -half_depth),
        (half_width, top, -half_depth),
        (half_width, top, half_depth),
        (-half_width, top, half_depth),
        (-half_width, bottom, -half_depth),
        (half_width, bottom, -half_depth),
        (half_width, bottom, half_depth),
        (-half_width, bottom, half_depth),
    ];
    let base = mesh.positions.len() as u32;
    for (index, (x, y, z)) in corners.into_iter().enumerate() {
        let uv = [
            if index % 2 == 0 { 0.0 } else { 1.0 },
            if index < 4 { 1.0 } else { 0.0 },
        ];
        push_raw(mesh, Vec3::new(x, y, z), uv);
    }
    for face in [
        [0, 1, 2, 0, 2, 3],
        [4, 6, 5, 4, 7, 6],
        [0, 4, 5, 0, 5, 1],
        [1, 5, 6, 1, 6, 2],
        [2, 6, 7, 2, 7, 3],
        [3, 7, 4, 3, 4, 0],
    ] {
        for index in face {
            mesh.indices.push(base + index);
        }
    }
}

fn compute_normals(mesh: &mut MeshData) {
    let mut normals = vec![Vec3::ZERO; mesh.positions.len()];
    for triangle in mesh.indices.chunks_exact(3) {
        let a = Vec3::from_array(mesh.positions[triangle[0] as usize]);
        let b = Vec3::from_array(mesh.positions[triangle[1] as usize]);
        let c = Vec3::from_array(mesh.positions[triangle[2] as usize]);
        let normal = (b - a).cross(c - a);
        if normal.length_squared() <= 1e-12 {
            continue;
        }
        for index in triangle {
            normals[*index as usize] += normal;
        }
    }
    for (index, normal) in normals.into_iter().enumerate() {
        mesh.normals[index] = safe_normalize(normal, Vec3::Z).to_array();
    }
}

fn triangulate(points: &[[f32; 2]]) -> Vec<[usize; 3]> {
    let mut indices: Vec<usize> = (0..points.len()).collect();
    if signed_area(points) < 0.0 {
        indices.reverse();
    }
    let mut triangles = Vec::new();
    let mut guard = 0;
    while indices.len() > 3 && guard < points.len() * points.len() {
        guard += 1;
        let mut ear = None;
        for index in 0..indices.len() {
            let a = indices[(index + indices.len() - 1) % indices.len()];
            let b = indices[index];
            let c = indices[(index + 1) % indices.len()];
            if cross2(points[a], points[b], points[c]) <= 1e-7 {
                continue;
            }
            let mut inside = false;
            for &other in &indices {
                if other == a || other == b || other == c {
                    continue;
                }
                if point_in_triangle(points[other], points[a], points[b], points[c]) {
                    inside = true;
                    break;
                }
            }
            if !inside {
                ear = Some((index, a, b, c));
                break;
            }
        }
        let Some((index, a, b, c)) = ear else {
            break;
        };
        triangles.push([a, b, c]);
        indices.remove(index);
    }
    if indices.len() == 3 {
        triangles.push([indices[0], indices[1], indices[2]]);
    }
    if triangles.is_empty() {
        for index in 1..points.len().saturating_sub(1) {
            triangles.push([0, index, index + 1]);
        }
    }
    triangles
}

fn signed_area(points: &[[f32; 2]]) -> f32 {
    let mut area = 0.0;
    for index in 0..points.len() {
        let next = (index + 1) % points.len();
        area += points[index][0] * points[next][1] - points[next][0] * points[index][1];
    }
    area * 0.5
}

fn cross2(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn point_in_triangle(point: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> bool {
    let ab = cross2(a, b, point);
    let bc = cross2(b, c, point);
    let ca = cross2(c, a, point);
    ab >= -1e-7 && bc >= -1e-7 && ca >= -1e-7
}

fn perpendicular(normal: Vec3) -> Vec3 {
    let candidate = if normal.x.abs() < 0.9 {
        Vec3::X
    } else {
        Vec3::Z
    };
    safe_normalize(candidate - normal * candidate.dot(normal), Vec3::X)
}

fn next_unit(state: &mut u64) -> f32 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

fn range(state: &mut u64, low: f32, high: f32) -> f32 {
    if !low.is_finite() || !high.is_finite() || high <= low {
        return low;
    }
    low + (high - low) * next_unit(state)
}
