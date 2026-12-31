//! Shared snow helpers for the exporters. Snow lands on upward-facing
//! triangles, the same rule the renderer shader and the software preview use.

use crate::mesh::MeshData;

/// True when this triangle catches snow: its average vertex normal points up
/// enough for the snow amount. A zero snow amount never catches snow, so the
/// old exports stay exactly as they were.
pub fn triangle_snowy(data: &MeshData, triangle: &[u32], snow: f32) -> bool {
    if !snow.is_finite() || snow <= 0.0 {
        return false;
    }
    let mut sum = 0.0f32;
    for index in triangle {
        sum += data
            .normals
            .get(*index as usize)
            .map(|n| n[1])
            .unwrap_or(0.0);
    }
    crate::tree::season::snow_cover(sum / 3.0, snow) > 0.05
}

/// A small value noise for the snow crust edge, the CPU twin of
/// `surface_noise` in the viewport shader.
fn hash3(p: [f32; 3]) -> f32 {
    let v = p[0] * 127.1 + p[1] * 311.7 + p[2] * 74.7;
    (v.sin() * 43758.5453).fract().abs()
}

fn value_noise(p: [f32; 3]) -> f32 {
    let i = [p[0].floor(), p[1].floor(), p[2].floor()];
    let f = [p[0] - i[0], p[1] - i[1], p[2] - i[2]];
    let u: [f32; 3] = [
        f[0] * f[0] * (3.0 - 2.0 * f[0]),
        f[1] * f[1] * (3.0 - 2.0 * f[1]),
        f[2] * f[2] * (3.0 - 2.0 * f[2]),
    ];
    let at = |dx: f32, dy: f32, dz: f32| hash3([i[0] + dx, i[1] + dy, i[2] + dz]);
    let x00 = at(0.0, 0.0, 0.0) + (at(1.0, 0.0, 0.0) - at(0.0, 0.0, 0.0)) * u[0];
    let x10 = at(0.0, 1.0, 0.0) + (at(1.0, 1.0, 0.0) - at(0.0, 1.0, 0.0)) * u[0];
    let x01 = at(0.0, 0.0, 1.0) + (at(1.0, 0.0, 1.0) - at(0.0, 0.0, 1.0)) * u[0];
    let x11 = at(0.0, 1.0, 1.0) + (at(1.0, 1.0, 1.0) - at(0.0, 1.0, 1.0)) * u[0];
    let y0 = x00 + (x10 - x00) * u[1];
    let y1 = x01 + (x11 - x01) * u[1];
    y0 + (y1 - y0) * u[2]
}

fn fbm(p: [f32; 3]) -> f32 {
    0.55 * value_noise(p)
        + 0.30 * value_noise([p[0] * 2.03 + 1.7, p[1] * 2.03 + 4.3, p[2] * 2.03 + 2.9])
        + 0.15 * value_noise([p[0] * 4.11 + 8.1, p[1] * 4.11 + 2.2, p[2] * 4.11 + 5.4])
}

/// Snow crust cover on one face at a world point: flat and windward faces
/// hold the most, with a soft noisy edge. This is the CPU twin of
/// `snow_cover_at` in the viewport shader and is shared by the software
/// preview, the billboards and the snow crust geometry of the exports.
pub fn snow_cover_cpu(normal: [f32; 3], world: [f32; 3], snow: f32) -> f32 {
    if !snow.is_finite() || snow <= 0.0 {
        return 0.0;
    }
    let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    let n = if len > 1e-6 {
        [normal[0] / len, normal[1] / len, normal[2] / len]
    } else {
        [0.0, 1.0, 0.0]
    };
    let up = n[1].clamp(0.0, 1.0);
    let t = ((up - 0.18) / (0.85 - 0.18)).clamp(0.0, 1.0);
    let curve = t * t * (3.0 - 2.0 * t);
    // Flat faces and faces toward the wind hold more snow.
    let wind_axis = [0.66f32, 0.42, 0.62];
    let wl =
        (wind_axis[0] * wind_axis[0] + wind_axis[1] * wind_axis[1] + wind_axis[2] * wind_axis[2])
            .sqrt();
    let toward =
        ((n[0] * wind_axis[0] + n[1] * wind_axis[1] + n[2] * wind_axis[2]) / wl).clamp(0.0, 1.0);
    let wind = 0.72 + 0.28 * toward;
    let lumps = fbm([
        world[0] * 2.6 + 1.3,
        world[1] * 2.6 + 4.1,
        world[2] * 2.6 + 2.7,
    ]);
    let fine = value_noise([world[0] * 9.0, world[1] * 9.0, world[2] * 9.0]);
    let crust = curve * snow.clamp(0.0, 1.0) * wind * (0.72 + 0.42 * lumps);
    let edge = ((crust + (fine - 0.5) * 0.16 - 0.08) / 0.26).clamp(0.0, 1.0);
    edge * edge * (3.0 - 2.0 * edge)
}

