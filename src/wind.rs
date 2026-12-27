//! Wind motion for a generated tree.
//!
//! The motion is a pure function of the tree, the [`Wind`] settings and the
//! time. It uses no clock and no random numbers, so the same time always gives
//! the same pose. Every vertex carries four baked channels: a sway weight, a
//! phase, the pivot of the branch it hangs from and a trunk weight.
//!
//! [`offset`] is the one source of truth. The Unity shader in `engine/unity/`
//! and the Unreal material in `engine/unreal/` follow the same lines, and
//! `src/wind_shader.rs` is a CPU copy of the shader maths that
//! `tests/wind_channels.rs` checks against it.
//!
//! The preview does not call [`offset`] for every vertex: that costs 3.6 ms per
//! frame on the oak. It uses [`PoseCache`], which bakes the phase terms of each
//! vertex once, and then a frame is arithmetic only. The two give the same pose
//! to within a tenth of a millimetre, and a test holds them together.

use crate::mesh::{Bounds, TreeMesh};
use crate::model::Wind;
use glam::Vec3;

/// Largest travel of a fully flexible point, in meters, at strength 1.
pub const TIP_TRAVEL: f32 = 0.55;
/// Extra flutter of a leaf card, in meters.
pub const FLUTTER: f32 = 0.07;
/// Travel of the crown when the whole tree leans, in meters, at strength 1.
pub const TRUNK_TRAVEL: f32 = 0.03;
/// Share of the sway that becomes a dip below the sway line.
pub const ARC_DIP: f32 = 0.12;

/// One vertex as the shaders see it: the four baked channels plus two flags.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindVertex {
    /// Vertex position in tree space, in meters.
    pub position: Vec3,
    /// The point the branch hangs from, in meters. Baked in UV2 and UV3.x.
    pub pivot: Vec3,
    /// How far along its branch the vertex sits, 0 to 1. Baked in UV1.x.
    pub sway: f32,
    /// Phase of the branch, in radians. Baked in UV1.y.
    pub phase: f32,
    /// Trunk weight, 0 at the ground and 1 at the crown. Baked in UV3.y.
    pub trunk: f32,
    /// Leaf cards add their own flutter on top of the branch sway.
    pub leaf: bool,
}

/// Default times for `frames` still frames at `fps`, starting at zero.
pub fn frame_times(frames: usize, fps: f32) -> Vec<f32> {
    let fps = if fps.is_finite() && fps > 0.01 {
        fps
    } else {
        4.0
    };
    (0..frames).map(|frame| frame as f32 / fps).collect()
}

impl TreeMesh {
    /// A copy of this tree, posed in the wind at `time` seconds.
    pub fn wind_at(&self, wind: &Wind, time: f32) -> TreeMesh {
        let mut tree = self.clone();
        apply(&mut tree, wind, time);
        tree
    }

    /// Pose this tree into `out` at `time` seconds, reusing `out`'s buffers and
    /// the baked terms in `cache`.
    ///
    /// The weights are baked in the mesh and the phase terms are baked in the
    /// cache, so a frame reads a few numbers per vertex and writes one
    /// position. It has no sine, no cosine and no square root per vertex, and
    /// makes no allocation after the first frame.
    pub fn wind_into(&self, out: &mut TreeMesh, cache: &mut PoseCache, wind: &Wind, time: f32) {
        if !cache.matches(self) {
            cache.bake(self);
        }
        let same_shape = out.bark.positions.len() == self.bark.positions.len()
            && out.roots.positions.len() == self.roots.positions.len()
            && out.leaves.positions.len() == self.leaves.positions.len()
            && out.bark.indices == self.bark.indices
            && out.roots.indices == self.roots.indices
            && out.leaves.indices == self.leaves.indices;
        if !same_shape {
            // A new tree, a new LOD or a new growth value changes the mesh.
            // Take a copy once; the following frames reuse it.
            out.bark = self.bark.clone();
            out.roots = self.roots.clone();
            out.leaves = self.leaves.clone();
        }
        if !time.is_finite() || !wind.is_moving() {
            out.bark.positions.copy_from_slice(&self.bark.positions);
            out.roots.positions.copy_from_slice(&self.roots.positions);
            out.leaves.positions.copy_from_slice(&self.leaves.positions);
        } else {
            let wind = wind.clamped();
            let frame = Frame::new(&wind, time.max(0.0));
            pose_terms(&self.bark, &mut out.bark, &cache.bark, &frame, false);
            pose_terms(&self.roots, &mut out.roots, &cache.roots, &frame, false);
            pose_terms(&self.leaves, &mut out.leaves, &cache.leaves, &frame, true);
        }
        out.bounds = Bounds::from_meshes(&[&out.bark, &out.leaves]);
    }
}

