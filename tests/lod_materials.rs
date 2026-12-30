//! Item 3: per-LOD materials.
//!
//! Each LOD level can carry its own bark and leaf base colour, roughness, leaf
//! card count, billboard tint and AO/normal bake source. These tests prove the
//! generator, software preview, billboard, LOD set export and `lod.json`,
//! forest GLB, importers, CLI and MCP all carry the per-LOD values.

use grove::agent;
use grove::export;
use grove::importer;
use grove::model::{Materials, Wind};
use grove::preview;
use grove::scene::SceneFile;
use grove::tree::bake::BakeSettings;
use grove::tree::billboard;
use grove::tree::forest::{ForestParams, ForestScene, SceneMode};
use grove::tree::generator;
use grove::tree::lod_materials::{LodBakeSource, LodMaterial};
use image::GenericImageView;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn grove(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(args)
        .output()
        .expect("run grove")
}

fn glb_json(bytes: &[u8]) -> Value {
    assert_eq!(&bytes[0..4], b"glTF", "not a GLB");
    let json_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
    serde_json::from_slice(&bytes[20..20 + json_len]).expect("GLB JSON chunk")
}

fn read_vec3_accessor(doc: &Value, bin: &[u8], index: usize) -> Vec<[f32; 3]> {
    let accessor = &doc["accessors"][index];
    let count = accessor["count"].as_u64().unwrap() as usize;
    let view = &doc["bufferViews"][accessor["bufferView"].as_u64().unwrap() as usize];
    let offset = view["byteOffset"].as_u64().unwrap_or(0) as usize
        + accessor["byteOffset"].as_u64().unwrap_or(0) as usize;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let base = offset + i * 12;
        out.push([
            f32::from_le_bytes(bin[base..base + 4].try_into().unwrap()),
            f32::from_le_bytes(bin[base + 4..base + 8].try_into().unwrap()),
            f32::from_le_bytes(bin[base + 8..base + 12].try_into().unwrap()),
        ]);
    }
    out
}

fn material<'a>(doc: &'a Value, name: &str) -> &'a Value {
    doc["materials"]
        .as_array()
        .expect("materials")
        .iter()
        .find(|m| m["name"] == name)
        .unwrap_or_else(|| panic!("missing material {name}"))
}

fn linear(colour: [f32; 3]) -> [f32; 3] {
    colour.map(grove::tree::model::srgb_to_linear)
}

fn assert_factor(mat: &Value, colour: [f32; 3]) {
    let expected = linear(colour);
    let factor = mat["pbrMetallicRoughness"]["baseColorFactor"]
        .as_array()
        .expect("baseColorFactor");
    for (got, want) in factor.iter().zip(expected) {
        assert!(
            (got.as_f64().unwrap() as f32 - want).abs() < 2e-3,
            "baseColorFactor {factor:?} != {expected:?}"
        );
    }
}

fn mean_brightness(image: &image::RgbImage) -> f32 {
    let mut total = 0.0f64;
    let mut count = 0.0f64;
    for pixel in image.pixels() {
        let luma = 0.299 * pixel[0] as f64 + 0.587 * pixel[1] as f64 + 0.114 * pixel[2] as f64;
        if luma > 0.0 {
            total += luma;
            count += 1.0;
        }
    }
    if count == 0.0 {
        0.0
    } else {
        (total / count) as f32
    }
}

fn oak_params() -> grove::model::TreeParams {
    let mut params = grove::tree::presets::find_builtin("oak").unwrap().params;
    params.leaf_cards = 3;
    params
}

fn scene_with(materials: Materials) -> SceneFile {
    let mut scene = SceneFile::new(Default::default(), materials, Wind::default(), 3, 1.0);
    scene.mode = SceneMode::SingleTree;
    scene
}

