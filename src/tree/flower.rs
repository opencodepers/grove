//! Solid bloom geometry for the named species: cupped petals with a darker
//! throat, a slightly twisted pinwheel and a stamen column. The geometry is
//! appended into the leaf mesh, so the bloom is shaded, two-sided, wind-blown
//! and exported like every other leaf, and the leaf shader's leaf atlas gives
//! the petals their vein picture.

use crate::tree::mesh::MeshData;
use glam::Vec3;

const TAU: f32 = std::f32::consts::TAU;

/// One bloom to build. Sizes are in metres.
#[derive(Clone, Debug)]
pub struct Bloom {
    /// Where the petals meet the stalk (the base of the throat).
    pub center: Vec3,
    /// The direction the bloom faces, unit length.
    pub normal: Vec3,
    /// The petals' up direction; only its part across `normal` is used.
    pub up: Vec3,
    /// Petal length in metres.
    pub size: f32,
    /// Petal count.
    pub petals: u32,
    /// Vertex-colour multiplier at the petal edge (the main petal colour).
    pub petal_tint: [f32; 3],
    /// Vertex-colour multiplier at the throat (deeper and darker).
    pub throat_tint: [f32; 3],
    /// Leaf atlas cell the petal UVs sample.
    pub cell: u32,
    /// Stamen column length as a fraction of `size`; 0 for none.
    pub stamen: f32,
    /// Vertex-colour multiplier of the stamen column.
    pub stamen_tint: [f32; 3],
    /// Petal cup depth: how far the petal edges lift along the normal.
    pub cup: f32,
    /// How far the petal tip bends back down; negative bends it back.
    pub reflex: f32,
    /// Pinwheel twist of the petals around the bloom axis, radians.
    pub swirl: f32,
    /// Seed phase of this bloom: staggers petal sizes and rolls.
    pub phase: f32,
    /// Wind sway at the bloom.
    pub sway: f32,
    /// The pivot the bloom hangs from.
    pub pivot: Vec3,
}

fn safe(v: Vec3, fallback: Vec3) -> Vec3 {
    if v.length_squared() > 1e-12 {
        v.normalize()
    } else {
        fallback
    }
}

fn push_vertex(
    mesh: &mut MeshData,
    position: Vec3,
    normal: Vec3,
    uv: [f32; 2],
    color: [f32; 3],
    bloom: &Bloom,
) {
    mesh.positions.push(position.to_array());
    mesh.normals.push(safe(normal, Vec3::Y).to_array());
    mesh.uvs.push(uv);
    mesh.colors.push(color);
    mesh.sway.push(bloom.sway);
    mesh.phase.push(bloom.phase.rem_euclid(TAU));
    mesh.pivots.push(bloom.pivot.to_array());
    mesh.trunk.push(0.0);
    mesh.sway_response.push(1.0);
    mesh.flutter_response.push(1.0);
    // A negative canopy shade marks a bloom petal in the leaf shader: the
    // tint in the vertex colour is then the petal's own colour (red-orange
    // to a yellow throat) instead of a multiplier on the green leaf base.
    mesh.shade.push(-1.0);
    mesh.ao.push(1.0);
}

