//! glTF 2.0 export: binary `.glb` by default, or `.gltf` plus a `.bin` file.
//!
//! The root node is named after the LOD (for example `LOD0`). It has two child
//! nodes, `bark` and `leaves`, and the two materials have the same names. Leaf
//! cards are double sided. The bark and leaf images are embedded in the same
//! buffer as the mesh data, so the file needs no external textures.

use crate::mesh::{MeshData, TreeMesh};
use crate::model::Materials;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const COMPONENT_FLOAT: u32 = 5126;
const COMPONENT_UINT32: u32 = 5125;
const TARGET_ARRAY: u32 = 34962;
const TARGET_ELEMENT: u32 = 34963;

/// Write glTF. A `.gltf` extension writes JSON plus a sidecar `.bin`; anything
/// else writes a self-contained `.glb`. Images are embedded in the buffer.
pub fn export_gltf(path: &Path, mesh: &TreeMesh, materials: &Materials) -> Result<(), String> {
    export_gltf_named(path, mesh, materials, "LOD0")
}

/// Write glTF with a chosen root node name, such as `LOD2` for a game export.
pub fn export_gltf_named(
    path: &Path,
    mesh: &TreeMesh,
    materials: &Materials,
    node_name: &str,
) -> Result<(), String> {
    let is_gltf = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("gltf"));

    if is_gltf {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("grove");
        let bin_name = format!("{stem}.bin");
        let (document, bin) = build_gltf(mesh, materials, Some(&bin_name), node_name)?;
        let text = serde_json::to_string_pretty(&document)
            .map_err(|e| format!("Cannot write glTF JSON: {e}"))?;
        let bin_path = path.with_file_name(&bin_name);
        fs::write(&bin_path, bin)
            .map_err(|e| format!("Cannot write {}: {e}", bin_path.display()))?;
        fs::write(path, text).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    } else {
        let (document, bin) = build_gltf(mesh, materials, None, node_name)?;
        let bytes = to_glb(&document, &bin)?;
        fs::write(path, bytes).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    }
    Ok(())
}

