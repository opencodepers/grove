//! Bake Grove's CPU wind into a looping glTF animation on the tree skeleton.
//!
//! The mesh already has one bone per bark tube in its [`crate::mesh::Skeleton`].
//! For each key we ask [`crate::wind::offset`] for the tip offset of every bone
//! and turn that offset into a shortest-arc rotation about the bone base. Child
//! bones store the rotation relative to their parent, so only rotation channels
//! are written. The first key is copied to the last key, which makes the clip
//! loop on its own.

use crate::mesh::TreeMesh;
use crate::model::Wind;
use crate::wind::{self, WindVertex};
use glam::{Quat, Vec3};

/// Name of the glTF animation clip.
pub const ANIMATION_NAME: &str = "wind";
/// Longest clip Grove writes, in seconds.
pub const MAX_SECONDS: f32 = 10.0;
/// Shortest clip Grove writes, in seconds.
pub const MIN_SECONDS: f32 = 0.5;
/// Most frames per second Grove writes.
pub const MAX_FPS: u32 = 60;
/// Fewest frames per second Grove writes.
pub const MIN_FPS: u32 = 5;

/// Settings for the wind bake. The default is off, so the static export stays
/// the default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindBake {
    pub enabled: bool,
    pub seconds: f32,
    pub fps: u32,
}

impl Default for WindBake {
    fn default() -> Self {
        Self {
            enabled: false,
            seconds: 4.0,
            fps: 30,
        }
    }
}

impl WindBake {
    /// Clamp the values to the range the exporter accepts.
    pub fn clamped(&self) -> Self {
        Self {
            enabled: self.enabled,
            seconds: if self.seconds.is_finite() {
                self.seconds.clamp(MIN_SECONDS, MAX_SECONDS)
            } else {
                4.0
            },
            fps: self.fps.clamp(MIN_FPS, MAX_FPS),
        }
    }

    /// Length of the clip in seconds.
    pub fn duration(&self) -> f32 {
        self.clamped().seconds
    }

    /// Number of keys, including the repeated first key at the end.
    pub fn key_count(&self) -> usize {
        let bake = self.clamped();
        let frames = ((bake.seconds * bake.fps as f32).round() as usize).max(1);
        frames + 1
    }

    /// Times of the keys from zero to the duration, with the last key at the
    /// exact duration.
    pub fn times(&self) -> Vec<f32> {
        let bake = self.clamped();
        let frames = self.key_count() - 1;
        (0..=frames)
            .map(|index| bake.seconds * index as f32 / frames as f32)
            .collect()
    }
}

/// The sampled rotations of one clip. `rotations[bone][key]` is a quaternion in
/// glTF order `[x, y, z, w]`, relative to the parent bone.
#[derive(Clone, Debug, PartialEq)]
pub struct WindClip {
    pub times: Vec<f32>,
    pub rotations: Vec<Vec<[f32; 4]>>,
}

/// Sample the CPU wind on every bone of the tree over one loop.
pub fn bake_clip(mesh: &TreeMesh, wind: &Wind, bake: &WindBake) -> Result<WindClip, String> {
    let bones = &mesh.skeleton.bones;
    if bones.is_empty() {
        return Err("This mesh has no wind skeleton, so it cannot bake wind.".to_owned());
    }
    let bake = bake.clamped();
    let times = bake.times();
    let frame_count = times.len() - 1;
    let min_y = mesh.bounds.min.y;
    let span = (mesh.bounds.max.y - min_y).max(1e-4);
    let mut frames: Vec<Vec<[f32; 4]>> = Vec::with_capacity(times.len());
    let mut previous: Vec<[f32; 4]> = Vec::new();

    for (frame, &time) in times[..frame_count].iter().enumerate() {
        let mut world = vec![Quat::IDENTITY; bones.len()];
        let mut local: Vec<[f32; 4]> = vec![[0.0, 0.0, 0.0, 1.0]; bones.len()];
        for (index, bone) in bones.iter().enumerate() {
            let head = Vec3::from_array(bone.head);
            let tail = Vec3::from_array(bone.tail);
            let vertex = WindVertex {
                position: tail,
                pivot: head,
                sway: bone.sway_end.clamp(0.0, 1.0),
                phase: bone.phase_end,
                // The zone response and phase offset are already baked into
                // the bone weights and phase by the generator. The trunk
                // zone response scales the whole-tree lean of every bone.
                trunk: (((tail.y - min_y) / span).clamp(0.0, 1.0)
                    * bone.trunk_response.clamp(0.0, 1.0)),
                sway_response: 1.0,
                flutter_response: 1.0,
                leaf: false,
            };
            let offset = wind::offset(&vertex, wind, time);
            let desired = rotation_from_offset(tail - head, offset);
            let parent = bone
                .parent
                .and_then(|parent| world.get(parent).copied())
                .unwrap_or(Quat::IDENTITY);
            let mut relative = parent.conjugate() * desired;
            let length = (relative.x * relative.x
                + relative.y * relative.y
                + relative.z * relative.z
                + relative.w * relative.w)
                .sqrt();
            if !length.is_finite() || length < 1e-8 {
                relative = Quat::IDENTITY;
            } else {
                relative = Quat::from_xyzw(
                    relative.x / length,
                    relative.y / length,
                    relative.z / length,
                    relative.w / length,
                );
            }
            if frame > 0 {
                if let Some(prior) = previous.get(index).copied().map(Quat::from_array) {
                    if relative.dot(prior) < 0.0 {
                        relative = -relative;
                    }
                }
            }
            world[index] = desired;
            local[index] = relative.to_array();
        }
        previous = local.clone();
        frames.push(local);
    }

    // The last key is the first key, so the clip loops without a seam key.
    if let Some(first) = frames.first().cloned() {
        frames.push(first);
    }
    let mut rotations = Vec::with_capacity(bones.len());
    for bone in 0..bones.len() {
        rotations.push(frames.iter().map(|frame| frame[bone]).collect());
    }
    Ok(WindClip { times, rotations })
}

/// Shortest rotation that turns `rest` toward `rest + offset`.
fn rotation_from_offset(rest: Vec3, offset: Vec3) -> Quat {
    if !rest.is_finite() || !offset.is_finite() || offset.length_squared() < 1e-12 {
        return Quat::IDENTITY;
    }
    let length = rest.length();
    if length < 1e-6 {
        return Quat::IDENTITY;
    }
    let moved = rest + offset;
    if moved.length_squared() < 1e-12 {
        return Quat::IDENTITY;
    }
    let from = rest / length;
    let to = moved.normalize();
    let dot = from.dot(to).clamp(-1.0, 1.0);
    let cross = from.cross(to);
    let sin = cross.length();
    let angle = sin.atan2(dot);
    if angle.abs() < 1e-6 {
        return Quat::IDENTITY;
    }
    if sin < 1e-8 {
        if dot > 0.0 {
            return Quat::IDENTITY;
        }
        let axis = if from.y.abs() < 0.9 {
            from.cross(Vec3::Y).normalize()
        } else {
            from.cross(Vec3::X).normalize()
        };
        return Quat::from_axis_angle(axis, std::f32::consts::PI);
    }
    Quat::from_axis_angle(cross / sin, angle)
}
