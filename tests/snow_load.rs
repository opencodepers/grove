//! Snow load: snow gathers on upward-facing leaf cards and branches, bends
//! them down proportional to the season's snow amount times the load slider,
//! droops and thins heavy crowns, and reaches the viewport, software preview,
//! billboards, glTF/GLB extras and OBJ. Zero in summer and at season amount 0.

use grove::export::forest as forest_export;
use grove::model::Materials;
use grove::scene::SceneFile;
use grove::tree::forest::{ForestCamera, ForestParams, ForestScene};
use grove::tree::generator;
use grove::tree::season::{Season, seasonal_params};
use grove::tree::snow::SnowLoad;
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

fn winter_scene(snow: SnowLoad, amount: f32) -> SceneFile {
    let mut params = oak_params();
    params.snow = snow;
    let mut scene = SceneFile::new(
        params,
        Materials::default(),
        grove::model::Wind::default(),
        2,
        1.0,
    );
    scene.season = Season::Winter;
    scene.season_amount = amount;
    scene
}

fn snow_smoke() -> serde_json::Value {
    serde_json::from_str(&grove::tree::snow::smoke_report()).expect("snow smoke json")
}

#[test]
fn snow_is_off_by_default_and_weight_is_zero_in_summer_and_at_amount_zero() {
    let params = oak_params();
    assert!(!params.snow.on);
    assert!(params.snow.is_default());
    assert_eq!(params.snow_weight, 0.0);
    let json = serde_json::to_value(&params).expect("params json");
    assert!(
        json.get("snow").is_none(),
        "default snow settings stay out of saved plants"
    );
    // An old scene without any snow fields loads with the load off.
    let mut old = json.clone();
    old.as_object_mut().expect("object").remove("snow");
    let loaded: grove::model::TreeParams = serde_json::from_value(old).expect("old scene");
    assert!(!loaded.snow.on);
    assert_eq!(loaded.snow_weight, 0.0);

    let load = SnowLoad {
        on: true,
        load: 0.8,
    };
    let summer = seasonal_params(&oak_params_with(load), Season::Summer, 1.0);
    assert_eq!(summer.snow_weight, 0.0, "summer has no snow load");
    let zero = seasonal_params(&oak_params_with(load), Season::Winter, 0.0);
    assert_eq!(zero.snow_weight, 0.0, "season amount 0 has no snow load");
    let spring = seasonal_params(&oak_params_with(load), Season::Spring, 1.0);
    assert_eq!(spring.snow_weight, 0.0);
    let winter = seasonal_params(&oak_params_with(load), Season::Winter, 1.0);
    let expected = Season::Winter.look().snow * 0.8;
    assert!((winter.snow_weight - expected).abs() < 1e-6);
    let off = seasonal_params(
        &oak_params_with(SnowLoad {
            on: false,
            load: 0.8,
        }),
        Season::Winter,
        1.0,
    );
    assert_eq!(off.snow_weight, 0.0);
    // Half the season blend gives half the weight.
    let half = seasonal_params(&oak_params_with(load), Season::Winter, 0.5);
    assert!((half.snow_weight - expected * 0.5).abs() < 1e-5);
}

fn oak_params_with(snow: SnowLoad) -> grove::model::TreeParams {
    let mut params = oak_params();
    params.snow = snow;
    params
}

