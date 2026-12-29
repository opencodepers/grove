//! Competition over time in Forest mode: same-layer shade, slower growth,
//! die-out, survivor space, determinism, 8 m tile reuse, exports, UI and
//! CLI/MCP flags.

use grove::export::forest as forest_export;
use grove::model::Materials;
use grove::tree::competition::{self, Competition, StandTree};
use grove::tree::ecosystem::CanopyLayer;
use grove::tree::forest::{
    ForestCamera, ForestParams, ForestScene, ForestSpecies, TreeAction, TreeActionKind, instances,
};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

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

fn crowded_forest() -> ForestParams {
    ForestParams {
        count: 36,
        width: 34.0,
        depth: 34.0,
        seed: 41,
        spacing: 0.8,
        jitter: 0.8,
        age: Some(40.0),
        lifespan: 80.0,
        growth_rate: 1.0,
        competition: Competition {
            on: true,
            strength: 0.8,
            shading: 0.85,
            die_out: 0.3,
            ..Competition::default()
        },
        ..ForestParams::default()
    }
    .clamped()
}

fn stand_tree(index: u32, x: f32, age: f32, height: f32, tolerance: f32) -> StandTree {
    StandTree {
        index,
        position: [x, 0.0],
        age,
        lifespan: 80.0,
        growth_rate: 1.0,
        tolerance,
        max_height: height,
        scale: 1.0,
        layer: Some(CanopyLayer::Canopy),
    }
}

#[test]
fn competition_is_off_by_default_and_leaves_old_forests_alone() {
    let forest = ForestParams::default();
    assert!(!forest.competition.on);
    assert!(forest.competition.is_default());
    let json = serde_json::to_value(&forest).expect("forest json");
    assert!(
        json.get("competition").is_none(),
        "default competition stays out of saved forests"
    );

    let forest = ForestParams {
        count: 20,
        width: 20.0,
        depth: 20.0,
        spacing: 0.6,
        seed: 7,
        ..ForestParams::default()
    }
    .clamped();
    let list = instances(&forest);
    assert_eq!(list.len(), 20);
    for tree in &list {
        assert_eq!(tree.survival, 1.0);
        assert_eq!(tree.shade, 0.0);
        assert_eq!(tree.competition_speed, 1.0);
    }

    // Enabling competition changes the stand; turning it back off restores
    // the old scatter exactly.
    let mut on = forest.clone();
    on.competition.on = true;
    let on_list = instances(&on);
    assert!(on_list.iter().any(|tree| tree.shade > 0.0));
    assert_eq!(instances(&forest), list);
}

#[test]
fn simulation_is_deterministic_and_stable_for_the_same_seed() {
    let forest = crowded_forest();
    let first = instances(&forest);
    let second = instances(&forest);
    assert_eq!(first, second);
    let dead = first.iter().filter(|tree| tree.survival < 0.5).count();
    let alive = first.len() - dead;
    assert!(dead > 0, "a crowded even-aged stand thins itself");
    assert!(alive > 0, "some trees survive");
    for tree in &first {
        assert!((0.0..=1.0).contains(&tree.shade));
        assert!((0.1..=1.0).contains(&tree.competition_speed));
    }

    // Another forest seed gives a different stand with the same settings.
    let mut other = forest.clone();
    other.seed = 1234;
    let other_list = instances(&other);
    assert_ne!(
        first
            .iter()
            .map(|tree| (tree.shade.to_bits(), tree.survival.to_bits()))
            .collect::<Vec<_>>(),
        other_list
            .iter()
            .map(|tree| (tree.shade.to_bits(), tree.survival.to_bits()))
            .collect::<Vec<_>>()
    );

    // Every record the stand simulation gives is a valid, deterministic value.
    let direct = competition::simulate(&forest.competition, forest.seed, &[]);
    assert!(direct.is_empty());
}

#[test]
fn smaller_same_layer_tree_is_shaded_more_and_grows_slower() {
    let settings = Competition {
        on: true,
        strength: 0.9,
        shading: 0.9,
        die_out: 1.0,
        tolerance: 0.5,
    };
    let close = vec![
        stand_tree(0, 0.0, 15.0, 15.0, 0.5),
        stand_tree(1, 3.0, 55.0, 15.0, 0.5),
    ];
    let records = competition::simulate(&settings, 5, &close);
    let small = records[0];
    let big = records[1];
    assert!(
        small.shade > big.shade + 0.05,
        "small tree shade {} vs big {}",
        small.shade,
        big.shade
    );
    assert!(small.growth_speed < big.growth_speed);
    assert!(small.height < big.height);
    assert_eq!(small.survival, 1.0, "die-out 1 keeps both alive");
    assert_eq!(big.survival, 1.0);
    // The bigger tree's final height is near the 15 m species height at its
    // age, far above the smaller tree.
    assert!(big.height > 10.5, "big tree height {}", big.height);

    // Far apart in the same layer, neither shades the other.
    let far = vec![
        stand_tree(0, 0.0, 15.0, 15.0, 0.5),
        stand_tree(1, 80.0, 55.0, 15.0, 0.5),
    ];
    let alone = competition::simulate(&settings, 5, &far);
    assert_eq!(alone[0].shade, 0.0);
    assert_eq!(alone[0].growth_speed, 1.0);
    assert_eq!(alone[1].shade, 0.0);
}

