//! Development tool: export the oak with the glTF wind bake on, evaluate the
//! exported `wind` clip through its glTF skin, and render three moments with a
//! fixed camera into `docs/shots/wind-bake/`.
//!
//! The `.glb` is read with its own small reader, so the pictures come from the
//! file data an engine reads and not from the Grove pose function.
//!
//! Run with: `cargo run --release --bin render_wind_bake`

use glam::{Mat4, Quat, Vec3};
use grove::export::gltf::export_gltf_with;
use grove::export::wind_bake::{ANIMATION_NAME, WindBake};
use grove::generator::generate;
use grove::mesh::{Bounds, MeshData, TreeMesh};
use grove::model::{Materials, Wind};
use grove::presets::find_builtin;
use grove::preview::render_tree;
use grove::text::draw_text;
use image::{Rgb, RgbImage};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

const PANEL_WIDTH: usize = 560;
const PANEL_HEIGHT: usize = 700;
const OUTPUT_DIR: &str = "docs/shots/wind-bake";

fn dimensions(kind: &str) -> usize {
    match kind {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        "MAT2" => 4,
        "MAT3" => 9,
        "MAT4" => 16,
        other => panic!("unknown accessor type {other}"),
    }
}

fn read_glb(path: &Path) -> (Value, Vec<u8>) {
    let data = fs::read(path).expect("read the baked glb");
    assert_eq!(&data[0..4], b"glTF");
    let mut offset = 12usize;
    let mut document = None;
    let mut binary = Vec::new();
    while offset + 8 <= data.len() {
        let length = u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap()) as usize;
        let kind = u32::from_le_bytes(data[offset + 4..offset + 8].try_into().unwrap());
        let body = &data[offset + 8..offset + 8 + length];
        match kind {
            0x4E4F_534A => document = Some(serde_json::from_slice(body).expect("glTF JSON")),
            0x004E_4942 => binary = body.to_vec(),
            _ => {}
        }
        offset += 8 + length;
    }
    (document.expect("a JSON chunk"), binary)
}

fn accessor_start(doc: &Value, index: usize) -> (usize, usize, u64) {
    let accessor = &doc["accessors"][index];
    let view = &doc["bufferViews"][accessor["bufferView"].as_u64().unwrap() as usize];
    let start = view["byteOffset"].as_u64().unwrap_or(0) as usize
        + accessor["byteOffset"].as_u64().unwrap_or(0) as usize;
    let components = dimensions(accessor["type"].as_str().unwrap());
    let count = accessor["count"].as_u64().unwrap() as usize * components;
    let component_type = accessor["componentType"].as_u64().unwrap();
    (start, count, component_type)
}

fn read_f32(doc: &Value, bin: &[u8], index: usize) -> Vec<f32> {
    let (start, count, component_type) = accessor_start(doc, index);
    assert_eq!(component_type, 5126, "float accessor expected");
    bin[start..start + count * 4]
        .chunks_exact(4)
        .map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap()))
        .collect()
}

/// First component of each VEC4 joint index in a JOINTS_0 accessor.
fn read_joint_axis(doc: &Value, bin: &[u8], index: usize) -> Vec<usize> {
    let (start, count, component_type) = accessor_start(doc, index);
    let vertices = count / 4;
    (0..vertices)
        .map(|vertex| match component_type {
            5121 => bin[start + vertex * 4] as usize,
            5123 => {
                let offset = start + vertex * 8;
                u16::from_le_bytes([bin[offset], bin[offset + 1]]) as usize
            }
            other => panic!("unexpected joint component type {other}"),
        })
        .collect()
}

fn read_indices(doc: &Value, bin: &[u8], index: usize) -> Vec<u32> {
    let (start, count, component_type) = accessor_start(doc, index);
    (0..count)
        .map(|item| match component_type {
            5121 => bin[start + item] as u32,
            5123 => {
                let offset = start + item * 2;
                u16::from_le_bytes([bin[offset], bin[offset + 1]]) as u32
            }
            5125 => {
                let offset = start + item * 4;
                u32::from_le_bytes(bin[offset..offset + 4].try_into().unwrap())
            }
            other => panic!("unexpected index component type {other}"),
        })
        .collect()
}

fn translation(node: &Value) -> Vec3 {
    node["translation"]
        .as_array()
        .map(|values| {
            Vec3::new(
                values[0].as_f64().unwrap() as f32,
                values[1].as_f64().unwrap() as f32,
                values[2].as_f64().unwrap() as f32,
            )
        })
        .unwrap_or(Vec3::ZERO)
}