/// The snow albedo on a face: bright on the sunlit top, blue in the shade
/// and under the canopy. Multiplied by the snow colour, it gives the crust
/// its bright top and blue flanks.
#[allow(clippy::needless_range_loop)]
pub fn snow_albedo_cpu(normal: [f32; 3], shade: f32) -> [f32; 3] {
    let white = [1.0, 1.0, 1.0];
    let blue = [0.62, 0.76, 1.06];
    let top = normal[1].clamp(0.0, 1.0);
    let by = (top * 0.80 + shade.clamp(0.0, 1.0) * 0.30).clamp(0.0, 1.0);
    let mut out = [0.0f32; 3];
    for c in 0..3 {
        let deep = blue[c] + (white[c] - blue[c]) * by;
        out[c] = white[c] + (deep - white[c]) * 0.55;
    }
    out
}

/// The snow crust geometry of one mesh: a prism per snowy triangle, with its
/// top face lifted along the vertex normals by a wobbly thickness and side
/// walls down to the original face. The top carries the snow material colour;
/// the walls are tinted blue in the vertex colour so the crust reads as a
/// thick layer even in a plain glTF or OBJ viewer. Deterministic for a given
/// mesh and snow amount.
pub fn build_snow_crust(data: &MeshData, snow: f32, thickness: f32, seed: u64) -> MeshData {
    let mut out = MeshData::default();
    if !snow.is_finite() || snow <= 0.0 || thickness <= 0.0 {
        return out;
    }
    let normal_at = |index: u32| -> [f32; 3] {
        data.normals
            .get(index as usize)
            .copied()
            .unwrap_or([0.0, 1.0, 0.0])
    };
    let position_at = |index: u32| -> [f32; 3] {
        data.positions
            .get(index as usize)
            .copied()
            .unwrap_or([0.0; 3])
    };
    let mut push = |position: [f32; 3], normal: [f32; 3], colour: [f32; 3], uv: [f32; 2]| -> u32 {
        let index = out.positions.len() as u32;
        out.positions.push(position);
        out.normals.push(normal);
        out.uvs.push(uv);
        out.colors.push(colour);
        out.sway.push(0.0);
        out.phase.push(0.0);
        out.pivots.push([0.0; 3]);
        out.trunk.push(0.0);
        out.sway_response.push(1.0);
        out.flutter_response.push(1.0);
        out.shade.push(1.0);
        out.ao.push(1.0);
        index
    };
    let blue_side = [0.60, 0.72, 0.92];
    for (tri_index, tri) in data.indices.chunks_exact(3).enumerate() {
        let mut mid = [0.0f32; 3];
        for index in tri {
            let p = position_at(*index);
            mid = [
                mid[0] + p[0] / 3.0,
                mid[1] + p[1] / 3.0,
                mid[2] + p[2] / 3.0,
            ];
        }
        let mut n_sum = [0.0f32; 3];
        for index in tri {
            let n = normal_at(*index);
            n_sum = [
                n_sum[0] + n[0] / 3.0,
                n_sum[1] + n[1] / 3.0,
                n_sum[2] + n[2] / 3.0,
            ];
        }
        let cover = snow_cover_cpu(n_sum, mid, snow);
        if cover < 0.30 {
            continue;
        }
        // A seeded roll thins the crust on leaf cards so the triangle count
        // stays bounded; bark keeps every snowy face.
        let roll = hash3([
            mid[0] * 3.7 + seed as f32 * 0.01,
            mid[1] * 5.1,
            mid[2] * 4.3 + tri_index as f32 * 0.001,
        ]);
        let lift_base = thickness * (0.55 + 0.6 * cover) * (0.65 + 0.5 * roll);
        let mut top_positions = [[0.0f32; 3]; 3];
        let mut top_normals = [[0.0f32; 3]; 3];
        for slot in 0..3 {
            let index = tri[slot];
            let p = position_at(index);
            let n = normal_at(index);
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
            let nn = [n[0] / len, n[1] / len, n[2] / len];
            // Upward faces lift most; the top face swells along the normal.
            let up = nn[1].max(0.0);
            let lift = lift_base * (0.35 + 0.65 * up);
            top_positions[slot] = [
                p[0] + nn[0] * lift,
                p[1] + nn[1] * lift,
                p[2] + nn[2] * lift,
            ];
            top_normals[slot] = [nn[0] * 0.4, (nn[1] + 0.6).max(0.2), nn[2] * 0.4];
        }
        let top_colour = [1.0, 1.0, 1.0];
        let uvs = [tri[0], tri[1], tri[2]]
            .map(|index| data.uvs.get(index as usize).copied().unwrap_or([0.0, 0.0]));
        let top = [
            push(top_positions[0], top_normals[0], top_colour, uvs[0]),
            push(top_positions[1], top_normals[1], top_colour, uvs[1]),
            push(top_positions[2], top_normals[2], top_colour, uvs[2]),
        ];
        out.indices.extend_from_slice(&[top[0], top[1], top[2]]);
        // Side walls: from each base edge up to the lifted top edge, tinted
        // blue so the crust has visible thickness from the side.
        let base = [
            push(position_at(tri[0]), top_normals[0], blue_side, uvs[0]),
            push(position_at(tri[1]), top_normals[1], blue_side, uvs[1]),
            push(position_at(tri[2]), top_normals[2], blue_side, uvs[2]),
        ];
        for edge in 0..3 {
            let next = (edge + 1) % 3;
            let (b0, b1) = (base[edge], base[next]);
            let (t0, t1) = (top[edge], top[next]);
            out.indices.extend_from_slice(&[b0, b1, t1, b0, t1, t0]);
        }
    }
    out
}