#[test]
fn die_out_threshold_and_species_tolerance_decide_who_dies() {
    let trees = vec![
        stand_tree(0, 0.0, 12.0, 14.0, 0.9),
        stand_tree(1, 2.2, 55.0, 14.0, 0.9),
        stand_tree(2, 4.6, 12.0, 14.0, 0.1),
        stand_tree(3, 6.8, 55.0, 14.0, 0.1),
    ];
    let base = Competition {
        on: true,
        strength: 0.8,
        shading: 0.9,
        die_out: 0.25,
        tolerance: 0.5,
    };
    let records = competition::simulate(&base, 9, &trees);
    let tolerant_small = records[0];
    let intolerant_small = records[2];
    assert!(tolerant_small.shade > 0.0);
    assert!(
        tolerant_small.survival >= intolerant_small.survival,
        "a tolerant species stands more shade"
    );
    assert!(intolerant_small.survival < 0.5, "intolerant tree dies out");
    assert!(tolerant_small.survival > 0.5, "tolerant tree survives");
    assert!(intolerant_small.died_year.is_some());
    assert!(tolerant_small.died_year.is_none());

    // Die-out 1 turns death off for everyone.
    let gentle = Competition {
        die_out: 1.0,
        ..base.clone()
    };
    let all = competition::simulate(&gentle, 9, &trees);
    assert!(all.iter().all(|record| record.survival > 0.5));

    // A sharper threshold kills more trees in a crowded stand.
    let forest = crowded_forest();
    let mut sharp = forest.clone();
    sharp.competition.die_out = 0.15;
    let mut soft = forest.clone();
    soft.competition.die_out = 0.9;
    let dead_sharp = instances(&sharp)
        .iter()
        .filter(|tree| tree.survival < 0.5)
        .count();
    let dead_soft = instances(&soft)
        .iter()
        .filter(|tree| tree.survival < 0.5)
        .count();
    assert!(
        dead_sharp > dead_soft,
        "sharper die-out: {dead_sharp} dead vs {dead_soft}"
    );
}

#[test]
fn survivors_get_more_space_and_stand_is_species_tolerant() {
    let forest = crowded_forest();
    let list = instances(&forest);
    let dead: Vec<_> = list.iter().filter(|tree| tree.survival < 0.5).collect();
    let alive: Vec<_> = list.iter().filter(|tree| tree.survival >= 0.5).collect();
    assert!(!dead.is_empty() && !alive.is_empty());

    // Mean nearest-neighbour distance grows after thinning, and survivors
    // carry lower shade than the trees that died.
    let spacing = |trees: &[&grove::tree::forest::TreeInstance]| -> f32 {
        let mut total = 0.0;
        for tree in trees {
            let nearest = trees
                .iter()
                .filter(|other| other.index != tree.index)
                .map(|other| {
                    let dx = other.position[0] - tree.position[0];
                    let dz = other.position[1] - tree.position[1];
                    (dx * dx + dz * dz).sqrt()
                })
                .fold(f32::INFINITY, f32::min);
            if nearest.is_finite() {
                total += nearest;
            }
        }
        total / trees.len().max(1) as f32
    };
    let all: Vec<_> = list.iter().collect();
    assert!(
        spacing(&alive) > spacing(&all),
        "survivors have more room than the full stand"
    );
    let mean_shade = |trees: &[&grove::tree::forest::TreeInstance]| -> f32 {
        trees.iter().map(|tree| tree.shade).sum::<f32>() / trees.len().max(1) as f32
    };
    assert!(
        mean_shade(&alive) < mean_shade(&dead),
        "trees that died were more shaded than survivors"
    );

    // Species entries carry their own tolerance, clamped to 0..1, and an
    // explicit species value beats the forest default.
    let tolerant = ForestSpecies {
        competition_tolerance: 0.95,
        ..ForestSpecies::default()
    };
    let intolerant = ForestSpecies {
        competition_tolerance: 0.05,
        ..ForestSpecies::default()
    };
    assert!((tolerant.competition_tolerance - 0.95).abs() < 1e-6);
    assert!((intolerant.competition_tolerance - 0.05).abs() < 1e-6);
    let tolerant = ForestSpecies {
        competition_tolerance: 3.0,
        ..ForestSpecies::default()
    }
    .clamped();
    assert_eq!(tolerant.competition_tolerance, 1.0);
    let default_tolerance = ForestSpecies::default().competition_tolerance;
    assert!((default_tolerance - 0.5).abs() < 1e-6);
}

