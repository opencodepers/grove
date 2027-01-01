//! CPU mesh data and the small builders that make bark tubes and leaf cards.

use crate::model::LeafKind;
use glam::Vec3;

/// Vertex data for one material. Positions, normals and UVs are parallel arrays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshData {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// A colour multiplier per vertex. White keeps the material colour.
    pub colors: Vec<[f32; 3]>,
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
    /// Sway response of the zone that owns this vertex, 0 to 1. Baked in
    /// UV4.x. A missing value means 1.
    pub sway_response: Vec<f32>,
    /// Flutter response of the zone that owns this vertex, 0 to 1. Baked in
    /// UV4.y. A missing value means 1.
    pub flutter_response: Vec<f32>,
    /// How much sun and sky reaches this vertex, 0 to 1. Leaves inside the
    /// crown and the limbs under it are darker than the sunlit crown edge, so
    /// the viewport can draw soft self-shadowing. A missing value means 1.
    pub shade: Vec<f32>,
    /// Baked per-vertex ambient occlusion, 1 is open sky. Missing means 1.
    pub ao: Vec<f32>,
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

/// How one leaf mesh is built: the kind, the cards in it, the fold angle and
/// the card size, plus the gap between the front and the back face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafShape {
    pub kind: LeafKind,
    /// Cards per leaf in the Cards kind. 1 to 4.
    pub cards: u32,
    /// The fold along the middle of a card, in degrees. 0 keeps it flat.
    pub fold_degrees: f32,
    /// Card width and height, as a fraction of the leaf size.
    pub width: f32,
    pub height: f32,
    /// The gap between the front and the back face, in metres. 0 writes one
    /// face and follows the Two-sided tick.
    pub back_spacing: f32,
}

impl Default for LeafShape {
    fn default() -> Self {
        Self {
            kind: LeafKind::Cards,
            cards: 1,
            fold_degrees: 0.0,
            width: 1.0,
            height: 1.0,
            back_spacing: 0.0,
        }
    }
}

impl LeafShape {
    /// The angle between the two halves of a card, in radians.
    pub fn fold(&self) -> f32 {
        self.fold_degrees.clamp(-90.0, 90.0).to_radians()
    }

    /// The cards one leaf mesh holds, before the fold splits a card in two.
    fn quads(&self) -> usize {
        match self.kind {
            LeafKind::Cards => self.cards.clamp(1, 4) as usize,
            LeafKind::Crossed => 2,
            LeafKind::Mesh => 3,
        }
    }

    /// Triangles one leaf mesh writes, back face included. The generator and
    /// the Meshes page both use this, so the counts always match.
    pub fn triangles(&self) -> usize {
        let folded = self.fold().abs() > 1e-3 && self.kind != LeafKind::Mesh;
        let per_quad = if folded { 4 } else { 2 };
        let faces = if self.back_spacing > 1e-4 { 2 } else { 1 };
        per_quad * self.quads() * faces
    }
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
        self.colors.push([1.0, 1.0, 1.0]);
        self.sway.push(sway);
        // Wrapped into 0..2π so the documented scale is a single turn.
        self.phase.push(phase.rem_euclid(std::f32::consts::TAU));
        self.pivots.push(pivot.to_array());
        self.trunk.push(0.0);
        self.sway_response.push(1.0);
        self.flutter_response.push(1.0);
        self.shade.push(1.0);
        self.ao.push(1.0);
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
    #[allow(clippy::too_many_arguments)]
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
        shape: &LeafShape,
        roll: f32,
        pitch: f32,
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
        let mut long = hint * cos + normal.cross(hint) * sin;
        let mut normal = rotate_axis(normal, long, roll);
        let mut short = normal.cross(long);
        long = rotate_axis(long, short, pitch);
        normal = rotate_axis(normal, short, pitch);
        short = normal.cross(long);
        let half_len = length * 0.5 * shape.height.max(0.1);
        let half_width = length * width_ratio.clamp(0.01, 1.0) * 0.5 * shape.width.max(0.1);
        let fold = shape.fold();

