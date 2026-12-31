//! glTF 2.0 export: binary `.glb` by default, or `.gltf` plus a `.bin` file.
//!
//! The root node is named after the LOD (for example `LOD0`). It has two child
//! nodes, `bark` and `leaves`, and the two materials have the same names. Leaf
//! cards are double sided. The bark and leaf images are embedded in the same
//! buffer as the mesh data, so the file needs no external textures.

use crate::export::growth_bake::{self, GrowthAge, GrowthBake};
use crate::export::wind_bake::{self, ANIMATION_NAME, WindBake};
use crate::mesh::{MeshData, TreeMesh};
use crate::model::{Materials, Wind};
use glam::Vec3;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

pub(crate) const COMPONENT_FLOAT: u32 = 5126;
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
    export_gltf_named_with(path, mesh, materials, None, node_name, None, None)
}

/// Write glTF with the wind clip baked in. With `bake.enabled` false this is
/// the same static export as [`export_gltf`].
pub fn export_gltf_with(
    path: &Path,
    mesh: &TreeMesh,
    materials: &Materials,
    wind: &Wind,
    bake: &WindBake,
) -> Result<(), String> {
    if !bake.enabled {
        return export_gltf(path, mesh, materials);
    }
    export_gltf_named_with(
        path,
        mesh,
        materials,
        None,
        "LOD0",
        Some((wind, bake)),
        None,
    )
}

/// Write glTF with the wind and growth clips, each baked when its settings
/// are on. With both off this is the same static export as [`export_gltf`].
pub fn export_gltf_with_animations(
    path: &Path,
    mesh: &TreeMesh,
    materials: &Materials,
    wind: &Wind,
    wind_bake: &WindBake,
    seed: u64,
    growth_bake: &GrowthBake,
) -> Result<(), String> {
    export_gltf_with_animations_and_age(
        path,
        mesh,
        materials,
        wind,
        wind_bake,
        seed,
        growth_bake,
        &GrowthAge::default(),
    )
}

/// Write glTF with the wind clip and the growth clip, the growth clip running
/// along the age curve of `growth_age` over the clip seconds.
#[allow(clippy::too_many_arguments)]
pub fn export_gltf_with_animations_and_age(
    path: &Path,
    mesh: &TreeMesh,
    materials: &Materials,
    wind: &Wind,
    wind_bake: &WindBake,
    seed: u64,
    growth_bake: &GrowthBake,
    growth_age: &GrowthAge,
) -> Result<(), String> {
    let wind = wind_bake.enabled.then_some((wind, wind_bake));
    let growth = growth_bake
        .enabled
        .then_some((growth_bake, growth_age, seed));
    if wind.is_none() && growth.is_none() {
        return export_gltf(path, mesh, materials);
    }
    export_gltf_named_with(path, mesh, materials, None, "LOD0", wind, growth)
}

/// Write glTF for the single-tree scene: the tree with its wind and growth
/// clips, plus the ground props (grass tufts, rocks and stones) when given.
#[allow(clippy::too_many_arguments)]
pub fn export_gltf_scene_with_animations_and_age(
    path: &Path,
    mesh: &TreeMesh,
    props: Option<&crate::tree::props::GroundPropsMesh>,
    materials: &Materials,
    wind: &Wind,
    wind_bake: &WindBake,
    seed: u64,
    growth_bake: &GrowthBake,
    growth_age: &GrowthAge,
) -> Result<(), String> {
    let wind = wind_bake.enabled.then_some((wind, wind_bake));
    let growth = growth_bake
        .enabled
        .then_some((growth_bake, growth_age, seed));
    export_gltf_named_with(path, mesh, materials, props, "LOD0", wind, growth)
}