/// The per-vertex terms the fast pose path needs, baked once for one tree.
///
/// Each vertex stores the sin and cos of the phase factors its branch uses,
/// plus the arc of its lever. The frame then reads them and multiplies: no
/// per-vertex `sin`, `cos` or `sqrt`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PoseCache {
    bark: Vec<VertexTerms>,
    roots: Vec<VertexTerms>,
    leaves: Vec<VertexTerms>,
    fingerprint: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct VertexTerms {
    /// sin and cos of the branch phase.
    branch: [f32; 2],
    /// sin and cos of phase * 1.7, the lateral sway.
    lateral: [f32; 2],
    /// sin and cos of phase * 0.7, the gust pulse.
    gust_pulse: [f32; 2],
    /// sin and cos of phase * 1.9, the gust ripple.
    gust_ripple: [f32; 2],
    /// sin and cos of phase * 2.3 + leaf grain * 3.0, the flutter.
    leaf: [f32; 2],
    /// Horizontal arm over the lever length: the dip of the arc.
    arc: f32,
}

impl PoseCache {
    /// Bake every term from `tree` once. A frame after this reuses them.
    pub fn bake(&mut self, tree: &TreeMesh) {
        self.bark.clear();
        self.roots.clear();
        self.leaves.clear();
        bake_mesh(&tree.bark, &mut self.bark, false);
        bake_mesh(&tree.roots, &mut self.roots, false);
        bake_mesh(&tree.leaves, &mut self.leaves, true);
        self.fingerprint = fingerprint(tree);
    }

    fn matches(&self, tree: &TreeMesh) -> bool {
        self.bark.len() == tree.bark.positions.len()
            && self.roots.len() == tree.roots.positions.len()
            && self.leaves.len() == tree.leaves.positions.len()
            && self.fingerprint == fingerprint(tree)
    }

    /// The bytes one tree's cache holds, for the performance page.
    pub fn bytes(&self) -> usize {
        (self.bark.len() + self.roots.len() + self.leaves.len())
            * std::mem::size_of::<VertexTerms>()
    }
}

fn bake_mesh(data: &crate::mesh::MeshData, out: &mut Vec<VertexTerms>, leaf: bool) {
    out.reserve(data.positions.len());
    for index in 0..data.positions.len() {
        let phase = data.phase.get(index).copied().unwrap_or(0.0);
        let position = Vec3::from_array(data.positions[index]);
        let pivot = data
            .pivots
            .get(index)
            .map(|p| Vec3::from_array(*p))
            .unwrap_or(position);
        let lever = position - pivot;
        let length = lever.length();
        let arm = Vec3::new(lever.x, 0.0, lever.z).length();
        let arc = if length > 1e-4 { arm / length } else { 0.0 };
        let leaf_phase = phase * 2.3
            + if leaf {
                leaf_grain(position, phase) * 3.0
            } else {
                0.0
            };
        out.push(VertexTerms {
            branch: sincos(phase),
            lateral: sincos(phase * 1.7),
            gust_pulse: sincos(phase * 0.7),
            gust_ripple: sincos(phase * 1.9),
            leaf: sincos(leaf_phase),
            arc,
        });
    }
}

fn sincos(angle: f32) -> [f32; 2] {
    [angle.sin(), angle.cos()]
}

/// A cheap stamp of the tree, so a cache from another tree is never used.
fn fingerprint(tree: &TreeMesh) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for data in [&tree.bark, &tree.roots, &tree.leaves] {
        hash = hash.wrapping_mul(0x100_0000_01b3) ^ data.positions.len() as u64;
        for index in [0, data.positions.len().saturating_sub(1)] {
            if let Some(position) = data.positions.get(index) {
                for value in position {
                    hash = hash.wrapping_mul(0x100_0000_01b3) ^ u64::from(value.to_bits());
                }
            }
        }
    }
    hash
}

/// The clocks of one frame, as sin and cos pairs. Every per-vertex term is a
/// sum of one of these and a baked phase, so the frame needs no trig per
/// vertex.
struct Frame {
    direction: Vec3,
    side: Vec3,
    strength: f32,
    trunk_strength: f32,
    flutter_strength: f32,
    gust_amount: f32,
    wave: [f32; 2],
    lateral: [f32; 2],
    pulse: [f32; 2],
    ripple: [f32; 2],
    flutter: [f32; 2],
    trunk_gust: f32,
}

