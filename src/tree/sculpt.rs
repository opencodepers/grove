//! Sculpting on generated trunks and branches.
//!
//! A sculpt is a list of brush dabs in world space. The generator builds the
//! plant as usual and then applies every dab to the bark mesh in order, so the
//! deformation is part of the mesh that the viewport, the headless renderer
//! and the glTF/OBJ exports all use. The dabs save with the plant parameters
//! in the scene file, so a reloaded plant keeps its sculpted shape.

use crate::mesh::{Bounds, MeshData, TreeMesh};
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Largest number of dabs a single plant keeps. A stroke adds a handful of
/// dabs, so this allows many strokes while keeping files and rebuilds bounded.
pub const MAX_SCULPT_DABS: usize = 2048;
/// Smallest and largest brush radius, in metres.
pub const MIN_RADIUS: f32 = 0.02;
pub const MAX_RADIUS: f32 = 4.0;
/// Smallest positive stroke strength.
pub const MIN_STRENGTH: f32 = 0.02;

/// The four sculpt brushes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SculptMode {
    /// Push the surface out along the brush normal, or pull it in.
    #[default]
    PushPull,
    /// Relax bumps and sharp edges toward the average of the neighbours.
    Smooth,
    /// Pull the surface toward the brush centre to sharpen a ridge.
    Pinch,
    /// Swell the surface outward along its own normals.
    Inflate,
}

impl SculptMode {
    pub const ALL: [SculptMode; 4] = [
        SculptMode::PushPull,
        SculptMode::Smooth,
        SculptMode::Pinch,
        SculptMode::Inflate,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SculptMode::PushPull => "Push/Pull",
            SculptMode::Smooth => "Smooth",
            SculptMode::Pinch => "Pinch",
            SculptMode::Inflate => "Inflate",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            SculptMode::PushPull => "push_pull",
            SculptMode::Smooth => "smooth",
            SculptMode::Pinch => "pinch",
            SculptMode::Inflate => "inflate",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "push_pull" | "pushpull" | "push" | "pull" => Some(SculptMode::PushPull),
            "smooth" => Some(SculptMode::Smooth),
            "pinch" => Some(SculptMode::Pinch),
            "inflate" => Some(SculptMode::Inflate),
            _ => None,
        }
    }
}

/// How the brush strength falls from the centre to the rim.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SculptFalloff {
    /// Soft shoulder: (1 - t²)².
    #[default]
    Smooth,
    /// Straight line from 1 at the centre to 0 at the rim.
    Linear,
    /// Tight core: (1 - t)³.
    Sharp,
}

impl SculptFalloff {
    pub const ALL: [SculptFalloff; 3] = [
        SculptFalloff::Smooth,
        SculptFalloff::Linear,
        SculptFalloff::Sharp,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SculptFalloff::Smooth => "Smooth",
            SculptFalloff::Linear => "Linear",
            SculptFalloff::Sharp => "Sharp",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            SculptFalloff::Smooth => "smooth",
            SculptFalloff::Linear => "linear",
            SculptFalloff::Sharp => "sharp",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "smooth" => Some(SculptFalloff::Smooth),
            "linear" => Some(SculptFalloff::Linear),
            "sharp" => Some(SculptFalloff::Sharp),
            _ => None,
        }
    }

    /// Weight at a distance from the dab centre, 0 at the rim and 1 at the
    /// centre. `t` is distance divided by radius.
    pub fn weight(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            SculptFalloff::Smooth => {
                let shoulder = 1.0 - t * t;
                shoulder * shoulder
            }
            SculptFalloff::Linear => 1.0 - t,
            SculptFalloff::Sharp => {
                let core = 1.0 - t;
                core * core * core
            }
        }
    }
}

/// The mirror plane used when symmetry is on. `X` mirrors left and right
/// across the X = 0 plane; `Z` mirrors front and back across Z = 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MirrorAxis {
    #[default]
    X,
    Z,
}

impl MirrorAxis {
    pub const ALL: [MirrorAxis; 2] = [MirrorAxis::X, MirrorAxis::Z];

    pub fn label(self) -> &'static str {
        match self {
            MirrorAxis::X => "X",
            MirrorAxis::Z => "Z",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            MirrorAxis::X => "x",
            MirrorAxis::Z => "z",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id.trim().to_ascii_lowercase().as_str() {
            "x" => Some(MirrorAxis::X),
            "z" => Some(MirrorAxis::Z),
            _ => None,
        }
    }
}

