//! Soil and water fields under the forest: seeded procedural field, image
//! maps, growth speed, final height, leaf density, exports, UI render
//! options, roots on terrain, scene round trip and CLI/MCP flags.

use grove::export::forest as forest_export;
use grove::model::Materials;
use grove::scene::SceneFile;
use grove::tree::forest::{ForestCamera, ForestParams, ForestScene, instances};
use grove::tree::soil::{SoilField, SoilPreview, SoilWater};
use grove::tree::terrain::GroundKind;
use std::process::Command;

fn oak_params() -> grove::model::TreeParams {
    let entry = grove::tree::library::find("oak").expect("oak is in the library");
    let species = entry.species();
    let mut params = species.individual_params(0);
    params.forces = Default::default();
    params.custom_leaf = None;
    params.overrides = Default::default();
    params.prune = Default::default();
    params
}

fn field_forest(soil: SoilWater) -> ForestParams {
    ForestParams {
        count: 24,
        width: 28.0,
        depth: 16.0,
        seed: 41,
        spacing: 0.8,
        jitter: 0.6,
        age: Some(40.0),
        lifespan: 80.0,
        growth_rate: 1.0,
        soil,
        ..ForestParams::default()
    }
    .clamped()
}

/// Write a two-pixel greyscale PNG: black on the left half, white on the
/// right half (or the reverse when `flip` is set).
fn half_map(path: &std::path::Path, flip: bool) {
    let left = if flip { 255 } else { 0 };
    let right = 255 - left;
    let image =
        image::GrayImage::from_fn(5, 1, |x, _| image::Luma([if x < 3 { left } else { right }]));
    image.save(path).expect("save map png");
}

#[test]
fn soil_is_off_by_default_and_leaves_old_forests_alone() {
    let forest = ForestParams::default();
    assert!(!forest.soil.on);
    assert!(forest.soil.is_default());
    let json = serde_json::to_value(&forest).expect("forest json");
    assert!(
        json.get("soil").is_none(),
        "default soil settings stay out of saved forests"
    );

    let off = field_forest(SoilWater::default());
    let list = instances(&off);
    assert_eq!(list.len(), 24);
    for tree in &list {
        assert_eq!(tree.soil_height, 1.0);
        assert_eq!(tree.soil_leaf, 1.0);
    }
    let params = oak_params();
    let scene = ForestScene::build_export(&params, &off, 1.0);
    let mut changed = off.clone();
    changed.soil = SoilWater {
        on: true,
        ..SoilWater::default()
    };
    let on = ForestScene::build_export(&params, &changed, 1.0);
    assert_ne!(
        on.trees[0].mesh.bounds, scene.trees[0].mesh.bounds,
        "turning soil on changes trees"
    );
    // Turning soil back off restores the exact old trees.
    let back = ForestScene::build_export(&params, &off, 1.0);
    assert_eq!(scene.trees[0].mesh.bounds, back.trees[0].mesh.bounds);
    assert_eq!(
        scene.trees[0].mesh.leaves.indices.len(),
        back.trees[0].mesh.leaves.indices.len()
    );
}