impl Frame {
    fn new(wind: &Wind, time: f32) -> Self {
        let speed = wind.speed;
        let wave = sincos(time * speed * 1.15);
        let lateral = sincos(time * speed * 0.83);
        let pulse = sincos(time * speed * wind.gust_scale * 0.6);
        let ripple = sincos(time * speed * wind.gust_scale * 1.35);
        let flutter = sincos(time * speed * 4.2);
        let direction = wind.direction();
        let trunk_gust = (1.0 + wind.gust_amount * (0.65 * pulse[0] + 0.35 * ripple[0])).max(0.0);
        Self {
            direction,
            side: Vec3::new(-direction.z, 0.0, direction.x),
            strength: wind.strength,
            trunk_strength: wind.trunk.clamp(0.0, 2.0),
            flutter_strength: wind.flutter.clamp(0.0, 2.0),
            gust_amount: wind.gust_amount,
            wave,
            lateral,
            pulse,
            ripple,
            flutter,
            trunk_gust,
        }
    }
}

/// The same maths as [`offset`], with the per-vertex trig replaced by the baked
/// terms. `tests/wind_channels.rs` checks the two agree within a tenth of a
/// millimetre on a real tree.
fn pose_terms(
    source: &crate::mesh::MeshData,
    target: &mut crate::mesh::MeshData,
    terms: &[VertexTerms],
    frame: &Frame,
    leaf: bool,
) {
    let empty = VertexTerms::default();
    for index in 0..source.positions.len() {
        let position = Vec3::from_array(source.positions[index]);
        let t = terms.get(index).unwrap_or(&empty);
        let mut offset = Vec3::ZERO;

        // The trunk lean: the whole tree, no branch phase.
        let trunk = source
            .trunk
            .get(index)
            .copied()
            .unwrap_or(0.0)
            .clamp(0.0, 1.0);
        if trunk > 0.0 && frame.trunk_strength > 0.0 {
            let lean =
                TRUNK_TRAVEL * trunk * frame.strength * frame.trunk_gust * frame.trunk_strength;
            offset += frame.direction * (frame.wave[0] * lean)
                + frame.side * (frame.lateral[1] * lean * 0.35);
        }

        let sway = source
            .sway
            .get(index)
            .copied()
            .unwrap_or(0.0)
            .clamp(0.0, 1.0)
            * frame.strength;
        if sway > 0.0 {
            let pulse = frame.pulse[0] * t.gust_pulse[1] + frame.pulse[1] * t.gust_pulse[0];
            let ripple = frame.ripple[0] * t.gust_ripple[1] + frame.ripple[1] * t.gust_ripple[0];
            let gust = (1.0 + frame.gust_amount * (0.65 * pulse + 0.35 * ripple)).max(0.0);

            let wave = frame.wave[0] * t.branch[1] + frame.wave[1] * t.branch[0];
            let lateral = frame.lateral[1] * t.lateral[1] - frame.lateral[0] * t.lateral[0];
            let amplitude = TIP_TRAVEL * sway * gust;
            offset +=
                frame.direction * (wave * amplitude) + frame.side * (lateral * amplitude * 0.35);
            offset.y -= t.arc * amplitude * ARC_DIP * wave.abs();

            if leaf && frame.flutter_strength > 0.0 {
                let flutter = frame.flutter[0] * t.leaf[1] + frame.flutter[1] * t.leaf[0];
                let amount = flutter * FLUTTER * gust * sway * frame.flutter_strength;
                offset += (frame.direction + frame.side * 0.4) * amount;
                offset.y += amount * 0.6;
            }
        }

        target.positions[index] = (position + offset).to_array();
    }
}