/// Append one bloom to `mesh`: `bloom.petals` cupped petals and, when
/// `bloom.stamen` is positive, a short yellow stamen column. UVs are written
/// inside the atlas cell's solid blade, so the caller bakes the cell into the
/// UVs afterwards with `bake_cell_uv`.
pub fn append_bloom(mesh: &mut MeshData, bloom: &Bloom) {
    let size = bloom.size.max(1e-4);
    let normal = safe(bloom.normal, Vec3::Y);
    let mut side = normal.cross(bloom.up);
    if side.length_squared() < 1e-8 {
        side = normal.cross(Vec3::Z);
    }
    if side.length_squared() < 1e-8 {
        side = normal.cross(Vec3::X);
    }
    let side = side.normalize();
    let up = side.cross(normal).normalize();
    let petals = bloom.petals.clamp(3, 8);

    // Petal grid: 4 across, 5 along.
    const NU: usize = 4;
    const NV: usize = 5;
    for p in 0..petals {
        let angle = bloom.phase + TAU * p as f32 / petals as f32;
        let out0 = up * angle.cos() + side * angle.sin();
        let tan0 = -up * angle.sin() + side * angle.cos();
        // Each petal gets a small size and roll jitter from the bloom phase,
        // so the five petals are not five copies.
        let wobble = (bloom.phase * 2.3 + p as f32 * 1.7).sin();
        let len = size * (0.94 + 0.08 * wobble);
        let roll = 0.10 * (bloom.phase * 1.9 + p as f32 * 2.1).cos();
        let rise = 0.24;
        // Position of the petal surface at (u across -1..1, v along 0..1).
        let point = |u: f32, v: f32| -> Vec3 {
            let half_w = len * 0.60 * (std::f32::consts::PI * (0.07 + 0.86 * v)).sin().powf(0.72);
            let sw = bloom.swirl * v;
            let (ss, cc) = sw.sin_cos();
            let dir = out0 * cc + tan0 * ss;
            let tan = tan0 * cc - out0 * ss;
            let across = u * half_w;
            let lift0 = len * (rise * v + bloom.reflex * v * v) + bloom.cup * 0.50 * u * u * half_w;
            // Roll the cross-section about the petal's radial axis.
            let (rs, rc) = roll.sin_cos();
            let lat = across * rc - lift0 * rs;
            let lift = across * rs + lift0 * rc;
            bloom.center + dir * (len * v * 0.94) + tan * lat + normal * lift
        };
        let base = mesh.positions.len() as u32;
        // Orientation of the petal's upper face (the inside of the cup).
        let du = point(0.15, 0.5) - point(-0.15, 0.5);
        let dv = point(0.0, 0.56) - point(0.0, 0.44);
        let flip = du.cross(dv).dot(normal) < 0.0;
        for j in 0..=NV {
            let v = j as f32 / NV as f32;
            for i in 0..=NU {
                let u = -1.0 + 2.0 * i as f32 / NU as f32;
                let position = point(u, v);
                let du = point(u + 0.05, v) - point(u - 0.05, v);
                let dv = point(u, v + 0.05) - point(u, v - 0.05);
                let mut n = safe(du.cross(dv), normal);
                if flip {
                    n = -n;
                }
                // Darker throat turning into the main petal colour, with a
                // lighter rim along the edge and the tip.
                let t = (v / 0.62).clamp(0.0, 1.0);
                let g = t * t * (3.0 - 2.0 * t);
                let edge = 1.0 + 0.12 * u * u * v;
                let color = [
                    (bloom.throat_tint[0] + (bloom.petal_tint[0] - bloom.throat_tint[0]) * g)
                        * edge,
                    (bloom.throat_tint[1] + (bloom.petal_tint[1] - bloom.throat_tint[1]) * g)
                        * edge,
                    (bloom.throat_tint[2] + (bloom.petal_tint[2] - bloom.throat_tint[2]) * g)
                        * edge,
                ];
                // Inside the solid blade of the atlas cell: the midrib and
                // side veins of the leaf picture run down the petal.
                let uv = [0.50 + 0.12 * u, 0.28 + 0.44 * v];
                push_vertex(mesh, position, n, uv, color, bloom);
            }
        }
        for j in 0..NV {
            for i in 0..NU {
                let a = base + (j * (NU + 1) + i) as u32;
                let b = a + 1;
                let c = a + (NU + 1) as u32;
                let d = c + 1;
                if flip {
                    mesh.indices.extend_from_slice(&[a, c, b, b, c, d]);
                } else {
                    mesh.indices.extend_from_slice(&[a, b, c, b, d, c]);
                }
            }
        }
    }

    // Stamen column: a short tapered column with a knobbed tip, rising from
    // the throat along the bloom axis.
    if bloom.stamen > 0.01 {
        let length = size * bloom.stamen;
        let sides = 5usize;
        let rings: [(f32, f32); 4] = [(0.0, 0.034), (0.45, 0.026), (0.85, 0.024), (1.0, 0.050)];
        let base = mesh.positions.len() as u32;
        let tint = bloom.stamen_tint;
        for (ring, &(s, r)) in rings.iter().enumerate() {
            let centre = bloom.center + normal * (length * s);
            // The tip ring is the round stigma knob, slightly brighter.
            let grad = 0.72 + 0.40 * s;
            for k in 0..=sides {
                let a = TAU * k as f32 / sides as f32;
                let radial = up * a.cos() + side * a.sin();
                let position = centre + radial * (size * r);
                let n = safe(
                    radial + normal * (if ring == rings.len() - 1 { 0.6 } else { 0.0 }),
                    radial,
                );
                push_vertex(
                    mesh,
                    position,
                    n,
                    [0.50, 0.50],
                    [tint[0] * grad, tint[1] * grad, tint[2] * grad],
                    bloom,
                );
            }
        }
        for ring in 0..rings.len() - 1 {
            for k in 0..sides {
                let a = base + (ring * (sides + 1) + k) as u32;
                let b = a + 1;
                let c = a + (sides + 1) as u32;
                let d = c + 1;
                mesh.indices.extend_from_slice(&[a, b, c, b, d, c]);
            }
        }
        // Cap the knob with a fan to a centre tip.
        let tip = bloom.center + normal * (length * 1.06);
        let centre_index = mesh.positions.len() as u32;
        push_vertex(mesh, tip, normal, [0.50, 0.50], tint, bloom);
        let last = base + ((rings.len() - 1) * (sides + 1)) as u32;
        for k in 0..sides {
            mesh.indices
                .extend_from_slice(&[last + k as u32, last + k as u32 + 1, centre_index]);
        }
    }
}
