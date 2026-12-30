//! Export to OBJ and glTF 2.0.

pub mod atlas;
pub mod billboard;
pub mod collision;
pub mod forest;
pub mod gltf;
pub mod growth_bake;
pub mod job;
pub mod lods;
pub mod obj;
pub mod snow;
pub mod wind_bake;

pub use atlas::{
    AtlasFormat, AtlasOptions, bake_forest_atlas, export_baked_forest_glb, pack_tiles,
    write_baked_forest,
};
pub use billboard::export_billboard;
pub use forest::{
    StreamingExport, export_forest_glb, export_forest_glb_shared,
    export_forest_glb_shared_with_ground, export_forest_glb_shared_with_ground_and_growth,
    export_forest_glb_streaming, export_forest_glb_with_ground,
    export_forest_glb_with_ground_and_growth, export_forest_json, export_forest_json_beside,
    export_forest_json_beside_with, export_forest_json_streaming_with, export_forest_json_with,
    export_forest_obj,
};
pub use gltf::{
    export_gltf, export_gltf_scene_with_animations_and_age, export_gltf_with,
    export_gltf_with_animations, export_gltf_with_animations_and_age,
};
pub use lods::{LodManifest, export_lod_set};
pub use obj::{export_obj, export_obj_scene};

/// The advanced surface values an export carries in `extras.grove` or as MTL
/// comments. The viewport, the previews and the billboards read the same
/// fields, so every output states the same numbers.
pub(crate) fn materials_response_json(materials: &crate::model::Materials) -> serde_json::Value {
    serde_json::json!({
        "leafTranslucency": materials.leaf_translucency.clamp(0.0, 1.0),
        "subsurface": materials.subsurface.clamp(0.0, 1.0),
        "barkBump": materials.bark_bump.clamp(0.0, 1.0),
        "barkWetness": materials.bark_wetness.clamp(0.0, 1.0),
        "materialVariation": materials.material_variation.clamp(0.0, 1.0),
        "materialSeed": materials.material_seed,
    })
}

/// The `extras` object for one glTF material: the advanced surface fields
/// when they are set, and the shader graph export report when a graph exists.
/// A plain material with no advanced fields and no graph has no extras.
pub(crate) fn grove_extras(
    materials: &crate::model::Materials,
    target: crate::tree::shader::ShaderTarget,
) -> Option<serde_json::Value> {
    let advanced = materials.has_advanced_response();
    let snow_load = materials.snow_weight.is_finite() && materials.snow_weight > 1e-6;
    let shader = materials
        .shaders
        .get(target)
        .zip(materials.shader_report(target))
        .map(|(graph, report)| report.to_json(graph));
    if !advanced && shader.is_none() && !snow_load {
        return None;
    }
    let mut grove = serde_json::Map::new();
    if snow_load {
        grove.insert(
            "snow_weight".to_owned(),
            serde_json::json!(materials.snow_weight),
        );
        grove.insert("snow".to_owned(), serde_json::json!(materials.snow));
    }
    if advanced && let Some(map) = materials_response_json(materials).as_object() {
        for (key, value) in map {
            grove.insert(key.clone(), value.clone());
        }
    }
    if let Some(shader) = shader {
        grove.insert("shader".to_owned(), shader);
    }
    Some(serde_json::json!({ "grove": serde_json::Value::Object(grove) }))
}