#[test]
fn procedural_field_is_stable_and_seed_and_scale_change_it() {
    let soil = SoilWater {
        on: true,
        seed: 41,
        scale: 20.0,
        ..SoilWater::default()
    };
    let forest = field_forest(soil.clone());
    let field = SoilField::from_forest(&forest);
    let again = SoilField::from_forest(&field_forest(soil.clone()));
    for (x, z) in [(-8.0, 2.0), (0.0, 0.0), (6.0, -4.0)] {
        assert_eq!(field.sample(x, z), again.sample(x, z));
        let response = field.response(x, z);
        assert!(response.speed.is_finite() && (0.04..=1.0).contains(&response.speed));
        assert!(response.height.is_finite() && (0.3..=1.0).contains(&response.height));
        assert!(response.leaf.is_finite() && (0.25..=1.0).contains(&response.leaf));
        for preview in SoilPreview::ALL {
            let value = field.preview_value(x, z, preview);
            assert!((0.0..=1.0).contains(&value), "preview {preview:?} in range");
        }
    }
    let other_seed = SoilField::from_forest(&field_forest(SoilWater {
        seed: 1234,
        ..soil.clone()
    }));
    let other_scale = SoilField::from_forest(&field_forest(SoilWater {
        scale: 80.0,
        ..soil.clone()
    }));
    let mut seed_differs = false;
    let mut scale_differs = false;
    for i in 0..10 {
        let x = -10.0 + i as f32 * 2.2;
        let base = field.sample(x, 0.0);
        if (base.depth - other_seed.sample(x, 0.0).depth).abs() > 0.005 {
            seed_differs = true;
        }
        if (base.quality - other_scale.sample(x, 0.0).quality).abs() > 0.005 {
            scale_differs = true;
        }
    }
    assert!(seed_differs, "a new soil seed changes the field");
    assert!(scale_differs, "a new soil scale changes the field");
    assert_eq!(field.response(50.0, 50.0), field.response(50.0, 50.0));
}

#[test]
fn image_maps_drive_the_field_and_missing_maps_fall_back() {
    let dir = tempfile::tempdir().expect("temp dir");
    let depth = dir.path().join("depth.png");
    let quality = dir.path().join("quality.png");
    let water = dir.path().join("water.png");
    half_map(&depth, false);
    half_map(&quality, false);
    // Black is a shallow, wet water table; white is a deep, dry one.
    half_map(&water, true);
    let soil = SoilWater {
        on: true,
        depth_min: 0.05,
        depth_max: 1.8,
        quality_min: 0.2,
        quality_max: 0.9,
        water_min: 0.35,
        water_max: 2.4,
        depth_map: depth.to_string_lossy().into_owned(),
        quality_map: quality.to_string_lossy().into_owned(),
        water_map: water.to_string_lossy().into_owned(),
        ..SoilWater::default()
    };
    let field = SoilField::from_forest(&field_forest(soil.clone()));
    let left = field.sample(-8.0, 0.0);
    let right = field.sample(8.0, 0.0);
    assert!(
        (left.depth - 0.05).abs() < 0.01,
        "left is shallow: {left:?}"
    );
    assert!((left.quality - 0.2).abs() < 0.01, "left is poor: {left:?}");
    assert!(
        (left.water_table - 2.4).abs() < 0.01,
        "left is dry: {left:?}"
    );
    assert!(field.response(-8.0, 0.0).stopped);
    assert!(
        (right.depth - 1.8).abs() <= 0.01,
        "right is deep: {right:?}"
    );
    assert!(
        (right.quality - 0.9).abs() <= 0.01,
        "right is rich: {right:?}"
    );
    assert!(
        (right.water_table - 0.35).abs() <= 0.01,
        "right is wet: {right:?}"
    );
    let healthy = field.response(8.0, 0.0);
    assert!(!healthy.stopped);
    assert!(healthy.speed > 0.85);
    assert!(healthy.height > 0.9);
    assert!(healthy.leaf > 0.9);
    assert!(field.preview_value(-8.0, 0.0, SoilPreview::Depth) < 0.1);
    assert!(field.preview_value(8.0, 0.0, SoilPreview::Depth) > 0.9);
    assert!(field.preview_value(-8.0, 0.0, SoilPreview::Water) < 0.1);
    assert!(field.preview_value(8.0, 0.0, SoilPreview::Water) > 0.9);

    // A missing image path falls back to the seeded procedural field.
    let fallback = SoilField::from_forest(&field_forest(SoilWater {
        on: true,
        depth_map: dir
            .path()
            .join("missing.png")
            .to_string_lossy()
            .into_owned(),
        ..SoilWater::default()
    }));
    let sample = fallback.sample(2.0, 1.0);
    assert!(sample.depth >= 0.25 && sample.depth <= 1.8);
}