/// Build the glTF document and its binary buffer.
pub fn build_gltf(
    mesh: &TreeMesh,
    materials: &Materials,
    buffer_uri: Option<&str>,
    node_name: &str,
) -> Result<(Value, Vec<u8>), String> {
    let mut bin: Vec<u8> = Vec::new();
    let mut buffer_views: Vec<Value> = Vec::new();
    let mut accessors: Vec<Value> = Vec::new();
    let mut meshes: Vec<Value> = Vec::new();
    let mut child_nodes: Vec<Value> = Vec::new();
    let mut children: Vec<usize> = Vec::new();

    for (name, data, material_index) in [
        ("bark", &mesh.bark, 0usize),
        ("leaves", &mesh.leaves, 1usize),
    ] {
        if data.is_empty() {
            continue;
        }
        let position = push_vec3(&mut bin, &mut buffer_views, &mut accessors, data, true);
        let normal = push_vec3(&mut bin, &mut buffer_views, &mut accessors, data, false);
        let texcoord = push_vec2(&mut bin, &mut buffer_views, &mut accessors, data);
        let (wind1, wind2, wind3) = wind_channels(data);
        let wind1 = push_vec2_values(&mut bin, &mut buffer_views, &mut accessors, &wind1);
        let wind2 = push_vec2_values(&mut bin, &mut buffer_views, &mut accessors, &wind2);
        let wind3 = push_vec2_values(&mut bin, &mut buffer_views, &mut accessors, &wind3);
        let indices = push_indices(&mut bin, &mut buffer_views, &mut accessors, &data.indices);
        let primitive = json!({
            "attributes": {
                "POSITION": position,
                "NORMAL": normal,
                "TEXCOORD_0": texcoord,
                "TEXCOORD_1": wind1,
                "TEXCOORD_2": wind2,
                "TEXCOORD_3": wind3,
            },
            "indices": indices,
            "material": material_index,
            "mode": 4,
        });
        let mesh_index = meshes.len();
        meshes.push(json!({ "name": name, "primitives": [primitive] }));
        let node_index = 1 + child_nodes.len();
        children.push(node_index);
        child_nodes.push(json!({ "name": name, "mesh": mesh_index }));
    }

    // Embed the two optional images in the same buffer.
    let mut images: Vec<Value> = Vec::new();
    let mut textures: Vec<Value> = Vec::new();
    let mut samplers: Vec<Value> = Vec::new();
    let mut material_texture: [Option<usize>; 2] = [None, None];
    for (slot, path) in [
        (0usize, materials.bark_texture.trim()),
        (1usize, materials.leaf_texture.trim()),
    ] {
        if path.is_empty() {
            continue;
        }
        let (bytes, mime) = read_texture(path)?;
        let view = add_view(&mut bin, &mut buffer_views, &bytes, None);
        images.push(json!({ "bufferView": view, "mimeType": mime }));
        samplers.push(json!({
            "magFilter": 9729,
            "minFilter": 9987,
            "wrapS": 10497,
            "wrapT": 10497,
        }));
        textures.push(json!({
            "sampler": samplers.len() - 1,
            "source": images.len() - 1,
        }));
        material_texture[slot] = Some(textures.len() - 1);
    }

    let mut bark_pbr = json!({
        "baseColorFactor": color_factor(materials.linear_bark()),
        "metallicFactor": 0.0,
        "roughnessFactor": 0.9,
    });
    if let Some(index) = material_texture[0] {
        bark_pbr["baseColorTexture"] = json!({
            "index": index,
            "extensions": { "KHR_texture_transform": { "scale": [materials.bark_tiling, materials.bark_tiling] } },
        });
    }
    let mut leaf_pbr = json!({
        "baseColorFactor": color_factor(materials.linear_leaves()),
        "metallicFactor": 0.0,
        "roughnessFactor": 0.75,
    });
    if let Some(index) = material_texture[1] {
        leaf_pbr["baseColorTexture"] = json!({
            "index": index,
            "extensions": { "KHR_texture_transform": { "scale": [materials.leaf_tiling, materials.leaf_tiling] } },
        });
    }

    let mut root_node = json!({ "name": node_name });
    if !children.is_empty() {
        root_node["children"] = json!(children);
    }
    let mut nodes = vec![root_node];
    nodes.extend(child_nodes);

    let mut root = json!({
        "asset": {
            "version": "2.0",
            "generator": concat!("Grove ", env!("CARGO_PKG_VERSION")),
        },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": nodes,
        "meshes": meshes,
        "materials": [
            {
                "name": "bark",
                "pbrMetallicRoughness": bark_pbr,
                "doubleSided": false,
            },
            {
                "name": "leaves",
                "pbrMetallicRoughness": leaf_pbr,
                "doubleSided": true,
                "alphaMode": "MASK",
                "alphaCutoff": 0.5,
            },
        ],
        "accessors": accessors,
        "bufferViews": buffer_views,
        "images": images,
        "textures": textures,
        "samplers": samplers,
    });

    let mut buffer = json!({ "byteLength": bin.len() });
    if let Some(uri) = buffer_uri {
        buffer["uri"] = json!(uri);
    }
    root["buffers"] = json!([buffer]);
    Ok((root, bin))
}

fn read_texture(path: &str) -> Result<(Vec<u8>, &'static str), String> {
    let bytes = fs::read(path).map_err(|e| format!("Cannot read texture {path}: {e}"))?;
    let extension = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mime = match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        _ if bytes.starts_with(&[0x89, b'P', b'N', b'G']) => "image/png",
        _ if bytes.starts_with(&[0xFF, 0xD8]) => "image/jpeg",
        _ => return Err(format!("Texture {path} is not a PNG or JPEG image.")),
    };
    Ok((bytes, mime))
}

fn color_factor(color: [f32; 3]) -> Value {
    json!([
        color[0].clamp(0.0, 1.0),
        color[1].clamp(0.0, 1.0),
        color[2].clamp(0.0, 1.0),
        1.0
    ])
}

fn align4(bin: &mut Vec<u8>) {
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
}

pub(crate) fn add_view(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    bytes: &[u8],
    target: Option<u32>,
) -> usize {
    align4(bin);
    let offset = bin.len();
    bin.extend_from_slice(bytes);
    align4(bin);
    let mut view = json!({
        "buffer": 0,
        "byteOffset": offset,
        "byteLength": bytes.len(),
    });
    if let Some(target) = target {
        view["target"] = json!(target);
    }
    buffer_views.push(view);
    buffer_views.len() - 1
}