fn lod_materials() -> Materials {
    let mut materials = Materials::default();
    let level1 = materials.lod_material_mut(1);
    level1.bark_color = Some([0.16, 0.10, 0.06]);
    level1.leaf_color = Some([0.10, 0.26, 0.08]);
    level1.roughness = Some(0.82);
    level1.leaf_cards = Some(1);
    level1.bake_source = LodBakeSource::Lod0;
    materials.lod_material_mut(0).billboard_tint = Some([0.55, 0.55, 0.55]);
    materials.bark_bump = 0.7;
    materials.bakes = BakeSettings {
        ao: true,
        normal_map: true,
        resolution: 64,
        strength: 0.8,
    };
    materials
}

#[test]
fn generation_preview_and_billboard_carry_per_lod_values() {
    let params = oak_params();
    let materials = lod_materials();
    let plain = Materials::default();

    // Leaf card count: LOD 1 uses one card per leaf instead of the base three.
    let lods = generator::generate_lods_with_materials(&params, 3, 1.0, &materials);
    let plain_lods = generator::generate_lods_grown(&params, 3, 1.0);
    assert_eq!(lods.len(), 3);
    assert!(
        lods[1].leaves.positions.len() < plain_lods[1].leaves.positions.len(),
        "per-LOD leaf card count did not change the geometry: {} vs {}",
        lods[1].leaves.positions.len(),
        plain_lods[1].leaves.positions.len()
    );
    assert_eq!(
        lods[0].leaves.positions.len(),
        plain_lods[0].leaves.positions.len(),
        "LOD 0 has no card override and must keep the base count"
    );

    // Software preview: LOD 1's own dark bark and leaf colours show up.
    let preview0 =
        preview::render_tree_materials_for_lod(&lods[0], &materials, 0, 128, 128, lods[0].bounds);
    let preview1 =
        preview::render_tree_materials_for_lod(&lods[1], &materials, 1, 128, 128, lods[1].bounds);
    let mean0 = mean_brightness(&preview0);
    let mean1 = mean_brightness(&preview1);
    assert!(
        mean1 < mean0 - 0.5,
        "per-LOD colours did not darken LOD 1 preview: {mean1} vs {mean0}"
    );
    let plain_preview =
        preview::render_tree_materials_for_lod(&lods[1], &plain, 1, 128, 128, lods[1].bounds);
    assert!(
        mean1 < mean_brightness(&plain_preview) - 0.5,
        "LOD 1 preview ignored its own material overrides"
    );
    // The plain preview entry point resolves LOD 0's overrides too.
    let lod0_preview =
        preview::render_tree_materials(&lods[0], &materials, 128, 128, lods[0].bounds);
    assert_eq!(lod0_preview.as_raw(), preview0.as_raw());
    // A copy already resolved for a level is not resolved a second time.
    let resolved1 = materials.for_lod(1);
    let from_resolved =
        preview::render_tree_materials_for_lod(&lods[1], &resolved1, 1, 128, 128, lods[1].bounds);
    assert_eq!(from_resolved.as_raw(), preview1.as_raw());

    // AO bake source: LOD 1 reuses LOD 0's values (spread to its vertex count).
    let lod0_leaf_ao = &lods[0].leaves.ao;
    let lod1_leaf_ao = &lods[1].leaves.ao;
    assert_eq!(lod1_leaf_ao.len(), lods[1].leaves.positions.len());
    assert!(lod0_leaf_ao.iter().any(|v| *v < 0.95));
    for (index, value) in lod1_leaf_ao.iter().enumerate() {
        let src = index * lod0_leaf_ao.len() / lod1_leaf_ao.len();
        assert!(
            (value - lod0_leaf_ao[src]).abs() < 1e-6,
            "LOD 1 does not reuse LOD 0's AO"
        );
    }
    // Own bake source gives LOD 1 its own values (not the spread copy).
    let mut own = materials.clone();
    own.lod_material_mut(1).bake_source = LodBakeSource::Own;
    let own_lods = generator::generate_lods_with_materials(&params, 3, 1.0, &own);
    assert_eq!(
        own_lods[1].leaves.ao.len(),
        own_lods[1].leaves.positions.len()
    );
    assert!(
        own_lods[1]
            .leaves
            .ao
            .iter()
            .zip(lod1_leaf_ao)
            .any(|(a, b)| (a - b).abs() > 1e-4),
        "own bake source produced the same AO as the LOD 0 copy"
    );

    // Billboard tint: LOD 0's tint darkens the baked billboard.
    let outline_billboard = billboard::bake_with(&lods[0], &plain, 2).unwrap();
    let tinted_billboard = billboard::bake_with(&lods[0], &materials, 2).unwrap();
    let plain_mean = outline_billboard
        .texture
        .pixels()
        .filter(|p| p[3] > 0)
        .map(|p| (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0)
        .sum::<f64>();
    let tinted_mean = tinted_billboard
        .texture
        .pixels()
        .filter(|p| p[3] > 0)
        .map(|p| (p[0] as f64 + p[1] as f64 + p[2] as f64) / 3.0)
        .sum::<f64>();
    assert!(
        tinted_mean < plain_mean * 0.85,
        "billboard tint did not darken the billboard"
    );
}

#[test]
fn lod_set_export_and_manifest_carry_per_lod_materials_and_bakes() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut scene = scene_with(lod_materials());
    scene.lod_count = 3;
    let out = dir.path().join("oak.glb");
    let summary = agent::export_scene(&scene, "lod", &out).expect("export lod set");
    assert!(summary.contains("LOD set"), "{summary}");
    let manifest: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("lod.json")).unwrap())
            .unwrap();
    let lods = manifest["lods"].as_array().unwrap();
    assert_eq!(lods.len(), 3);
    let entry1 = lods[1]["materials"].as_object().expect("level 1 materials");
    for (got, want) in entry1["bark_color"]
        .as_array()
        .unwrap()
        .iter()
        .zip([0.16, 0.10, 0.06])
    {
        assert!((got.as_f64().unwrap() as f32 - want).abs() < 1e-4);
    }
    for (got, want) in entry1["leaf_color"]
        .as_array()
        .unwrap()
        .iter()
        .zip([0.10, 0.26, 0.08])
    {
        assert!((got.as_f64().unwrap() as f32 - want).abs() < 1e-4);
    }
    assert!((entry1["roughness"].as_f64().unwrap() - 0.82).abs() < 1e-5);
    assert_eq!(entry1["leaf_cards"].as_u64(), Some(1));
    assert_eq!(entry1["bake_source"], "lod0");
    assert_eq!(entry1["customised"], true);
    let entry0 = lods[0]["materials"].as_object().expect("level 0 materials");
    for (got, want) in entry0["billboard_tint"]
        .as_array()
        .unwrap()
        .iter()
        .zip([0.55, 0.55, 0.55])
    {
        assert!((got.as_f64().unwrap() as f32 - want).abs() < 1e-4);
    }
    let entry2 = lods[2]["materials"].as_object().expect("level 2 materials");
    assert_eq!(entry2["customised"], false);

    // Each LOD GLB carries its own bark and leaf colours and roughness.
    let glb0 = glb_json(&std::fs::read(dir.path().join("oak_LOD0.glb")).unwrap());
    let glb1 = glb_json(&std::fs::read(dir.path().join("oak_LOD1.glb")).unwrap());
    assert_factor(material(&glb0, "bark"), [0.33, 0.25, 0.19]);
    assert_factor(material(&glb1, "bark"), [0.16, 0.10, 0.06]);
    assert_factor(material(&glb1, "leaves"), [0.10, 0.26, 0.08]);
    let roughness0 = material(&glb0, "bark")["pbrMetallicRoughness"]["roughnessFactor"]
        .as_f64()
        .unwrap();
    let roughness1 = material(&glb1, "bark")["pbrMetallicRoughness"]["roughnessFactor"]
        .as_f64()
        .unwrap();
    assert!(
        (roughness1 - 0.82).abs() < 1e-4 && (roughness0 - 0.82).abs() > 0.05,
        "{roughness0} {roughness1}"
    );
    assert_eq!(glb1["nodes"][0]["name"], "LOD1");
    // Leaf cards: LOD 1 has fewer leaf vertices than LOD 0 because it uses one card.
    let leaf_count = |doc: &Value| -> u64 {
        doc["meshes"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|mesh| mesh["primitives"].as_array().unwrap().iter())
            .filter(|p| p["material"].as_u64() == Some(1))
            .map(|p| {
                let accessor =
                    &doc["accessors"][p["attributes"]["POSITION"].as_u64().unwrap() as usize];
                accessor["count"].as_u64().unwrap()
            })
            .sum()
    };
    let lod0_leaves = leaf_count(&glb0);
    let lod1_leaves = leaf_count(&glb1);
    assert!(
        lod1_leaves > 0 && lod1_leaves < lod0_leaves,
        "leaf cards not reflected: {lod1_leaves} vs {lod0_leaves}"
    );

    // Normal map files next to each LOD; LOD 1 reuses LOD 0's bake pixels.
    let bark0 = dir.path().join("oak_LOD0_bark_normal.png");
    let bark1 = dir.path().join("oak_LOD1_bark_normal.png");
    assert!(bark0.is_file() && bark1.is_file());
    assert_eq!(
        std::fs::read(&bark0).unwrap(),
        std::fs::read(&bark1).unwrap()
    );
    assert_eq!(image::open(&bark1).unwrap().dimensions(), (64, 64));
    assert!(material(&glb1, "bark")["normalTexture"].is_object());

    // Per-LOD AO values reached the exported geometry through the scene builder.
    let tree = agent::tree_for(&scene);
    assert!(tree.leaves.ao.iter().any(|v| *v < 0.95));

    // The importers still read the new manifest with per-LOD records.
    let manifest_read =
        importer::read_lod_manifest(&dir.path().join("lod.json")).expect("read manifest");
    assert_eq!(manifest_read.lods.len(), 3);
    assert!(manifest_read.lods.iter().all(|entry| !entry.billboard));
    let unity = dir.path().join("ImportLodSet.cs");
    let unreal = dir.path().join("import_lod_set.py");
    importer::write_script(&dir.path().join("lod.json"), "unity", &unity).expect("unity script");
    importer::write_script(&dir.path().join("lod.json"), "unreal", &unreal).expect("unreal script");
    assert!(unity.is_file() && unreal.is_file());
    let _ = summary;
}