#[allow(clippy::too_many_arguments)]
fn export_gltf_named_with(
    path: &Path,
    mesh: &TreeMesh,
    materials: &Materials,
    props: Option<&crate::tree::props::GroundPropsMesh>,
    node_name: &str,
    wind: Option<(&Wind, &WindBake)>,
    growth: Option<(&GrowthBake, &GrowthAge, u64)>,
) -> Result<(), String> {
    let is_gltf = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("gltf"));
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("grove");
    let normal_uris = if materials.bakes.normal_map {
        let report = crate::tree::bake::write_normal_maps(
            &crate::tree::bake::export_directory(path),
            stem,
            materials,
        )?;
        match (report.normal_files.first(), report.normal_files.get(1)) {
            (Some(bark), Some(leaf)) => Some([bark.clone(), leaf.clone()]),
            _ => None,
        }
    } else {
        None
    };

    if is_gltf {
        let bin_name = format!("{stem}.bin");
        let (document, bin) = build_gltf_impl(
            mesh,
            props,
            materials,
            Some(&bin_name),
            node_name,
            wind,
            growth,
            normal_uris.as_ref(),
        )?;
        let text = serde_json::to_string_pretty(&document)
            .map_err(|e| format!("Cannot write glTF JSON: {e}"))?;
        let bin_path = path.with_file_name(&bin_name);
        fs::write(&bin_path, bin)
            .map_err(|e| format!("Cannot write {}: {e}", bin_path.display()))?;
        fs::write(path, text).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    } else {
        let (document, bin) = build_gltf_impl(
            mesh,
            props,
            materials,
            None,
            node_name,
            wind,
            growth,
            normal_uris.as_ref(),
        )?;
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
    build_gltf_impl(
        mesh, None, materials, buffer_uri, node_name, None, None, None,
    )
}

/// Build the glTF document with the wind clip baked in.
pub fn build_gltf_baked(
    mesh: &TreeMesh,
    materials: &Materials,
    buffer_uri: Option<&str>,
    node_name: &str,
    wind: &Wind,
    bake: &WindBake,
) -> Result<(Value, Vec<u8>), String> {
    let wind = if bake.enabled {
        Some((wind, bake))
    } else {
        None
    };
    build_gltf_impl(
        mesh, None, materials, buffer_uri, node_name, wind, None, None,
    )
}

/// Build the glTF document with the wind and growth clips baked in when their
/// settings are on.
#[allow(clippy::too_many_arguments)]
pub fn build_gltf_with_animations(
    mesh: &TreeMesh,
    materials: &Materials,
    buffer_uri: Option<&str>,
    node_name: &str,
    wind: &Wind,
    wind_bake: &WindBake,
    seed: u64,
    growth_bake: &GrowthBake,
) -> Result<(Value, Vec<u8>), String> {
    build_gltf_with_animations_and_age(
        mesh,
        materials,
        buffer_uri,
        node_name,
        wind,
        wind_bake,
        seed,
        growth_bake,
        &GrowthAge::default(),
    )
}

/// Build the glTF document with the growth clip running along the age curve
/// of `growth_age`.
#[allow(clippy::too_many_arguments)]
pub fn build_gltf_with_animations_and_age(
    mesh: &TreeMesh,
    materials: &Materials,
    buffer_uri: Option<&str>,
    node_name: &str,
    wind: &Wind,
    wind_bake: &WindBake,
    seed: u64,
    growth_bake: &GrowthBake,
    growth_age: &GrowthAge,
) -> Result<(Value, Vec<u8>), String> {
    let wind = wind_bake.enabled.then_some((wind, wind_bake));
    let growth = growth_bake
        .enabled
        .then_some((growth_bake, growth_age, seed));
    build_gltf_impl(
        mesh, None, materials, buffer_uri, node_name, wind, growth, None,
    )
}

/// Build the glTF document of the single-tree scene: the tree with its wind
/// and growth clips plus the ground props when given.
#[allow(clippy::too_many_arguments)]
pub fn build_gltf_scene_with_animations_and_age(
    mesh: &TreeMesh,
    props: Option<&crate::tree::props::GroundPropsMesh>,
    materials: &Materials,
    buffer_uri: Option<&str>,
    node_name: &str,
    wind: &Wind,
    wind_bake: &WindBake,
    seed: u64,
    growth_bake: &GrowthBake,
    growth_age: &GrowthAge,
) -> Result<(Value, Vec<u8>), String> {
    let wind = wind_bake.enabled.then_some((wind, wind_bake));
    let growth = growth_bake
        .enabled
        .then_some((growth_bake, growth_age, seed));
    build_gltf_impl(
        mesh, props, materials, buffer_uri, node_name, wind, growth, None,
    )
}

