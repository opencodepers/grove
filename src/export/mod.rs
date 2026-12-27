//! Export to OBJ and glTF 2.0.

pub mod atlas;
pub mod billboard;
pub mod collision;
pub mod forest;
pub mod gltf;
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
    export_forest_glb, export_forest_glb_shared, export_forest_glb_shared_with_ground,
    export_forest_glb_with_ground, export_forest_json, export_forest_json_beside,
    export_forest_json_beside_with, export_forest_json_with, export_forest_obj,
};
pub use gltf::{export_gltf, export_gltf_with};
pub use lods::{LodManifest, export_lod_set};
pub use obj::export_obj;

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
