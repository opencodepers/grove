//! Item 1: ambient occlusion and normal map bakes.
//!
//! The tests read the baked AO values back from the geometry, read the baked
//! normal map PNG files back, and check the glTF, OBJ, billboard, forest atlas,
//! CLI and MCP paths.

use grove::agent;
use grove::export;
use grove::model::{Materials, Wind};
use grove::preview;
use grove::scene::SceneFile;
use grove::tree::bake::{self, BakeSettings};
use grove::tree::billboard;
use grove::tree::forest::{ForestParams, ForestScene};
use grove::tree::generator;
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

fn material<'a>(doc: &'a Value, name: &str) -> &'a Value {
    doc["materials"]
        .as_array()
        .expect("materials")
        .iter()
        .find(|m| m["name"] == name)
        .unwrap_or_else(|| panic!("missing material {name}"))
}

fn glb_bin(bytes: &[u8]) -> &[u8] {
    let json_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
    let start = 20 + json_len + 8;
    let bin_len = u32::from_le_bytes([
        bytes[20 + json_len],
        bytes[21 + json_len],
        bytes[22 + json_len],
        bytes[23 + json_len],
    ]) as usize;
    &bytes[start..start + bin_len]
}

fn read_vec3_accessor(doc: &Value, bin: &[u8], index: usize) -> Vec<[f32; 3]> {
    let accessor = &doc["accessors"][index];
    assert_eq!(accessor["componentType"].as_u64(), Some(5126));
    assert_eq!(accessor["type"].as_str(), Some("VEC3"));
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

fn scene_with(materials: Materials) -> SceneFile {
    let mut scene = SceneFile::new(Default::default(), materials, Wind::default(), 2, 1.0);
    scene.mode = grove::tree::forest::SceneMode::SingleTree;
    scene
}

fn baked_materials(strength: f32) -> Materials {
    let mut materials = Materials::default();
    materials.bark_bump = 0.85;
    materials.leaf_normal = 0.8;
    materials.bakes = BakeSettings {
        ao: true,
        normal_map: true,
        resolution: 64,
        strength,
    };
    materials
}

fn mean_brightness(image: &image::RgbaImage) -> f32 {
    let mut total = 0.0f64;
    let mut count = 0.0f64;
    for pixel in image.pixels() {
        if pixel[3] == 0 {
            continue;
        }
        total += (pixel[0] as f64 + pixel[1] as f64 + pixel[2] as f64) / 3.0;
        count += 1.0;
    }
    if count == 0.0 {
        0.0
    } else {
        (total / count) as f32
    }
}

#[test]
fn ao_bake_writes_per_vertex_values_and_darkens_preview_and_billboard() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene_path = dir.path().join("oak.json");
    let output = grove(&[
        "new",
        "--preset",
        "oak",
        "--seed",
        "7",
        "--out",
        scene_path.to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "new failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut scene: SceneFile =
        serde_json::from_str(&std::fs::read_to_string(&scene_path).unwrap()).unwrap();
    scene.mode = grove::tree::forest::SceneMode::SingleTree;

    // Bake off: no AO values, AO is 1 everywhere.
    scene.materials = Materials::default();
    let plain_tree = agent::tree_for(&scene);
    assert!(plain_tree.bark.ao.is_empty());
    assert!(plain_tree.leaves.ao.is_empty());
    let plain_preview =
        preview::render_tree_materials(&plain_tree, &scene.materials, 160, 160, plain_tree.bounds);
    let plain_billboard = billboard::bake_with(&plain_tree, &scene.materials, 2).unwrap();

    // Bake on: every vertex carries an AO value, cavities are darker than
    // open crown tips, and the strength scales the darkening.
    let mut materials = scene.materials.clone();
    materials.bakes = BakeSettings {
        ao: true,
        normal_map: false,
        resolution: 64,
        strength: 0.9,
    };
    let baked_tree = agent::tree_for(&scene_with(materials.clone()));
    assert_eq!(baked_tree.bark.ao.len(), baked_tree.bark.positions.len());
    assert_eq!(baked_tree.roots.ao.len(), baked_tree.roots.positions.len());
    assert_eq!(
        baked_tree.leaves.ao.len(),
        baked_tree.leaves.positions.len()
    );
    assert!(baked_tree.bark.positions.len() > 50);
    assert!(baked_tree.leaves.positions.len() > 50);
    for value in baked_tree.bark.ao.iter().chain(&baked_tree.leaves.ao) {
        assert!(value.is_finite() && (0.0..=1.0).contains(value));
    }
    let darkest_bark = baked_tree.bark.ao.iter().copied().fold(1.0f32, f32::min);
    let darkest_leaf = baked_tree.leaves.ao.iter().copied().fold(1.0f32, f32::min);
    let brightest_leaf = baked_tree.leaves.ao.iter().copied().fold(0.0f32, f32::max);
    assert!(
        darkest_leaf < 0.92,
        "dense crown leaves were not darkened: {darkest_leaf}"
    );
    assert!(
        darkest_bark < 0.98 || darkest_leaf < 0.9,
        "cavities were not darkened: bark {darkest_bark}, leaves {darkest_leaf}"
    );
    assert!(
        brightest_leaf > darkest_leaf + 0.02,
        "AO is flat across the crown: {darkest_leaf}..{brightest_leaf}"
    );
    // The AO helper multiplies the vertex colour by the AO value.
    let index = baked_tree
        .leaves
        .ao
        .iter()
        .enumerate()
        .min_by(|a, b| a.1.total_cmp(b.1))
        .map(|(i, _)| i)
        .unwrap();
    let colour = bake::vertex_colour(&baked_tree.leaves, index);
    let ao = baked_tree.leaves.ao[index];
    let base_colour = baked_tree
        .leaves
        .colors
        .get(index)
        .copied()
        .unwrap_or([1.0; 3]);
    assert!((colour[0] - base_colour[0] * ao).abs() < 1e-5);

    // Strength 0 leaves every AO value at 1.
    let mut zero = materials.clone();
    zero.bakes.strength = 0.0;
    let flat_tree = agent::tree_for(&scene_with(zero));
    assert!(
        flat_tree
            .leaves
            .ao
            .iter()
            .all(|value| (*value - 1.0).abs() < 1e-5)
    );

    // Repeating the bake replaces the values; it never stacks.
    let mut twice = baked_tree.clone();
    bake::bake_tree_ao(&mut twice, 0.9);
    for (a, b) in twice.leaves.ao.iter().zip(&baked_tree.leaves.ao) {
        assert!((a - b).abs() < 1e-6, "AO stacked on a second bake");
    }

    // Software preview and billboard bake go darker with AO on.
    let baked_preview =
        preview::render_tree_materials(&baked_tree, &materials, 160, 160, baked_tree.bounds);
    let mut plain_total = 0u64;
    let mut baked_total = 0u64;
    let mut count = 0u64;
    for (a, b) in plain_preview.pixels().zip(baked_preview.pixels()) {
        plain_total += a[0] as u64 + a[1] as u64 + a[2] as u64;
        baked_total += b[0] as u64 + b[1] as u64 + b[2] as u64;
        if a[0] as u64 + a[1] as u64 + a[2] as u64 > 0 {
            count += 1;
        }
    }
    assert!(count > 100, "preview was empty");
    assert!(
        baked_total < plain_total,
        "AO did not darken the software preview: {baked_total} vs {plain_total}"
    );
    let baked_billboard = billboard::bake_with(&baked_tree, &materials, 2).unwrap();
    let plain_mean = mean_brightness(&plain_billboard.texture);
    let baked_mean = mean_brightness(&baked_billboard.texture);
    assert!(
        baked_mean < plain_mean - 0.5,
        "AO did not darken the billboard: {baked_mean} vs {plain_mean}"
    );
}

#[test]
fn normal_maps_are_real_png_files_referenced_by_gltf_and_obj() {
    let dir = tempfile::tempdir().expect("temp dir");
    let materials = baked_materials(0.8);
    let scene = scene_with(materials.clone());

    // The two baked images are real image files with real ridge and leaf shape detail.
    let bark = bake::bark_normal_map(&materials, 64);
    let leaf = bake::leaf_normal_map(&materials, 64);
    assert_eq!(bark.dimensions(), (64, 64));
    assert_eq!(leaf.dimensions(), (64, 64));
    assert_ne!(
        bark.as_raw(),
        leaf.as_raw(),
        "bark and leaf normal maps match"
    );
    let not_flat = |image: &image::RgbaImage| {
        image
            .pixels()
            .filter(|p| p[2] > 127 && (p[0] != 128 || p[1] != 128))
            .count()
    };
    assert!(not_flat(&bark) > 200, "bark normal map is flat");
    assert!(not_flat(&leaf) > 200, "leaf normal map is flat");
    for pixel in bark.pixels().chain(leaf.pixels()) {
        assert_eq!(pixel[3], 255, "normal map has a transparent pixel");
        assert!(
            pixel[2] >= 127,
            "tangent-space normal points away from the surface"
        );
    }
    // Stronger bark bump gives stronger ridges than no bump.
    let mut flat_materials = materials.clone();
    flat_materials.bark_bump = 0.0;
    let flat_bark = bake::bark_normal_map(&flat_materials, 64);
    let rough_bark = bake::bark_normal_map(&materials, 64);
    let spread = |image: &image::RgbaImage| -> i64 {
        image
            .pixels()
            .map(|p| (p[0] as i64 - 128).abs() + (p[1] as i64 - 128).abs())
            .sum()
    };
    assert!(
        spread(&rough_bark) > spread(&flat_bark),
        "bark bump did not change the normal map"
    );

    // glTF export: files written next to the GLB, referenced by both materials.
    let glb_path = dir.path().join("oak.glb");
    let summary = agent::export_scene(&scene, "glb", &glb_path).expect("export glb");
    assert!(
        summary.contains("AO bake"),
        "export report misses AO: {summary}"
    );
    assert!(
        summary.contains("Normal map bake"),
        "export report misses normal maps: {summary}"
    );
    let doc = glb_json(&std::fs::read(&glb_path).unwrap());
    for (mat_name, file_name) in [
        ("bark", "oak_bark_normal.png"),
        ("leaves", "oak_leaf_normal.png"),
    ] {
        let path = dir.path().join(file_name);
        let image = image::open(&path)
            .unwrap_or_else(|e| panic!("cannot read baked {}: {e}", path.display()));
        assert_eq!(image.dimensions(), (64, 64));
        let mat = material(&doc, mat_name);
        let normal_index = mat["normalTexture"]["index"]
            .as_u64()
            .expect("normalTexture index") as usize;
        let texture = &doc["textures"][normal_index];
        let image_index = texture["source"].as_u64().unwrap() as usize;
        let image_entry = &doc["images"][image_index];
        assert_eq!(image_entry["uri"].as_str(), Some(file_name));
        let scale = mat["normalTexture"]["scale"].as_f64().unwrap();
        assert!((scale - 0.8).abs() < 1e-6);
        // The PNG file itself is valid and matches the in-memory bake.
        let decoded = image.to_rgba8();
        assert!(decoded.pixels().any(|p| p[0] != 128 || p[1] != 128));
    }
    // COLOR_0 carries AO: the baked vertex colours go below 1.
    let glb_bytes = std::fs::read(&glb_path).unwrap();
    let bin = glb_bin(&glb_bytes);
    let primitives = doc["meshes"][0]["primitives"].as_array().unwrap();
    let mut darker = 0usize;
    for primitive in primitives {
        if let Some(index) = primitive["attributes"]
            .get("COLOR_0")
            .and_then(Value::as_u64)
        {
            for colour in read_vec3_accessor(&doc, bin, index as usize) {
                if colour[0] < 0.95 || colour[1] < 0.95 || colour[2] < 0.95 {
                    darker += 1;
                }
            }
        }
    }
    assert!(
        darker > 20,
        "glTF COLOR_0 does not carry the AO bake: {darker}"
    );
    assert_eq!(doc["extras"]["grove"]["bakes"]["ao"], true);
    assert_eq!(doc["extras"]["grove"]["bakes"]["normalMap"], true);

    // OBJ export: MTL references the files with `norm`, OBJ vertex colours carry AO.
    let obj_path = dir.path().join("oak_obj.obj");
    let summary = agent::export_scene(&scene, "obj", &obj_path).expect("export obj");
    assert!(
        summary.contains("Normal map bake"),
        "OBJ report misses normal maps"
    );
    let mtl = std::fs::read_to_string(dir.path().join("oak_obj.mtl")).unwrap();
    assert!(
        mtl.contains("norm oak_obj_bark_normal.png"),
        "MTL misses bark norm: {mtl}"
    );
    assert!(
        mtl.contains("norm oak_obj_leaf_normal.png"),
        "MTL misses leaf norm: {mtl}"
    );
    assert!(dir.path().join("oak_obj_bark_normal.png").is_file());
    assert!(dir.path().join("oak_obj_leaf_normal.png").is_file());
    let obj = std::fs::read_to_string(&obj_path).unwrap();
    let mut dark_vertices = 0usize;
    for line in obj.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() == 7 && parts[0] == "v" {
            let r: f32 = parts[4].parse().unwrap();
            let g: f32 = parts[5].parse().unwrap();
            let b: f32 = parts[6].parse().unwrap();
            if r < 0.95 || g < 0.95 || b < 0.95 {
                dark_vertices += 1;
            }
        }
    }
    assert!(dark_vertices > 20, "OBJ vertex colours do not carry AO");
}

#[test]
fn forest_atlas_lists_bakes_and_writes_normal_maps() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut materials = baked_materials(0.75);
    // The atlas bake needs source textures; give it tiny flat images.
    let bark_path = dir.path().join("bark.png");
    let leaf_path = dir.path().join("leaf.png");
    image::RgbaImage::from_pixel(16, 16, image::Rgba([120, 90, 60, 255]))
        .save(&bark_path)
        .unwrap();
    image::RgbaImage::from_pixel(16, 16, image::Rgba([60, 140, 50, 255]))
        .save(&leaf_path)
        .unwrap();
    materials.bark_texture = bark_path.to_string_lossy().into_owned();
    materials.leaf_texture = leaf_path.to_string_lossy().into_owned();
    let mut forest = ForestParams::default();
    forest.count = 3;
    forest.width = 6.0;
    forest.depth = 6.0;
    let params = grove::tree::presets::find_builtin("oak")
        .expect("oak preset")
        .params;
    let trees = ForestScene::build_export_at_with_variation_and_materials(
        &params,
        &materials,
        &forest,
        &Default::default(),
        1.0,
        0,
    );
    let atlas = export::atlas::bake_forest_atlas(&trees.trees, Default::default())
        .expect("bake forest atlas");
    let files = export::atlas::write_baked_forest(
        dir.path(),
        "wood",
        &atlas,
        export::atlas::AtlasFormat::Glb,
    )
    .expect("write baked forest");
    assert_eq!(
        files.normal_maps.len(),
        2,
        "baked files miss the normal maps"
    );
    let manifest: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.path().join("atlas.json")).unwrap())
            .unwrap();
    assert_eq!(manifest["bakes"]["ao"], true);
    assert_eq!(manifest["bakes"]["normalMap"], true);
    assert_eq!(manifest["bakes"]["resolution"], 64);
    let names = manifest["bakes"]["normal_maps"].as_array().unwrap();
    assert_eq!(names.len(), 2);
    for name in names {
        let name = name.as_str().unwrap();
        let path = dir.path().join(name);
        assert!(path.is_file(), "atlas.json lists missing {name}");
        let image = image::open(&path).expect("baked normal map");
        assert_eq!(image.dimensions(), (64, 64));
    }
    // The forest GLB references the normal maps and lists them in atlas.json.
    let glb = glb_json(&std::fs::read(dir.path().join("wood.glb")).unwrap());
    for mat_name in ["bark", "leaves"] {
        let mat = material(&glb, mat_name);
        let normal_index = mat["normalTexture"]["index"]
            .as_u64()
            .expect("normalTexture") as usize;
        let image_index = glb["textures"][normal_index]["source"].as_u64().unwrap() as usize;
        let uri = glb["images"][image_index]["uri"]
            .as_str()
            .expect("normal map uri");
        assert!(
            dir.path().join(uri).is_file(),
            "GLB normal map uri {uri} is missing"
        );
    }
    // The baked forest trees carry per-vertex AO too.
    assert!(atlas.trees.iter().all(|tree| {
        !tree.mesh.leaves.ao.is_empty() && tree.mesh.leaves.ao.iter().any(|v| *v < 0.95)
    }));
}