fn build_gltf_impl(
    mesh: &TreeMesh,
    props: Option<&crate::tree::props::GroundPropsMesh>,
    materials: &Materials,
    buffer_uri: Option<&str>,
    node_name: &str,
    wind: Option<(&Wind, &WindBake)>,
    growth: Option<(&GrowthBake, &GrowthAge, u64)>,
    normal_uris: Option<&[String; 2]>,
) -> Result<(Value, Vec<u8>), String> {
    let clip = match wind {
        Some((wind, bake)) => Some(wind_bake::bake_clip(mesh, wind, bake)?),
        None => None,
    };
    let growth_age = growth.map(|(_, age, _)| age.clamped());
    let growth_clip = match growth {
        Some((bake, age, seed)) => Some(growth_bake::bake_clip_with_age(mesh, seed, bake, age)?),
        None => None,
    };
    let is_baked = clip.is_some() || growth_clip.is_some();
    let mut bin: Vec<u8> = Vec::new();
    let mut buffer_views: Vec<Value> = Vec::new();
    let mut accessors: Vec<Value> = Vec::new();
    let mut meshes: Vec<Value> = Vec::new();
    let mut child_nodes: Vec<Value> = Vec::new();
    let mut children: Vec<usize> = Vec::new();
    let mut snow_used = false;

    for (name, data, material_index, joints, skinned) in [
        ("bark", &mesh.bark, 0usize, &mesh.skeleton.bark_joints, true),
        (
            "roots",
            &mesh.roots,
            0usize,
            &mesh.skeleton.bark_joints,
            false,
        ),
        (
            "leaves",
            &mesh.leaves,
            1usize,
            &mesh.skeleton.leaves_joints,
            true,
        ),
    ] {
        if data.is_empty() {
            continue;
        }
        let position = push_vec3(&mut bin, &mut buffer_views, &mut accessors, data, true);
        let normal = push_vec3(&mut bin, &mut buffer_views, &mut accessors, data, false);
        let texcoord = push_vec2(&mut bin, &mut buffer_views, &mut accessors, data);
        let (wind1, wind2, wind3, wind4) = wind_channels(data);
        let wind1 = push_vec2_values(&mut bin, &mut buffer_views, &mut accessors, &wind1);
        let wind2 = push_vec2_values(&mut bin, &mut buffer_views, &mut accessors, &wind2);
        let wind3 = push_vec2_values(&mut bin, &mut buffer_views, &mut accessors, &wind3);
        let wind4 = push_vec2_values(&mut bin, &mut buffer_views, &mut accessors, &wind4);
        let indices = push_indices(&mut bin, &mut buffer_views, &mut accessors, &data.indices);
        let mut attributes = json!({
            "POSITION": position,
            "NORMAL": normal,
            "TEXCOORD_0": texcoord,
            "TEXCOORD_1": wind1,
            "TEXCOORD_2": wind2,
            "TEXCOORD_3": wind3,
            "TEXCOORD_4": wind4,
        });
        // Leaf and petal cards carry their colour as a vertex tint multiplier
        // (white is the plain leaf material). COLOR_0 multiplies the material
        // base colour by that tint, so broad petals keep their colour in glTF.
        if crate::tree::bake::mesh_has_vertex_shading(data) {
            let colours: Vec<[f32; 3]> = (0..data.positions.len())
                .map(|index| crate::tree::bake::vertex_colour(data, index))
                .collect();
            let colours = push_vec3_values(&mut bin, &mut buffer_views, &mut accessors, &colours);
            attributes["COLOR_0"] = json!(colours);
        }
        if is_baked && skinned {
            let joint_accessor = push_joints(
                &mut bin,
                &mut buffer_views,
                &mut accessors,
                data.positions.len(),
                joints,
                mesh.skeleton.bones.len(),
            );
            let weight_accessor = push_weights(
                &mut bin,
                &mut buffer_views,
                &mut accessors,
                data.positions.len(),
            );
            attributes["JOINTS_0"] = json!(joint_accessor);
            attributes["WEIGHTS_0"] = json!(weight_accessor);
        }
        let effective_snow = materials.effective_snow();
        // Snow crust: a thick white layer on top of branches and leaf clusters,
        // built as its own geometry (bright top, blue sides in COLOR_0) so the
        // exported model keeps real snow thickness.
        let crust = if effective_snow > 0.0 && name != "roots" {
            let thickness = (mesh.bounds.size().y * 0.011).clamp(0.02, 0.09);
            let seed = if name == "leaves" { 23 } else { 11 };
            crate::export::snow::build_snow_crust(data, effective_snow, thickness, seed)
        } else {
            crate::mesh::MeshData::default()
        };
        let mut primitives = vec![json!({
            "attributes": attributes.clone(),
            "indices": indices,
            "material": material_index,
            "mode": 4,
        })];
        if !crust.is_empty() {
            let position = push_vec3(&mut bin, &mut buffer_views, &mut accessors, &crust, true);
            let normal = push_vec3(&mut bin, &mut buffer_views, &mut accessors, &crust, false);
            let texcoord = push_vec2(&mut bin, &mut buffer_views, &mut accessors, &crust);
            let colours: Vec<[f32; 3]> = crust
                .colors
                .iter()
                .map(|colour| colour.map(crate::model::srgb_to_linear))
                .collect();
            let colours = push_vec3_values(&mut bin, &mut buffer_views, &mut accessors, &colours);
            let indices = push_indices(&mut bin, &mut buffer_views, &mut accessors, &crust.indices);
            let snow_attributes = json!({
                "POSITION": position,
                "NORMAL": normal,
                "TEXCOORD_0": texcoord,
                "COLOR_0": colours,
            });
            primitives.push(json!({
                "attributes": snow_attributes,
                "indices": indices,
                "material": 2,
                "mode": 4,
            }));
            snow_used = true;
        }
        let mesh_index = meshes.len();
        meshes.push(json!({ "name": name, "primitives": primitives }));
        let node_index = 1 + child_nodes.len();
        children.push(node_index);
        let mut node = json!({ "name": name, "mesh": mesh_index });
        if is_baked && skinned {
            node["skin"] = json!(0);
        }
        child_nodes.push(node);
    }

    // Ground props of the single-tree scene: grass and rocks as two extra
    // nodes. Their colours live in linear vertex colours (COLOR_0), so both
    // draw with a plain white material.
    if let Some(props) = props {
        let first = 2 + usize::from(snow_used);
        let grass_material = (!props.grass.is_empty()).then_some(first);
        let rocks_material =
            (!props.rocks.is_empty()).then_some(first + usize::from(!props.grass.is_empty()));
        for (name, data, material) in [
            ("ground_grass", &props.grass, grass_material),
            ("ground_rocks", &props.rocks, rocks_material),
        ] {
            let Some(material_index) = material else {
                continue;
            };
            let position = push_vec3(&mut bin, &mut buffer_views, &mut accessors, data, true);
            let normal = push_vec3(&mut bin, &mut buffer_views, &mut accessors, data, false);
            let texcoord = push_vec2(&mut bin, &mut buffer_views, &mut accessors, data);
            let colours: Vec<[f32; 3]> = data
                .colors
                .iter()
                .map(|colour| colour.map(crate::model::srgb_to_linear))
                .collect();
            let colours = push_vec3_values(&mut bin, &mut buffer_views, &mut accessors, &colours);
            let indices = push_indices(&mut bin, &mut buffer_views, &mut accessors, &data.indices);
            let attributes = json!({
                "POSITION": position,
                "NORMAL": normal,
                "TEXCOORD_0": texcoord,
                "COLOR_0": colours,
            });
            let mesh_index = meshes.len();
            meshes.push(json!({
                "name": name,
                "primitives": [{
                    "attributes": attributes,
                    "indices": indices,
                    "material": material_index,
                    "mode": 4,
                }],
            }));
            let node_index = 1 + child_nodes.len();
            children.push(node_index);
            child_nodes.push(json!({ "name": name, "mesh": mesh_index }));
        }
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
    // Baked tangent-space normal maps: referenced by URI next to the export
    // when the writer knows the path, or embedded in the GLB buffer for
    // in-memory builds.
    let mut material_normal: [Option<usize>; 2] = [None, None];
    if materials.bakes.normal_map {
        let settings = materials.bakes.clamped();
        let baked = [
            crate::tree::bake::bark_normal_map(materials, settings.resolution),
            crate::tree::bake::leaf_normal_map(materials, settings.resolution),
        ];
        for (slot, image) in baked.iter().enumerate() {
            if let Some(names) = normal_uris {
                images.push(json!({ "uri": names[slot] }));
            } else {
                let mut png: Vec<u8> = Vec::new();
                image
                    .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
                    .map_err(|e| format!("Cannot encode normal map {slot}: {e}"))?;
                let view = add_view(&mut bin, &mut buffer_views, &png, None);
                images.push(json!({ "bufferView": view, "mimeType": "image/png" }));
            }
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
            material_normal[slot] = Some(textures.len() - 1);
        }
    }

    let wet = materials.bark_wetness.clamp(0.0, 1.0);
    let mut bark_roughness = if wet > 0.0 { 0.9 - wet * 0.55 } else { 0.9 };
    let mut leaf_roughness = 0.75f32;
    // A per-LOD material sets its own roughness (the default gloss is 0.3).
    if (materials.gloss - 0.3).abs() > 1e-4 {
        let level_roughness = materials.gloss.clamp(0.02, 1.0);
        bark_roughness = level_roughness;
        leaf_roughness = level_roughness;
    }
    let mut bark_factor = materials.linear_bark_varied();
    if let Some(report) = materials.shader_report(crate::tree::shader::ShaderTarget::Bark) {
        bark_factor = report.linear_base();
        bark_roughness = report.roughness;
    }
    let mut bark_pbr = json!({
        "baseColorFactor": color_factor(bark_factor),
        "metallicFactor": 0.0,
        "roughnessFactor": bark_roughness,
    });
    if let Some(index) = material_texture[0] {
        bark_pbr["baseColorTexture"] = json!({
            "index": index,
            "extensions": { "KHR_texture_transform": { "scale": [materials.bark_tiling, materials.bark_tiling] } },
        });
    }
    let mut leaf_factor = materials.linear_leaves_varied();
    if let Some(report) = materials.shader_report(crate::tree::shader::ShaderTarget::Leaf) {
        leaf_factor = report.linear_base();
        leaf_roughness = report.roughness;
    }
    let mut leaf_pbr = json!({
        "baseColorFactor": color_factor(leaf_factor),
        "metallicFactor": 0.0,
        "roughnessFactor": leaf_roughness,
    });
    if let Some(index) = material_texture[1] {
        leaf_pbr["baseColorTexture"] = json!({
            "index": index,
            "extensions": { "KHR_texture_transform": { "scale": [materials.leaf_tiling, materials.leaf_tiling] } },
        });
    }

    let mut root_children = children.clone();
    let mut joint_nodes: Vec<Value> = Vec::new();
    let mut skins: Vec<Value> = Vec::new();
    let mut animations: Vec<Value> = Vec::new();
    if is_baked {
        let bones = &mesh.skeleton.bones;
        let joint_base = 1 + child_nodes.len();
        let mut bone_children: Vec<Vec<usize>> = vec![Vec::new(); bones.len()];
        for (index, bone) in bones.iter().enumerate() {
            if let Some(parent) = bone.parent {
                if parent < bones.len() {
                    bone_children[parent].push(joint_base + index);
                }
            }
        }
        for (index, bone) in bones.iter().enumerate() {
            let head = Vec3::from_array(bone.head);
            let local = bone
                .parent
                .and_then(|parent| bones.get(parent))
                .map(|parent| head - Vec3::from_array(parent.head))
                .unwrap_or(head);
            let mut node = json!({
                "name": format!("bone_{:03}", index),
                "translation": local.to_array(),
            });
            if !bone_children[index].is_empty() {
                node["children"] = json!(bone_children[index]);
            }
            joint_nodes.push(node);
            if bone.parent.is_none_or(|parent| parent >= bones.len()) {
                root_children.push(joint_base + index);
            }
        }

        // Inverse bind matrices: bind rotations are identity and each bone
        // origin is its head, so the inverse is a translation by -head.
        let mut bind_bytes = Vec::with_capacity(bones.len() * 64);
        for bone in bones {
            let head = Vec3::from_array(bone.head);
            let matrix: [f32; 16] = [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -head.x, -head.y,
                -head.z, 1.0,
            ];
            for value in matrix {
                bind_bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        let bind_view = add_view(&mut bin, &mut buffer_views, &bind_bytes, None);
        accessors.push(json!({
            "bufferView": bind_view,
            "componentType": COMPONENT_FLOAT,
            "count": bones.len(),
            "type": "MAT4",
        }));
        let bind_accessor = accessors.len() - 1;
        let joint_indices: Vec<usize> = (joint_base..joint_base + bones.len()).collect();
        let root_joint = bones
            .iter()
            .position(|bone| bone.parent.is_none_or(|parent| parent >= bones.len()))
            .unwrap_or(0);
        skins.push(json!({
            "name": ANIMATION_NAME,
            "joints": joint_indices,
            "inverseBindMatrices": bind_accessor,
            "skeleton": joint_base + root_joint,
        }));

        if let Some(clip) = &clip {
            // One shared input accessor for time, one output accessor per bone.
            let mut time_bytes = Vec::with_capacity(clip.times.len() * 4);
            for time in &clip.times {
                time_bytes.extend_from_slice(&time.to_le_bytes());
            }
            let time_view = add_view(&mut bin, &mut buffer_views, &time_bytes, None);
            let first_time = clip.times.first().copied().unwrap_or(0.0);
            let last_time = clip.times.last().copied().unwrap_or(0.0);
            accessors.push(json!({
                "bufferView": time_view,
                "componentType": COMPONENT_FLOAT,
                "count": clip.times.len(),
                "type": "SCALAR",
                "min": [first_time],
                "max": [last_time],
            }));
            let time_accessor = accessors.len() - 1;
            let key_count = clip.times.len();
            let mut rotation_bytes = Vec::with_capacity(bones.len() * key_count * 16);
            for keys in &clip.rotations {
                for quat in keys {
                    for value in quat {
                        rotation_bytes.extend_from_slice(&value.to_le_bytes());
                    }
                }
            }
            let rotation_view = add_view(&mut bin, &mut buffer_views, &rotation_bytes, None);
            let rotation_base = accessors.len();
            for bone in 0..bones.len() {
                accessors.push(json!({
                    "bufferView": rotation_view,
                    "byteOffset": bone * key_count * 16,
                    "componentType": COMPONENT_FLOAT,
                    "count": key_count,
                    "type": "VEC4",
                }));
            }
            let samplers: Vec<Value> = (0..bones.len())
                .map(|bone| {
                    json!({
                        "input": time_accessor,
                        "output": rotation_base + bone,
                        "interpolation": "LINEAR",
                    })
                })
                .collect();
            let channels: Vec<Value> = (0..bones.len())
                .map(|bone| {
                    json!({
                        "sampler": bone,
                        "target": { "node": joint_base + bone, "path": "rotation" },
                    })
                })
                .collect();
            // The wind clip's own extras block: clip length, key rate, key
            // count and the number of rotation channels (one per bone).
            let mut animation = json!({
                "name": ANIMATION_NAME,
                "samplers": samplers,
                "channels": channels,
            });
            if let Some((_, bake)) = wind {
                let bake = bake.clamped();
                animation["extras"] = json!({
                    "grove": {
                        "wind": {
                            "seconds": bake.duration(),
                            "fps": bake.fps,
                            "keys": clip.times.len(),
                            "bones": clip.rotations.len(),
                            "loop": true,
                        }
                    }
                });
            }
            animations.push(animation);
        }

        if let Some(clip) = &growth_clip {
            let mut time_bytes = Vec::with_capacity(clip.times.len() * 4);
            for time in &clip.times {
                time_bytes.extend_from_slice(&time.to_le_bytes());
            }
            let time_view = add_view(&mut bin, &mut buffer_views, &time_bytes, None);
            let first_time = clip.times.first().copied().unwrap_or(0.0);
            let last_time = clip.times.last().copied().unwrap_or(0.0);
            accessors.push(json!({
                "bufferView": time_view,
                "componentType": COMPONENT_FLOAT,
                "count": clip.times.len(),
                "type": "SCALAR",
                "min": [first_time],
                "max": [last_time],
            }));
            let time_accessor = accessors.len() - 1;
            let key_count = clip.times.len();
            let mut scale_bytes = Vec::with_capacity(bones.len() * key_count * 12);
            for keys in &clip.scales {
                for scale in keys {
                    for value in scale {
                        scale_bytes.extend_from_slice(&value.to_le_bytes());
                    }
                }
            }
            let scale_view = add_view(&mut bin, &mut buffer_views, &scale_bytes, None);
            let scale_base = accessors.len();
            for bone in 0..bones.len() {
                accessors.push(json!({
                    "bufferView": scale_view,
                    "byteOffset": bone * key_count * 12,
                    "componentType": COMPONENT_FLOAT,
                    "count": key_count,
                    "type": "VEC3",
                }));
            }
            let samplers: Vec<Value> = (0..bones.len())
                .map(|bone| {
                    json!({
                        "input": time_accessor,
                        "output": scale_base + bone,
                        "interpolation": "LINEAR",
                    })
                })
                .collect();
            let channels: Vec<Value> = (0..bones.len())
                .map(|bone| {
                    json!({
                        "sampler": bone,
                        "target": { "node": joint_base + bone, "path": "scale" },
                    })
                })
                .collect();
            // The clip's year readout: the lifespan, rate, the age in years
            // at each end of the clip and the pace in years per second.
            let start_year = clip.years.first().copied().unwrap_or(0.0);
            let growth = json!({
                "name": growth_bake::ANIMATION_NAME,
                "samplers": samplers,
                "channels": channels,
                "extras": {
                    "grove": {
                        "growth": {
                            "lifespan": growth_age.map_or(0.0, |age| age.lifespan),
                            "growth_rate": growth_age.map_or(1.0, |age| age.growth_rate),
                            "start_year": start_year,
                            "end_year": clip.end_age,
                            "years_per_second": clip.years_per_second,
                            "years": [start_year, clip.end_age],
                        }
                    }
                },
            });
            animations.push(growth);
        }
    }

    let mut root_node = json!({ "name": node_name });
    if !root_children.is_empty() {
        root_node["children"] = json!(root_children);
    }
    let mut nodes = vec![root_node];
    nodes.extend(child_nodes);
    nodes.extend(joint_nodes);

    let mut bark_material = json!({
        "name": "bark",
        "pbrMetallicRoughness": bark_pbr,
        "doubleSided": false,
    });
    let mut leaf_material = json!({
        "name": "leaves",
        "pbrMetallicRoughness": leaf_pbr,
        "doubleSided": true,
        "alphaMode": "MASK",
        "alphaCutoff": 0.5,
    });
    if let Some(index) = material_normal[0] {
        bark_material["normalTexture"] =
            json!({ "index": index, "scale": materials.bakes.clamped().strength });
    }
    if let Some(index) = material_normal[1] {
        leaf_material["normalTexture"] =
            json!({ "index": index, "scale": materials.bakes.clamped().strength });
    }
    if let Some(extras) =
        crate::export::grove_extras(materials, crate::tree::shader::ShaderTarget::Bark)
    {
        bark_material["extras"] = extras;
    }
    if let Some(extras) =
        crate::export::grove_extras(materials, crate::tree::shader::ShaderTarget::Leaf)
    {
        leaf_material["extras"] = extras;
    }
    let mut material_json = vec![bark_material, leaf_material];
    if snow_used {
        material_json.push(crate::export::snow::snow_material_json_for(materials));
    }
    // The ground prop materials are plain white: the colour is in COLOR_0.
    if let Some(props) = props {
        if !props.grass.is_empty() {
            material_json.push(json!({
                "name": "ground_grass",
                "pbrMetallicRoughness": {
                    "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                    "metallicFactor": 0.0,
                    "roughnessFactor": 0.7,
                },
                "doubleSided": true,
            }));
        }
        if !props.rocks.is_empty() {
            material_json.push(json!({
                "name": "ground_rocks",
                "pbrMetallicRoughness": {
                    "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                    "metallicFactor": 0.0,
                    "roughnessFactor": 0.86,
                },
                "doubleSided": false,
            }));
        }
    }
    let mut root = json!({
        "asset": {
            "version": "2.0",
            "generator": concat!("Grove ", env!("CARGO_PKG_VERSION")),
        },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": nodes,
        "meshes": meshes,
        "materials": material_json,
        "accessors": accessors,
        "bufferViews": buffer_views,
        "images": images,
        "textures": textures,
        "samplers": samplers,
    });
    if !skins.is_empty() {
        root["skins"] = json!(skins);
        root["animations"] = json!(animations);
    }
    // State the snow load weight used on the geometry, so viewers and tools
    // can read it without guessing from the vertices.
    let mut grove_extras = serde_json::Map::new();
    if materials.snow_weight.is_finite() && materials.snow_weight > 1e-6 {
        grove_extras.insert("snow_weight".to_owned(), json!(materials.snow_weight));
        grove_extras.insert("snow".to_owned(), json!(materials.snow));
    }
    if materials.bakes.any_enabled() {
        let settings = materials.bakes.clamped();
        grove_extras.insert(
            "bakes".to_owned(),
            json!({
                "ao": settings.ao,
                "normalMap": settings.normal_map,
                "resolution": settings.resolution,
                "strength": settings.strength,
                "normalMaps": normal_uris
                    .map(|names| json!(names))
                    .unwrap_or_else(|| json!([])),
            }),
        );
    }
    // Root extras blocks for the baked clips, beside the clip-level growth
    // readout: the wind block names the clip length, key rate, key count and
    // bone count; the growth block names the clip length and the age range.
    if let (Some(clip), Some((_, bake))) = (&clip, wind) {
        let bake = bake.clamped();
        grove_extras.insert(
            "wind".to_owned(),
            json!({
                "seconds": bake.duration(),
                "fps": bake.fps,
                "keys": clip.times.len(),
                "bones": clip.rotations.len(),
                "loop": true,
            }),
        );
    }
    if let (Some(clip), Some((bake, age, _))) = (&growth_clip, growth) {
        let bake = bake.clamped();
        let age = age.clamped();
        let start_year = clip.years.first().copied().unwrap_or(0.0);
        grove_extras.insert(
            "growth".to_owned(),
            json!({
                "seconds": bake.duration(),
                "lifespan": age.lifespan,
                "growth_rate": age.growth_rate,
                "start_year": start_year,
                "end_year": clip.end_age,
                "years_per_second": clip.years_per_second,
                "years": [start_year, clip.end_age],
            }),
        );
    }
    if !grove_extras.is_empty() {
        root["extras"] = json!({ "grove": grove_extras });
    }

    let mut buffer = json!({ "byteLength": bin.len() });
    if let Some(uri) = buffer_uri {
        buffer["uri"] = json!(uri);
    }
    root["buffers"] = json!([buffer]);
    Ok((root, bin))
}

fn read_texture(path: &str) -> Result<(Vec<u8>, &'static str), String> {
    let bytes = crate::assets::read_bytes(path)?;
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

/// A flat list of `VEC3` float values, such as vertex colours.
pub(crate) fn push_vec3_values(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    values: &[[f32; 3]],
) -> usize {
    let mut bytes = Vec::with_capacity(values.len() * 12);
    for value in values {
        for c in value {
            bytes.extend_from_slice(&c.to_le_bytes());
        }
    }
    let view = add_view(bin, buffer_views, &bytes, Some(TARGET_ARRAY));
    accessors.push(json!({
        "bufferView": view,
        "componentType": COMPONENT_FLOAT,
        "count": values.len(),
        "type": "VEC3",
    }));
    accessors.len() - 1
}

/// The four wind UV sets of one mesh, in the documented layout:
/// UV1 = (sway, phase), UV2 = (pivot.x, pivot.z), UV3 = (pivot.y, trunk),
/// UV4 = (sway response, flutter response).
#[allow(clippy::type_complexity)]
pub fn wind_channels(
    data: &MeshData,
) -> (Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<[f32; 2]>) {
    let count = data.positions.len();
    let mut uv1 = Vec::with_capacity(count);
    let mut uv2 = Vec::with_capacity(count);
    let mut uv3 = Vec::with_capacity(count);
    let mut uv4 = Vec::with_capacity(count);
    for index in 0..count {
        let pivot = data.pivots.get(index).copied().unwrap_or([0.0; 3]);
        uv1.push([
            data.sway.get(index).copied().unwrap_or(0.0),
            data.phase.get(index).copied().unwrap_or(0.0),
        ]);
        uv2.push([pivot[0], pivot[2]]);
        uv3.push([pivot[1], data.trunk.get(index).copied().unwrap_or(0.0)]);
        uv4.push([
            data.sway_response.get(index).copied().unwrap_or(1.0),
            data.flutter_response.get(index).copied().unwrap_or(1.0),
        ]);
    }
    (uv1, uv2, uv3, uv4)
}

/// JOINTS_0 as one bone index per vertex and zero for the other three slots.
pub(crate) fn push_joints(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    vertex_count: usize,
    joints: &[u32],
    bone_count: usize,
) -> usize {
    let joint = |index: usize| joints.get(index).copied().unwrap_or(0);
    let (bytes, component_type, type_name) = if bone_count <= 256 {
        let mut bytes = Vec::with_capacity(vertex_count * 4);
        for index in 0..vertex_count {
            bytes.extend_from_slice(&[joint(index).min(255) as u8, 0, 0, 0]);
        }
        (bytes, 5121u32, "VEC4")
    } else {
        let mut bytes = Vec::with_capacity(vertex_count * 8);
        for index in 0..vertex_count {
            bytes.extend_from_slice(&(joint(index) as u16).to_le_bytes());
            bytes.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        }
        (bytes, 5123u32, "VEC4")
    };
    let view = add_view(bin, buffer_views, &bytes, Some(TARGET_ARRAY));
    accessors.push(json!({
        "bufferView": view,
        "componentType": component_type,
        "count": vertex_count,
        "type": type_name,
    }));
    accessors.len() - 1
}

/// WEIGHTS_0 as one full weight per vertex, on the vertex's single bone.
pub(crate) fn push_weights(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    vertex_count: usize,
) -> usize {
    let mut bytes = Vec::with_capacity(vertex_count * 16);
    for _ in 0..vertex_count {
        for value in [1.0f32, 0.0, 0.0, 0.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
    }
    let view = add_view(bin, buffer_views, &bytes, Some(TARGET_ARRAY));
    accessors.push(json!({
        "bufferView": view,
        "componentType": COMPONENT_FLOAT,
        "count": vertex_count,
        "type": "VEC4",
    }));
    accessors.len() - 1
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

pub fn to_glb(document: &Value, bin: &[u8]) -> Result<Vec<u8>, String> {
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