/// The offset this vertex gets at `time`. Every implementation follows this
/// function: the app, the Unity shader and the Unreal shader.
pub fn offset(vertex: &WindVertex, wind: &Wind, time: f32) -> Vec3 {
    if !time.is_finite() || !vertex.position.is_finite() || !wind.strength.is_finite() {
        return Vec3::ZERO;
    }
    let wind = wind.clamped();
    let strength = wind.strength;
    if strength <= 0.0 {
        return Vec3::ZERO;
    }
    let time = time.max(0.0);
    let speed = wind.speed;
    let direction = wind.direction();
    let side = Vec3::new(-direction.z, 0.0, direction.x);
    let phase = if vertex.phase.is_finite() {
        vertex.phase
    } else {
        0.0
    };

    let mut offset = Vec3::ZERO;

    // The trunk carries the whole tree. It is slow, it has no branch phase, and
    // the crown leans more than the base. Its own strength dials it up or down.
    let trunk = vertex.trunk.clamp(0.0, 1.0);
    let trunk_strength = wind.trunk.clamp(0.0, 2.0);
    if trunk > 0.0 && trunk_strength > 0.0 {
        let gust = gust_at(&wind, time, 0.0);
        let wave = (time * speed * 1.15).sin();
        let lateral = (time * speed * 0.83).cos();
        let lean = TRUNK_TRAVEL * trunk * strength * gust * trunk_strength;
        offset += direction * (wave * lean) + side * (lateral * lean * 0.35);
    }

    // The branch sways on its own, with its own phase.
    let sway = vertex.sway.clamp(0.0, 1.0) * strength;
    if sway > 0.0 {
        let gust = gust_at(&wind, time, phase);
        let wave = (time * speed * 1.15 + phase).sin();
        let lateral = (time * speed * 0.83 + phase * 1.7).cos();
        let amplitude = TIP_TRAVEL * sway * gust;
        offset += direction * (wave * amplitude) + side * (lateral * amplitude * 0.35);

        // The vertex bends about its pivot, so the dip below the sway line
        // grows with the horizontal distance from it. A branch base does not
        // dip; a tip does.
        let lever = vertex.position - vertex.pivot;
        let length = lever.length();
        if length > 1e-4 {
            let arm = Vec3::new(lever.x, 0.0, lever.z).length();
            offset.y -= arm / length * amplitude * ARC_DIP * wave.abs();
        }

        if vertex.leaf {
            // Cards wave on their own, slightly ahead of the branch. The
            // flutter control scales only this term, not the branch sway.
            let flutter_strength = wind.flutter.clamp(0.0, 2.0);
            if flutter_strength > 0.0 {
                let grain = leaf_grain(vertex.position, phase);
                let flutter = (time * speed * 4.2 + phase * 2.3 + grain * 3.0).sin();
                let amount = flutter * FLUTTER * gust * sway * flutter_strength;
                offset += (direction + side * 0.4) * amount;
                offset.y += amount * 0.6;
            }
        }
    }

    offset
}

/// The gust factor at `time` for the whole tree. The gust graph and the tests
/// read this one function, so the curve on screen is the curve in the wind.
pub fn gust(wind: &Wind, time: f32) -> f32 {
    gust_at(wind, time, 0.0)
}

/// How far a fully flexible point bends at `time`, in meters. The timeline
/// draws this over the loop, so the shape of the gusts is visible.
pub fn bend(wind: &Wind, time: f32) -> f32 {
    let wind = wind.clamped();
    TIP_TRAVEL * wind.strength * gust(&wind, time)
}

/// The gust factor: a slow pulse and a faster ripple, both tied to the branch
/// phase so the whole tree does not pump at once.
fn gust_at(wind: &Wind, time: f32, phase: f32) -> f32 {
    let pulse = (time * wind.speed * wind.gust_scale * 0.6 + phase * 0.7).sin();
    let ripple = (time * wind.speed * wind.gust_scale * 1.35 + phase * 1.9).sin();
    (1.0 + wind.gust_amount * (0.65 * pulse + 0.35 * ripple)).max(0.0)
}

/// Bend `tree` into the wind pose at `time` seconds. Strength 0 leaves it alone.
pub fn apply(tree: &mut TreeMesh, wind: &Wind, time: f32) {
    if !time.is_finite() || !wind.is_moving() {
        return;
    }
    let wind = wind.clamped();

    for (mesh, leaf) in [
        (&mut tree.bark, false),
        (&mut tree.roots, false),
        (&mut tree.leaves, true),
    ] {
        for index in 0..mesh.positions.len() {
            let position = Vec3::from_array(mesh.positions[index]);
            let vertex = vertex_at(mesh, index, position, leaf);
            let offset = offset(&vertex, &wind, time);
            if offset != Vec3::ZERO {
                mesh.positions[index] = (position + offset).to_array();
            }
        }
    }
    tree.bounds = Bounds::from_meshes(&[&tree.bark, &tree.leaves]);
}

/// One vertex as the wind maths reads it: the position plus the baked weights.
fn vertex_at(mesh: &crate::mesh::MeshData, index: usize, position: Vec3, leaf: bool) -> WindVertex {
    WindVertex {
        position,
        pivot: mesh
            .pivots
            .get(index)
            .map(|p| Vec3::from_array(*p))
            .unwrap_or(position),
        sway: mesh.sway.get(index).copied().unwrap_or(0.0),
        phase: mesh.phase.get(index).copied().unwrap_or(0.0),
        trunk: mesh.trunk.get(index).copied().unwrap_or(0.0),
        leaf,
    }
}

/// Per-corner value for leaf flutter, so the four corners move differently.
///
/// It is two smooth waves on purpose: a hash built from `fract(sin(x) * big)`
/// amplifies rounding, so the CPU and the GPU would not agree on it.
fn leaf_grain(position: Vec3, phase: f32) -> f32 {
    let a = position.x * 3.1 + position.y * 5.7 + position.z * 2.3;
    let b = -1.7 * position.x + 4.3 * position.y + 6.1 * position.z;
    0.5 * ((a * 4.0 + phase * 2.0).sin() + (b * 4.0 - phase * 1.3).sin())
}
