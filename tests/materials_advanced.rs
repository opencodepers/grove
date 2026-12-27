//! Advanced bark and leaf materials: saved values, seeded per-plant variation,
//! software preview, billboards, glTF/OBJ/forest GLB exports, CLI and MCP flags.

use grove::agent;
use grove::export;
use grove::model::{Materials, TreeParams, Wind};
use grove::preview;
use grove::scene::SceneFile;
use grove::tree::billboard;
use grove::tree::forest::{ForestParams, ForestScene, ForestVariation, SceneMode};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

const OAK: &str = "examples/species/meadow_oak.species.json";

fn params() -> TreeParams {
    TreeParams {
        branch_count: 3,
        children_per_split: 2,
        levels: 2,
        leaf_density: 0.4,
        radial_segments: 4,
        segments_per_branch: 2,
        ..TreeParams::default()
    }
}

fn advanced() -> Materials {
    Materials {
        leaf_translucency: 0.65,
        subsurface: 0.45,
        bark_bump: 0.55,
        bark_wetness: 0.35,
        material_variation: 0.40,
        material_seed: 2718,
        ..Materials::default()
    }
}

fn scene_with(materials: Materials) -> SceneFile {
    let mut scene = SceneFile::new(params(), materials, Wind::default(), 2, 1.0);
    scene.mode = SceneMode::SingleTree;
    scene
}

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

fn material<'a>(doc: &'a Value, name: &str) -> &'a Value {
    doc["materials"]
        .as_array()
        .expect("materials")
        .iter()
        .find(|m| m["name"] == name)
        .unwrap_or_else(|| panic!("missing material {name}"))
}

#[test]
fn advanced_materials_save_in_scenes_and_old_scenes_keep_defaults() {
    let materials = advanced();
    let scene = scene_with(materials.clone());
    let back = SceneFile::from_json(&scene.to_json().expect("scene json")).expect("load scene");
    assert!((back.materials.leaf_translucency - 0.65).abs() < 1e-5);
    assert!((back.materials.subsurface - 0.45).abs() < 1e-5);
    assert!((back.materials.bark_bump - 0.55).abs() < 1e-5);
    assert!((back.materials.bark_wetness - 0.35).abs() < 1e-5);
    assert!((back.materials.material_variation - 0.40).abs() < 1e-5);
    assert_eq!(back.materials.material_seed, 2718);

    // Old scenes have none of the new fields; they load with neutral defaults.
    let mut value: Value = serde_json::from_str(&scene.to_json().expect("scene json")).unwrap();
    let block = value["materials"]
        .as_object_mut()
        .expect("materials object");
    for key in [
        "leaf_translucency",
        "bark_bump",
        "bark_wetness",
        "material_variation",
        "material_seed",
    ] {
        block.remove(key);
    }
    let old = SceneFile::from_json(&serde_json::to_string(&value).unwrap()).expect("old scene");
    let defaults = Materials::default();
    assert_eq!(old.materials.leaf_translucency, defaults.leaf_translucency);
    assert_eq!(old.materials.bark_bump, defaults.bark_bump);
    assert_eq!(old.materials.bark_wetness, defaults.bark_wetness);
    assert_eq!(
        old.materials.material_variation,
        defaults.material_variation
    );
    assert_eq!(old.materials.material_seed, defaults.material_seed);
}

#[test]
fn plant_variation_is_small_seeded_and_shared_by_all_outputs() {
    let base = Materials {
        material_variation: 0.0,
        material_seed: 2718,
        ..advanced()
    };
    assert_eq!(base.variation_tint(), [1.0; 3], "zero variation is neutral");
    let same = Materials {
        material_variation: 0.5,
        ..advanced()
    };
    let other = Materials {
        material_seed: 99,
        ..same.clone()
    };
    let a = same.variation_tint();
    let b = same.variation_tint();
    let c = other.variation_tint();
    assert_eq!(a, b, "same seed must give the same shift");
    assert_ne!(a, c, "another seed must give another shift");
    for channel in a {
        assert!(
            (0.5..=1.0).contains(&channel),
            "shift {channel} is not small"
        );
    }
    // The tinted colours are the plain colours times that shift.
    let bark = same.tinted_bark();
    for channel in 0..3 {
        let expected = (same.bark_color[channel] * a[channel]).clamp(0.0, 1.0);
        assert!((bark[channel] - expected).abs() < 1e-6);
    }
}