/// One brush dab on the bark mesh, in world metres.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SculptDab {
    /// Centre of the brush on the surface.
    pub center: [f32; 3],
    /// Surface normal at the brush centre. Push/Pull moves along this line.
    pub normal: [f32; 3],
    /// Brush radius in metres.
    pub radius: f32,
    /// Stroke strength, 0 to 1.
    pub strength: f32,
    pub mode: SculptMode,
    pub falloff: SculptFalloff,
}

impl Default for SculptDab {
    fn default() -> Self {
        Self {
            center: [0.0; 3],
            normal: [0.0, 1.0, 0.0],
            radius: 0.4,
            strength: 0.5,
            mode: SculptMode::PushPull,
            falloff: SculptFalloff::Smooth,
        }
    }
}

impl SculptDab {
    pub fn clamped(&self) -> Self {
        let finite = |value: f32, fallback: f32| if value.is_finite() { value } else { fallback };
        let normal = Vec3::new(
            finite(self.normal[0], 0.0),
            finite(self.normal[1], 1.0),
            finite(self.normal[2], 0.0),
        );
        let normal = if normal.length_squared() > 1e-8 {
            normal.normalize().to_array()
        } else {
            [0.0, 1.0, 0.0]
        };
        Self {
            center: [
                finite(self.center[0], 0.0),
                finite(self.center[1], 0.0),
                finite(self.center[2], 0.0),
            ],
            normal,
            radius: finite(self.radius, 0.4).clamp(MIN_RADIUS, MAX_RADIUS),
            strength: finite(self.strength, 0.5).clamp(0.0, 1.0),
            mode: self.mode,
            falloff: self.falloff,
        }
    }

    /// The same dab on the other side of the mirror plane.
    pub fn mirrored(&self, axis: MirrorAxis) -> Self {
        let mut dab = *self;
        match axis {
            MirrorAxis::X => {
                dab.center[0] = -dab.center[0];
                dab.normal[0] = -dab.normal[0];
            }
            MirrorAxis::Z => {
                dab.center[2] = -dab.center[2];
                dab.normal[2] = -dab.normal[2];
            }
        }
        dab.clamped()
    }

    /// Distance from the dab centre to a point, in metres.
    pub fn distance(&self, point: Vec3) -> f32 {
        (point - Vec3::from_array(self.center)).length()
    }
}

/// All sculpt strokes on one plant, in the order they were made.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sculpt {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dabs: Vec<SculptDab>,
}

impl Sculpt {
    pub fn is_empty(&self) -> bool {
        self.dabs.is_empty()
    }

    pub fn len(&self) -> usize {
        self.dabs.len()
    }

    /// Keep the list within the limit and every dab inside its ranges.
    pub fn clamped(&self) -> Self {
        let skip = self.dabs.len().saturating_sub(MAX_SCULPT_DABS);
        Self {
            dabs: self
                .dabs
                .iter()
                .skip(skip)
                .map(SculptDab::clamped)
                .collect(),
        }
    }

    /// Add one dab. Returns false when the list is already full.
    pub fn push(&mut self, dab: SculptDab) -> bool {
        if self.dabs.len() >= MAX_SCULPT_DABS {
            self.dabs.remove(0);
        }
        self.dabs.push(dab.clamped());
        true
    }

    /// Apply every dab to the bark mesh, in order, then recompute the bark
    /// normals and the plant bounds. An empty sculpt leaves the mesh alone.
    pub fn apply(&self, mesh: &mut TreeMesh) {
        if self.dabs.is_empty() || mesh.bark.positions.is_empty() {
            return;
        }
        let mut neighbours = if self.dabs.iter().any(|dab| dab.mode == SculptMode::Smooth) {
            Some(bark_neighbours(&mesh.bark))
        } else {
            None
        };
        for dab in &self.dabs {
            apply_dab(&mut mesh.bark, &dab.clamped(), neighbours.as_mut());
        }
        recompute_normals(&mut mesh.bark);
        mesh.bounds = Bounds::from_meshes(&[&mesh.bark, &mesh.roots, &mesh.leaves]);
    }
}

/// Apply one sculpt to a full plant mesh.
pub fn apply(mesh: &mut TreeMesh, sculpt: &Sculpt) {
    sculpt.apply(mesh);
}