#[test]
fn shallow_ground_makes_smaller_trees_with_thinner_leaves() {
    let dir = tempfile::tempdir().expect("temp dir");
    let depth = dir.path().join("depth.png");
    let quality = dir.path().join("quality.png");
    let water = dir.path().join("water.png");
    half_map(&depth, false);
    half_map(&quality, false);
    half_map(&water, true);
    let soil = SoilWater {
        on: true,
        depth_min: 0.05,
        depth_max: 1.8,
        quality_min: 0.2,
        quality_max: 1.0,
        water_min: 0.35,
        water_max: 2.4,
        depth_map: depth.to_string_lossy().into_owned(),
        quality_map: quality.to_string_lossy().into_owned(),
        water_map: water.to_string_lossy().into_owned(),
        ..SoilWater::default()
    };
    let mut forest = field_forest(soil);
    // Hold the stage fixed so the leaf comparison sees the soil thinning alone;
    // the age-driven slowdown is covered by the growth_speed check below.
    forest.age = None;
    forest.stage = grove::tree::growth::GrowthStage::Mature;
    forest.stage_blend = 0.0;
    let mut off = forest.clone();
    off.soil.on = false;
    let params = oak_params();
    let scene = ForestScene::build_export(&params, &forest, 1.0);
    let plain = ForestScene::build_export(&params, &off, 1.0);
    assert_eq!(scene.len(), plain.len());
    let mut stopped = 0usize;
    let mut checked = 0usize;
    let mut healthy = 0usize;
    for tree in &scene.trees {
        let x = tree.instance.position[0];
        let old = plain
            .trees
            .iter()
            .find(|other| other.instance.index == tree.instance.index)
            .expect("same tree index in the plain stand");
        if x < -1.0 {
            stopped += 1;
            assert!(tree.instance.soil_height <= 0.31);
            assert!(tree.instance.soil_leaf <= 0.26);
            let old_height = old.mesh.bounds.size().y;
            let new_height = tree.mesh.bounds.size().y;
            assert!(
                new_height < old_height * 0.45,
                "shallow ground lowers the tree ({new_height} vs {old_height})"
            );
            assert!(
                tree.mesh.leaves.indices.len() < old.mesh.leaves.indices.len() / 2,
                "shallow ground thins the leaves ({} vs {})",
                tree.mesh.leaves.indices.len(),
                old.mesh.leaves.indices.len()
            );
            assert!(tree.growth_speed < 0.2, "shallow ground slows growth");
            checked += 1;
        } else if x > 4.0 {
            assert!(
                tree.instance.soil_height > 0.9,
                "x={x} height {}",
                tree.instance.soil_height
            );
            assert!(tree.instance.soil_leaf > 0.9);
            assert!(
                tree.mesh.leaves.indices.len() <= old.mesh.leaves.indices.len()
                    && tree.mesh.leaves.indices.len() * 100 >= old.mesh.leaves.indices.len() * 75,
                "deep rich ground keeps most of its leaves ({} vs {})",
                tree.mesh.leaves.indices.len(),
                old.mesh.leaves.indices.len()
            );
            healthy += 1;
        }
    }
    assert!(stopped >= 4, "the shallow half stops trees (got {stopped})");
    assert!(checked >= 4);
    assert!(
        healthy >= 2,
        "the deep half keeps full trees (got {healthy})"
    );
    // The stand has both sizes, so it is stable for the same seed and maps.
    let again = ForestScene::build_export(&params, &forest, 1.0);
    assert_eq!(scene.trees[0].mesh.bounds, again.trees[0].mesh.bounds);
}