#[test]
fn software_preview_and_billboards_respond_to_advanced_values() {
    let tree = agent::tree_for(&scene_with(Materials::default()));
    let plain = Materials::default();
    let tuned = advanced();
    let default_image = preview::render_tree_materials(&tree, &plain, 96, 96, tree.bounds);
    let tuned_image = preview::render_tree_materials(&tree, &tuned, 96, 96, tree.bounds);
    assert_ne!(
        default_image.as_raw(),
        tuned_image.as_raw(),
        "software preview ignored the advanced materials"
    );
    let again = preview::render_tree_materials(&tree, &tuned, 96, 96, tree.bounds);
    assert_eq!(
        tuned_image.as_raw(),
        again.as_raw(),
        "preview is not stable"
    );

    let plain_bake = billboard::bake_with(&tree, &plain, 2).expect("plain billboard");
    let tuned_bake = billboard::bake_with(&tree, &tuned, 2).expect("tuned billboard");
    assert_ne!(
        plain_bake.texture.as_raw(),
        tuned_bake.texture.as_raw(),
        "billboard bake ignored the advanced materials"
    );
    let again_bake = billboard::bake_with(&tree, &tuned, 2).expect("tuned billboard again");
    assert_eq!(tuned_bake.texture.as_raw(), again_bake.texture.as_raw());
}

#[test]
fn gltf_obj_and_forest_glb_carry_the_advanced_values() {
    let dir = tempfile::tempdir().expect("temp dir");
    let tuned = advanced();
    let tree = agent::tree_for(&scene_with(tuned.clone()));

    // Single-tree glTF.
    let gltf_path = dir.path().join("tree.glb");
    export::export_gltf(&gltf_path, &tree, &tuned).expect("gltf");
    let doc = glb_json(&std::fs::read(&gltf_path).expect("glb"));
    for name in ["bark", "leaves"] {
        let extras = &material(&doc, name)["extras"]["grove"];
        assert!((extras["leafTranslucency"].as_f64().unwrap() - 0.65).abs() < 1e-4);
        assert!((extras["subsurface"].as_f64().unwrap() - 0.45).abs() < 1e-4);
        assert!((extras["barkBump"].as_f64().unwrap() - 0.55).abs() < 1e-4);
        assert!((extras["barkWetness"].as_f64().unwrap() - 0.35).abs() < 1e-4);
        assert!((extras["materialVariation"].as_f64().unwrap() - 0.40).abs() < 1e-4);
        assert_eq!(extras["materialSeed"], 2718);
    }
    // Bark wetness lowers the roughness and the variation tints the factor.
    let bark = material(&doc, "bark");
    assert!(
        bark["pbrMetallicRoughness"]["roughnessFactor"]
            .as_f64()
            .unwrap()
            < 0.75
    );
    let plain_mat = Materials::default();
    let plain_tree = agent::tree_for(&scene_with(plain_mat.clone()));
    let plain_path = dir.path().join("plain.glb");
    export::export_gltf(&plain_path, &plain_tree, &plain_mat).expect("plain gltf");
    let plain_doc = glb_json(&std::fs::read(&plain_path).expect("plain glb"));
    assert_ne!(
        material(&doc, "leaves")["pbrMetallicRoughness"]["baseColorFactor"],
        material(&plain_doc, "leaves")["pbrMetallicRoughness"]["baseColorFactor"],
        "plant variation did not reach the glTF colour"
    );

    // OBJ and its material library.
    let obj_path = dir.path().join("tree.obj");
    export::export_obj(&obj_path, &tree, &tuned).expect("obj");
    let mtl = std::fs::read_to_string(dir.path().join("tree.mtl")).expect("mtl");
    assert!(mtl.contains("# grove_leaf_translucency 0.65000"), "{mtl}");
    assert!(mtl.contains("# grove_subsurface 0.45000"), "{mtl}");
    assert!(mtl.contains("# grove_bark_bump 0.55000"), "{mtl}");
    assert!(mtl.contains("# grove_bark_wetness 0.35000"), "{mtl}");
    assert!(mtl.contains("# grove_material_variation 0.40000"), "{mtl}");
    assert!(mtl.contains("# grove_material_seed 2718"), "{mtl}");

    // Forest GLB: one bark and one leaf material pair per species, each with
    // the same extras block.
    let forest = ForestParams {
        count: 4,
        width: 20.0,
        depth: 20.0,
        ..ForestParams::default()
    };
    let built = ForestScene::build_export_at_with_variation_and_materials(
        &params(),
        &tuned,
        &forest,
        &ForestVariation::default(),
        1.0,
        0,
    );
    assert!(!built.trees.is_empty());
    let forest_path = dir.path().join("forest.glb");
    export::export_forest_glb_with_ground(&forest_path, &built.trees, &tuned, None)
        .expect("forest glb");
    let forest_doc = glb_json(&std::fs::read(&forest_path).expect("forest glb"));
    let leaf_material = forest_doc["materials"]
        .as_array()
        .expect("forest materials")
        .iter()
        .find(|m| m["name"].as_str().is_some_and(|n| n.ends_with("leaves")))
        .expect("forest leaf material");
    let extras = &leaf_material["extras"]["grove"];
    assert!((extras["leafTranslucency"].as_f64().unwrap() - 0.65).abs() < 1e-4);
    assert_eq!(extras["materialSeed"], 2718);
    let _ = &leaf_material["pbrMetallicRoughness"]["baseColorFactor"];
}