/// Apply one brush dab to a bark mesh. Public so the app can deform a cached
/// mesh while a stroke is dragged, and so the tests can check each brush.
pub fn apply_dab(mesh: &mut MeshData, dab: &SculptDab, neighbours: Option<&mut Vec<Vec<u32>>>) {
    if mesh.positions.is_empty() || dab.radius <= 0.0 || dab.strength <= 0.0 {
        return;
    }
    let dab = dab.clamped();
    let center = Vec3::from_array(dab.center);
    let normal = Vec3::from_array(dab.normal);
    let radius = dab.radius;
    let radius_sq = radius * radius;
    let strength = dab.strength;
    let mut positions: Vec<Vec3> = mesh
        .positions
        .iter()
        .map(|p| Vec3::from_array(*p))
        .collect();

    if dab.mode == SculptMode::Smooth {
        if let Some(neighbours) = neighbours {
            let mut smoothed = positions.clone();
            for (index, point) in positions.iter().enumerate() {
                if point.distance_squared(center) > radius_sq {
                    continue;
                }
                let list = &neighbours[index];
                if list.is_empty() {
                    continue;
                }
                let mut average = Vec3::ZERO;
                for &other in list {
                    average += positions[other as usize];
                }
                average /= list.len() as f32;
                let weight = dab.falloff.weight(point.distance(center) / radius);
                smoothed[index] = *point + (average - *point) * (strength * weight * 0.9).min(0.95);
            }
            positions = smoothed;
            for (slot, point) in mesh.positions.iter_mut().enumerate() {
                *point = positions[slot].to_array();
            }
            recompute_normals(mesh);
            return;
        }
    }

    let vertex_normals = if dab.mode == SculptMode::Inflate {
        mesh.normals.clone()
    } else {
        Vec::new()
    };
    for (index, point) in positions.iter_mut().enumerate() {
        let distance = point.distance(center);
        if distance > radius {
            continue;
        }
        let weight = dab.falloff.weight(distance / radius);
        if weight <= 0.0 {
            continue;
        }
        match dab.mode {
            SculptMode::PushPull => {
                *point += normal * (strength * radius * 0.35 * weight);
            }
            SculptMode::Inflate => {
                let vertex_normal = vertex_normals
                    .get(index)
                    .map(|n| Vec3::from_array(*n))
                    .filter(|n| n.length_squared() > 1e-8)
                    .unwrap_or(normal);
                *point += vertex_normal * (strength * radius * 0.3 * weight);
            }
            SculptMode::Pinch => {
                let to_center = center - *point;
                let along_normal = normal * to_center.dot(normal);
                let tangent = to_center - along_normal;
                let pull = (strength * 0.55 * weight).min(0.85);
                *point += tangent * pull;
            }
            SculptMode::Smooth => {}
        }
    }
    for (slot, point) in mesh.positions.iter_mut().enumerate() {
        *point = positions[slot].to_array();
    }
    recompute_normals(mesh);
}

/// Unique undirected neighbours of every vertex in a mesh.
fn bark_neighbours(mesh: &MeshData) -> Vec<Vec<u32>> {
    let mut neighbours = vec![Vec::new(); mesh.positions.len()];
    for triangle in mesh.indices.chunks_exact(3) {
        for edge in [(0, 1), (1, 2), (2, 0)] {
            let a = triangle[edge.0] as usize;
            let b = triangle[edge.1] as usize;
            if a >= neighbours.len() || b >= neighbours.len() || a == b {
                continue;
            }
            if !neighbours[a].contains(&(b as u32)) {
                neighbours[a].push(b as u32);
            }
            if !neighbours[b].contains(&(a as u32)) {
                neighbours[b].push(a as u32);
            }
        }
    }
    neighbours
}

