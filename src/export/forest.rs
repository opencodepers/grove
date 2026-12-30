//! Forest export: one `forest.glb` with a named node per tree, and one OBJ file
//! with a named object per tree.
//!
//! Each tree is its own node, `tree_0001` first, so an engine can pick a single
//! tree out of the file. The OBJ route is the same as the single tree: one
//! `.obj` next to one `.mtl`, with the bark and leaf materials.

use crate::export::gltf::{
    COMPONENT_FLOAT, add_view, push_indices, push_joints, push_vec2, push_vec2_values, push_vec3,
    push_vec3_values, push_weights, to_glb, wind_channels,
};
use crate::export::growth_bake::{self, GrowthAge, GrowthBake, GrowthClip};
use crate::mesh::{MeshData, TreeMesh};
use crate::model::Materials;
use crate::tree::forest::{ForestTree, compose};
use crate::tree::ground::{GroundKindMesh, GroundLayer};
use glam::{Quat, Vec3};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

/// The node name of tree number `index`, counted from 1. It is nine
/// characters wide, well inside the 64 a game engine allows.
pub fn tree_name(index: usize) -> String {
    format!("tree_{:04}", index + 1)
}

/// The node name of tree `index` with its species appended. A single
/// implicit species keeps the short `tree_0001` name, so old exports and the
/// existing tests stay the same. A mixed forest gets `tree_0001_oak`.
pub fn tree_name_for(index: usize, species: &str) -> String {
    let base = tree_name(index);
    let species = species.trim();
    if species.is_empty() {
        return base;
    }
    let mut slug = String::new();
    for character in species.chars() {
        if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
            slug.push(character.to_ascii_lowercase());
        } else if !slug.ends_with('_') {
            slug.push('_');
        }
    }
    let slug = slug.trim_matches('_');
    if slug.is_empty() {
        return base;
    }
    let room = 63usize.saturating_sub(base.len() + 1);
    let slug: String = slug.chars().take(room).collect();
    format!("{base}_{slug}")
}

/// The node name of tree `index` with its species and, when the tree has an
/// age in years, its age appended: `tree_0001_oak_age150`. The age is rounded
/// to whole years. A tree without an age keeps the old name, so old exports
/// stay the same.
pub fn tree_name_for_age(index: usize, species: &str, age: Option<f32>) -> String {
    let base = tree_name_for(index, species);
    let Some(age) = age.filter(|age| age.is_finite()) else {
        return base;
    };
    let suffix = format!("_age{:.0}", age.max(0.0).round());
    let room = 63usize.saturating_sub(suffix.len());
    let head: String = base.chars().take(room).collect();
    format!("{head}{suffix}")
}

/// Write every tree as a node of one `.glb`. Returns the bytes written.
pub fn export_forest_glb(
    path: &Path,
    trees: &[ForestTree],
    materials: &Materials,
) -> Result<u64, String> {
    export_forest_glb_with_ground(path, trees, materials, None)
}

/// Write every tree and the ground layer as nodes of one `.glb`. Every ground
/// kind gets its own mesh, node and `ground_<kind>` material.
pub fn export_forest_glb_with_ground(
    path: &Path,
    trees: &[ForestTree],
    materials: &Materials,
    ground: Option<&GroundLayer>,
) -> Result<u64, String> {
    let (document, bin) = build_forest_gltf_with_ground(trees, materials, ground)?;
    write_gltf(path, &document, &bin)
}

/// The forest `.glb` with the ground layer and a `growth` clip baked in. Every
/// tree gets its own joint set and skin, and the single `growth` clip carries
/// the scale channels of every tree, each along its own age and seed.
#[allow(clippy::too_many_arguments)]
pub fn export_forest_glb_with_ground_and_growth(
    path: &Path,
    trees: &[ForestTree],
    materials: &Materials,
    ground: Option<&GroundLayer>,
    growth_bake: &GrowthBake,
    growth_age: &GrowthAge,
    seed: u64,
) -> Result<u64, String> {
    let (document, bin) = build_forest_gltf_with_ground_and_growth(
        trees,
        materials,
        ground,
        Some((growth_bake, growth_age, seed)),
    )?;
    write_gltf(path, &document, &bin)
}

/// Write one tree mesh and one node per tree. Every node points at the same
/// mesh and carries its own place, turn and scale, so the file is small. Every
/// tree in the file is the first tree, so the per-tree shape is lost.
pub fn export_forest_glb_shared(
    path: &Path,
    trees: &[ForestTree],
    materials: &Materials,
) -> Result<u64, String> {
    export_forest_glb_shared_with_ground(path, trees, materials, None)
}

/// The shared-mesh route with the ground layer nodes added beside the trees.
pub fn export_forest_glb_shared_with_ground(
    path: &Path,
    trees: &[ForestTree],
    materials: &Materials,
    ground: Option<&GroundLayer>,
) -> Result<u64, String> {
    let (document, bin) = build_forest_gltf_shared_with_ground(trees, materials, ground)?;
    write_gltf(path, &document, &bin)
}

/// The shared-mesh forest `.glb` with the ground layer and a `growth` clip.
/// The mesh is written once; every tree node has its own joint set and skin,
/// so the shared mesh still grows tree by tree along each age and seed.
#[allow(clippy::too_many_arguments)]
pub fn export_forest_glb_shared_with_ground_and_growth(
    path: &Path,
    trees: &[ForestTree],
    materials: &Materials,
    ground: Option<&GroundLayer>,
    growth_bake: &GrowthBake,
    growth_age: &GrowthAge,
    seed: u64,
) -> Result<u64, String> {
    let (document, bin) = build_forest_gltf_shared_with_ground_and_growth(
        trees,
        materials,
        ground,
        Some((growth_bake, growth_age, seed)),
    )?;
    write_gltf(path, &document, &bin)
}

fn write_gltf(path: &Path, document: &Value, bin: &[u8]) -> Result<u64, String> {
    let bytes = to_glb(document, bin)?;
    fs::write(path, &bytes).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    Ok(bytes.len() as u64)
}

/// The glTF document and its buffer, one mesh and one node per tree.
pub fn build_forest_gltf(
    trees: &[ForestTree],
    materials: &Materials,
) -> Result<(Value, Vec<u8>), String> {
    build_forest_gltf_with_ground(trees, materials, None)
}

/// The glTF document with the ground layer nodes and their own materials.
pub fn build_forest_gltf_with_ground(
    trees: &[ForestTree],
    materials: &Materials,
    ground: Option<&GroundLayer>,
) -> Result<(Value, Vec<u8>), String> {
    build_forest_gltf_with_ground_and_growth(trees, materials, ground, None)
}

/// One tree of the forest growth bake: its node, its skeleton and its clip.
struct GrowthTree {
    node_index: usize,
    tree_index: usize,
    clip: GrowthClip,
    lifespan: f32,
    growth_rate: f32,
}

/// The age settings of one forest tree: the shared lifespan and growth rate,
/// and the tree's own age when it has one, else the scene age.
fn forest_tree_age(tree: &ForestTree, age: &GrowthAge) -> GrowthAge {
    let mut tree_age = age.clamped();
    if let Some(years) = tree.age.filter(|value| value.is_finite()) {
        tree_age.end_age = Some(crate::tree::growth::clamp_age(years, tree_age.lifespan));
    }
    tree_age
}