#[test]
fn soil_reaches_preview_glb_billboards_and_forest_json() {
    let soil = SoilWater {
        on: true,
        seed: 41,
        scale: 14.0,
        depth_min: 0.1,
        depth_max: 1.8,
        quality_min: 0.2,
        quality_max: 0.9,
        water_min: 0.3,
        water_max: 2.2,
        ..SoilWater::default()
    };
    let forest = field_forest(soil);
    let mut off = forest.clone();
    off.soil.on = false;
    let params = oak_params();
    let scene = ForestScene::build_export(&params, &forest, 1.0);
    let plain = ForestScene::build_export(&params, &off, 1.0);
    assert!(
        scene
            .trees
            .iter()
            .any(|tree| tree.instance.soil_height < 0.95 || tree.instance.soil_leaf < 0.95),
        "some trees feel the soil field"
    );

    // Software preview differs from the plain stand.
    let materials = Materials::default();
    let mut mesh_a = grove::tree::mesh::TreeMesh::default();
    scene.compose_still(&mut mesh_a);
    let mut mesh_b = grove::tree::mesh::TreeMesh::default();
    plain.compose_still(&mut mesh_b);
    let image_a =
        grove::preview::render_tree_materials(&mesh_a, &materials, 160, 120, mesh_a.bounds);
    let image_b =
        grove::preview::render_tree_materials(&mesh_b, &materials, 160, 120, mesh_b.bounds);
    assert!(
        image_a.as_raw() != image_b.as_raw(),
        "software preview shows the soil-shaped stand"
    );

    // GLB carries the real, reshaped geometry.
    let (doc_a, bin_a) =
        forest_export::build_forest_gltf(&scene.trees, &materials).expect("soil GLB");
    let (doc_b, bin_b) =
        forest_export::build_forest_gltf(&plain.trees, &materials).expect("plain GLB");
    assert!(doc_a != doc_b && bin_a != bin_b, "GLB differs with soil on");

    // forest.json writes the root soil settings and every tree's soil values.
    let json = forest_export::forest_json_text_with(&forest, &scene.trees).expect("forest json");
    let value: serde_json::Value = serde_json::from_str(&json).expect("valid json");
    assert_eq!(value["soil"]["on"], serde_json::json!(true));
    assert_eq!(value["soil"]["seed"], serde_json::json!(41));
    let entries = value["trees"].as_array().expect("trees");
    assert_eq!(entries.len(), scene.len());
    for entry in entries {
        let soil = entry["soil"].as_object().expect("every tree has soil");
        for key in [
            "depth",
            "quality",
            "water_table",
            "growth_speed",
            "height_factor",
            "leaf_density",
        ] {
            assert!(soil.get(key).is_some(), "tree soil has {key}");
        }
        assert!(soil["depth"].as_f64().unwrap() >= 0.1);
        assert!((0.24..=1.0).contains(&soil["leaf_density"].as_f64().unwrap()));
    }
    // Plain forest.json keeps the old shape: no per-tree soil values.
    let plain_json = forest_export::forest_json_text_with(&off, &plain.trees).expect("plain json");
    let plain_value: serde_json::Value = serde_json::from_str(&plain_json).expect("plain json");
    assert!(plain_value.get("soil").is_none());
    assert!(plain_value["trees"][0].get("soil").is_none());

    // Billboards: a far camera drops trees to billboard cards and still carries
    // the same soil factors on every instance.
    let far = ForestCamera::new(glam::Vec3::new(0.0, 900.0, 1800.0), 50.0, &params, 3);
    let far_scene = ForestScene::build(&params, &forest, 1.0, &far, None);
    assert!(far_scene.counts.billboards > 0);
    for tree in &far_scene.trees {
        let sample = SoilField::from_forest(&forest)
            .response(tree.instance.position[0], tree.instance.position[1]);
        assert!((tree.instance.soil_height - sample.height).abs() < 1e-4);
        assert!((tree.instance.soil_leaf - sample.leaf).abs() < 1e-4);
    }
}