/// Area-weighted vertex normals from the current positions.
pub fn recompute_normals(mesh: &mut MeshData) {
    let count = mesh.positions.len();
    if count == 0 || mesh.indices.is_empty() {
        return;
    }
    let positions: Vec<Vec3> = mesh
        .positions
        .iter()
        .map(|p| Vec3::from_array(*p))
        .collect();
    let mut normals = vec![Vec3::ZERO; count];
    for triangle in mesh.indices.chunks_exact(3) {
        let [a, b, c] = [
            triangle[0] as usize,
            triangle[1] as usize,
            triangle[2] as usize,
        ];
        if a >= count || b >= count || c >= count {
            continue;
        }
        let n = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
        normals[a] += n;
        normals[b] += n;
        normals[c] += n;
    }
    mesh.normals.resize(count, [0.0, 1.0, 0.0]);
    for (slot, normal) in normals.iter().enumerate() {
        let length = normal.length();
        mesh.normals[slot] = if length > 1e-12 {
            (*normal / length).to_array()
        } else {
            [0.0, 1.0, 0.0]
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bark_plane() -> MeshData {
        let mut mesh = MeshData::default();
        // A 3x3 grid on the XZ plane at y = 0, facing up.
        for z in 0..3 {
            for x in 0..3 {
                mesh.positions
                    .push([x as f32 * 0.5 - 0.5, 0.0, z as f32 * 0.5 - 0.5]);
                mesh.normals.push([0.0, 1.0, 0.0]);
                mesh.uvs.push([x as f32 / 2.0, z as f32 / 2.0]);
                mesh.sway.push(0.0);
                mesh.phase.push(0.0);
                mesh.pivots.push([0.0, 0.0, 0.0]);
            }
        }
        for z in 0..2 {
            for x in 0..2 {
                let a = (z * 3 + x) as u32;
                let b = a + 1;
                let c = a + 3;
                let d = c + 1;
                mesh.indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
        mesh
    }

    fn tree_with_bark() -> TreeMesh {
        let mut mesh = TreeMesh::default();
        mesh.bark = bark_plane();
        mesh.bounds = Bounds::from_meshes(&[&mesh.bark]);
        mesh
    }

    #[test]
    fn push_pull_moves_the_surface_along_the_normal_and_keeps_far_vertices() {
        let mut tree = tree_with_bark();
        let before = tree.bark.positions.clone();
        let dab = SculptDab {
            center: [0.0, 0.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            radius: 0.30,
            strength: 0.8,
            mode: SculptMode::PushPull,
            falloff: SculptFalloff::Smooth,
        };
        let mut sculpt = Sculpt::default();
        sculpt.push(dab);
        sculpt.apply(&mut tree);
        let centre = tree.bark.positions[4][1];
        let corner = tree.bark.positions[0][1];
        assert!(centre > 0.05, "centre moved {centre}");
        assert!(
            corner.abs() < 1e-6,
            "far corner moved {}",
            corner - before[0][1]
        );
        assert!(tree.bounds.max.y > 0.05);
    }

    #[test]
    fn inflate_and_pinch_change_the_bark() {
        for mode in [SculptMode::Inflate, SculptMode::Pinch] {
            let mut tree = tree_with_bark();
            let before = tree.bark.positions.clone();
            let mut sculpt = Sculpt::default();
            sculpt.push(SculptDab {
                center: [0.0, 0.0, 0.0],
                normal: [0.0, 1.0, 0.0],
                radius: 0.6,
                strength: 0.7,
                mode,
                falloff: SculptFalloff::Linear,
            });
            sculpt.apply(&mut tree);
            assert_ne!(tree.bark.positions, before, "{mode:?} did nothing");
        }
    }

    #[test]
    fn smooth_relaxes_a_raised_spike() {
        let mut tree = tree_with_bark();
        tree.bark.positions[0][1] = 0.4;
        let mut neighbours = Some(bark_neighbours(&tree.bark));
        let dab = SculptDab {
            center: [tree.bark.positions[0][0], 0.4, tree.bark.positions[0][2]],
            normal: [0.0, 1.0, 0.0],
            radius: 0.5,
            strength: 0.8,
            mode: SculptMode::Smooth,
            falloff: SculptFalloff::Smooth,
        };
        apply_dab(&mut tree.bark, &dab, neighbours.as_mut());
        assert!(tree.bark.positions[0][1] < 0.4, "spike was not relaxed");
    }

    #[test]
    fn mirrored_dabs_flip_across_the_axis() {
        let dab = SculptDab {
            center: [0.3, 1.0, 0.2],
            normal: [1.0, 0.0, 0.0],
            ..SculptDab::default()
        };
        let across_x = dab.mirrored(MirrorAxis::X);
        assert!((across_x.center[0] + 0.3).abs() < 1e-6);
        assert!((across_x.center[2] - 0.2).abs() < 1e-6);
        assert!((across_x.normal[0] + 1.0).abs() < 1e-6);
        let across_z = dab.mirrored(MirrorAxis::Z);
        assert!((across_z.center[2] + 0.2).abs() < 1e-6);
    }
}
