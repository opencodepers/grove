//! Wind motion for a generated tree.
//!
//! The motion is a pure function of the tree, the [`Wind`] settings and the
//! time. It uses no clock and no random numbers, so the same time always gives
//! the same pose. Every vertex carries four baked channels: a sway weight, a
//! phase, the pivot of the branch it hangs from and a trunk weight.
//!
//! [`offset`] is the one source of truth. The app calls it for every vertex,
//! the Unity shader in `engine/unity/` and the Unreal material in
//! `engine/unreal/` follow the same lines, and `src/wind_shader.rs` is a CPU
//! copy of the shader maths that `tests/wind.rs` checks against it.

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
    // the crown leans more than the base.
    let trunk = vertex.trunk.clamp(0.0, 1.0);
    if trunk > 0.0 {
        let gust = gust_at(&wind, time, 0.0);
        let wave = (time * speed * 1.15).sin();
        let lateral = (time * speed * 0.83).cos();
        let lean = TRUNK_TRAVEL * trunk * strength * gust;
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
            // Cards wave on their own, slightly ahead of the branch.
            let grain = leaf_grain(vertex.position, phase);
            let flutter = (time * speed * 4.2 + phase * 2.3 + grain * 3.0).sin();
            let amount = flutter * FLUTTER * gust * sway;
            offset += (direction + side * 0.4) * amount;
            offset.y += amount * 0.6;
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
    if !time.is_finite() || !wind.strength.is_finite() || wind.strength <= 0.0 {
        return;
    }
    let wind = wind.clamped();
    if wind.strength <= 0.0 {
        return;
    }

    for (mesh, leaf) in [(&mut tree.bark, false), (&mut tree.leaves, true)] {
        for index in 0..mesh.positions.len() {
            let position = Vec3::from_array(mesh.positions[index]);
            let vertex = WindVertex {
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
            };
            let offset = offset(&vertex, &wind, time);
            if offset != Vec3::ZERO {
                mesh.positions[index] = (position + offset).to_array();
            }
        }
    }
    tree.bounds = Bounds::from_meshes(&[&tree.bark, &tree.leaves]);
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