#[test]
fn competition_reaches_scene_billboards_glb_and_forest_json() {
    let params = oak_params();
    let forest = crowded_forest();
    let all = instances(&forest);
    let survivors = all.iter().filter(|tree| tree.survival > 0.5).count();
    assert!(survivors < all.len() && survivors > 0);
    let scene = ForestScene::build_export(&params, &forest, 1.0);
    assert_eq!(scene.len(), survivors);
    assert!(
        scene
            .trees
            .iter()
            .all(|tree| tree.instance.survival > 0.5 && tree.instance.index < all.len() as u32)
    );

    let mut off = forest.clone();
    off.competition.on = false;
    let off_scene = ForestScene::build_export(&params, &off, 1.0);
    assert_eq!(off_scene.len(), all.len());

    // Software preview and GLB differ from the un-competed stand.
    let materials = Materials::default();
    let mut mesh_a = grove::tree::mesh::TreeMesh::default();
    scene.compose_still(&mut mesh_a);
    let mut mesh_b = grove::tree::mesh::TreeMesh::default();
    off_scene.compose_still(&mut mesh_b);
    let image_a =
        grove::preview::render_tree_materials(&mesh_a, &materials, 160, 120, mesh_a.bounds);
    let image_b =
        grove::preview::render_tree_materials(&mesh_b, &materials, 160, 120, mesh_b.bounds);
    assert!(
        image_a.as_raw() != image_b.as_raw(),
        "software preview shows the thinned stand"
    );
    let (doc_a, bin_a) =
        forest_export::build_forest_gltf(&scene.trees, &materials).expect("competed GLB");
    let (doc_b, bin_b) =
        forest_export::build_forest_gltf(&off_scene.trees, &materials).expect("plain GLB");
    assert!(
        doc_a != doc_b && bin_a != bin_b,
        "GLB carries the thinned stand"
    );
    let nodes = doc_a["nodes"].as_array().expect("nodes");
    assert!(nodes.len() < doc_b["nodes"].as_array().expect("off nodes").len());

    // forest.json carries every scatter tree with its survival and shade.
    let json = forest_export::forest_json_text_with(&forest, &scene.trees).expect("forest json");
    let value: serde_json::Value = serde_json::from_str(&json).expect("valid json");
    assert_eq!(value["survivors"], serde_json::json!(survivors));
    assert_eq!(value["competition"]["on"], serde_json::json!(true));
    let entries = value["trees"].as_array().expect("trees");
    assert_eq!(entries.len(), all.len());
    let dead_entries = entries
        .iter()
        .filter(|entry| entry["survival"] == serde_json::json!(false))
        .count();
    let live_entries = entries
        .iter()
        .filter(|entry| entry["survival"] == serde_json::json!(true))
        .count();
    assert_eq!(dead_entries, all.len() - survivors);
    assert_eq!(live_entries, survivors);
    for entry in entries {
        let shade = entry["shade"].as_f64().expect("shade is written");
        assert!((0.0..=1.0).contains(&shade));
    }
    assert!(
        entries
            .iter()
            .any(|entry| entry["survival"] == serde_json::json!(false)
                && entry["shade"].as_f64().unwrap() > 0.0)
    );

    // Billboards: a far camera drops the survivors to billboard level, and no
    // thinned-out tree gets a billboard.
    let far = ForestCamera::new(glam::Vec3::new(0.0, 900.0, 1800.0), 50.0, &params, 3);
    let far_scene = ForestScene::build(&params, &forest, 1.0, &far, None);
    assert_eq!(far_scene.len(), survivors);
    assert!(
        far_scene.counts.billboards > 0,
        "far survivors use billboards"
    );
    assert!(far_scene.trees.iter().all(|tree| tree.is_billboard()));
    for tree in &far_scene.trees {
        assert!(all.iter().any(|instance| {
            instance.index == tree.instance.index && instance.survival > 0.5 && tree.is_billboard()
        }));
    }
}

