//! CPU mesh data and the small builders that make bark tubes and leaf cards.

use crate::model::LeafKind;
use glam::Vec3;

/// Vertex data for one material. Positions, normals and UVs are parallel arrays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    /// Wind weight per vertex. 0 is stiff, 1 moves the most.
    pub sway: Vec<f32>,
    /// Wind phase per vertex, in radians. This makes parts move out of step.
    pub phase: Vec<f32>,
    /// The point the branch that owns this vertex hangs from, in tree space.
    /// The shader bends the vertex about it, so the base stays put.
    pub pivots: Vec<[f32; 3]>,
    /// Trunk weight per vertex, 0 at the ground and 1 high in the crown.
    /// The whole tree leans with it.
    pub trunk: Vec<f32>,
}

/// Wind weights at both ends of a tube, with a phase and a trunk weight at
/// each end. The pivot of a tube is its first spine point.
#[derive(Clone, Copy, Debug)]
pub struct Sway {
    pub start: f32,
    pub end: f32,
    pub phase_start: f32,
    pub phase_end: f32,
}

impl MeshData {
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    fn push_vertex(
        &mut self,
        position: Vec3,
        normal: Vec3,
        uv: [f32; 2],
        sway: f32,
        phase: f32,
        pivot: Vec3,
    ) -> u32 {
        let index = self.positions.len() as u32;
        self.positions.push(position.to_array());
        self.normals.push(normal.to_array());
        self.uvs.push(uv);
        self.sway.push(sway);
        // Wrapped into 0..2π so the documented scale is a single turn.
        self.phase.push(phase.rem_euclid(std::f32::consts::TAU));
        self.pivots.push(pivot.to_array());
        self.trunk.push(0.0);
        index
    }

    /// Fill the trunk weight of every vertex from its height in `bounds`. 0 is
    /// the ground and 1 is the top of the tree.
    pub fn fill_trunk_weights(&mut self, bounds: &Bounds) {
        let min = bounds.min.y;
        let height = (bounds.max.y - min).max(1e-4);
        for (index, position) in self.positions.iter().enumerate() {
            let weight = ((position[1] - min) / height).clamp(0.0, 1.0);
            if let Some(slot) = self.trunk.get_mut(index) {
                *slot = weight;
            }
        }
    }

    /// One flat leaf card centered at `center`, facing `normal`.
    ///
    /// `length` is the long side, `width_ratio` its width as a fraction of the
    /// length, and `long_hint` the preferred direction of the long side before
    /// `angle` rotates it inside the card plane. Palm fronds pass the branch
    /// tangent here so their cards follow the frond.
    pub fn push_card(
        &mut self,
        center: Vec3,
        normal: Vec3,
        length: f32,
        width_ratio: f32,
        long_hint: Vec3,
        angle: f32,
        sway: f32,
        phase: f32,
        pivot: Vec3,
        kind: LeafKind,
    ) {
        if !length.is_finite() || length <= 0.0 {
            return;
        }
        let normal = safe_normalize(normal, Vec3::Y);
        let projected = long_hint - normal * long_hint.dot(normal);
        let hint = if projected.length_squared() > 1e-8 {
            projected.normalize()
        } else {
            perpendicular(normal)
        };
        let (sin, cos) = angle.sin_cos();
        let long = hint * cos + normal.cross(hint) * sin;
        let short = normal.cross(long);
        let half_len = length * 0.5;
        let half_width = length * width_ratio.clamp(0.01, 1.0) * 0.5;

        // One flat card is the base shape. The other kinds add quads: a second
        // card at a right angle, or three folded segments along the length.
        self.push_quad(
            center, normal, long, short, half_len, half_width, sway, phase, pivot,
        );
        if kind == LeafKind::Crossed {
            // Turn the second card a quarter turn about the long axis.
            self.push_quad(
                center, short, long, normal, half_len, half_width, sway, phase, pivot,
            );
        }
        if kind == LeafKind::Mesh {
            // Three segments, each a little tilted, make a folded leaf.
            for (index, tilt) in [-0.35f32, 0.0, 0.35].into_iter().enumerate() {
                let offset = (index as f32 - 1.0) * half_len * 0.66;
                let folded = long * tilt.cos() + normal * tilt.sin();
                self.push_quad(
                    center + long * offset,
                    normal,
                    folded,
                    short,
                    half_len * 0.34,
                    half_width,
                    sway,
                    phase,
                    pivot,
                );
            }
        }
    }