#[test]
fn cli_and_mcp_flags_carry_the_advanced_material_values() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene_path = dir.path().join("mats.json");
    let output = grove(&[
        "new",
        "--species",
        OAK,
        "--leaf-translucency",
        "0.7",
        "--subsurface",
        "0.3",
        "--bark-bump",
        "0.4",
        "--bark-wetness",
        "0.2",
        "--material-variation",
        "0.5",
        "--material-seed",
        "1234",
        "--out",
        scene_path.to_str().expect("scene"),
    ]);
    assert!(
        output.status.success(),
        "new failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let scene: Value =
        serde_json::from_str(&std::fs::read_to_string(&scene_path).expect("scene")).unwrap();
    let mats = &scene["materials"];
    assert!((mats["leaf_translucency"].as_f64().unwrap() - 0.7).abs() < 1e-4);
    assert!((mats["subsurface"].as_f64().unwrap() - 0.3).abs() < 1e-4);
    assert!((mats["bark_bump"].as_f64().unwrap() - 0.4).abs() < 1e-4);
    assert!((mats["bark_wetness"].as_f64().unwrap() - 0.2).abs() < 1e-4);
    assert!((mats["material_variation"].as_f64().unwrap() - 0.5).abs() < 1e-4);
    assert_eq!(mats["material_seed"], 1234);

    // Export from the saved scene carries the fields into the GLB.
    let glb = dir.path().join("flags.glb");
    let output = grove(&[
        "export",
        scene_path.to_str().expect("scene"),
        "--format",
        "glb",
        "--out",
        glb.to_str().expect("glb"),
    ]);
    assert!(
        output.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = glb_json(&std::fs::read(&glb).expect("glb"));
    let extras = &material(&doc, "leaves")["extras"]["grove"];
    assert!((extras["leafTranslucency"].as_f64().unwrap() - 0.7).abs() < 1e-4);
    assert_eq!(extras["materialSeed"], 1234);

    // MCP: new_tree takes the fields and tools/list shows them.
    let mcp_scene = dir.path().join("mcp.json");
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
                "species": OAK,
                "leaf_translucency": 0.6,
                "subsurface": 0.25,
                "bark_bump": 0.35,
                "bark_wetness": 0.15,
                "material_variation": 0.45,
                "material_seed": 4321,
                "out": mcp_scene.to_str().expect("scene"),
            },
        },
    }));
    let created = read();
    assert_eq!(created["result"]["isError"], false, "{created}");
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(&mcp_scene).expect("mcp scene")).unwrap();
    let mats = &saved["materials"];
    assert!((mats["leaf_translucency"].as_f64().unwrap() - 0.6).abs() < 1e-4);
    assert!((mats["bark_wetness"].as_f64().unwrap() - 0.15).abs() < 1e-4);
    assert_eq!(mats["material_seed"], 4321);
    send(json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/list",
        "params": {},
    }));
    let listed = read();
    let tools = listed["result"]["tools"].as_array().expect("tools");
    let new_tree = tools
        .iter()
        .find(|tool| tool["name"] == "new_tree")
        .expect("new_tree tool");
    let props = new_tree["inputSchema"]["properties"]
        .as_object()
        .expect("properties");
    for key in [
        "leaf_translucency",
        "subsurface",
        "bark_bump",
        "bark_wetness",
        "material_variation",
        "material_seed",
    ] {
        assert!(props.contains_key(key), "MCP schema lacks {key}");
    }
    let _ = child.kill();
    let _ = child.wait();
}