#[test]
fn forest_glb_carries_per_lod_materials_and_tints() {
    let materials = lod_materials();
    let params = oak_params();
    let mut forest = ForestParams::default();
    forest.count = 3;
    forest.width = 6.0;
    forest.depth = 6.0;
    let trees = ForestScene::build_export_at_with_variation_and_materials(
        &params,
        &materials,
        &forest,
        &Default::default(),
        1.0,
        1,
    );
    assert_eq!(trees.trees.len(), 3);
    let (doc, bin) =
        export::forest::build_forest_gltf(&trees.trees, &materials).expect("forest gltf");
    let records = doc["extras"]["grove"]["lodMaterials"]
        .as_array()
        .expect("lodMaterials extras");
    assert_eq!(records.len(), 4);
    for (got, want) in records[1]["bark_color"]
        .as_array()
        .unwrap()
        .iter()
        .zip([0.16, 0.10, 0.06])
    {
        assert!((got.as_f64().unwrap() as f32 - want).abs() < 1e-4);
    }
    for (got, want) in records[1]["leaf_color"]
        .as_array()
        .unwrap()
        .iter()
        .zip([0.10, 0.26, 0.08])
    {
        assert!((got.as_f64().unwrap() as f32 - want).abs() < 1e-4);
    }
    assert!((records[1]["roughness"].as_f64().unwrap() - 0.82).abs() < 1e-5);
    assert_eq!(records[1]["leaf_cards"].as_u64(), Some(1));
    assert_eq!(records[1]["bake_source"], "lod0");
    // Trees built at LOD 1 carry the darker per-LOD colour as vertex colour.
    let mut darker = 0usize;
    for mesh in doc["meshes"].as_array().unwrap() {
        for primitive in mesh["primitives"].as_array().unwrap() {
            if let Some(index) = primitive["attributes"]
                .get("COLOR_0")
                .and_then(Value::as_u64)
            {
                for colour in read_vec3_accessor(&doc, &bin, index as usize) {
                    if colour[0] < 0.6 && colour[1] < 0.6 {
                        darker += 1;
                    }
                }
            }
        }
    }
    assert!(
        darker > 20,
        "forest GLB vertex colours miss the per-LOD colours: {darker}"
    );
    // The forest trees also carry AO when the bake is on.
    assert!(
        trees
            .trees
            .iter()
            .all(|tree| !tree.mesh.leaves.ao.is_empty())
    );
}