#[test]
fn winter_snow_bends_bark_and_leaves_down_and_thins_the_outer_crown() {
    let light = seasonal_params(
        &oak_params_with(SnowLoad {
            on: true,
            load: 0.4,
        }),
        Season::Winter,
        1.0,
    );
    let heavy = seasonal_params(
        &oak_params_with(SnowLoad {
            on: true,
            load: 1.0,
        }),
        Season::Winter,
        1.0,
    );
    let off = seasonal_params(
        &oak_params_with(SnowLoad {
            on: false,
            load: 1.0,
        }),
        Season::Winter,
        1.0,
    );
    let plain = generator::generate_level(&off, 0, 1.0);
    let bent = generator::generate_level(&light, 0, 1.0);
    let loaded = generator::generate_level(&heavy, 0, 1.0);
    // The full-tree entry point (CLI preview and tree_for) agrees with the
    // level builder, so snow reaches both paths.
    let grown = generator::generate_grown(&heavy, 1.0);
    assert_eq!(grown.bounds, loaded.bounds);
    assert_eq!(grown.leaves.indices, loaded.leaves.indices);
    // Deterministic: the same input gives the same geometry.
    let again = generator::generate_level(&heavy, 0, 1.0);
    assert_eq!(loaded.bounds, again.bounds);
    assert_eq!(loaded.leaves.indices, again.leaves.indices);

    // The crown droops: lower top, and more so at the heavier load.
    let top = |mesh: &grove::tree::mesh::TreeMesh| {
        mesh.bark
            .positions
            .iter()
            .chain(mesh.leaves.positions.iter())
            .map(|p| p[1])
            .fold(f32::MIN, f32::max)
    };
    let plain_top = top(&plain);
    let bent_top = top(&bent);
    let loaded_top = top(&loaded);
    assert!(
        bent_top < plain_top - 0.05,
        "moderate snow lowers the crown ({bent_top} vs {plain_top})"
    );
    assert!(
        loaded_top < bent_top - 0.05,
        "heavy snow lowers it further ({loaded_top} vs {bent_top})"
    );
    // Real branch geometry moves, not a tint: bark vertices differ, the base
    // stays put and the roots are untouched, and bounds follow.
    let mut bark_differs = 0usize;
    for (a, b) in plain
        .bark
        .positions
        .iter()
        .zip(loaded.bark.positions.iter())
    {
        if (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs() > 1e-4 {
            bark_differs += 1;
        }
    }
    assert!(
        bark_differs > plain.bark.positions.len() / 4,
        "snow bends the branches ({bark_differs} moved)"
    );
    assert_eq!(plain.roots.positions, loaded.roots.positions);
    let base = plain
        .bark
        .positions
        .iter()
        .enumerate()
        .min_by(|a, b| a.1[1].total_cmp(&b.1[1]))
        .map(|(index, _)| index)
        .expect("bark has a base vertex");
    assert_eq!(plain.bark.positions[base], loaded.bark.positions[base]);
    assert!(loaded.bounds.max.y < plain.bounds.max.y);
    assert!(loaded.bounds.min.y >= plain.bounds.min.y - 1e-4);
    // Modest snow does not thin the leaves; heavy snow thins the outer crown.
    assert_eq!(plain.leaves.indices.len(), bent.leaves.indices.len());
    assert!(
        loaded.leaves.indices.len() < plain.leaves.indices.len(),
        "heavy snow thins the outer leaves ({} vs {})",
        loaded.leaves.indices.len(),
        plain.leaves.indices.len()
    );
    assert!(
        loaded.leaves.indices.len() > plain.leaves.indices.len() / 3,
        "a heavy crown keeps most of its leaves"
    );
    // Every remaining leaf is drawn from real triangles.
    assert_eq!(loaded.leaves.indices.len() % 3, 0);
    assert!(
        loaded
            .leaves
            .indices
            .iter()
            .all(|i| (*i as usize) < loaded.leaves.positions.len())
    );

    // Summer with snow on produces exactly the old summer tree.
    let summer_on = seasonal_params(
        &oak_params_with(SnowLoad {
            on: true,
            load: 1.0,
        }),
        Season::Summer,
        1.0,
    );
    let summer_off = oak_params();
    let a = generator::generate_level(&summer_on, 0, 1.0);
    let b = generator::generate_level(&summer_off, 0, 1.0);
    assert_eq!(a.bounds, b.bounds);
    assert_eq!(a.leaves.indices, b.leaves.indices);
    assert_eq!(a.bark.positions, b.bark.positions);
}

#[test]
fn snow_reaches_software_preview_billboards_and_vertex_colours() {
    let on = winter_scene(
        SnowLoad {
            on: true,
            load: 0.8,
        },
        1.0,
    );
    let off = winter_scene(
        SnowLoad {
            on: false,
            load: 0.8,
        },
        1.0,
    );
    let params_on = on.effective_params();
    let params_off = off.effective_params();
    assert!(params_on.snow_weight > 0.0);
    assert_eq!(params_off.snow_weight, 0.0);
    let loaded = generator::generate_level(&params_on, 0, 1.0);
    let plain = generator::generate_level(&params_off, 0, 1.0);

    // Software preview sees the bent, thinned mesh.
    let materials = on.seasonal_materials();
    let image_a =
        grove::preview::render_tree_materials(&loaded, &materials, 160, 120, plain.bounds);
    let image_b = grove::preview::render_tree_materials(&plain, &materials, 160, 120, plain.bounds);
    let changed = image_a
        .as_raw()
        .chunks_exact(3)
        .zip(image_b.as_raw().chunks_exact(3))
        .filter(|(a, b)| a != b)
        .count();
    assert!(changed > 150, "software preview changed ({changed} pixels)");

    // Billboards bake from the loaded mesh: lower world height and a
    // different texture than the plain winter tree.
    let plain_materials = off.seasonal_materials();
    let billboard_on = grove::billboard::bake_with(&loaded, &materials, 4).expect("snow billboard");
    let billboard_off =
        grove::billboard::bake_with(&plain, &plain_materials, 4).expect("plain billboard");
    assert!(
        billboard_on.world_height < billboard_off.world_height - 0.05,
        "billboard follows the drooped crown ({} vs {})",
        billboard_on.world_height,
        billboard_off.world_height
    );
    assert!(billboard_on.texture.as_raw() != billboard_off.texture.as_raw());
    assert!(billboard_on.bounds().max.y < billboard_off.bounds().max.y);

    // The forest billboard path uses the same baked billboard for far trees.
    let mut forest = ForestParams {
        count: 24,
        width: 28.0,
        depth: 16.0,
        seed: 41,
        spacing: 0.8,
        age: Some(40.0),
        lifespan: 80.0,
        growth_rate: 1.0,
        ..ForestParams::default()
    }
    .clamped();
    forest.season = Season::Winter;
    forest.season_amount = 1.0;
    let mut forest_on = params_on.clone();
    forest_on.snow = SnowLoad {
        on: true,
        load: 0.8,
    };
    let mut forest_off = forest_on.clone();
    forest_off.snow.on = false;
    let far = ForestCamera::new(glam::Vec3::new(0.0, 900.0, 1800.0), 50.0, &forest_on, 3);
    let far_scene = ForestScene::build(&forest_on, &forest, 1.0, &far, Some(&billboard_on));
    let far_plain = ForestScene::build(&forest_off, &forest, 1.0, &far, Some(&billboard_off));
    assert!(far_scene.counts.billboards > 0);
    assert_eq!(far_scene.counts.billboards, far_plain.counts.billboards);
    // The live forest stand also builds snow geometry on its loaded trees.
    let near = ForestScene::build_export(&forest_on, &forest, 1.0);
    let near_plain = ForestScene::build_export(&forest_off, &forest, 1.0);
    assert_eq!(near.len(), near_plain.len());
    assert!(
        near.trees[0].mesh.bounds.max.y < near_plain.trees[0].mesh.bounds.max.y,
        "forest trees carry the snow droop"
    );
    assert!(near.trees[0].materials.snow_weight > 0.0);
    assert_eq!(near_plain.trees[0].materials.snow_weight, 0.0);
}

#[test]
fn snow_weight_reaches_glb_extras_snow_material_and_obj_comment() {
    let on = winter_scene(
        SnowLoad {
            on: true,
            load: 0.8,
        },
        1.0,
    );
    let off = winter_scene(
        SnowLoad {
            on: false,
            load: 0.8,
        },
        1.0,
    );
    let weight = on.snow_weight();
    assert!(weight > 0.5);
    let materials_on = on.seasonal_materials();
    assert!((materials_on.snow_weight - weight).abs() < 1e-5);
    let materials_off = off.seasonal_materials();
    assert_eq!(materials_off.snow_weight, 0.0);
    let loaded = generator::generate_level(&on.effective_params(), 0, 1.0);
    let plain = generator::generate_level(&off.effective_params(), 0, 1.0);

    // glTF/GLB: real geometry, a snow material and extras.grove.snow_weight.
    let (doc_on, bin_on) =
        grove::export::gltf::build_gltf(&loaded, &materials_on, None, "Oak").expect("snow glb");
    let (doc_off, bin_off) =
        grove::export::gltf::build_gltf(&plain, &materials_off, None, "Oak").expect("plain glb");
    let reported = doc_on["extras"]["grove"]["snow_weight"]
        .as_f64()
        .expect("snow weight in GLB extras");
    assert!((reported - weight as f64).abs() < 1e-4);
    assert!(doc_off["extras"]["grove"]["snow_weight"].is_null());
    let names: Vec<&str> = doc_on["materials"]
        .as_array()
        .expect("materials")
        .iter()
        .filter_map(|m| m["name"].as_str())
        .collect();
    assert!(
        names.iter().any(|name| *name == "snow"),
        "snow material exists: {names:?}"
    );
    assert!(!names.iter().any(|name| *name == "snow_plain"));
    let bark_on = doc_on["materials"]
        .as_array()
        .expect("materials")
        .iter()
        .find(|m| m["name"].as_str() == Some("bark"))
        .expect("bark material");
    assert!(
        (bark_on["extras"]["grove"]["snow_weight"]
            .as_f64()
            .expect("bark snow weight")
            - weight as f64)
            .abs()
            < 1e-4
    );
    assert!(bin_on != bin_off, "GLB geometry differs with snow load");
    let json_on = serde_json::to_string(&doc_on).expect("json");
    assert!(!json_on.is_empty());

    // OBJ: the comment states the snow weight, and the snow material is used.
    let obj = grove::export::obj::obj_text_scene_with_snow_load(
        &loaded,
        None,
        "Oak.mtl",
        materials_on.snow,
        materials_on.snow_weight,
    );
    assert!(
        obj.contains(&format!("# grove_snow_weight {weight:.5}")),
        "OBJ comment carries the snow weight"
    );
    assert!(obj.contains("usemtl Snow"));
    let obj_plain =
        grove::export::obj::obj_text_scene_with_snow(&plain, None, "Oak.mtl", materials_off.snow);
    assert!(!obj_plain.contains("# grove_snow_weight"));
    let mtl = grove::export::obj::mtl_text_with_snow(&materials_on, None, None, materials_on.snow);
    assert!(mtl.contains("newmtl Snow"));

    // Forest GLB and OBJ state the highest snow weight in the stand.
    let mut forest = ForestParams {
        count: 12,
        width: 20.0,
        depth: 12.0,
        seed: 5,
        age: Some(40.0),
        ..ForestParams::default()
    }
    .clamped();
    forest.season = Season::Winter;
    forest.season_amount = 1.0;
    let mut params = on.params.clone();
    params.snow = SnowLoad {
        on: true,
        load: 0.8,
    };
    let scene = ForestScene::build_export(&params, &forest, 1.0);
    let (forest_doc, _) =
        forest_export::build_forest_gltf(&scene.trees, &Materials::default()).expect("forest glb");
    let forest_weight = forest_doc["extras"]["grove"]["snow_weight"]
        .as_f64()
        .expect("forest extras snow weight");
    assert!(forest_weight > 0.3, "forest GLB carries the snow weight");
    let forest_obj = forest_export::forest_obj_text(&scene.trees, "forest.mtl");
    assert!(forest_obj.contains("# grove_snow_weight "));
}

#[test]
fn scene_round_trip_keeps_snow_load_and_the_season_steps_the_weight() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("snow.scene.json");
    let scene = winter_scene(
        SnowLoad {
            on: true,
            load: 0.75,
        },
        1.0,
    );
    grove::scene::save_scene(&path, &scene).expect("save scene");
    let loaded = grove::scene::load_scene(&path).expect("load scene");
    assert_eq!(
        loaded.params.snow,
        SnowLoad {
            on: true,
            load: 0.75
        }
    );
    assert_eq!(loaded.snow_weight(), scene.snow_weight());
    let applied = loaded.season_applied();
    assert!((applied.params.snow_weight - scene.snow_weight()).abs() < 1e-5);
    assert!((applied.materials.snow_weight - scene.snow_weight()).abs() < 1e-5);
    assert!((loaded.seasonal_params().snow_weight - scene.snow_weight()).abs() < 1e-5);
    // An off-load scene saves without the snow block and loads off.
    let off = winter_scene(SnowLoad::default(), 1.0);
    let json = serde_json::to_value(&off).expect("off json");
    assert!(json["params"].get("snow").is_none());
    let text = serde_json::to_string(&json).expect("text");
    let back: SceneFile = serde_json::from_str(&text).expect("back");
    assert!(!back.params.snow.on);
    // Switching the scene season to summer zeroes the weight.
    let mut summer = loaded.clone();
    summer.season = Season::Summer;
    assert_eq!(summer.snow_weight(), 0.0);
    assert_eq!(summer.seasonal_params().snow_weight, 0.0);
    assert_eq!(summer.seasonal_materials().snow_weight, 0.0);
}