pub(crate) fn push_vec3(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    data: &MeshData,
    with_bounds: bool,
) -> usize {
    let values = if with_bounds {
        &data.positions
    } else {
        &data.normals
    };
    let mut bytes = Vec::with_capacity(values.len() * 12);
    for v in values {
        for c in v {
            bytes.extend_from_slice(&c.to_le_bytes());
        }
    }
    let view = add_view(bin, buffer_views, &bytes, Some(TARGET_ARRAY));

    let mut accessor = json!({
        "bufferView": view,
        "componentType": COMPONENT_FLOAT,
        "count": values.len(),
        "type": "VEC3",
    });
    if with_bounds {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for v in values {
            for i in 0..3 {
                min[i] = min[i].min(v[i]);
                max[i] = max[i].max(v[i]);
            }
        }
        if values.is_empty() {
            min = [0.0; 3];
            max = [0.0; 3];
        }
        accessor["min"] = json!(min);
        accessor["max"] = json!(max);
    }
    accessors.push(accessor);
    accessors.len() - 1
}

pub(crate) fn push_vec2(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    data: &MeshData,
) -> usize {
    push_vec2_values(bin, buffer_views, accessors, &data.uvs)
}

pub(crate) fn push_vec2_values(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    values: &[[f32; 2]],
) -> usize {
    let mut bytes = Vec::with_capacity(values.len() * 8);
    for uv in values {
        for c in uv {
            bytes.extend_from_slice(&c.to_le_bytes());
        }
    }
    let view = add_view(bin, buffer_views, &bytes, Some(TARGET_ARRAY));
    accessors.push(json!({
        "bufferView": view,
        "componentType": COMPONENT_FLOAT,
        "count": values.len(),
        "type": "VEC2",
    }));
    accessors.len() - 1
}

/// The three wind UV sets of one mesh, in the documented layout:
/// UV1 = (sway, phase), UV2 = (pivot.x, pivot.z), UV3 = (pivot.y, trunk).
#[allow(clippy::type_complexity)]
pub fn wind_channels(data: &MeshData) -> (Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 2]>) {
    let count = data.positions.len();
    let mut uv1 = Vec::with_capacity(count);
    let mut uv2 = Vec::with_capacity(count);
    let mut uv3 = Vec::with_capacity(count);
    for index in 0..count {
        let pivot = data.pivots.get(index).copied().unwrap_or([0.0; 3]);
        uv1.push([
            data.sway.get(index).copied().unwrap_or(0.0),
            data.phase.get(index).copied().unwrap_or(0.0),
        ]);
        uv2.push([pivot[0], pivot[2]]);
        uv3.push([pivot[1], data.trunk.get(index).copied().unwrap_or(0.0)]);
    }
    (uv1, uv2, uv3)
}

pub(crate) fn push_indices(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    indices: &[u32],
) -> usize {
    let mut bytes = Vec::with_capacity(indices.len() * 4);
    for index in indices {
        bytes.extend_from_slice(&index.to_le_bytes());
    }
    let view = add_view(bin, buffer_views, &bytes, Some(TARGET_ELEMENT));
    accessors.push(json!({
        "bufferView": view,
        "componentType": COMPONENT_UINT32,
        "count": indices.len(),
        "type": "SCALAR",
    }));
    accessors.len() - 1
}

pub(crate) fn to_glb(document: &Value, bin: &[u8]) -> Result<Vec<u8>, String> {
    let json = serde_json::to_vec(document).map_err(|e| format!("Cannot write glTF JSON: {e}"))?;
    let mut json_chunk = json;
    while json_chunk.len() % 4 != 0 {
        json_chunk.push(b' ');
    }
    let mut bin_chunk = bin.to_vec();
    while bin_chunk.len() % 4 != 0 {
        bin_chunk.push(0);
    }

    let total = 12
        + 8
        + json_chunk.len()
        + if bin_chunk.is_empty() {
            0
        } else {
            8 + bin_chunk.len()
        };
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json_chunk.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534A_u32.to_le_bytes()); // "JSON"
    out.extend_from_slice(&json_chunk);
    if !bin_chunk.is_empty() {
        out.extend_from_slice(&(bin_chunk.len() as u32).to_le_bytes());
        out.extend_from_slice(&0x004E_4942_u32.to_le_bytes()); // "BIN\0"
        out.extend_from_slice(&bin_chunk);
    }
    Ok(out)
}