/// Sample the growth clip of one forest tree along its own age and seed.
fn forest_tree_growth_clip(
    tree: &ForestTree,
    seed: u64,
    bake: &GrowthBake,
    age: &GrowthAge,
) -> Result<GrowthClip, String> {
    let tree_age = forest_tree_age(tree, age);
    let tree_seed = seed.wrapping_add(tree.instance.seed_offset);
    growth_bake::bake_clip_with_age(&tree.mesh, tree_seed, bake, &tree_age)
}

/// Plan the growth bake of one tree node: bake the clip and remember the node.
fn plan_tree_growth(
    tree: &ForestTree,
    tree_index: usize,
    node_index: usize,
    growth: Option<(&GrowthBake, &GrowthAge, u64)>,
    growth_trees: &mut Vec<GrowthTree>,
) -> Result<(), String> {
    let Some((bake, age, seed)) = growth.filter(|(bake, _, _)| bake.enabled) else {
        return Ok(());
    };
    let clip = forest_tree_growth_clip(tree, seed, bake, age)?;
    let tree_age = forest_tree_age(tree, age);
    growth_trees.push(GrowthTree {
        node_index,
        tree_index,
        clip,
        lifespan: tree_age.lifespan,
        growth_rate: tree_age.growth_rate,
    });
    Ok(())
}

/// The glTF document with the ground layer nodes and their own materials, and
/// the forest `growth` clip when `growth` is given.
pub fn build_forest_gltf_with_ground_and_growth(
    trees: &[ForestTree],
    materials: &Materials,
    ground: Option<&GroundLayer>,
    growth: Option<(&GrowthBake, &GrowthAge, u64)>,
) -> Result<(Value, Vec<u8>), String> {
    let ground_kinds = ground.map_or(&[][..], |layer| layer.kinds.as_slice());
    let mut bin: Vec<u8> = Vec::new();
    let mut buffer_views: Vec<Value> = Vec::new();
    let mut accessors: Vec<Value> = Vec::new();
    let mut meshes: Vec<Value> = Vec::new();
    let mut nodes: Vec<Value> = Vec::new();
    let mut roots: Vec<usize> = Vec::new();
    let mut growth_trees: Vec<GrowthTree> = Vec::new();
    let skinned = growth.is_some_and(|(bake, _, _)| bake.enabled);

    let (entries, slots) = forest_materials(trees, materials);
    let snow_material = trees
        .iter()
        .any(|tree| tree.materials.effective_snow() > 0.0)
        .then_some(entries.len() * 2);
    for (index, tree) in trees.iter().enumerate() {
        let name = tree_name_for_age(index, &tree.species_name, tree.age);
        let base = slots.get(material_key(tree)).copied().unwrap_or(0) * 2;
        let primitives = tree_primitives(
            &mut bin,
            &mut buffer_views,
            &mut accessors,
            &tree.mesh,
            base,
            tree.materials.effective_snow(),
            snow_material,
            skinned,
        );
        if primitives.is_empty() {
            continue;
        }
        let mesh_index = meshes.len();
        meshes.push(json!({ "name": name, "primitives": primitives }));
        let node_index = nodes.len();
        nodes.push(tree_node(tree, &name, mesh_index));
        plan_tree_growth(tree, index, node_index, growth, &mut growth_trees)?;
        roots.push(node_index);
    }

    if roots.is_empty() {
        return Err("The forest holds no tree, so there is nothing to write.".to_owned());
    }
    let ground_base = entries.len() * 2 + usize::from(snow_material.is_some());
    append_ground_nodes(
        &mut bin,
        &mut buffer_views,
        &mut accessors,
        &mut meshes,
        &mut nodes,
        &mut roots,
        ground_kinds,
        ground_base,
    );
    let (skins, animations) = append_forest_growth(
        &mut bin,
        &mut buffer_views,
        &mut accessors,
        &mut nodes,
        trees,
        &growth_trees,
    );

    Ok(finish_forest(
        nodes,
        roots,
        meshes,
        accessors,
        buffer_views,
        bin,
        &entries,
        snow_material.is_some(),
        ground_kinds,
        skins,
        animations,
    ))
}

/// The glTF document and its buffer, one shared mesh and one node per tree.
/// This is instancing inside one file: the mesh attributes are written once and
/// every node reads them, with its own transform.
pub fn build_forest_gltf_shared(
    trees: &[ForestTree],
    materials: &Materials,
) -> Result<(Value, Vec<u8>), String> {
    build_forest_gltf_shared_with_ground(trees, materials, None)
}

/// The shared-mesh route with the ground layer nodes and materials.
pub fn build_forest_gltf_shared_with_ground(
    trees: &[ForestTree],
    materials: &Materials,
    ground: Option<&GroundLayer>,
) -> Result<(Value, Vec<u8>), String> {
    build_forest_gltf_shared_with_ground_and_growth(trees, materials, ground, None)
}

/// The shared-mesh route with the ground layer nodes and materials, and the
/// forest `growth` clip when `growth` is given. Every tree gets its own joint
/// set and skin, so the shared mesh grows tree by tree.
pub fn build_forest_gltf_shared_with_ground_and_growth(
    trees: &[ForestTree],
    materials: &Materials,
    ground: Option<&GroundLayer>,
    growth: Option<(&GrowthBake, &GrowthAge, u64)>,
) -> Result<(Value, Vec<u8>), String> {
    let ground_kinds = ground.map_or(&[][..], |layer| layer.kinds.as_slice());
    if trees.is_empty() {
        return Err("The forest holds no tree, so there is nothing to write.".to_owned());
    }
    let mut bin: Vec<u8> = Vec::new();
    let mut buffer_views: Vec<Value> = Vec::new();
    let mut accessors: Vec<Value> = Vec::new();
    let mut meshes: Vec<Value> = Vec::new();
    let mut mesh_for_species: HashMap<String, usize> = HashMap::new();
    let mut nodes: Vec<Value> = Vec::with_capacity(trees.len());
    let mut growth_trees: Vec<GrowthTree> = Vec::new();
    let skinned = growth.is_some_and(|(bake, _, _)| bake.enabled);
    let (entries, slots) = forest_materials(trees, materials);
    let snow_material = trees
        .iter()
        .any(|tree| tree.materials.effective_snow() > 0.0)
        .then_some(entries.len() * 2);
    for (index, tree) in trees.iter().enumerate() {
        let mesh_index = if let Some(index) = mesh_for_species.get(&tree.species_name) {
            *index
        } else {
            let slot = meshes.len();
            let base = slots.get(material_key(tree)).copied().unwrap_or(0) * 2;
            let primitives = tree_primitives(
                &mut bin,
                &mut buffer_views,
                &mut accessors,
                &tree.mesh,
                base,
                tree.materials.snow,
                snow_material,
                skinned,
            );
            if primitives.is_empty() {
                return Err("The tree holds no triangle, so there is nothing to write.".to_owned());
            }
            let label = if tree.species_name.trim().is_empty() {
                "tree".to_owned()
            } else {
                tree.species_name.clone()
            };
            meshes.push(json!({ "name": label, "primitives": primitives }));
            mesh_for_species.insert(tree.species_name.clone(), slot);
            slot
        };
        let node_index = nodes.len();
        nodes.push(tree_node(
            tree,
            &tree_name_for_age(index, &tree.species_name, tree.age),
            mesh_index,
        ));
        plan_tree_growth(tree, index, node_index, growth, &mut growth_trees)?;
    }
    let mut roots: Vec<usize> = (0..nodes.len()).collect();
    let ground_base = entries.len() * 2 + usize::from(snow_material.is_some());
    append_ground_nodes(
        &mut bin,
        &mut buffer_views,
        &mut accessors,
        &mut meshes,
        &mut nodes,
        &mut roots,
        ground_kinds,
        ground_base,
    );
    let (skins, animations) = append_forest_growth(
        &mut bin,
        &mut buffer_views,
        &mut accessors,
        &mut nodes,
        trees,
        &growth_trees,
    );
    Ok(finish_forest(
        nodes,
        roots,
        meshes,
        accessors,
        buffer_views,
        bin,
        &entries,
        snow_material.is_some(),
        ground_kinds,
        skins,
        animations,
    ))
}

