//! glTF export of the baked billboard: two crossed quads and one embedded PNG.

use crate::billboard::Billboard;
use crate::export::gltf::{
    add_view, push_indices, push_vec2, push_vec2_values, push_vec3, to_glb, wind_channels,
};
use serde_json::json;
use std::fs;
use std::io::Cursor;
use std::path::Path;

/// Write a self-contained `.glb` with the quads, the material and the image.
pub fn export_billboard(path: &Path, billboard: &Billboard) -> Result<(), String> {
    let bytes = billboard_glb_bytes(billboard)?;
    fs::write(path, bytes).map_err(|e| format!("Cannot write {}: {e}", path.display()))
}

/// Build the billboard `.glb` bytes without writing a file.
pub fn billboard_glb_bytes(billboard: &Billboard) -> Result<Vec<u8>, String> {
    let mut bin: Vec<u8> = Vec::new();
    let mut buffer_views = Vec::new();
    let mut accessors = Vec::new();

    // The quads are stored in `leaves`, so one mesh and one material are
    // enough. The bark mesh stays empty.
    let mesh = &billboard.mesh;
    let position = push_vec3(
        &mut bin,
        &mut buffer_views,
        &mut accessors,
        &mesh.leaves,
        true,
    );
    let normal = push_vec3(
        &mut bin,
        &mut buffer_views,
        &mut accessors,
        &mesh.leaves,
        false,
    );
    let texcoord = push_vec2(&mut bin, &mut buffer_views, &mut accessors, &mesh.leaves);
    let (wind1, wind2, wind3, wind4) = wind_channels(&mesh.leaves);
    let wind1 = push_vec2_values(&mut bin, &mut buffer_views, &mut accessors, &wind1);
    let wind2 = push_vec2_values(&mut bin, &mut buffer_views, &mut accessors, &wind2);
    let wind3 = push_vec2_values(&mut bin, &mut buffer_views, &mut accessors, &wind3);
    let wind4 = push_vec2_values(&mut bin, &mut buffer_views, &mut accessors, &wind4);
    let indices = push_indices(
        &mut bin,
        &mut buffer_views,
        &mut accessors,
        &mesh.leaves.indices,
    );

    let mut png = Cursor::new(Vec::new());
    billboard
        .texture
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| format!("Cannot encode the billboard texture: {e}"))?;
    let png = png.into_inner();
    let image_view = add_view(&mut bin, &mut buffer_views, &png, None);

    let mut document = json!({
        "asset": {
            "version": "2.0",
            "generator": concat!("Grove ", env!("CARGO_PKG_VERSION")),
        },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [
            { "name": "billboard", "children": [1] },
            { "name": "billboard", "mesh": 0 },
        ],
        "meshes": [{
            "name": "billboard",
            "primitives": [{
                "attributes": {
                    "POSITION": position,
                    "NORMAL": normal,
                    "TEXCOORD_0": texcoord,
                    "TEXCOORD_1": wind1,
                    "TEXCOORD_2": wind2,
                    "TEXCOORD_3": wind3,
                    "TEXCOORD_4": wind4,
                },
                "indices": indices,
                "material": 0,
                "mode": 4,
            }],
        }],
        "materials": [{
            "name": "billboard",
            "pbrMetallicRoughness": {
                "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                "baseColorTexture": { "index": 0 },
                "metallicFactor": 0.0,
                "roughnessFactor": 0.75,
            },
            "doubleSided": true,
            "alphaMode": "MASK",
            "alphaCutoff": 0.5,
        }],
        "images": [{ "bufferView": image_view, "mimeType": "image/png" }],
        "textures": [{ "sampler": 0, "source": 0 }],
        "samplers": [{
            "magFilter": 9729,
            "minFilter": 9987,
            "wrapS": 33071,
            "wrapT": 33071,
        }],
        "accessors": accessors,
        "bufferViews": buffer_views,
        "buffers": [{ "byteLength": bin.len() }],
    });

    if billboard.views > 1 {
        let meta = serde_json::to_value(billboard.metadata())
            .map_err(|e| format!("Cannot encode the billboard metadata: {e}"))?;
        let [u0, v0, u1, v1] = billboard.cell_uv(0);
        document["extras"] = json!({ "grove_billboard": meta.clone() });
        document["nodes"][0]["extras"] = json!({ "grove_billboard": meta });
        document["extensionsUsed"] = json!(["KHR_texture_transform"]);
        document["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"] = json!({
            "index": 0,
            "extensions": {
                "KHR_texture_transform": {
                    "offset": [u0, v0],
                    "scale": [u1 - u0, v1 - v0],
                }
            }
        });
    }

    to_glb(&document, &bin)
}