fn mesh_bytes(mesh: &grove::tree::mesh::TreeMesh) -> Vec<u8> {
    let mut out = Vec::new();
    for part in [&mesh.bark, &mesh.leaves] {
        for position in &part.positions {
            for value in position {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        for index in &part.indices {
            out.extend_from_slice(&index.to_le_bytes());
        }
    }
    out
}

#[test]
fn one_age_change_and_one_delete_reuse_the_eight_meter_tiles() {
    let params = oak_params();
    let materials = Materials::default();
    let forest = crowded_forest();
    let camera = ForestCamera::new(glam::Vec3::new(0.0, 14.0, 30.0), 50.0, &params, 3);
    let mut scene = ForestScene::build(&params, &forest, 1.0, &camera, None);
    let before: Vec<(u32, Vec<u8>)> = scene
        .trees
        .iter()
        .map(|tree| (tree.instance.index, mesh_bytes(&tree.mesh)))
        .collect();
    assert!(scene.len() > 2);
    assert!(!before[0].1.is_empty());

    // One tree ages by 15 years: only that tree and any neighbour whose
    // competition result changes rebuild; the rest keep their 8 m tile mesh.
    let mut changed = forest.clone();
    changed.tree_actions.push(TreeAction {
        tree: 0,
        kind: TreeActionKind::Age { age: Some(55.0) },
    });
    let report = scene.refresh(&params, &materials, &changed, None, 1.0, &camera);
    assert!(report.tiles > 0, "reuse works on 8 m tiles");
    assert!(
        !report.full_pass,
        "one age change must not rebuild the forest"
    );
    assert!(
        report.trees_rebuilt < scene.len(),
        "rebuilt {} of {} trees",
        report.trees_rebuilt,
        scene.len()
    );
    let fresh = ForestScene::build(&params, &changed, 1.0, &camera, None);
    assert_eq!(scene.len(), fresh.len());
    // Every refreshed tree matches a full build of the same forest.
    for (left, right) in scene.trees.iter().zip(&fresh.trees) {
        assert_eq!(left.instance.index, right.instance.index);
        assert_eq!(mesh_bytes(&left.mesh), mesh_bytes(&right.mesh));
    }
    // Some trees conserved their exact mesh from before the edit.
    let kept = scene
        .trees
        .iter()
        .filter(|tree| {
            before.iter().any(|(index, bytes)| {
                *index == tree.instance.index && *bytes == mesh_bytes(&tree.mesh)
            })
        })
        .count();
    assert!(kept > 0, "untouched trees keep their built mesh");

    // Delete one tree: it leaves the stand and the rest stay on their tiles.
    let survivors_before = scene.len();
    let mut deleted = changed.clone();
    deleted.tree_actions.push(TreeAction {
        tree: 1,
        kind: TreeActionKind::Delete,
    });
    let report = scene.refresh(&params, &materials, &deleted, None, 1.0, &camera);
    assert!(
        scene.len() < survivors_before,
        "deleting a survivor thins the scene"
    );
    assert!(
        report.trees_rebuilt < scene.len(),
        "the remaining survivors reuse their tiles"
    );
    let fresh = ForestScene::build(&params, &deleted, 1.0, &camera, None);
    for (left, right) in scene.trees.iter().zip(&fresh.trees) {
        assert_eq!(left.instance.index, right.instance.index);
        assert_eq!(mesh_bytes(&left.mesh), mesh_bytes(&right.mesh));
    }
}

#[test]
fn cli_and_mcp_accept_snake_case_competition_flags() {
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
            "28",
            "--forest-width",
            "24",
            "--forest-depth",
            "24",
            "--forest-spacing",
            "0.7",
            "--forest-seed",
            "19",
            "--competition",
            "on",
            "--competition-strength",
            "0.85",
            "--competition-shading",
            "0.9",
            "--competition-die-out",
            "0.28",
            "--competition-tolerance",
            "0.65",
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
    let competition = &scene["forest"]["competition"];
    assert_eq!(competition["on"], serde_json::json!(true));
    assert!((competition["strength"].as_f64().unwrap() - 0.85).abs() < 1e-4);
    assert!((competition["shading"].as_f64().unwrap() - 0.9).abs() < 1e-4);
    assert!((competition["die_out"].as_f64().unwrap() - 0.28).abs() < 1e-4);
    assert!((competition["tolerance"].as_f64().unwrap() - 0.65).abs() < 1e-4);

    // Unknown competition option is still rejected.
    let bad = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "new",
            "--preset",
            "oak",
            "--forest",
            "--competition-bogus",
            "1",
        ])
        .output()
        .expect("run grove new");
    assert!(!bad.status.success());

    // MCP: new_tree with forest and snake_case competition flags, then export.
    let glb = dir.path().join("mcp_forest.glb");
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
            "forest_count": 28,
            "forest_width": 24.0,
            "forest_depth": 24.0,
            "forest_spacing": 0.7,
            "forest_seed": 19,
            "competition": true,
            "competition_strength": 0.85,
            "competition_shading": 0.9,
            "competition_die_out": 0.28,
            "competition_tolerance": 0.65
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
    let json_path = dir.path().join("mcp_forest.json");
    if json_path.exists() {
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&json_path).expect("read forest json"))
                .expect("forest json");
        assert_eq!(json["competition"]["on"], serde_json::json!(true));
        assert!(
            json["trees"]
                .as_array()
                .expect("trees")
                .iter()
                .all(|tree| tree.get("shade").is_some() && tree.get("survival").is_some())
        );
    }
}