    /// One quad, centred on `center`, spanned by `long` and `short`.
    #[allow(clippy::too_many_arguments)]
    fn push_quad(
        &mut self,
        center: Vec3,
        normal: Vec3,
        long: Vec3,
        short: Vec3,
        half_len: f32,
        half_width: f32,
        sway: f32,
        phase: f32,
        pivot: Vec3,
    ) {
        let base = self.vertex_count() as u32;
        self.push_vertex(
            center - long * half_len - short * half_width,
            normal,
            [0.0, 1.0],
            sway,
            phase,
            pivot,
        );
        self.push_vertex(
            center + long * half_len - short * half_width,
            normal,
            [1.0, 1.0],
            sway,
            phase,
            pivot,
        );
        self.push_vertex(
            center + long * half_len + short * half_width,
            normal,
            [1.0, 0.0],
            sway,
            phase,
            pivot,
        );
        self.push_vertex(
            center - long * half_len + short * half_width,
            normal,
            [0.0, 0.0],
            sway,
            phase,
            pivot,
        );
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// Sweep a circle along `spine`. `radii` must have the same length.
    pub fn push_tube(
        &mut self,
        spine: &[Vec3],
        radii: &[f32],
        sides: u32,
        cap_start: bool,
        cap_end: bool,
        uv_scale: f32,
        sway: Sway,
    ) {
        if spine.len() < 2 || radii.len() != spine.len() {
            return;
        }
        let sides = sides.max(3) as usize;
        let mut frames: Vec<(Vec3, Vec3)> = Vec::with_capacity(spine.len());
        let mut prev_normal = Vec3::ZERO;
        let mut along = 0.0;

        for i in 0..spine.len() {
            let tangent = if i == 0 {
                spine[1] - spine[0]
            } else if i + 1 == spine.len() {
                spine[i] - spine[i - 1]
            } else {
                spine[i + 1] - spine[i - 1]
            };
            let tangent = safe_normalize(tangent, Vec3::Y);
            let normal = if i == 0 || prev_normal == Vec3::ZERO {
                perpendicular(tangent)
            } else {
                let projected = prev_normal - tangent * prev_normal.dot(tangent);
                if projected.length_squared() < 1e-8 {
                    perpendicular(tangent)
                } else {
                    projected.normalize()
                }
            };
            prev_normal = normal;
            frames.push((tangent, normal));
        }

        let base = self.vertex_count() as u32;
        for (i, (position, radius)) in spine.iter().zip(radii).enumerate() {
            let (_, normal) = frames[i];
            let tangent = frames[i].0;
            let binormal = tangent.cross(normal);
            if i > 0 {
                along += spine[i].distance(spine[i - 1]);
            }
            let t = i as f32 / (spine.len() - 1) as f32;
            let vertex_sway = sway.start + (sway.end - sway.start) * t;
            let vertex_phase = sway.phase_start + (sway.phase_end - sway.phase_start) * t;
            for s in 0..sides {
                let a = s as f32 / sides as f32 * std::f32::consts::TAU;
                let (sin, cos) = a.sin_cos();
                let dir = normal * cos + binormal * sin;
                let uv = [s as f32 / sides as f32, along * uv_scale];
                self.push_vertex(
                    *position + dir * *radius,
                    dir,
                    uv,
                    vertex_sway,
                    vertex_phase,
                    spine[0],
                );
            }
        }

        for ring in 0..spine.len() as u32 - 1 {
            for s in 0..sides as u32 {
                let next = (s + 1) % sides as u32;
                let a = base + ring * sides as u32 + s;
                let b = base + ring * sides as u32 + next;
                let c = base + (ring + 1) * sides as u32 + s;
                let d = base + (ring + 1) * sides as u32 + next;
                self.indices.extend_from_slice(&[a, b, c, b, d, c]);
            }
        }

        if cap_start {
            let center = self.push_vertex(
                spine[0],
                -frames[0].0,
                [0.5, 0.0],
                sway.start,
                sway.phase_start,
                spine[0],
            );
            let ring = base;
            for s in 0..sides as u32 {
                let next = (s + 1) % sides as u32;
                self.indices
                    .extend_from_slice(&[center, ring + next, ring + s]);
            }
        }

        if cap_end {
            let last = spine.len() - 1;
            let tangent = frames[last].0;
            let center = self.push_vertex(
                spine[last],
                tangent,
                [0.5, 1.0],
                sway.end,
                sway.phase_end,
                spine[0],
            );
            let ring = base + last as u32 * sides as u32;
            for s in 0..sides as u32 {
                let next = (s + 1) % sides as u32;
                self.indices
                    .extend_from_slice(&[center, ring + s, ring + next]);
            }
        }
    }

    /// Line-list indices for a wireframe view. Every triangle edge is one line.
    pub fn wireframe_indices(&self) -> Vec<u32> {
        let mut lines = Vec::with_capacity(self.indices.len() * 2);
        for tri in self.indices.chunks_exact(3) {
            lines.extend_from_slice(&[tri[0], tri[1], tri[1], tri[2], tri[2], tri[0]]);
        }
        lines
    }
}

/// The generated tree: bark tubes plus leaf cards.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreeMesh {
    pub bark: MeshData,
    pub leaves: MeshData,
    pub bounds: Bounds,
}