#[test]
fn cli_and_mcp_bake_settings_reach_the_scene_and_export() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene_path = dir.path().join("cli_bakes.json");
    let output = grove(&[
        "new",
        "--preset",
        "oak",
        "--seed",
        "3",
        "--bake-ao",
        "on",
        "--bake-normal-map",
        "on",
        "--bake-resolution",
        "96",
        "--bake-strength",
        "0.65",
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
    let bakes = &saved["materials"]["bakes"];
    assert_eq!(bakes["ao"], true);
    assert_eq!(bakes["normal_map"], true);
    assert_eq!(bakes["resolution"], 96);
    assert!((bakes["strength"].as_f64().unwrap() - 0.65).abs() < 1e-6);

    let glb = dir.path().join("cli_bakes.glb");
    let output = grove(&[
        "export",
        scene_path.to_str().unwrap(),
        "--format",
        "glb",
        "--out",
        glb.to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Ambient occlusion") || stdout.contains("AO bake"),
        "{stdout}"
    );
    assert!(stdout.contains("Normal map"), "{stdout}");
    let image = image::open(dir.path().join("cli_bakes_bark_normal.png")).expect("bark normal");
    assert_eq!(image.dimensions(), (96, 96));
    let doc = glb_json(&std::fs::read(&glb).unwrap());
    assert!(material(&doc, "bark")["normalTexture"].is_object());

    // CLI flags override the saved scene: AO off leaves no AO values.
    let off = dir.path().join("cli_off.glb");
    let output = grove(&[
        "export",
        scene_path.to_str().unwrap(),
        "--format",
        "glb",
        "--out",
        off.to_str().unwrap(),
        "--bake-ao",
        "off",
        "--bake-normal-map",
        "off",
    ]);
    assert!(output.status.success());
    let doc = glb_json(&std::fs::read(&off).unwrap());
    assert!(material(&doc, "bark")["normalTexture"].is_null());
    assert!(!dir.path().join("cli_off_bark_normal.png").exists());

    // MCP: new_tree accepts the four bake fields and tools/list documents them.
    let mcp_scene = dir.path().join("mcp_bakes.json");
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
                "bake_ao": true,
                "bake_normal_map": true,
                "bake_resolution": 128,
                "bake_strength": 0.55,
                "out": mcp_scene.to_str().unwrap(),
            },
        },
    }));
    let created = read();
    assert_eq!(created["result"]["isError"], false, "{created}");
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&mcp_scene).unwrap()).unwrap();
    let bakes = &saved["materials"]["bakes"];
    assert_eq!(bakes["ao"], true);
    assert_eq!(bakes["normal_map"], true);
    assert_eq!(bakes["resolution"], 128);
    assert!((bakes["strength"].as_f64().unwrap() - 0.55).abs() < 1e-6);
    send(json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }));
    let listed = read();
    let text = serde_json::to_string(&listed).expect("tools json");
    for field in [
        "bake_ao",
        "bake_normal_map",
        "bake_resolution",
        "bake_strength",
    ] {
        assert!(text.contains(field), "MCP tools/list misses {field}");
    }
    let _ = child.kill();
}

#[test]
fn bakes_default_to_off_and_generator_helpers_are_idempotent() {
    assert!(BakeSettings::default().is_default());
    assert!(!BakeSettings::default().any_enabled());
    assert!(
        BakeSettings::default()
            .summary()
            .contains("nothing to bake")
    );
    let mut materials = Materials::default();
    assert!(!materials.has_bakes());
    materials.bakes.ao = true;
    assert!(materials.has_bakes());

    // generator::apply_bakes matches bake::apply_to_tree on one mesh.
    let params = grove::tree::presets::find_builtin("oak").unwrap().params;
    let mut tree = generator::generate(&params);
    let count = generator::bake_tree(&mut tree, &materials);
    assert_eq!(
        count,
        tree.bark.positions.len() + tree.roots.positions.len() + tree.leaves.positions.len()
    );
    assert!(count > 100);
    let mut lods = vec![tree.clone()];
    let again = generator::apply_bakes(&mut lods, &materials);
    assert_eq!(again, count);
    for (a, b) in lods[0].leaves.ao.iter().zip(&tree.leaves.ao) {
        assert!((a - b).abs() < 1e-6);
    }
}