#[test]
fn roots_follow_the_terrain_with_soil_on() {
    let mut params = oak_params();
    params.roots.on = true;
    let forest = ForestParams {
        count: 12,
        width: 30.0,
        depth: 20.0,
        ground: GroundKind::Heightfield,
        hill_height: 6.0,
        hill_scale: 22.0,
        spacing: 1.0,
        age: Some(40.0),
        soil: SoilWater {
            on: true,
            seed: 41,
            scale: 16.0,
            depth_min: 0.1,
            depth_max: 1.8,
            ..SoilWater::default()
        },
        ..ForestParams::default()
    }
    .clamped();
    let scene = ForestScene::build_export(&params, &forest, 1.0);
    assert!(scene.len() >= 8);
    let heights: Vec<f32> = scene
        .trees
        .iter()
        .map(|tree| tree.instance.ground_height)
        .collect();
    assert!(
        heights.iter().any(|h| h.abs() > 0.05),
        "the heightfield lifts trees off zero"
    );
    for tree in &scene.trees {
        assert!(!tree.mesh.roots.is_empty(), "roots stay on with soil on");
        assert!(
            tree.mesh.roots.positions.iter().any(|p| p[1] < -0.05),
            "roots still reach below the trunk base"
        );
        let expected = forest.height_at(tree.instance.position[0], tree.instance.position[1]);
        assert!(
            (tree.instance.ground_height - expected).abs() < 1e-3,
            "the tree still sits on the terrain"
        );
    }
}

#[test]
fn scene_round_trip_keeps_the_soil_settings() {
    let soil = SoilWater {
        on: true,
        seed: 99,
        scale: 44.0,
        depth_min: 0.15,
        depth_max: 2.2,
        quality_min: 0.3,
        quality_max: 0.85,
        water_min: 0.5,
        water_max: 1.9,
        depth_map: "maps/depth.png".into(),
        quality_map: "maps/quality.png".into(),
        water_map: "maps/water.png".into(),
        preview: SoilPreview::Water,
    };
    let mut scene = SceneFile::new(
        oak_params(),
        Materials::default(),
        grove::model::Wind::default(),
        2,
        1.0,
    );
    scene.mode = grove::tree::forest::SceneMode::Forest;
    scene.forest = field_forest(soil.clone());
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("scene.json");
    grove::scene::save_scene(&path, &scene).expect("save scene");
    let loaded = grove::scene::load_scene(&path).expect("load scene");
    assert_eq!(loaded.forest.soil, soil);
    assert_eq!(loaded.forest.soil.seed, 99);
    assert_eq!(loaded.forest.soil.preview, SoilPreview::Water);
    assert!(loaded.forest.soil.on);

    // A saved forest without a soil block loads with soil off.
    let mut plain = serde_json::to_value(&scene).expect("scene json");
    let object = plain.as_object_mut().expect("scene object");
    if let Some(forest) = object
        .get_mut("forest")
        .and_then(|value| value.as_object_mut())
    {
        forest.remove("soil");
    }
    let from_json = SceneFile::from_json(&serde_json::to_string(&plain).expect("text"))
        .expect("scene from json");
    assert!(!from_json.forest.soil.on);
    assert!(from_json.forest.soil.is_default());
}