fn rotation(node: &Value) -> Quat {
    node["rotation"]
        .as_array()
        .map(|values| {
            Quat::from_xyzw(
                values[0].as_f64().unwrap() as f32,
                values[1].as_f64().unwrap() as f32,
                values[2].as_f64().unwrap() as f32,
                values[3].as_f64().unwrap() as f32,
            )
        })
        .unwrap_or(Quat::IDENTITY)
}

fn world_matrix(
    index: usize,
    nodes: &[Value],
    parent: &[Option<usize>],
    world: &mut [Option<Mat4>],
    rotations: &HashMap<usize, Quat>,
) -> Mat4 {
    if let Some(matrix) = world[index] {
        return matrix;
    }
    let node = &nodes[index];
    let local = Mat4::from_scale_rotation_translation(
        Vec3::ONE,
        rotations
            .get(&index)
            .copied()
            .unwrap_or_else(|| rotation(node)),
        translation(node),
    );
    let matrix = match parent[index] {
        Some(parent_index) => world_matrix(parent_index, nodes, parent, world, rotations) * local,
        None => local,
    };
    world[index] = Some(matrix);
    matrix
}

/// Evaluate the exported `wind` clip at `time` through the glTF nodes and skin,
/// and return the posed TreeMesh that a viewer or engine would draw.
fn pose_from_gltf(path: &PowerPath, time: f32) -> TreeMesh {
    let (doc, bin) = read_glb(&path.0);
    let animation = doc["animations"]
        .as_array()
        .and_then(|list| {
            list.iter()
                .find(|clip| clip["name"].as_str() == Some(ANIMATION_NAME))
        })
        .expect("the wind animation");
    let simplices = animation["samplers"].as_array().expect("samplers");
    let mut rotations: HashMap<usize, Quat> = HashMap::new();
    for channel in animation["channels"].as_array().expect("channels") {
        let node = channel["target"]["node"].as_u64().expect("target node") as usize;
        let sampler = &simplices[channel["sampler"].as_u64().unwrap() as usize];
        let times = read_f32(&doc, &bin, sampler["input"].as_u64().unwrap() as usize);
        let values = read_f32(&doc, &bin, sampler["output"].as_u64().unwrap() as usize);
        let key = times
            .iter()
            .enumerate()
            .min_by(|a, b| {
                (a.1 - time)
                    .abs()
                    .partial_cmp(&(b.1 - time).abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(index, _)| index)
            .unwrap_or(0);
        rotations.insert(
            node,
            Quat::from_xyzw(
                values[key * 4],
                values[key * 4 + 1],
                values[key * 4 + 2],
                values[key * 4 + 3],
            )
            .normalize(),
        );
    }

    let nodes = doc["nodes"].as_array().expect("nodes");
    let mut parent: Vec<Option<usize>> = vec![None; nodes.len()];
    for (index, node) in nodes.iter().enumerate() {
        if let Some(children) = node["children"].as_array() {
            for child in children {
                parent[child.as_u64().unwrap() as usize] = Some(index);
            }
        }
    }
    let mut world = vec![None; nodes.len()];
    for index in 0..nodes.len() {
        world_matrix(index, nodes, &parent, &mut world, &rotations);
    }

    let skin = &doc["skins"][0];
    let bind = read_f32(
        &doc,
        &bin,
        skin["inverseBindMatrices"].as_u64().expect("bind matrices") as usize,
    );
    let joint_matrices: Vec<Mat4> = skin["joints"]
        .as_array()
        .expect("joints")
        .iter()
        .enumerate()
        .map(|(slot, node)| {
            let node = node.as_u64().unwrap() as usize;
            let values: [f32; 16] = bind[slot * 16..slot * 16 + 16].try_into().unwrap();
            world[node].expect("joint world matrix") * Mat4::from_cols_array(&values)
        })
        .collect();

    let mut bark = MeshData::default();
    let mut leaves = MeshData::default();
    for mesh in doc["meshes"].as_array().expect("meshes") {
        let target = match mesh["name"].as_str() {
            Some("bark") => &mut bark,
            Some("leaves") => &mut leaves,
            _ => continue,
        };
        for primitive in mesh["primitives"].as_array().expect("primitives") {
            let attributes = &primitive["attributes"];
            let positions = read_f32(
                &doc,
                &bin,
                attributes["POSITION"].as_u64().unwrap() as usize,
            );
            let joints = read_joint_axis(
                &doc,
                &bin,
                attributes["JOINTS_0"].as_u64().unwrap() as usize,
            );
            let weights = read_f32(
                &doc,
                &bin,
                attributes["WEIGHTS_0"].as_u64().unwrap() as usize,
            );
            let base = target.positions.len() as u32;
            for vertex in 0..joints.len() {
                let source = Vec3::new(
                    positions[vertex * 3],
                    positions[vertex * 3 + 1],
                    positions[vertex * 3 + 2],
                );
                let mut point = Vec3::ZERO;
                let mut total = 0.0f32;
                for slot in 0..4 {
                    let weight = weights[vertex * 4 + slot];
                    if weight > 0.0 {
                        let joint = joint_matrices[joints[vertex]];
                        point += (joint * source.extend(1.0)).truncate() * weight;
                        total += weight;
                    }
                }
                if total > 0.0 {
                    point /= total;
                }
                target.positions.push(point.to_array());
                target.colors.push([1.0, 1.0, 1.0]);
            }
            let local_indices = read_indices(
                &doc,
                &bin,
                primitive["indices"].as_u64().expect("indices") as usize,
            );
            target
                .indices
                .extend(local_indices.into_iter().map(|index| base + index));
        }
    }
    let bounds = Bounds::from_meshes(&[&bark, &leaves]);
    TreeMesh {
        bark,
        roots: MeshData::default(),
        leaves,
        bounds,
        skeleton: Default::default(),
        bark_tube: Vec::new(),
        leaf_tube: Vec::new(),
    }
}

struct PowerPath(PathBuf);

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;
    let preset = find_builtin("oak").ok_or_else(|| "No oak preset".to_owned())?;
    let tree = generate(&preset.params);
    let wind = Wind {
        strength: 0.9,
        ..Wind::default()
    };
    let bake = WindBake {
        enabled: true,
        seconds: 4.0,
        fps: 30,
    };
    let glb = std::env::temp_dir().join(format!("grove_wind_bake_{}.glb", std::process::id()));
    export_gltf_with(&glb, &tree, &Materials::default(), &wind, &bake)
        .map_err(|e| format!("Cannot export the baked oak: {e}"))?;
    let path = PowerPath(glb.clone());
    let framing = tree.bounds;

    let moments = [
        ("start", "START", 0.0f32),
        ("quarter", "1 OF 4", 1.0),
        ("half", "2 OF 4", 2.0),
    ];
    let mut sheet = RgbImage::from_pixel(
        (PANEL_WIDTH * moments.len()) as u32,
        PANEL_HEIGHT as u32,
        Rgb([20, 22, 25]),
    );
    let mut rest_frame: Option<Vec<[f32; 3]>> = None;
    let mut sheet_x = 0i64;
    for (label, tag, time) in moments {
        let posed = pose_from_gltf(&path, time);
        if let Some(rest) = &rest_frame {
            let mut worst = 0.0f32;
            for (a, b) in rest.iter().zip(&posed.bark.positions) {
                worst = worst.max(Vec3::from_array(*a).distance(Vec3::from_array(*b)));
            }
            println!("{label} (t = {time:.2} s): max bark move {:.3} m", worst);
        } else {
            rest_frame = Some(posed.bark.positions.clone());
        }
        let panel = render_tree(
            &posed,
            preset.bark_color,
            preset.leaf_color,
            PANEL_WIDTH,
            PANEL_HEIGHT,
            framing,
        );
        let out = PathBuf::from(OUTPUT_DIR).join(format!("{label}.png"));
        panel
            .save(&out)
            .map_err(|e| format!("Cannot save {}: {e}", out.display()))?;
        println!("saved {}", out.display());
        image::imageops::replace(&mut sheet, &panel, sheet_x, 0);
        // A thin divider and a label over the panel.
        let x = sheet_x as u32;
        for y in 0..PANEL_HEIGHT as u32 {
            sheet.put_pixel(x, y, Rgb([52, 56, 60]));
        }
        draw_text(&mut sheet, x as usize + 16, 16, tag, 3, [235, 238, 240]);
        sheet_x += PANEL_WIDTH as i64;
    }
    let strip = PathBuf::from(OUTPUT_DIR).join("wind-bake.png");
    sheet
        .save(&strip)
        .map_err(|e| format!("Cannot save {}: {e}", strip.display()))?;
    println!("saved {}", strip.display());
    let _ = fs::remove_file(&glb);
    Ok(())
}