impl TreeMesh {
    pub fn triangle_count(&self) -> usize {
        self.bark.triangle_count() + self.leaves.triangle_count()
    }

    pub fn vertex_count(&self) -> usize {
        self.bark.vertex_count() + self.leaves.vertex_count()
    }

    pub fn is_empty(&self) -> bool {
        self.bark.is_empty() && self.leaves.is_empty()
    }
}

/// Axis-aligned bounds of the generated tree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            min: Vec3::splat(f32::INFINITY),
            max: Vec3::splat(f32::NEG_INFINITY),
        }
    }
}

impl Bounds {
    pub fn add(&mut self, point: Vec3) {
        self.min = self.min.min(point);
        self.max = self.max.max(point);
    }

    pub fn from_meshes(meshes: &[&MeshData]) -> Self {
        let mut bounds = Self::default();
        for mesh in meshes {
            for p in &mesh.positions {
                bounds.add(Vec3::from_array(*p));
            }
        }
        if !bounds.is_valid() {
            bounds = Self {
                min: Vec3::ZERO,
                max: Vec3::ZERO,
            };
        }
        bounds
    }

    pub fn is_valid(&self) -> bool {
        self.min.is_finite()
            && self.max.is_finite()
            && self.min.x <= self.max.x
            && self.min.y <= self.max.y
            && self.min.z <= self.max.z
    }

    pub fn center(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }

    pub fn size(&self) -> Vec3 {
        if self.is_valid() {
            self.max - self.min
        } else {
            Vec3::ZERO
        }
    }
}

/// Normalize, or return `fallback` when the vector is zero or not finite.
pub fn safe_normalize(v: Vec3, fallback: Vec3) -> Vec3 {
    let length = v.length();
    if length.is_finite() && length > 1e-8 {
        v / length
    } else {
        fallback
    }
}

/// Any unit vector at a right angle to `t`.
fn perpendicular(t: Vec3) -> Vec3 {
    let axis = if t.y.abs() < 0.95 { Vec3::Y } else { Vec3::X };
    safe_normalize(axis.cross(t), Vec3::X)
}
