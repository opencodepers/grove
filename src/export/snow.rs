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