/// The sRGB snow colour used by the OBJ material and the tests.
pub fn snow_srgb() -> [f32; 3] {
    crate::tree::season::snow_color()
}

/// The snow colour in linear light, for glTF baseColorFactor.
pub fn snow_linear() -> [f32; 3] {
    snow_srgb().map(crate::model::srgb_to_linear)
}

/// The glTF material of snow.
pub fn snow_material_json() -> serde_json::Value {
    let color = snow_linear();
    serde_json::json!({
        "name": "snow",
        "pbrMetallicRoughness": {
            "baseColorFactor": [
                color[0].clamp(0.0, 1.0),
                color[1].clamp(0.0, 1.0),
                color[2].clamp(0.0, 1.0),
                1.0
            ],
            "metallicFactor": 0.0,
            "roughnessFactor": 0.65,
        },
        "doubleSided": false,
    })
}

/// The glTF material of snow with the snow shader graph baked in, when there
/// is one. Without a snow graph this is the plain snow material.
pub fn snow_material_json_for(materials: &crate::model::Materials) -> serde_json::Value {
    let mut snow = snow_material_json();
    if let Some(report) = materials.shader_report(crate::tree::shader::ShaderTarget::Snow) {
        let color = report.linear_base();
        snow["pbrMetallicRoughness"]["baseColorFactor"] = serde_json::json!([
            color[0].clamp(0.0, 1.0),
            color[1].clamp(0.0, 1.0),
            color[2].clamp(0.0, 1.0),
            1.0
        ]);
        snow["pbrMetallicRoughness"]["roughnessFactor"] = serde_json::json!(report.roughness);
        if let Some(graph) = materials.shaders.snow.as_ref() {
            snow["extras"] = serde_json::json!({
                "grove": { "shader": report.to_json(graph) },
            });
        }
    }
    snow
}
