//! A CPU copy of the wind maths in the Unity and Unreal shaders.
//!
//! The lines here match `engine/unity/GroveWind.hlsl` and the custom node in
//! `engine/unreal/` one for one. `tests/wind_channels.rs` runs a sample set
//! through this copy and through [`crate::wind::offset`] and checks they agree
//! within 1 mm.
//!
//! Change the maths in the app, the HLSL and this file together. The constants
//! are written out as plain numbers here on purpose: if the app and the shader
//! drift apart, the test must fail.

use glam::Vec3;

/// The wind settings as a shader sees them. `direction_degrees` is the same
/// number the app uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShaderWind {
    pub strength: f32,
    pub speed: f32,
    pub direction_degrees: f32,
    pub gust_amount: f32,
    pub gust_scale: f32,
    /// `GroveTrunkStrength`: how far the trunk leans, 0 to 2.
    pub trunk_strength: f32,
    /// `GroveFlutterStrength`: how much the leaf cards flutter, 0 to 2.
    pub flutter_strength: f32,
    /// `GroveGustStrength`: how far a travelling gust bends the tree, 0 to 1.
    pub gust_strength: f32,
    /// `GroveGustLength`: wavelength of a travelling gust, in metres.
    pub gust_length: f32,
    /// `GroveGustSpeed`: how fast a travelling gust moves over the ground.
    pub gust_speed: f32,
    /// `GroveOrigin`: where the tree stands on the ground plane, x and z.
    pub origin: [f32; 2],
    /// `GroveSeed`: phase of the tree in turns, 0 to 1.
    pub seed: f32,
}

/// The baked channels of one vertex, in the documented layout.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShaderVertex {
    /// Object-space position, in meters.
    pub position: [f32; 3],
    /// UV1.x, 0 to 1.
    pub sway: f32,
    /// UV1.y, radians.
    pub phase: f32,
    /// UV2.xy and UV3.x, meters.
    pub pivot: [f32; 3],
    /// UV3.y, 0 to 1.
    pub trunk: f32,
    /// UV4.x, 0 to 1. 0 keeps the zone still.
    pub sway_response: f32,
    /// UV4.y, 0 to 1. 0 stops the flutter of the zone.
    pub flutter_response: f32,
    /// Leaves in this mesh add the flutter term.
    pub leaf: bool,
}

/// `GroveGust` in the HLSL.
fn gust_at(wind: &ShaderWind, time: f32, phase: f32) -> f32 {
    let pulse = (time * wind.speed * wind.gust_scale * 0.6 + phase * 0.7).sin();
    let ripple = (time * wind.speed * wind.gust_scale * 1.35 + phase * 1.9).sin();
    (1.0 + wind.gust_amount * (0.65 * pulse + 0.35 * ripple)).max(0.0)
}

/// `GroveTravelGust` in the HLSL: the tree's share of the travelling gust,
/// 1 for the steady wind and up to 2.5 in a full gust.
fn travel_gust(wind: &ShaderWind, time: f32) -> f32 {
    let gust_strength = wind.gust_strength.clamp(0.0, 1.0);
    if gust_strength <= 0.0 || wind.gust_speed <= 0.0 {
        return 1.0;
    }
    let length = wind.gust_length.max(2.0);
    let radians = wind.direction_degrees.to_radians();
    let direction = Vec3::new(radians.cos(), 0.0, radians.sin());
    let along = wind.origin[0] * direction.x + wind.origin[1] * direction.z;
    let across = -wind.origin[0] * direction.z + wind.origin[1] * direction.x;
    let turns = (along - time.max(0.0) * wind.gust_speed) / length;
    let k = std::f32::consts::TAU;
    let seed = wind.seed;
    let bow = (across / length * k * 0.5).sin();
    let wave = 0.62 * (k * turns + 0.25 * k * seed + 0.35 * bow).sin()
        + 0.26 * (0.57 * k * turns - 1.3 - 0.21 * bow).sin()
        + 0.12 * (2.3 * k * turns + 0.7 + 0.43 * k * seed).sin();
    let gate = ((wave - 0.25) / 0.65).clamp(0.0, 1.0);
    let envelope = gate * gate * (3.0 - 2.0 * gate);
    1.0 + 1.5 * gust_strength * envelope
}

/// `GroveLeafGrain` in the HLSL.
fn leaf_grain(position: Vec3, phase: f32) -> f32 {
    let a = position.x * 3.1 + position.y * 5.7 + position.z * 2.3;
    let b = -1.7 * position.x + 4.3 * position.y + 6.1 * position.z;
    0.5 * ((a * 4.0 + phase * 2.0).sin() + (b * 4.0 - phase * 1.3).sin())
}

/// `GroveWindOffset` in the HLSL.
pub fn offset(vertex: &ShaderVertex, wind: &ShaderWind, time: f32) -> [f32; 3] {
    let strength = wind.strength.clamp(0.0, 1.0);
    if strength <= 0.0 || !time.is_finite() {
        return [0.0; 3];
    }
    let time = time.max(0.0);
    let radians = wind.direction_degrees.to_radians();
    let direction = Vec3::new(radians.cos(), 0.0, radians.sin());
    let side = Vec3::new(-direction.z, 0.0, direction.x);
    let position = Vec3::from_array(vertex.position);
    let pivot = Vec3::from_array(vertex.pivot);
    let phase = vertex.phase;
    let tree_gust = travel_gust(wind, time);

    let mut offset = Vec3::ZERO;

    // Trunk lean: the whole tree moves, with no branch phase.
    let trunk = vertex.trunk.clamp(0.0, 1.0);
    let trunk_strength = wind.trunk_strength.clamp(0.0, 2.0);
    if trunk > 0.0 && trunk_strength > 0.0 {
        let gust = gust_at(wind, time, 0.0) * tree_gust;
        let wave = (time * wind.speed * 1.15).sin();
        let lateral = (time * wind.speed * 0.83).cos();
        let lean = 0.03 * trunk * strength * gust * trunk_strength;
        offset += direction * (wave * lean) + side * (lateral * lean * 0.35);
    }

    // Branch sway: its own phase, the zone response and an arc about the pivot.
    let sway_response = vertex.sway_response.clamp(0.0, 1.0);
    let sway = vertex.sway.clamp(0.0, 1.0) * sway_response * strength;
    if sway > 0.0 {
        let gust = gust_at(wind, time, phase) * tree_gust;
        let wave = (time * wind.speed * 1.15 + phase).sin();
        let lateral = (time * wind.speed * 0.83 + phase * 1.7).cos();
        let amplitude = 0.55 * sway * gust;
        offset += direction * (wave * amplitude) + side * (lateral * amplitude * 0.35);

        let lever = position - pivot;
        let lever_length = lever.length();
        if lever_length > 1e-4 {
            let arm = Vec3::new(lever.x, 0.0, lever.z).length();
            offset.y -= arm / lever_length * amplitude * 0.12 * wave.abs();
        }

        if vertex.leaf {
            let flutter_response = vertex.flutter_response.clamp(0.0, 1.0);
            let flutter_strength = wind.flutter_strength.clamp(0.0, 2.0);
            if flutter_strength > 0.0 && flutter_response > 0.0 {
                let grain = leaf_grain(position, phase);
                let flutter = (time * wind.speed * 4.2 + phase * 2.3 + grain * 3.0).sin();
                let amount = flutter * 0.07 * gust * sway * flutter_response * flutter_strength;
                offset += (direction + side * 0.4) * amount;
                offset.y += amount * 0.6;
            }
        }
    }

    offset.to_array()
}