/// Add one joint set, one skin and one tree's channels per baked tree, and one
/// `growth` animation that carries every tree's scale channels. The joint
/// nodes hang under each tree node, so each tree keeps its place, turn and
/// scale. Returns the skins and the animations for the glTF document.
fn append_forest_growth(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    nodes: &mut Vec<Value>,
    trees: &[ForestTree],
    growth_trees: &[GrowthTree],
) -> (Vec<Value>, Vec<Value>) {
    let mut skins: Vec<Value> = Vec::new();
    let mut animations: Vec<Value> = Vec::new();
    if growth_trees.is_empty() {
        return (skins, animations);
    }
    let joint_base = nodes.len();
    let key_count = growth_trees[0].clip.times.len();

    // One shared input accessor for time: every clip has the same keys.
    let times = &growth_trees[0].clip.times;
    let mut time_bytes = Vec::with_capacity(times.len() * 4);
    for time in times {
        time_bytes.extend_from_slice(&time.to_le_bytes());
    }
    let time_view = add_view(bin, buffer_views, &time_bytes, None);
    accessors.push(json!({
        "bufferView": time_view,
        "componentType": COMPONENT_FLOAT,
        "count": times.len(),
        "type": "SCALAR",
        "min": [times.first().copied().unwrap_or(0.0)],
        "max": [times.last().copied().unwrap_or(0.0)],
    }));
    let time_accessor = accessors.len() - 1;

    let mut joint_nodes: Vec<Value> = Vec::new();
    let mut scale_bytes: Vec<u8> = Vec::new();
    let mut extras_trees: Vec<Value> = Vec::new();
    let mut bone_offset = 0usize;
    for (skin_index, entry) in growth_trees.iter().enumerate() {
        let tree = &trees[entry.tree_index];
        let bones = &tree.mesh.skeleton.bones;
        let root_base = joint_base + bone_offset;
        let mut bone_children: Vec<Vec<usize>> = vec![Vec::new(); bones.len()];
        for (index, bone) in bones.iter().enumerate() {
            if let Some(parent) = bone.parent {
                if parent < bones.len() {
                    bone_children[parent].push(root_base + index);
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
        let bind_view = add_view(bin, buffer_views, &bind_bytes, None);
        accessors.push(json!({
            "bufferView": bind_view,
            "componentType": COMPONENT_FLOAT,
            "count": bones.len(),
            "type": "MAT4",
        }));
        let bind_accessor = accessors.len() - 1;
        let joint_indices: Vec<usize> = (root_base..root_base + bones.len()).collect();
        let root_joint = bones
            .iter()
            .position(|bone| bone.parent.is_none_or(|parent| parent >= bones.len()))
            .unwrap_or(0);
        skins.push(json!({
            "name": format!("growth_{skin_index}"),
            "joints": joint_indices,
            "inverseBindMatrices": bind_accessor,
            "skeleton": root_base + root_joint,
        }));
        // The joint nodes hang under the tree node, so the tree keeps its
        // place, turn and scale; the node itself carries the skin.
        if let Some(node) = nodes.get_mut(entry.node_index) {
            node["skin"] = json!(skin_index);
            node["children"] = json!([root_base + root_joint]);
        }
        for keys in &entry.clip.scales {
            for scale in keys {
                for value in scale {
                    scale_bytes.extend_from_slice(&value.to_le_bytes());
                }
            }
        }
        extras_trees.push(json!({
            "tree": tree_name_for_age(entry.tree_index, &tree.species_name, tree.age),
            "lifespan": entry.lifespan,
            "growth_rate": entry.growth_rate,
            "start_year": entry.clip.years.first().copied().unwrap_or(0.0),
            "end_year": entry.clip.end_age,
            "years_per_second": entry.clip.years_per_second,
        }));
        bone_offset += bones.len();
    }

    let scale_view = add_view(bin, buffer_views, &scale_bytes, None);
    let mut samplers: Vec<Value> = Vec::new();
    let mut channels: Vec<Value> = Vec::new();
    let mut flat_bone = 0usize;
    for entry in growth_trees {
        let bones = trees[entry.tree_index].mesh.skeleton.bones.len();
        for _bone in 0..bones {
            accessors.push(json!({
                "bufferView": scale_view,
                "byteOffset": flat_bone * key_count * 12,
                "componentType": COMPONENT_FLOAT,
                "count": key_count,
                "type": "VEC3",
            }));
            samplers.push(json!({
                "input": time_accessor,
                "output": accessors.len() - 1,
                "interpolation": "LINEAR",
            }));
            channels.push(json!({
                "sampler": samplers.len() - 1,
                "target": { "node": joint_base + flat_bone, "path": "scale" },
            }));
            flat_bone += 1;
        }
    }
    animations.push(json!({
        "name": growth_bake::ANIMATION_NAME,
        "samplers": samplers,
        "channels": channels,
        "extras": {
            "grove": {
                "growth": {
                    "trees": extras_trees,
                }
            }
        },
    }));
    nodes.extend(joint_nodes);
    (skins, animations)
}

/// One material key per species. An empty key is the implicit single species.
fn material_key(tree: &ForestTree) -> &str {
    tree.species_name.trim()
}

/// One bark and leaf material pair per species, plus the slot of every key.
/// A single implicit species keeps the old `bark` and `leaves` names.
fn forest_materials(
    trees: &[ForestTree],
    fallback: &Materials,
) -> (Vec<(String, Materials)>, HashMap<String, usize>) {
    let mut entries: Vec<(String, Materials)> = Vec::new();
    let mut slots: HashMap<String, usize> = HashMap::new();
    for tree in trees {
        let key = material_key(tree).to_owned();
        if slots.contains_key(&key) {
            continue;
        }
        let slot = entries.len();
        slots.insert(key, slot);
        entries.push((tree.species_name.trim().to_owned(), tree.materials.clone()));
    }
    if entries.is_empty() {
        slots.insert(String::new(), 0);
        entries.push((String::new(), fallback.clone()));
    }
    (entries, slots)
}

fn material_slug(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_owned()
}

/// The primitives of one tree: bark, roots, then leaves. The wind channels
/// and the indices go in the same buffer as the rest of the file. With
/// `skinned` every part carries `JOINTS_0` and `WEIGHTS_0`, so the whole tree
/// follows its own skin and grows with its joint set.
pub(crate) fn tree_primitives(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    mesh: &TreeMesh,
    material_base: usize,
    snow: f32,
    snow_material: Option<usize>,
    skinned: bool,
) -> Vec<Value> {
    let mut primitives: Vec<Value> = Vec::new();
    for (data, material_index, joints) in [
        (&mesh.bark, material_base, &mesh.skeleton.bark_joints),
        (&mesh.roots, material_base, &mesh.skeleton.bark_joints),
        (
            &mesh.leaves,
            material_base + 1,
            &mesh.skeleton.leaves_joints,
        ),
    ] {
        if data.is_empty() {
            continue;
        }
        let position = push_vec3(bin, buffer_views, accessors, data, true);
        let normal = push_vec3(bin, buffer_views, accessors, data, false);
        let texcoord = push_vec2(bin, buffer_views, accessors, data);
        let (wind1, wind2, wind3, wind4) = wind_channels(data);
        let wind1 = push_vec2_values(bin, buffer_views, accessors, &wind1);
        let wind2 = push_vec2_values(bin, buffer_views, accessors, &wind2);
        let wind3 = push_vec2_values(bin, buffer_views, accessors, &wind3);
        let wind4 = push_vec2_values(bin, buffer_views, accessors, &wind4);
        let indices = push_indices(bin, buffer_views, accessors, &data.indices);
        let mut attributes = json!({
            "POSITION": position,
            "NORMAL": normal,
            "TEXCOORD_0": texcoord,
            "TEXCOORD_1": wind1,
            "TEXCOORD_2": wind2,
            "TEXCOORD_3": wind3,
            "TEXCOORD_4": wind4,
        });
        if !data.colors.is_empty()
            && data.colors.iter().any(|c| {
                (c[0] - 1.0).abs() > 1e-4 || (c[1] - 1.0).abs() > 1e-4 || (c[2] - 1.0).abs() > 1e-4
            })
        {
            let colours = push_vec3_values(bin, buffer_views, accessors, &data.colors);
            attributes["COLOR_0"] = json!(colours);
        }
        if skinned {
            let joint_accessor = push_joints(
                bin,
                buffer_views,
                accessors,
                data.positions.len(),
                joints,
                mesh.skeleton.bones.len(),
            );
            let weight_accessor = push_weights(bin, buffer_views, accessors, data.positions.len());
            attributes["JOINTS_0"] = json!(joint_accessor);
            attributes["WEIGHTS_0"] = json!(weight_accessor);
        }
        primitives.push(json!({
            "attributes": attributes.clone(),
            "indices": indices,
            "material": material_index,
            "mode": 4,
        }));
        if let Some(snow_index) = snow_material {
            let snowy: Vec<u32> = data
                .indices
                .chunks_exact(3)
                .filter(|tri| crate::export::snow::triangle_snowy(data, tri, snow))
                .flatten()
                .copied()
                .collect();
            if !snowy.is_empty() {
                let snow_accessor = push_indices(bin, buffer_views, accessors, &snowy);
                primitives.push(json!({
                    "attributes": attributes,
                    "indices": snow_accessor,
                    "material": snow_index,
                    "mode": 4,
                }));
            }
        }
    }
    primitives
}

/// One tree node: its name, its mesh and its place on the ground.
pub(crate) fn tree_node(tree: &ForestTree, name: &str, mesh_index: usize) -> Value {
    // The turn is about Y, plus any tilt away from vertical.
    let quaternion = Quat::from_rotation_y(tree.instance.rotation_degrees.to_radians())
        * Quat::from_rotation_x(tree.instance.tilt_degrees[0].to_radians())
        * Quat::from_rotation_z(tree.instance.tilt_degrees[1].to_radians());
    let scale = tree.instance.scale;
    json!({
        "name": name,
        "mesh": mesh_index,
        "translation": [
            tree.instance.position[0],
            tree.instance.ground_height,
            tree.instance.position[1]
        ],
        "rotation": [quaternion.x, quaternion.y, quaternion.z, quaternion.w],
        "scale": [scale, scale, scale],
    })
}

/// The whole glTF document, from the parts the two routes build.
#[allow(clippy::too_many_arguments)]
fn finish_forest(
    nodes: Vec<Value>,
    roots: Vec<usize>,
    meshes: Vec<Value>,
    accessors: Vec<Value>,
    buffer_views: Vec<Value>,
    bin: Vec<u8>,
    materials: &[(String, Materials)],
    snow: bool,
    ground: &[GroundKindMesh],
    skins: Vec<Value>,
    animations: Vec<Value>,
) -> (Value, Vec<u8>) {
    let names: Vec<String> = materials.iter().map(|(name, _)| name.clone()).collect();
    let single = materials.len() == 1 && names[0].is_empty();
    let mut material_json: Vec<Value> = Vec::new();
    for (name, materials) in materials {
        let (bark_name, leaf_name) = if single {
            ("bark".to_owned(), "leaves".to_owned())
        } else {
            let slug = material_slug(name);
            let slug = if slug.is_empty() {
                "tree".to_owned()
            } else {
                slug
            };
            (format!("{slug}_bark"), format!("{slug}_leaves"))
        };
        let wet = materials.bark_wetness.clamp(0.0, 1.0);
        let mut bark_roughness = if wet > 0.0 { 0.9 - wet * 0.55 } else { 0.9 };
        let mut bark_factor = materials.linear_bark_varied();
        if let Some(report) = materials.shader_report(crate::tree::shader::ShaderTarget::Bark) {
            bark_factor = report.linear_base();
            bark_roughness = report.roughness;
        }
        let mut bark_material = json!({
            "name": bark_name,
            "pbrMetallicRoughness": {
                "baseColorFactor": color_factor(bark_factor),
                "metallicFactor": 0.0,
                "roughnessFactor": bark_roughness,
            },
            "doubleSided": false,
        });
        let mut leaf_roughness = 0.75f32;
        let mut leaf_factor = materials.linear_leaves_varied();
        if let Some(report) = materials.shader_report(crate::tree::shader::ShaderTarget::Leaf) {
            leaf_factor = report.linear_base();
            leaf_roughness = report.roughness;
        }
        let mut leaf_material = json!({
            "name": leaf_name,
            "pbrMetallicRoughness": {
                "baseColorFactor": color_factor(leaf_factor),
                "metallicFactor": 0.0,
                "roughnessFactor": leaf_roughness,
            },
            "doubleSided": true,
            "alphaMode": "MASK",
            "alphaCutoff": 0.5,
        });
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
        material_json.push(bark_material);
        material_json.push(leaf_material);
    }
    if snow {
        let fallback = Materials::default();
        let scene_materials = materials.first().map(|(_, m)| m).unwrap_or(&fallback);
        material_json.push(crate::export::snow::snow_material_json_for(scene_materials));
    }
    for kind in ground {
        material_json.push(json!({
            "name": format!("ground_{}", kind.kind.id()),
            "pbrMetallicRoughness": {
                "baseColorFactor": color_factor(kind.color),
                "metallicFactor": 0.0,
                "roughnessFactor": 0.85,
            },
            "doubleSided": true,
        }));
    }
    let mut document = json!({
        "asset": {
            "version": "2.0",
            "generator": concat!("Grove ", env!("CARGO_PKG_VERSION")),
        },
        "scene": 0,
        "scenes": [{ "nodes": roots }],
        "nodes": nodes,
        "meshes": meshes,
        "materials": material_json,
        "accessors": accessors,
        "bufferViews": buffer_views,
        "buffers": [{ "byteLength": bin.len() }],
    });
    if !skins.is_empty() {
        document["skins"] = json!(skins);
    }
    if !animations.is_empty() {
        document["animations"] = json!(animations);
    }
    // The highest snow load weight carried by any tree in the stand, stated
    // in extras.grove so tools can read the snow load used.
    let snow_weight = material_json
        .iter()
        .filter_map(|material| material["extras"]["grove"]["snow_weight"].as_f64())
        .fold(0.0f64, f64::max);
    let mut grove_extras = serde_json::Map::new();
    if snow_weight > 1e-6 {
        let snow_cover = material_json
            .iter()
            .filter_map(|material| material["extras"]["grove"]["snow"].as_f64())
            .fold(0.0f64, f64::max);
        grove_extras.insert("snow_weight".to_owned(), json!(snow_weight));
        grove_extras.insert("snow".to_owned(), json!(snow_cover));
    }
    let levels = crate::lod::LOD_COUNT as usize;
    let mut lod_by_species = serde_json::Map::new();
    for (name, species_materials) in materials {
        if species_materials.has_lod_materials() {
            lod_by_species.insert(
                name.clone(),
                json!(species_materials.lod_material_records(levels)),
            );
        }
    }
    if let Some((_, species_materials)) = materials
        .iter()
        .find(|(_, species_materials)| species_materials.has_lod_materials())
    {
        grove_extras.insert(
            "lodMaterials".to_owned(),
            json!(species_materials.lod_material_records(levels)),
        );
    }
    if !lod_by_species.is_empty() {
        grove_extras.insert(
            "lodMaterialsBySpecies".to_owned(),
            Value::Object(lod_by_species),
        );
    }
    // The stand growth block at the root, beside the clip-level trees list.
    if let Some(growth) = animations
        .iter()
        .find(|animation| {
            animation["name"].as_str() == Some(crate::export::growth_bake::ANIMATION_NAME)
        })
        .and_then(|animation| animation["extras"]["grove"]["growth"].as_object())
    {
        grove_extras.insert("growth".to_owned(), Value::Object(growth.clone()));
    }
    if !grove_extras.is_empty() {
        document["extras"] = json!({ "grove": grove_extras });
    }
    (document, bin)
}

/// Add one node and one mesh per ground kind. The geometry is already in
/// world space, so the nodes carry no transform.
#[allow(clippy::too_many_arguments)]
fn append_ground_nodes(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    meshes: &mut Vec<Value>,
    nodes: &mut Vec<Value>,
    roots: &mut Vec<usize>,
    ground: &[GroundKindMesh],
    material_base: usize,
) {
    for (index, kind) in ground.iter().enumerate() {
        let primitives = ground_primitives(
            bin,
            buffer_views,
            accessors,
            &kind.mesh,
            material_base + index,
        );
        if primitives.is_empty() {
            continue;
        }
        let name = format!("ground_{}", kind.kind.id());
        let mesh_index = meshes.len();
        meshes.push(json!({ "name": name, "primitives": primitives }));
        let node_index = nodes.len();
        nodes.push(json!({ "name": name, "mesh": mesh_index }));
        roots.push(node_index);
    }
}

/// One ground kind as a single primitive with its own material and vertex
/// colours, so the exported ground carries the same colour variation.
fn ground_primitives(
    bin: &mut Vec<u8>,
    buffer_views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    data: &MeshData,
    material_index: usize,
) -> Vec<Value> {
    if data.is_empty() {
        return Vec::new();
    }
    let position = push_vec3(bin, buffer_views, accessors, data, true);
    let normal = push_vec3(bin, buffer_views, accessors, data, false);
    let texcoord = push_vec2(bin, buffer_views, accessors, data);
    let colors: Vec<[f32; 3]> = data
        .positions
        .iter()
        .enumerate()
        .map(|(index, _)| {
            let c = data.colors.get(index).copied().unwrap_or([1.0; 3]);
            [
                c[0].clamp(0.0, 1.0),
                c[1].clamp(0.0, 1.0),
                c[2].clamp(0.0, 1.0),
            ]
        })
        .collect();
    let color = push_vec3_values(bin, buffer_views, accessors, &colors);
    let indices = push_indices(bin, buffer_views, accessors, &data.indices);
    vec![json!({
        "attributes": {
            "POSITION": position,
            "NORMAL": normal,
            "TEXCOORD_0": texcoord,
            "COLOR_0": color,
        },
        "indices": indices,
        "material": material_index,
        "mode": 4,
    })]
}

fn color_factor(color: [f32; 3]) -> Value {
    json!([
        color[0].clamp(0.0, 1.0),
        color[1].clamp(0.0, 1.0),
        color[2].clamp(0.0, 1.0),
        1.0
    ])
}

/// Write every tree as an object of one `.obj`, plus its `.mtl`. Returns the
/// bytes of the two files together.
pub fn export_forest_obj(
    path: &Path,
    trees: &[ForestTree],
    materials: &Materials,
) -> Result<u64, String> {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("forest");
    let mtl_name = format!("{stem}.mtl");
    let mtl_path = path.with_file_name(&mtl_name);
    let text = forest_obj_text(trees, &mtl_name);
    fs::write(path, &text).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    let snow = trees
        .iter()
        .map(|tree| tree.materials.snow)
        .fold(materials.snow, f32::max);
    let mtl = crate::export::obj::mtl_text_with_snow(materials, None, None, snow);
    fs::write(&mtl_path, &mtl).map_err(|e| format!("Cannot write {}: {e}", mtl_path.display()))?;
    Ok((text.len() + mtl.len()) as u64)
}

/// The OBJ text of a whole forest. Every tree is one `o` block, and its
/// vertices are already in world space, because OBJ has no node transforms.
pub fn forest_obj_text(trees: &[ForestTree], mtl_name: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Grove forest export");
    let _ = writeln!(out, "# units: meters, Y up, one object per tree");
    let snow_weight = trees
        .iter()
        .map(|tree| {
            if tree.materials.snow_weight.is_finite() {
                tree.materials.snow_weight.max(0.0)
            } else {
                0.0
            }
        })
        .fold(0.0f32, f32::max);
    if snow_weight > 1e-6 {
        let _ = writeln!(out, "# grove_snow_weight {snow_weight:.5}");
    }
    let _ = writeln!(out, "mtllib {mtl_name}");
    let mut vertex_offset = 0u32;
    let with_colors = trees.iter().any(|tree| {
        crate::export::obj::mesh_has_tint(&tree.mesh.leaves)
            || crate::export::obj::mesh_has_tint(&tree.mesh.bark)
            || crate::export::obj::mesh_has_tint(&tree.mesh.roots)
    });
    let mut world = TreeMesh::default();
    for (index, tree) in trees.iter().enumerate() {
        compose(
            std::slice::from_ref(tree),
            std::slice::from_ref(&tree.mesh),
            &mut world,
        );
        // One object per tree, with the two materials inside it, so every tree
        // has one name and one block.
        if world.bark.is_empty() && world.roots.is_empty() && world.leaves.is_empty() {
            continue;
        }
        let _ = writeln!(
            out,
            "o {}",
            tree_name_for_age(index, &tree.species_name, tree.age)
        );
        let snow = tree.materials.snow;
        vertex_offset = write_obj_part(
            &mut out,
            "Bark",
            &world.bark,
            vertex_offset,
            snow,
            with_colors,
        );
        vertex_offset = write_obj_part(
            &mut out,
            "Bark",
            &world.roots,
            vertex_offset,
            snow,
            with_colors,
        );
        vertex_offset = write_obj_part(
            &mut out,
            "Leaves",
            &world.leaves,
            vertex_offset,
            snow,
            with_colors,
        );
    }
    out
}

fn write_obj_part(
    out: &mut String,
    material: &str,
    data: &MeshData,
    offset: u32,
    snow: f32,
    with_colors: bool,
) -> u32 {
    if data.is_empty() {
        return offset;
    }
    // Leaf and petal cards carry their tint in vertex colours, so an OBJ
    // reader that keeps `v x y z r g b` shows the petal colours.
    for (index, p) in data.positions.iter().enumerate() {
        if with_colors {
            let c = data.colors.get(index).copied().unwrap_or([1.0, 1.0, 1.0]);
            let _ = writeln!(
                out,
                "v {:.6} {:.6} {:.6} {:.6} {:.6} {:.6}",
                p[0], p[1], p[2], c[0], c[1], c[2]
            );
        } else {
            let _ = writeln!(out, "v {:.6} {:.6} {:.6}", p[0], p[1], p[2]);
        }
    }
    for uv in &data.uvs {
        let _ = writeln!(out, "vt {:.6} {:.6}", uv[0], 1.0 - uv[1]);
    }
    for n in &data.normals {
        let _ = writeln!(out, "vn {:.6} {:.6} {:.6}", n[0], n[1], n[2]);
    }
    let _ = writeln!(out, "usemtl {material}");
    let _ = writeln!(out, "s 1");
    let mut current = material;
    for tri in data.indices.chunks_exact(3) {
        let next = if crate::export::snow::triangle_snowy(data, tri, snow) {
            "Snow"
        } else {
            material
        };
        if next != current {
            let _ = writeln!(out, "usemtl {next}");
            current = next;
        }
        let a = tri[0] + offset + 1;
        let b = tri[1] + offset + 1;
        let c = tri[2] + offset + 1;
        let _ = writeln!(out, "f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}");
    }
    offset + data.vertex_count() as u32
}

/// What a streaming export did: how many tiles and trees it wrote, the most
/// trees alive at once (one tile), the file size and the tile order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StreamingExport {
    pub tiles: usize,
    pub trees: usize,
    pub peak_trees: usize,
    pub bytes: u64,
    pub tile_order: Vec<(i32, i32)>,
    pub ms: f64,
}

/// One glTF document merged from tile documents, so each tile's meshes are
/// alive only while that tile is built.
#[derive(Default)]
struct MergedGltf {
    nodes: Vec<Value>,
    meshes: Vec<Value>,
    accessors: Vec<Value>,
    buffer_views: Vec<Value>,
    materials: Vec<Value>,
    roots: Vec<Value>,
    bin: Vec<u8>,
    material_names: HashMap<String, usize>,
}

impl MergedGltf {
    fn merge(&mut self, document: &Value, bin: &[u8]) -> Result<(), String> {
        while self.bin.len() % 4 != 0 {
            self.bin.push(0);
        }
        let bin_offset = self.bin.len() as u64;
        let view_offset = self.buffer_views.len();
        let accessor_offset = self.accessors.len();
        let mesh_offset = self.meshes.len();
        let node_offset = self.nodes.len();
        self.bin.extend_from_slice(bin);
        for mut view in document["bufferViews"]
            .as_array()
            .cloned()
            .unwrap_or_default()
        {
            let offset = view["byteOffset"].as_u64().unwrap_or(0) + bin_offset;
            view["byteOffset"] = json!(offset);
            view["buffer"] = json!(0);
            self.buffer_views.push(view);
        }
        for mut accessor in document["accessors"]
            .as_array()
            .cloned()
            .unwrap_or_default()
        {
            if let Some(view) = accessor["bufferView"].as_u64() {
                accessor["bufferView"] = json!(view as usize + view_offset);
            }
            self.accessors.push(accessor);
        }
        let mut local_materials: Vec<usize> = Vec::new();
        for material in document["materials"]
            .as_array()
            .cloned()
            .unwrap_or_default()
        {
            let name = material["name"].as_str().unwrap_or("").to_owned();
            if let Some(&existing) = self.material_names.get(&name) {
                local_materials.push(existing);
            } else {
                let index = self.materials.len();
                self.material_names.insert(name, index);
                self.materials.push(material);
                local_materials.push(index);
            }
        }
        for mut mesh in document["meshes"].as_array().cloned().unwrap_or_default() {
            if let Some(primitives) = mesh["primitives"].as_array_mut() {
                for primitive in primitives {
                    if let Some(attributes) = primitive["attributes"].as_object_mut() {
                        for value in attributes.values_mut() {
                            if let Some(index) = value.as_u64() {
                                *value = json!(index as usize + accessor_offset);
                            }
                        }
                    }
                    if let Some(index) = primitive["indices"].as_u64() {
                        primitive["indices"] = json!(index as usize + accessor_offset);
                    }
                    if let Some(index) = primitive["material"].as_u64() {
                        let mapped = local_materials
                            .get(index as usize)
                            .copied()
                            .unwrap_or(index as usize);
                        primitive["material"] = json!(mapped);
                    }
                }
            }
            self.meshes.push(mesh);
        }
        for mut node in document["nodes"].as_array().cloned().unwrap_or_default() {
            if let Some(mesh) = node["mesh"].as_u64() {
                node["mesh"] = json!(mesh as usize + mesh_offset);
            }
            self.nodes.push(node);
        }
        for root in document["scenes"][0]["nodes"]
            .as_array()
            .cloned()
            .unwrap_or_default()
        {
            if let Some(index) = root.as_u64() {
                self.roots.push(json!(index as usize + node_offset));
            }
        }
        Ok(())
    }

    fn finish(self) -> Result<Vec<u8>, String> {
        let document = json!({
            "asset": {
                "version": "2.0",
                "generator": concat!("Grove ", env!("CARGO_PKG_VERSION")),
            },
            "scene": 0,
            "scenes": [{ "nodes": self.roots }],
            "nodes": self.nodes,
            "meshes": self.meshes,
            "materials": self.materials,
            "accessors": self.accessors,
            "bufferViews": self.buffer_views,
            "buffers": [{ "byteLength": self.bin.len() }],
        });
        crate::export::gltf::to_glb(&document, &self.bin)
    }
}

/// Export a large forest tile by tile: each stream tile is built, written
/// into one `.glb` and dropped before the next tile starts, so only one
/// tile's trees are alive at once. The file is written to a temporary path
/// and renamed into place, so a failed export never leaves a partial model.
pub fn export_forest_glb_streaming(
    path: &Path,
    params: &crate::model::TreeParams,
    materials: &Materials,
    forest: &crate::tree::forest::ForestParams,
) -> Result<StreamingExport, String> {
    let started = std::time::Instant::now();
    let forest = forest.clamped();
    let tile_size = forest.streaming.tile_size;
    let variation = crate::tree::forest::ForestVariation::default();
    let all = crate::tree::forest::instances(&forest);
    let tiles = crate::tree::streaming::tiles_from_instances(all, tile_size);
    let ground = crate::tree::ground::layer(&forest);
    let mut merged = MergedGltf::default();
    let mut report = StreamingExport::default();
    let mut first = true;
    for (key, list) in &tiles {
        let instances: Vec<_> = list
            .iter()
            .copied()
            .filter(|tree| tree.survival > 0.5)
            .collect();
        if instances.is_empty() {
            continue;
        }
        report.trees += instances.len();
        report.peak_trees = report.peak_trees.max(instances.len());
        report.tiles += 1;
        report.tile_order.push(*key);
        let scene = crate::tree::forest::ForestScene::build_export_instances(
            params, materials, &forest, &variation, 1.0, 0, instances,
        );
        let (document, bin) = build_forest_gltf_with_ground_and_growth(
            &scene.trees,
            materials,
            if first { Some(&ground) } else { None },
            None,
        )?;
        let prefix = format!("tile_{}_{}_", key.0, key.1);
        let mut document = document;
        if let Some(nodes) = document["nodes"].as_array_mut() {
            for node in nodes {
                if let Some(name) = node["name"].as_str() {
                    if name.starts_with("tree_") {
                        let renamed = format!("{prefix}{name}");
                        node["name"] = json!(renamed);
                    }
                }
            }
        }
        merged.merge(&document, &bin)?;
        first = false;
        drop(scene);
    }
    if report.tiles == 0 {
        return Err("The forest holds no tree, so there is nothing to write.".to_owned());
    }
    let bytes = merged.finish()?;
    let temp = path.with_extension("glb.tmp");
    fs::write(&temp, &bytes).map_err(|e| format!("Cannot write {}: {e}", temp.display()))?;
    fs::rename(&temp, path).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    report.bytes = bytes.len() as u64;
    report.ms = started.elapsed().as_secs_f64() * 1000.0;
    Ok(report)
}

/// One JSON document with every tree: its name, species, position, rotation
/// and scale. This is the companion to `forest.glb` and `forest.obj`, without
/// the forest settings.
pub fn forest_json_text(trees: &[ForestTree]) -> Result<String, String> {
    forest_json_text_with(&forest_from_trees(trees), trees)
}

/// The forest settings an old caller did not pass: one tree per entry, no
/// paint strokes.
fn forest_from_trees(trees: &[ForestTree]) -> crate::tree::forest::ForestParams {
    crate::tree::forest::ForestParams {
        count: trees.len().clamp(2, 5000) as u32,
        seed: 0,
        paint_strokes: Vec::new(),
        ..crate::tree::forest::ForestParams::default()
    }
}

/// One JSON document with every tree and the forest settings that made it,
/// including the paint brush and the saved strokes. Reloading this file with
/// `load_forest_file` gives the same painted forest again.
fn live_tree_entry(
    forest: &crate::tree::forest::ForestParams,
    soil_field: &crate::tree::soil::SoilField,
    index: usize,
    tree: &ForestTree,
) -> Value {
    let instance = &tree.instance;
    let quaternion = Quat::from_rotation_y(instance.rotation_degrees.to_radians())
        * Quat::from_rotation_x(instance.tilt_degrees[0].to_radians())
        * Quat::from_rotation_z(instance.tilt_degrees[1].to_radians());
    let species = if tree.species_name.trim().is_empty() {
        "current".to_owned()
    } else {
        tree.species_name.clone()
    };
    let layer = forest
        .species
        .get(instance.species as usize)
        .and_then(|entry| entry.layer)
        .map(|layer| layer.id());
    let mut entry = json!({
        "name": tree_name_for_age(index, &tree.species_name, tree.age),
        "species": species,
        "position": [
            instance.position[0],
            instance.ground_height,
            instance.position[1]
        ],
        "rotation": [quaternion.x, quaternion.y, quaternion.z, quaternion.w],
        "rotation_degrees": instance.rotation_degrees,
        "tilt_degrees": instance.tilt_degrees,
        "scale": instance.scale,
        "seed_offset": instance.seed_offset,
        "season": tree.season.id(),
        "season_amount": tree.season_amount,
        "stage": tree.stage.id(),
        "stage_blend": tree.stage_blend,
        "survival": true,
        "shade": tree.shade,
    });
    if let Some(layer) = layer {
        entry["layer"] = json!(layer);
    }
    if let Some(age) = tree.age {
        entry["age"] = json!(age);
    }
    if (tree.growth_speed - 1.0).abs() > 1e-3 {
        entry["growth_speed"] = json!(tree.growth_speed);
    }
    if forest.soil.on {
        let sample = soil_field.sample(instance.position[0], instance.position[1]);
        let response = soil_field.response(instance.position[0], instance.position[1]);
        entry["soil"] = json!({
            "depth": sample.depth,
            "quality": sample.quality,
            "water_table": sample.water_table,
            "growth_speed": response.speed,
            "height_factor": instance.soil_height,
            "leaf_density": instance.soil_leaf,
            "stopped": response.stopped,
        });
    }
    if !tree.overrides.is_empty() {
        entry["overrides"] = json!(tree.overrides);
    }
    entry
}

fn dead_tree_entry(
    forest: &crate::tree::forest::ForestParams,
    soil_field: &crate::tree::soil::SoilField,
    instance: &crate::tree::forest::TreeInstance,
) -> Value {
    let quaternion = Quat::from_rotation_y(instance.rotation_degrees.to_radians())
        * Quat::from_rotation_x(instance.tilt_degrees[0].to_radians())
        * Quat::from_rotation_z(instance.tilt_degrees[1].to_radians());
    let species = forest
        .species
        .get(instance.species as usize)
        .map(|entry| entry.label("Current tree"))
        .unwrap_or_else(|| "current".to_owned());
    let mut dead = json!({
        "name": tree_name_for_age(instance.index as usize, &species, None),
        "species": species,
        "position": [instance.position[0], instance.ground_height, instance.position[1]],
        "rotation": [quaternion.x, quaternion.y, quaternion.z, quaternion.w],
        "rotation_degrees": instance.rotation_degrees,
        "tilt_degrees": instance.tilt_degrees,
        "scale": instance.scale,
        "seed_offset": instance.seed_offset,
        "survival": false,
        "shade": instance.shade,
    });
    if forest.soil.on {
        let sample = soil_field.sample(instance.position[0], instance.position[1]);
        let response = soil_field.response(instance.position[0], instance.position[1]);
        dead["soil"] = json!({
            "depth": sample.depth,
            "quality": sample.quality,
            "water_table": sample.water_table,
            "growth_speed": response.speed,
            "height_factor": instance.soil_height,
            "leaf_density": instance.soil_leaf,
            "stopped": response.stopped,
        });
    }
    dead
}

fn forest_json_document(
    forest: &crate::tree::forest::ForestParams,
    live_count: usize,
    first: Option<&ForestTree>,
    entries: Vec<Value>,
) -> Result<String, String> {
    let season = first.map(|tree| tree.season).unwrap_or_default();
    let season_amount = first.map(|tree| tree.season_amount).unwrap_or(1.0);
    let stage = first
        .map(|tree| tree.stage)
        .unwrap_or(crate::tree::growth::GrowthStage::Mature);
    let stage_blend = first.map(|tree| tree.stage_blend).unwrap_or(0.0);
    let stage_spread = first.map(|tree| tree.stage_spread).unwrap_or(0.0);
    let mut document = json!({
        "version": 1,
        "units": "meters, Y up",
        "tree_count": live_count,
        "season": season.id(),
        "season_amount": season_amount,
        "stage": stage.id(),
        "stage_blend": stage_blend,
        "stage_spread": stage_spread,
        "lifespan": forest.lifespan,
        "growth_rate": forest.growth_rate,
        "paint": forest.paint,
        "paint_strokes": forest.paint_strokes,
        "paint_target": forest.paint_target,
        "ground_paint_species": forest.ground_paint_species,
        "ground_paint_strokes": forest.ground_paint_strokes,
        "ecosystem": forest.ecosystem,
        "competition": forest.competition,
        "survivors": live_count,
        "forest": forest,
        "trees": entries,
    });
    if !forest.timeline.is_default() {
        document["timeline"] = json!(forest.timeline);
    }
    if !forest.streaming.is_default() {
        document["streaming"] = json!(forest.streaming);
    }
    if forest.soil.on {
        document["soil"] = json!(forest.soil);
    }
    if let Some(age) = forest.age {
        document["age"] = json!(age);
    }
    if let Some(age_spread) = forest.age_spread {
        document["age_spread"] = json!(age_spread);
    }
    let mut text = serde_json::to_string_pretty(&document)
        .map_err(|error| format!("Cannot write forest JSON: {error}"))?;
    text.push('\n');
    Ok(text)
}

pub fn forest_json_text_with(
    forest: &crate::tree::forest::ForestParams,
    trees: &[ForestTree],
) -> Result<String, String> {
    let forest = forest.clamped();
    let soil_field = crate::tree::soil::SoilField::from_forest(&forest);
    let mut entries: Vec<Value> = trees
        .iter()
        .enumerate()
        .map(|(index, tree)| live_tree_entry(&forest, &soil_field, index, tree))
        .collect();
    // Competition over time also writes the trees it thinned out, so every
    // scatter tree carries its own survival and the shade value it got.
    let all_instances = crate::tree::forest::instances(&forest);
    let alive: std::collections::HashSet<(u32, u64)> = trees
        .iter()
        .map(|tree| (tree.instance.index, tree.instance.seed_offset))
        .collect();
    for instance in &all_instances {
        if alive.contains(&(instance.index, instance.seed_offset)) {
            continue;
        }
        entries.push(dead_tree_entry(&forest, &soil_field, instance));
    }
    forest_json_document(&forest, trees.len(), trees.first(), entries)
}

/// Write the `forest.json` companion for a streaming export tile by tile:
/// tree meshes are alive for one tile at a time, so the JSON never needs the
/// whole forest built. Returns the bytes written and the live tree count.
pub fn export_forest_json_streaming_with(
    path: &Path,
    params: &crate::model::TreeParams,
    materials: &Materials,
    forest: &crate::tree::forest::ForestParams,
) -> Result<(u64, usize), String> {
    let forest = forest.clamped();
    let soil_field = crate::tree::soil::SoilField::from_forest(&forest);
    let variation = crate::tree::forest::ForestVariation::default();
    let all = crate::tree::forest::instances(&forest);
    let live_count = all.iter().filter(|tree| tree.survival > 0.5).count();
    let tiles =
        crate::tree::streaming::tiles_from_instances(all.clone(), forest.streaming.tile_size);
    let mut entries: Vec<Value> = Vec::with_capacity(all.len());
    let mut meta: Option<(
        crate::tree::season::Season,
        f32,
        crate::tree::growth::GrowthStage,
        f32,
        f32,
    )> = None;
    let mut index = 0usize;
    for list in tiles.values() {
        let live: Vec<_> = list
            .iter()
            .copied()
            .filter(|tree| tree.survival > 0.5)
            .collect();
        if live.is_empty() {
            continue;
        }
        let scene = crate::tree::forest::ForestScene::build_export_instances(
            params, materials, &forest, &variation, 1.0, 0, live,
        );
        for tree in &scene.trees {
            if meta.is_none() {
                meta = Some((
                    tree.season,
                    tree.season_amount,
                    tree.stage,
                    tree.stage_blend,
                    tree.stage_spread,
                ));
            }
            entries.push(live_tree_entry(&forest, &soil_field, index, tree));
            index += 1;
        }
        drop(scene);
    }
    for instance in &all {
        if instance.survival > 0.5 {
            continue;
        }
        entries.push(dead_tree_entry(&forest, &soil_field, instance));
    }
    let season = meta.map(|m| m.0).unwrap_or_default();
    let season_amount = meta.map(|m| m.1).unwrap_or(1.0);
    let stage = meta
        .map(|m| m.2)
        .unwrap_or(crate::tree::growth::GrowthStage::Mature);
    let stage_blend = meta.map(|m| m.3).unwrap_or(0.0);
    let stage_spread = meta.map(|m| m.4).unwrap_or(0.0);
    let mut document = json!({
        "version": 1,
        "units": "meters, Y up",
        "tree_count": index,
        "season": season.id(),
        "season_amount": season_amount,
        "stage": stage.id(),
        "stage_blend": stage_blend,
        "stage_spread": stage_spread,
        "lifespan": forest.lifespan,
        "growth_rate": forest.growth_rate,
        "paint": forest.paint,
        "paint_strokes": forest.paint_strokes,
        "paint_target": forest.paint_target,
        "ground_paint_species": forest.ground_paint_species,
        "ground_paint_strokes": forest.ground_paint_strokes,
        "ecosystem": forest.ecosystem,
        "competition": forest.competition,
        "survivors": index,
        "forest": forest,
        "trees": entries,
    });
    if !forest.timeline.is_default() {
        document["timeline"] = json!(forest.timeline);
    }
    if !forest.streaming.is_default() {
        document["streaming"] = json!(forest.streaming);
    }
    if forest.soil.on {
        document["soil"] = json!(forest.soil);
    }
    if let Some(age) = forest.age {
        document["age"] = json!(age);
    }
    if let Some(age_spread) = forest.age_spread {
        document["age_spread"] = json!(age_spread);
    }
    let mut text = serde_json::to_string_pretty(&document)
        .map_err(|error| format!("Cannot write forest JSON: {error}"))?;
    text.push('\n');
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
    }
    fs::write(path, &text).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    Ok((text.len() as u64, live_count))
}

/// Write `forest.json` next to a forest model. Returns the bytes written.
pub fn export_forest_json(path: &Path, trees: &[ForestTree]) -> Result<u64, String> {
    export_forest_json_with(path, &forest_from_trees(trees), trees)
}

/// Write `forest.json` with the forest settings and paint strokes included.
pub fn export_forest_json_with(
    path: &Path,
    forest: &crate::tree::forest::ForestParams,
    trees: &[ForestTree],
) -> Result<u64, String> {
    let text = forest_json_text_with(forest, trees)?;
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
    }
    fs::write(path, &text).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    Ok(text.len() as u64)
}

/// Write `forest.json` in the same folder as a forest model path.
pub fn export_forest_json_beside(model: &Path, trees: &[ForestTree]) -> Result<u64, String> {
    export_forest_json_beside_with(model, &forest_from_trees(trees), trees)
}

/// Write `forest.json` beside a forest model, with the forest settings and
/// paint strokes included.
pub fn export_forest_json_beside_with(
    model: &Path,
    forest: &crate::tree::forest::ForestParams,
    trees: &[ForestTree],
) -> Result<u64, String> {
    let folder = model
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    export_forest_json_with(&folder.join("forest.json"), forest, trees)
}

/// The names of every object a forest OBJ holds, in order. The export test
/// reads this, so a name that breaks the format shows up there.
pub fn obj_object_names(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.strip_prefix("o "))
        .map(|name| name.trim().to_owned())
        .collect()
}