#[test]
fn cli_and_mcp_accept_snake_case_soil_flags() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene_path = dir.path().join("scene.json");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "new",
            "--out",
            scene_path.to_str().expect("path"),
            "--preset",
            "oak",
            "--forest",
            "--forest-count",
            "16",
            "--forest-width",
            "20",
            "--forest-depth",
            "20",
            "--forest-spacing",
            "0.8",
            "--forest-seed",
            "19",
            "--soil",
            "on",
            "--soil-seed",
            "77",
            "--soil-scale",
            "36",
            "--soil-depth-min",
            "0.12",
            "--soil-depth-max",
            "1.6",
            "--soil-quality-min",
            "0.3",
            "--soil-quality-max",
            "0.8",
            "--soil-water-min",
            "0.4",
            "--soil-water-max",
            "2.1",
            "--soil-depth-map",
            "maps/depth.png",
            "--soil-quality-map",
            "maps/quality.png",
            "--soil-water-map",
            "maps/water.png",
        ])
        .output()
        .expect("run grove new");
    assert!(
        output.status.success(),
        "grove new failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let scene: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&scene_path).expect("read scene"))
            .expect("scene json");
    assert_eq!(scene["mode"], serde_json::json!("forest"));
    let soil = &scene["forest"]["soil"];
    assert_eq!(soil["on"], serde_json::json!(true));
    assert_eq!(soil["seed"], serde_json::json!(77));
    assert!((soil["scale"].as_f64().unwrap() - 36.0).abs() < 1e-4);
    assert!((soil["depth_min"].as_f64().unwrap() - 0.12).abs() < 1e-4);
    assert!((soil["depth_max"].as_f64().unwrap() - 1.6).abs() < 1e-4);
    assert!((soil["quality_min"].as_f64().unwrap() - 0.3).abs() < 1e-4);
    assert!((soil["quality_max"].as_f64().unwrap() - 0.8).abs() < 1e-4);
    assert!((soil["water_min"].as_f64().unwrap() - 0.4).abs() < 1e-4);
    assert!((soil["water_max"].as_f64().unwrap() - 2.1).abs() < 1e-4);
    assert_eq!(soil["depth_map"], serde_json::json!("maps/depth.png"));
    assert_eq!(soil["quality_map"], serde_json::json!("maps/quality.png"));
    assert_eq!(soil["water_map"], serde_json::json!("maps/water.png"));

    // An unknown soil option is rejected.
    let bad = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(["new", "--preset", "oak", "--forest", "--soil-bogus", "1"])
        .output()
        .expect("run grove new");
    assert!(!bad.status.success());

    // MCP: new_tree with forest and snake_case soil flags, then export.
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let glb = dir.path().join("mcp_soil.glb");
    let mut child = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
    let mut send = |message: serde_json::Value| {
        writeln!(stdin, "{}", serde_json::to_string(&message).expect("json")).expect("write");
        stdin.flush().expect("flush");
    };
    let mut read = || {
        let mut line = String::new();
        stdout.read_line(&mut line).expect("read");
        serde_json::from_str::<serde_json::Value>(&line).expect("response json")
    };
    let call_tool = |send: &mut dyn FnMut(serde_json::Value),
                     read: &mut dyn FnMut() -> serde_json::Value,
                     id: u64,
                     name: &str,
                     arguments: serde_json::Value|
     -> String {
        send(serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        }));
        let response = read();
        let result = &response["result"];
        assert_eq!(result["isError"], false, "tool {name} failed: {result}");
        result["content"][0]["text"]
            .as_str()
            .unwrap_or("")
            .to_owned()
    };
    send(serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }
    }));
    let _ = read();
    send(serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    let created = call_tool(
        &mut send,
        &mut read,
        2,
        "new_tree",
        serde_json::json!({
            "preset": "oak",
            "forest": true,
            "forest_count": 16,
            "forest_width": 20.0,
            "forest_depth": 20.0,
            "forest_spacing": 0.8,
            "forest_seed": 19,
            "soil": true,
            "soil_seed": 77,
            "soil_scale": 36.0,
            "soil_depth_min": 0.12,
            "soil_depth_max": 1.6,
            "soil_quality_min": 0.3,
            "soil_quality_max": 0.8,
            "soil_water_min": 0.4,
            "soil_water_max": 2.1
        }),
    );
    assert!(created.contains("forest"), "new_tree reply: {created}");
    let exported = call_tool(
        &mut send,
        &mut read,
        3,
        "export",
        serde_json::json!({ "format": "glb", "out": glb.to_str().expect("path") }),
    );
    assert!(!exported.is_empty());
    drop(stdin);
    let _ = child.wait();
    let json_path = dir.path().join("mcp_soil.json");
    if json_path.exists() {
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&json_path).expect("read forest json"))
                .expect("forest json");
        assert_eq!(json["soil"]["on"], serde_json::json!(true));
        assert_eq!(json["soil"]["seed"], serde_json::json!(77));
        assert!(
            json["trees"]
                .as_array()
                .expect("trees")
                .iter()
                .all(|tree| tree.get("soil").is_some())
        );
    }
}