        // A card with a back face writes the whole shape twice. The back copy
        // sits `back_spacing` behind the front one, along the normal, so a
        // leaf lit from behind shows its back material and not the front one.
        let copies = if shape.back_spacing > 1e-4 { 2 } else { 1 };
        for copy in 0..copies {
            let center = if copy == 0 {
                center
            } else {
                center - normal * shape.back_spacing
            };
            self.push_leaf(
                center, normal, long, short, half_len, half_width, fold, sway, phase, pivot, shape,
            );
        }
    }

    /// The cards one leaf mesh holds, in the shape the Meshes page chose.
    #[allow(clippy::too_many_arguments)]
    fn push_leaf(
        &mut self,
        center: Vec3,
        normal: Vec3,
        long: Vec3,
        short: Vec3,
        half_len: f32,
        half_width: f32,
        fold: f32,
        sway: f32,
        phase: f32,
        pivot: Vec3,
        shape: &LeafShape,
    ) {
        match shape.kind {
            LeafKind::Cards => {
                // The cards fan around the long axis, so one leaf reads as one
                // leaf and two cards give it bulk from two sides.
                let count = shape.cards.clamp(1, 4);
                for index in 0..count {
                    let turn = std::f32::consts::PI * index as f32 / count as f32;
                    let (sin, cos) = turn.sin_cos();
                    let turned = normal * cos + short * sin;
                    let side = turned.cross(long);
                    self.push_folded(
                        center, turned, long, side, half_len, half_width, fold, sway, phase, pivot,
                    );
                }
            }
            LeafKind::Crossed => {
                // The second card stands at a right angle to the first.
                self.push_folded(
                    center, normal, long, short, half_len, half_width, fold, sway, phase, pivot,
                );
                self.push_folded(
                    center, short, long, normal, half_len, half_width, fold, sway, phase, pivot,
                );
            }
            LeafKind::Mesh => {
                // Three segments along the length. The middle one stays flat
                // and the two outer ones lean by the fold.
                for (index, tilt) in [-fold, 0.0, fold].into_iter().enumerate() {
                    let offset = (index as f32 - 1.0) * half_len * 0.66;
                    let (sin, cos) = tilt.sin_cos();
                    let tilted = long * cos + normal * sin;
                    self.push_quad(
                        center + long * offset,
                        normal,
                        tilted,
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
    }

    /// One card, bent along its middle when `fold` is not zero. The two halves
    /// meet at the crease, so the card keeps its length.
    #[allow(clippy::too_many_arguments)]
    fn push_folded(
        &mut self,
        center: Vec3,
        normal: Vec3,
        long: Vec3,
        short: Vec3,
        half_len: f32,
        half_width: f32,
        fold: f32,
        sway: f32,
        phase: f32,
        pivot: Vec3,
    ) {
        if fold.abs() <= 1e-3 {
            self.push_quad(
                center, normal, long, short, half_len, half_width, sway, phase, pivot,
            );
            return;
        }
        let half = fold * 0.5;
        let (sin, cos) = half.sin_cos();
        let near = long * cos - normal * sin;
        let far = long * cos + normal * sin;
        let near_center = center - long * (half_len * 0.5);
        let far_center = center + long * (half_len * 0.5);
        self.push_quad(
            near_center,
            near.cross(short),
            near,
            short,
            half_len * 0.5,
            half_width,
            sway,
            phase,
            pivot,
        );
        self.push_quad(
            far_center,
            far.cross(short),
            far,
            short,
            half_len * 0.5,
            half_width,
            sway,
            phase,
            pivot,
        );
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
    #[allow(clippy::too_many_arguments)]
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
        self.push_tube_relief(
            spine,
            radii,
            sides,
            cap_start,
            cap_end,
            uv_scale,
            sway,
            &crate::tree::relief::BarkRelief::default(),
        );
    }

    /// Sweep a circle along `spine` and move its skin along the normal from
    /// the bark depth pattern. `relief.subdiv` adds rings around and along the
    /// tube so the relief has vertices to move; `relief.height` 0 keeps the
    /// exact smooth tube of [`MeshData::push_tube`].
    #[allow(clippy::too_many_arguments)]
    pub fn push_tube_relief(
        &mut self,
        spine: &[Vec3],
        radii: &[f32],
        sides: u32,
        cap_start: bool,
        cap_end: bool,
        uv_scale: f32,
        sway: Sway,
        relief: &crate::tree::relief::BarkRelief,
    ) {
        if spine.len() < 2 || radii.len() != spine.len() {
            return;
        }
        let relief_on = relief.active();
        // Subdivide only where the tube is thick enough to carry the detail:
        // trunks and main limbs get the full subdivision, twigs and grass
        // stems keep their rings and just move their existing vertices.
        let max_radius = radii.iter().cloned().fold(0.0f32, f32::max);
        let thickness_detail = 1 + (max_radius / 0.12).floor().clamp(0.0, 3.0) as u32;
        let subdiv = if relief_on {
            relief.subdiv.clamp(1, 4).min(thickness_detail) as usize
        } else {
            1
        };
        let sides_orig = sides.max(3) as usize;
        let sides = if relief_on && subdiv > 1 {
            (sides_orig * subdiv).clamp(sides_orig, 64)
        } else {
            sides_orig
        };
        // Subdivide rings: each original segment gets `subdiv` steps, then the
        // final endpoint closes the tube.
        let mut ring_positions: Vec<Vec3> = Vec::new();
        let mut ring_radii: Vec<f32> = Vec::new();
        if subdiv > 1 {
            for i in 0..spine.len() - 1 {
                for k in 0..subdiv {
                    let t = k as f32 / subdiv as f32;
                    ring_positions.push(spine[i].lerp(spine[i + 1], t));
                    ring_radii.push(radii[i] + (radii[i + 1] - radii[i]) * t);
                }
            }
            ring_positions.push(*spine.last().unwrap());
            ring_radii.push(*radii.last().unwrap());
        } else {
            ring_positions.extend_from_slice(spine);
            ring_radii.extend_from_slice(radii);
        }
        let ring_count = ring_positions.len();
        let mut frames: Vec<(Vec3, Vec3)> = Vec::with_capacity(ring_count);
        let mut prev_normal = Vec3::ZERO;
        let mut along = 0.0;

        for i in 0..ring_count {
            let tangent = if i == 0 {
                ring_positions[1] - ring_positions[0]
            } else if i + 1 == ring_count {
                ring_positions[i] - ring_positions[i - 1]
            } else {
                ring_positions[i + 1] - ring_positions[i - 1]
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
        for i in 0..ring_count {
            let position = ring_positions[i];
            let radius = ring_radii[i];
            let (_, normal) = frames[i];
            let tangent = frames[i].0;
            let binormal = tangent.cross(normal);
            if i > 0 {
                along += ring_positions[i].distance(ring_positions[i - 1]);
            }
            let t = i as f32 / (ring_count - 1) as f32;
            let vertex_sway = sway.start + (sway.end - sway.start) * t;
            let vertex_phase = sway.phase_start + (sway.phase_end - sway.phase_start) * t;
            for s in 0..sides {
                let u_frac = s as f32 / sides as f32;
                let a = u_frac * std::f32::consts::TAU;
                let (sin, cos) = a.sin_cos();
                let dir = normal * cos + binormal * sin;
                // Use arc length along the tube instead of world height so the
                // relief pattern moves and rotates with the branch.
                let disp = crate::tree::relief::bark_displacement(u_frac, along, radius, relief);
                let uv = [u_frac, along * uv_scale];
                self.push_vertex(
                    position + dir * (radius + disp),
                    dir,
                    uv,
                    vertex_sway,
                    vertex_phase,
                    spine[0],
                );
            }
        }

        for ring in 0..ring_count as u32 - 1 {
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
                ring_positions[0],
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
            let last = ring_count - 1;
            let tangent = frames[last].0;
            let center = self.push_vertex(
                ring_positions[last],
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

    /// A curved ribbon along `spine`: a thin strip with a full width at each
    /// point. Grass blades use it. `width_axis` is the preferred direction of
    /// the width; the strip keeps that direction square to the spine. The strip
    /// writes both faces, so it reads from any side. UVs stay inside one cell
    /// of the 2x2 leaf atlas, like a leaf card.
    #[allow(clippy::too_many_arguments)]
    pub fn push_ribbon(
        &mut self,
        spine: &[Vec3],
        widths: &[f32],
        width_axis: Vec3,
        cell: u32,
        sway: Sway,
        pivot: Vec3,
    ) {
        if spine.len() < 2 || widths.len() != spine.len() {
            return;
        }
        let columns = crate::tree::leaf_atlas::ATLAS_COLUMNS.max(1) as f32;
        let rows = crate::tree::leaf_atlas::ATLAS_ROWS.max(1) as f32;
        let column = (cell % crate::tree::leaf_atlas::ATLAS_COLUMNS.max(1)) as f32;
        let row = ((cell / crate::tree::leaf_atlas::ATLAS_COLUMNS.max(1))
            % crate::tree::leaf_atlas::ATLAS_ROWS.max(1)) as f32;
        let uv = |u: f32, v: f32| [(u + column) / columns, (v + row) / rows];

        let mut frames: Vec<(Vec3, Vec3)> = Vec::with_capacity(spine.len());
        for i in 0..spine.len() {
            let tangent = if i == 0 {
                spine[1] - spine[0]
            } else if i + 1 == spine.len() {
                spine[i] - spine[i - 1]
            } else {
                spine[i + 1] - spine[i - 1]
            };
            let tangent = safe_normalize(tangent, Vec3::Y);
            let projected = width_axis - tangent * width_axis.dot(tangent);
            let side = if projected.length_squared() > 1e-8 {
                projected.normalize()
            } else {
                perpendicular(tangent)
            };
            let normal = safe_normalize(tangent.cross(side), Vec3::Y);
            frames.push((side, normal));
        }

        for face in 0..2 {
            let flip = face == 1;
            let base = self.vertex_count() as u32;
            for i in 0..spine.len() {
                let t = i as f32 / (spine.len() - 1) as f32;
                let (side, normal) = frames[i];
                let normal = if flip { -normal } else { normal };
                let offset = if flip {
                    -frames[i].1 * 0.0008
                } else {
                    Vec3::ZERO
                };
                let half = widths[i].max(0.0) * 0.5;
                let vertex_sway = sway.start + (sway.end - sway.start) * t;
                let vertex_phase = sway.phase_start + (sway.phase_end - sway.phase_start) * t;
                let center = spine[i] + offset;
                self.push_vertex(
                    center - side * half,
                    normal,
                    uv(0.0, t),
                    vertex_sway,
                    vertex_phase,
                    pivot,
                );
                self.push_vertex(
                    center + side * half,
                    normal,
                    uv(1.0, t),
                    vertex_sway,
                    vertex_phase,
                    pivot,
                );
            }
            for i in 0..spine.len() as u32 - 1 {
                let l0 = base + i * 2;
                let r0 = l0 + 1;
                let l1 = l0 + 2;
                let r1 = l0 + 3;
                if flip {
                    self.indices.extend_from_slice(&[l0, r0, l1, r0, r1, l1]);
                } else {
                    self.indices.extend_from_slice(&[l0, l1, r0, r0, l1, r1]);
                }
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

/// One bone of the wind skeleton. A bone follows one bark tube from its base
/// to its tip, and its parent is the tube it grows from.
#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    pub head: [f32; 3],
    pub tail: [f32; 3],
    pub parent: Option<usize>,
    pub sway_start: f32,
    pub sway_end: f32,
    pub phase_start: f32,
    pub phase_end: f32,
    /// Sway response of the trunk zone, 0 to 1. The whole-tree lean weights
    /// of the mesh are already scaled by it, so the bake scales its bone
    /// weights with it too. 0 holds the crown straight.
    pub trunk_response: f32,
}

/// The wind skeleton and the bone each vertex belongs to. The arrays match
/// the vertices of `TreeMesh::bark` and `TreeMesh::leaves` in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skeleton {
    pub bones: Vec<Bone>,
    pub bark_joints: Vec<u32>,
    pub leaves_joints: Vec<u32>,
}

/// The generated tree: bark tubes, roots below the trunk and leaf cards.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreeMesh {
    pub bark: MeshData,
    /// Root tubes under the trunk base, with bark material and wind channels.
    /// Empty when the root system is off.
    pub roots: MeshData,
    pub leaves: MeshData,
    /// Bounds of the above-ground tree. Root meshes carry their own bounds.
    pub bounds: Bounds,
    /// The wind bones and per-vertex bone indices. Empty for meshes that are
    /// not generated trees, such as billboards and collision proxies.
    pub skeleton: Skeleton,
    /// Branch tube index of each bark vertex, for picking a branch in the
    /// viewport. Empty for meshes not built from a tube structure.
    pub bark_tube: Vec<u32>,
    /// Parent tube index of each leaf vertex, the leaf cluster it belongs to.
    /// Empty for meshes not built from a tube structure.
    pub leaf_tube: Vec<u32>,
}

impl TreeMesh {
    pub fn triangle_count(&self) -> usize {
        self.bark.triangle_count() + self.roots.triangle_count() + self.leaves.triangle_count()
    }

    pub fn vertex_count(&self) -> usize {
        self.bark.vertex_count() + self.roots.vertex_count() + self.leaves.vertex_count()
    }

    pub fn is_empty(&self) -> bool {
        self.bark.is_empty() && self.roots.is_empty() && self.leaves.is_empty()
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
/// Turn `v` around `axis` by `angle` radians. The axis is normalized first.
pub(crate) fn rotate_axis(v: Vec3, axis: Vec3, angle: f32) -> Vec3 {
    if angle.abs() < 1e-8 || axis.length_squared() < 1e-12 {
        return v;
    }
    let axis = axis.normalize();
    let (sin, cos) = angle.sin_cos();
    v * cos + axis.cross(v) * sin + axis * axis.dot(v) * (1.0 - cos)
}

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