#[test]
fn scene_and_species_files_round_trip_per_lod_materials() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut scene = scene_with(lod_materials());
    scene.lod_count = 3;
    let path = dir.path().join("lod_scene.json");
    grove::scene::save_scene(&path, &scene).expect("save scene");
    let loaded = grove::scene::load_scene(&path).expect("load scene");
    assert_eq!(
        loaded.materials.lod_materials,
        scene.materials.lod_materials
    );
    assert_eq!(
        loaded.materials.material_for_lod(1).bark_color,
        [0.16, 0.10, 0.06]
    );
    assert_eq!(loaded.materials.material_for_lod(1).leaf_cards, Some(1));
    assert_eq!(
        loaded.materials.material_for_lod(1).bake_source,
        LodBakeSource::Lod0
    );
    assert_eq!(
        loaded.materials.material_for_lod(0).billboard_tint,
        [0.55, 0.55, 0.55]
    );
    // Old files without lod_materials load unchanged.
    let mut old_value: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    old_value["materials"]
        .as_object_mut()
        .unwrap()
        .remove("lod_materials");
    let old: SceneFile = serde_json::from_value(old_value).unwrap();
    assert!(old.materials.lod_materials.is_empty());
    assert!(!old.materials.has_lod_materials());
    // Species file round trip.
    let species =
        grove::tree::species::SpeciesFile::from_plant("LOD oak", &scene.params, &scene.materials);
    let text = species.to_json().expect("species json");
    let back = grove::tree::species::SpeciesFile::from_json(&text).expect("species back");
    assert_eq!(
        back.materials.lod_materials,
        species.materials.lod_materials
    );
    assert_eq!(
        back.materials.material_for_lod(1).bark_color,
        [0.16, 0.10, 0.06]
    );
}