#[test]
fn ui_render_snow_option_changes_the_image() {
    use grove::theme::ThemeMode;
    use grove::ui_render::{self, RenderOptions};
    if std::env::var_os("GROVE_SKIP_GPU_TESTS").is_some() {
        return;
    }
    let base = RenderOptions {
        width: 960,
        height: 600,
        preset: "oak".to_owned(),
        theme: ThemeMode::Light,
        season: Some(Season::Winter),
        season_amount: Some(1.0),
        camera_target: Some([0.0, 4.0, 0.0]),
        camera_distance: Some(13.0),
        ..RenderOptions::default()
    };
    let off = ui_render::render(&RenderOptions {
        snow: Some(SnowLoad {
            on: false,
            load: 1.0,
        }),
        ..base.clone()
    });
    let on = ui_render::render(&RenderOptions {
        snow: Some(SnowLoad {
            on: true,
            load: 1.0,
        }),
        ..base
    });
    let (off, on) = match (off, on) {
        (Ok(a), Ok(b)) => (a, b),
        _ => return,
    };
    assert!(
        off.image.as_raw() != on.image.as_raw(),
        "snow load changes the rendered viewport"
    );
}

#[test]
fn cli_and_mcp_accept_snow_flags_and_the_viewport_matches() {
    let dir = tempfile::tempdir().expect("temp dir");
    // CLI new: snow on without a season selects winter and saves the load.
    let scene_path = dir.path().join("snow.json");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "new",
            "--preset",
            "oak",
            "--snow",
            "on",
            "--snow-load",
            "0.8",
            "--out",
            scene_path.to_str().expect("path"),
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
    assert_eq!(scene["season"], serde_json::json!("Winter"));
    assert_eq!(scene["params"]["snow"]["on"], serde_json::json!(true));
    assert!((scene["params"]["snow"]["load"].as_f64().unwrap() - 0.8).abs() < 1e-5);

    // CLI export: the GLB states the snow weight and carries the snow material.
    let glb = dir.path().join("snow.glb");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "export",
            "--preset",
            "oak",
            "--format",
            "glb",
            "--season",
            "winter",
            "--snow",
            "on",
            "--snow-load",
            "0.8",
            "--out",
            glb.to_str().expect("path"),
        ])
        .output()
        .expect("run grove export");
    assert!(
        output.status.success(),
        "grove export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let bytes = std::fs::read(&glb).expect("read glb");
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().expect("len")) as usize;
    let doc: serde_json::Value =
        serde_json::from_slice(&bytes[20..20 + json_len]).expect("glb json");
    let weight = doc["extras"]["grove"]["snow_weight"]
        .as_f64()
        .expect("snow weight in exported GLB");
    assert!(
        (weight - Season::Winter.look().snow as f64 * 0.8).abs() < 1e-3,
        "exported snow weight {weight}"
    );

    // An explicit summer export with snow on has no snow weight.
    let summer_glb = dir.path().join("summer.glb");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "export",
            "--preset",
            "oak",
            "--format",
            "glb",
            "--season",
            "summer",
            "--snow",
            "on",
            "--snow-load",
            "0.8",
            "--out",
            summer_glb.to_str().expect("path"),
        ])
        .output()
        .expect("run grove export");
    assert!(output.status.success());
    let bytes = std::fs::read(&summer_glb).expect("read glb");
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().expect("len")) as usize;
    let doc: serde_json::Value =
        serde_json::from_slice(&bytes[20..20 + json_len]).expect("glb json");
    assert!(doc["extras"]["grove"]["snow_weight"].is_null());

    // Unknown snow options and out-of-range load are rejected.
    for args in [
        vec!["new", "--preset", "oak", "--snow-bogus", "1"],
        vec!["new", "--preset", "oak", "--snow-load", "2"],
    ] {
        let bad = Command::new(env!("CARGO_BIN_EXE_grove"))
            .args(args)
            .output()
            .expect("run grove new");
        assert!(!bad.status.success());
    }

    // MCP: new_tree with snake_case snow flags, then export a GLB.
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let mcp_glb = dir.path().join("mcp_snow.glb");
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
            "season": "winter",
            "snow": true,
            "snow_load": 0.9
        }),
    );
    assert!(
        created.contains("oak") || created.contains("tree"),
        "new_tree reply: {created}"
    );
    let exported = call_tool(
        &mut send,
        &mut read,
        3,
        "export",
        serde_json::json!({ "format": "glb", "out": mcp_glb.to_str().expect("path") }),
    );
    assert!(!exported.is_empty());
    drop(stdin);
    let _ = child.wait();
    let bytes = std::fs::read(&mcp_glb).expect("read mcp glb");
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().expect("len")) as usize;
    let doc: serde_json::Value =
        serde_json::from_slice(&bytes[20..20 + json_len]).expect("glb json");
    let weight = doc["extras"]["grove"]["snow_weight"]
        .as_f64()
        .expect("snow weight in MCP GLB");
    assert!(
        (weight - Season::Winter.look().snow as f64 * 0.9).abs() < 1e-3,
        "MCP snow weight {weight}"
    );

    // The shared wasm/desktop smoke report passes every snow check.
    let smoke = snow_smoke();
    assert_eq!(smoke["ok"], serde_json::json!(true), "smoke: {smoke}");
    assert_eq!(smoke["summer_zero"], serde_json::json!(true));
    assert_eq!(smoke["amount_zero"], serde_json::json!(true));
    assert_eq!(smoke["glb_extras"], serde_json::json!(true));
    assert_eq!(smoke["obj_comment"], serde_json::json!(true));
    assert!(smoke["render_pixels"].as_u64().unwrap_or(0) > 0);
    // The smoke report is deterministic.
    assert_eq!(smoke, snow_smoke());
}