#[test]
fn cli_and_mcp_lod_material_flags_reach_the_scene() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene_path = dir.path().join("cli_lod.json");
    let output = grove(&[
        "new",
        "--preset",
        "oak",
        "--lod-bark-colour",
        "1:#402010",
        "--lod-leaf-colour",
        "1:#204020",
        "--lod-roughness",
        "1:0.6",
        "--lod-leaf-cards",
        "1:2",
        "--lod-billboard-tint",
        "1:#c0c0c0",
        "--lod-bake-source",
        "1:lod0",
        "--out",
        scene_path.to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "new failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(&scene_path).unwrap()).unwrap();
    let entry = &saved["materials"]["lod_materials"][1];
    let expected_bark: [f32; 3] = [
        0x40 as f32 / 255.0,
        0x20 as f32 / 255.0,
        0x10 as f32 / 255.0,
    ];
    for (got, want) in entry["bark_color"]
        .as_array()
        .unwrap()
        .iter()
        .zip(expected_bark)
    {
        assert!(
            (got.as_f64().unwrap() as f32 - want).abs() < 1e-4,
            "{entry}"
        );
    }
    assert!((entry["roughness"].as_f64().unwrap() - 0.6).abs() < 1e-5);
    assert_eq!(entry["leaf_cards"].as_u64(), Some(2));
    assert_eq!(entry["bake_source"], "lod0");
    assert!(entry["billboard_tint"].is_array());
    // Export the scene as a LOD set and read the manifest back.
    let out = dir.path().join("oak.glb");
    let output = grove(&[
        "export",
        scene_path.to_str().unwrap(),
        "--format",
        "lod",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "lod export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let manifest: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("lod.json")).unwrap())
            .unwrap();
    let entry1 = &manifest["lods"][1]["materials"];
    assert_eq!(entry1["leaf_cards"].as_u64(), Some(2));
    assert_eq!(entry1["bake_source"], "lod0");
    assert!((entry1["roughness"].as_f64().unwrap() - 0.6).abs() < 1e-5);

    // MCP: new_tree accepts lod_materials and tools/list documents it.
    let mcp_scene = dir.path().join("mcp_lod.json");
    let mut child = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start grove --mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
    let mut send = |message: Value| {
        writeln!(stdin, "{}", serde_json::to_string(&message).expect("json")).expect("write");
        stdin.flush().expect("flush");
    };
    let mut read = || -> Value {
        let mut line = String::new();
        stdout.read_line(&mut line).expect("read");
        serde_json::from_str(&line).expect("mcp json")
    };
    send(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "grove-test", "version": "1" },
        },
    }));
    let _ = read();
    send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    send(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "new_tree",
            "arguments": {
                "preset": "oak",
                "lod_materials": {
                    "2": {
                        "bark_color": "#603020",
                        "leaf_color": [0.2, 0.5, 0.1],
                        "roughness": 0.5,
                        "leaf_cards": 1,
                        "billboard_tint": "#cccccc",
                        "bake_source": "lod0",
                    }
                },
                "out": mcp_scene.to_str().unwrap(),
            },
        },
    }));
    let created = read();
    assert_eq!(created["result"]["isError"], false, "{created}");
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&mcp_scene).unwrap()).unwrap();
    let entry = &saved["materials"]["lod_materials"][2];
    assert!((entry["roughness"].as_f64().unwrap() - 0.5).abs() < 1e-5);
    assert_eq!(entry["leaf_cards"].as_u64(), Some(1));
    assert_eq!(entry["bake_source"], "lod0");
    assert!(entry["bark_color"].is_array() && entry["leaf_color"].is_array());
    send(json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }));
    let listed = read();
    assert!(
        serde_json::to_string(&listed)
            .unwrap()
            .contains("lod_materials"),
        "MCP tools/list misses lod_materials"
    );
    let _ = child.kill();
}

#[test]
fn lod_material_defaults_and_clamping() {
    let mut materials = Materials::default();
    assert!(!materials.has_lod_materials());
    let resolved = materials.material_for_lod(2);
    assert!(!resolved.customised);
    assert_eq!(resolved.bake_source, LodBakeSource::Own);
    assert_eq!(resolved.bark_color, materials.bark_color);
    let entry = materials.lod_material_mut(1);
    entry.bark_color = Some([1.5, -0.2, 0.4]);
    entry.roughness = Some(0.0);
    entry.leaf_cards = Some(9);
    materials.clamp_lod_materials();
    let resolved = materials.material_for_lod(1);
    assert_eq!(resolved.bark_color, [1.0, 0.0, 0.4]);
    assert_eq!(resolved.roughness, 0.02);
    assert_eq!(resolved.leaf_cards, Some(4));
    assert_eq!(LodMaterial::default(), LodMaterial::default());
    // Resolving a level clears the overrides on the copy.
    assert!(materials.for_lod(1).lod_materials.is_empty());
    assert_eq!(materials.for_lod(1).bark_color, [1.0, 0.0, 0.4]);
    assert_eq!(
        materials.billboard_materials().leaf_color,
        materials.leaf_color
    );
}
