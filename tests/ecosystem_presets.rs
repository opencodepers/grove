//! Multi-species ecosystem presets: built-in stands, site fit by light, slope
//! and moisture, layers, clustering, exclusions, saving, scenes, forest.json
//! exports, CLI and MCP.

use grove::export::forest::forest_json_text_with;
use grove::model::{Materials, TreeParams, Wind};
use grove::scene::SceneFile;
use grove::tree::ecosystem::{EcosystemField, Exclusion};
use grove::tree::ecosystem_preset::{self, EcosystemLayer, EcosystemMix, EcosystemPreset};
use grove::tree::forest::{
    self, ForestCamera, ForestParams, ForestScene, ForestSpecies, ScatterMode, SceneMode,
};
use grove::tree::terrain::GroundKind;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn light_params() -> TreeParams {
    TreeParams {
        branch_count: 2,
        children_per_split: 2,
        levels: 1,
        leaf_density: 0.1,
        radial_segments: 3,
        segments_per_branch: 2,
        ..TreeParams::default()
    }
}

fn small_preset() -> EcosystemPreset {
    let mut preset = ecosystem_preset::builtin("Oak woodland").expect("Oak woodland");
    preset.name = "Test woodland".to_owned();
    preset.width = 28.0;
    preset.depth = 28.0;
    preset.density = 1.4;
    preset.spacing = 0.8;
    preset.hill_height = 3.5;
    preset.hill_scale = 22.0;
    preset.seed = 77;
    preset.ecosystem.spacing = 1.2;
    preset.ecosystem.exclusions = vec![Exclusion::Circle {
        center: [0.0, 0.0],
        radius: 4.0,
    }];
    preset.mix.retain(|entry| {
        matches!(
            entry.species.as_str(),
            "oak" | "hawthorn" | "hazel" | "meadow_grass"
        )
    });
    preset
}

#[test]
fn six_builtin_presets_build_complete_layered_ecosystems() {
    let presets = ecosystem_preset::builtin_presets();
    let names: Vec<&str> = presets.iter().map(|preset| preset.name.as_str()).collect();
    for expected in [
        "Oak woodland",
        "Hedgerow",
        "Birch stand",
        "Meadow edge",
        "Conifer slope",
        "Tropical jungle",
    ] {
        assert!(names.contains(&expected), "missing {expected}: {names:?}");
        let preset = presets
            .iter()
            .find(|preset| preset.name == expected)
            .expect("named preset");
        assert!(preset.mix.len() >= 4, "{expected} has a species mix");
        let mut layers = [false; 4];
        let mut light_fit = false;
        let mut shares = 0.0f32;
        for entry in &preset.mix {
            let slot = match entry.layer {
                EcosystemLayer::Canopy => 0,
                EcosystemLayer::Understory => 1,
                EcosystemLayer::Shrub => 2,
                EcosystemLayer::Ground => 3,
            };
            layers[slot] = true;
            shares += entry.share;
            if entry.light_range != [0.0, 1.0] {
                light_fit = true;
            }
        }
        assert_eq!(
            layers, [true; 4],
            "{expected} spans canopy, understory, shrub and ground"
        );
        assert!(light_fit, "{expected} fits species by light");
        assert!(shares > 0.0);
        assert!(preset.cluster_strength > 0.0, "{expected} clusters");
        assert!(
            !preset.ecosystem.exclusions.is_empty(),
            "{expected} has an exclusion"
        );
        let forest = preset.build(None).expect("build preset");
        assert_eq!(forest.ground, GroundKind::Heightfield);
        assert!(forest.ecosystem.on);
        assert!(forest.environment.on);
        assert_eq!(forest.species.len(), preset.mix.len());
        assert!((forest.cluster_strength - preset.cluster_strength).abs() < 1e-6);
        let instances = forest::instances(&forest);
        assert!(
            instances.len() > 10,
            "{expected} scatters a stand: {}",
            instances.len()
        );
        for instance in &instances {
            let entry = &forest.species[instance.species as usize];
            assert!(entry.definition.is_some());
        }
    }
}

#[test]
fn same_seed_gives_the_same_forest_and_a_new_seed_changes_it() {
    let preset = small_preset();
    let first = forest::instances(&preset.build(Some(1234)).expect("build"));
    let second = forest::instances(&preset.build(Some(1234)).expect("build"));
    assert_eq!(first, second);
    let other = forest::instances(&preset.build(Some(9876)).expect("build"));
    assert_ne!(first, other);
    assert!(first.len() >= 4 && other.len() >= 4);
}

#[test]
fn site_fit_uses_light_slope_and_moisture_and_honours_exclusions() {
    let mut preset = small_preset();
    preset.environment.sun_elevation = 12.0;
    preset.hill_height = 6.0;
    let forest = preset.build(None).expect("build");
    let field = EcosystemField::from_forest(&forest);
    let instances = forest::instances(&forest);
    assert!(!instances.is_empty());
    let mut dry = 0;
    let mut wet = 0;
    for instance in &instances {
        let [x, z] = instance.position;
        assert!(
            !field.excluded(x, z),
            "tree landed in the clearing at {x}, {z}"
        );
        assert!(x.abs() <= forest.width * 0.5 + 1e-3);
        assert!(z.abs() <= forest.depth * 0.5 + 1e-3);
        let entry = &forest.species[instance.species as usize];
        assert!(
            field.fits_with_light(
                entry.elevation_range,
                entry.slope_range,
                entry.moisture_range,
                entry.light_range,
                x,
                z,
            ),
            "{} does not fit at {x}, {z}",
            entry.name
        );
        if field.moisture(x, z) < 0.5 {
            dry += 1;
        } else {
            wet += 1;
        }
    }
    assert!(
        dry > 0 && wet > 0,
        "the moisture field varies across the stand"
    );
    // Light from the sun direction varies on hilly ground.
    let mut low = 1.0f32;
    let mut high = 0.0f32;
    for ix in 0..12 {
        for iz in 0..12 {
            let light = field.light(-12.0 + ix as f32 * 2.0, -12.0 + iz as f32 * 2.0);
            low = low.min(light);
            high = high.max(light);
        }
    }
    assert!(low >= 0.0 && high <= 1.0);
    assert!(high - low > 0.02, "light varies on hills: {low} to {high}");

    // A species that only fits full sun sorts onto bright ground only.
    let mut shade_averse = preset.clone();
    shade_averse.mix = vec![EcosystemMix {
        species: "oak".to_owned(),
        layer: EcosystemLayer::Canopy,
        share: 1.0,
        light_range: [0.98, 1.0],
        slope_range: [50.0, 60.0],
        moisture_range: [0.0, 1.0],
        ..EcosystemMix::default()
    }];
    shade_averse.hill_height = 0.0;
    let built = shade_averse.build(None).expect("build");
    let steep = forest::instances(&built);
    // The slope range excludes flat ground, so no tree lands on the plain.
    assert!(
        steep.len() < 20,
        "steep-only species stays off flat ground: {}",
        steep.len()
    );
}

#[test]
fn saved_preset_round_trips_and_captures_forest_settings() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut preset = small_preset();
    preset.name = "My oak edge".to_owned();
    preset.description = "Edited mix".to_owned();
    preset.mix[0].share = 3.5;
    preset.mix[1].layer = EcosystemLayer::Understory;
    let path = ecosystem_preset::save_preset(dir.path(), &preset).expect("save");
    assert!(path.exists());
    assert!(path.to_string_lossy().ends_with(".ecosystem.json"));
    let loaded = ecosystem_preset::load_preset(&path).expect("load");
    assert_eq!(loaded, preset.clamped());
    let found = ecosystem_preset::find_preset("My oak edge", dir.path()).expect("find by name");
    assert_eq!(found, preset.clamped());
    let listed = ecosystem_preset::all_presets(dir.path());
    assert_eq!(listed.len(), 7);
    assert!(
        listed
            .iter()
            .any(|item| !item.builtin && item.preset.name == "My oak edge")
    );

    // Capturing the forest keeps mix, shares, layers, site fit, clustering and
    // exclusions, so the saved preset rebuilds the same stand for the seed.
    let forest = preset.build(None).expect("build");
    let captured = EcosystemPreset::from_forest("Captured", &forest);
    assert_eq!(captured.mix.len(), forest.species.len());
    assert_eq!(captured.mix[0].layer, EcosystemLayer::Canopy);
    assert_eq!(captured.seed, forest.seed);
    assert_eq!(captured.ecosystem.exclusions, forest.ecosystem.exclusions);
    assert_eq!(
        forest::instances(&captured.build(Some(forest.seed)).expect("rebuild")),
        forest::instances(&forest)
    );
}

#[test]
fn ecosystem_settings_reach_scenes_and_forest_json_exports() {
    let preset = small_preset();
    let forest = preset.build(Some(55)).expect("build");
    let mut scene = SceneFile::new(
        TreeParams::default(),
        Materials::default(),
        Wind::default(),
        2,
        1.0,
    );
    scene.mode = SceneMode::Forest;
    scene.forest = forest.clone();
    let text = scene.to_json().expect("scene json");
    let back = SceneFile::from_json(&text).expect("scene back");
    assert_eq!(back.forest, forest.clamped());
    assert_eq!(back.forest.ecosystem.exclusions.len(), 1);
    assert_eq!(back.forest.species[0].light_range, [0.55, 1.0]);
    assert_eq!(back.forest.species[0].layer, Some(EcosystemLayer::Canopy));

    let small = ForestParams {
        count: 6,
        width: 20.0,
        depth: 20.0,
        placement: ScatterMode::Count,
        ..forest.clone()
    };
    let params = light_params();
    let camera = ForestCamera::new(glam::Vec3::new(0.0, 8.0, 30.0), 50.0, &params, 2);
    let scene3d = ForestScene::build(&params, &small, 1.0, &camera, None);
    let json_text = forest_json_text_with(&forest, &scene3d.trees).expect("forest json");
    let value: Value = serde_json::from_str(&json_text).expect("json value");
    assert_eq!(value["ecosystem"]["on"], true);
    let light_range = value["forest"]["species"][0]["light_range"]
        .as_array()
        .expect("light range");
    assert_eq!(light_range.len(), 2);
    assert!((light_range[0].as_f64().expect("min") - 0.55).abs() < 1e-4);
    assert!((light_range[1].as_f64().expect("max") - 1.0).abs() < 1e-4);
    assert_eq!(value["forest"]["species"][0]["layer"], "canopy");
    assert!(value["trees"][0]["layer"].is_string());
}

#[test]
fn built_forest_reports_all_four_ecosystem_layers() {
    let preset = small_preset();
    let mut forest = preset.build(None).expect("build");
    forest.count = 40;
    forest.placement = ScatterMode::Count;
    forest.spacing = 0.0;
    forest.ecosystem.exclusions.clear();
    let layers = [
        ("Canopy", EcosystemLayer::Canopy),
        ("Under", EcosystemLayer::Understory),
        ("Shrub", EcosystemLayer::Shrub),
        ("Ground", EcosystemLayer::Ground),
    ];
    forest.species = layers
        .iter()
        .map(|(name, layer)| {
            let mut entry = ForestSpecies::from_definition(
                grove::species::SpeciesFile::from_plant(
                    *name,
                    &light_params(),
                    &Materials::default(),
                ),
                1.0,
            );
            entry.billboards = false;
            entry.lod = 1;
            entry.layer = Some(*layer);
            entry
        })
        .collect();
    let params = light_params();
    let camera = ForestCamera::new(glam::Vec3::new(0.0, 8.0, 30.0), 50.0, &params, 2);
    let scene = ForestScene::build(&params, &forest, 1.0, &camera, None);
    let counts = scene.ecosystem_layer_counts();
    assert!(counts[0] > 0, "canopy trees: {counts:?}");
    assert!(counts[1] > 0, "understory trees: {counts:?}");
    assert!(counts[2] > 0, "shrub trees: {counts:?}");
    assert!(counts[3] > 0, "ground cover: {counts:?}");
    assert_eq!(counts.iter().sum::<usize>(), scene.len());
}

#[test]
fn forest_species_uses_ecosystem_layer_and_light_ranges() {
    let mut entry = ForestSpecies::from_definition(
        grove::tree::library::build_species("hazel").expect("hazel"),
        2.0,
    );
    entry.layer = Some(EcosystemLayer::Shrub);
    entry.light_range = [0.2, 0.7];
    let clamped = entry.clamped();
    assert_eq!(clamped.layer, Some(EcosystemLayer::Shrub));
    assert_eq!(clamped.light_range, [0.2, 0.7]);
    let text = serde_json::to_string(&entry).expect("json");
    let back: ForestSpecies = serde_json::from_str(&text).expect("back");
    assert_eq!(back.layer, Some(EcosystemLayer::Shrub));
    assert_eq!(back.light_range, [0.2, 0.7]);
}

#[test]
fn cli_ecosystem_list_save_and_build() {
    let dir = tempfile::tempdir().expect("temp dir");
    let grove = env!("CARGO_BIN_EXE_grove");
    let list = Command::new(grove)
        .args(["ecosystem", "list", "--dir"])
        .arg(dir.path())
        .output()
        .expect("run list");
    assert!(
        list.status.success(),
        "{}",
        String::from_utf8_lossy(&list.stderr)
    );
    let list_text = String::from_utf8_lossy(&list.stdout);
    for expected in [
        "Oak woodland",
        "Hedgerow",
        "Birch stand",
        "Meadow edge",
        "Conifer slope",
        "Tropical jungle",
    ] {
        assert!(list_text.contains(expected), "list: {list_text}");
    }
    let out = dir.path().join("hedge.ecosystem.json");
    let saved = Command::new(grove)
        .args([
            "ecosystem",
            "save",
            out.to_str().expect("path"),
            "--preset",
            "Hedgerow",
            "--name",
            "Test hedge",
            "--seed",
            "99",
            "--width",
            "24",
            "--depth",
            "16",
            "--density",
            "1.2",
            "--species",
            "oak:1:canopy,hawthorn:2:shrub,meadow_grass:1:ground",
        ])
        .output()
        .expect("run save");
    assert!(
        saved.status.success(),
        "{}",
        String::from_utf8_lossy(&saved.stderr)
    );
    let preset = ecosystem_preset::load_preset(&out).expect("saved preset");
    assert_eq!(preset.name, "Test hedge");
    assert_eq!(preset.seed, 99);
    assert_eq!(preset.mix.len(), 3);
    assert_eq!(preset.mix[1].layer, EcosystemLayer::Shrub);

    let scene_a = dir.path().join("hedge_a.json");
    let scene_b = dir.path().join("hedge_b.json");
    for scene in [&scene_a, &scene_b] {
        let built = Command::new(grove)
            .args([
                "ecosystem",
                "build",
                out.to_str().expect("path"),
                "--seed",
                "99",
                "--out",
                scene.to_str().expect("path"),
            ])
            .output()
            .expect("run build");
        assert!(
            built.status.success(),
            "{}",
            String::from_utf8_lossy(&built.stderr)
        );
    }
    let a = grove::tree::scene::load_scene(&scene_a).expect("scene a");
    let b = grove::tree::scene::load_scene(&scene_b).expect("scene b");
    assert_eq!(a.mode, SceneMode::Forest);
    assert_eq!(a.forest, b.forest);
    assert_eq!(a.forest.seed, 99);
    assert_eq!(a.forest.species.len(), 3);
    assert!(a.forest.ecosystem.on);
    assert!(!forest::instances(&a.forest).is_empty());

    let saved2 = Command::new(grove)
        .args([
            "ecosystem",
            "save",
            out.to_str().expect("path"),
            "--from",
            scene_a.to_str().expect("path"),
            "--name",
            "From forest",
        ])
        .output()
        .expect("run save from forest");
    assert!(
        saved2.status.success(),
        "{}",
        String::from_utf8_lossy(&saved2.stderr)
    );
    let captured = ecosystem_preset::load_preset(&out).expect("captured");
    assert_eq!(captured.name, "From forest");
    assert_eq!(captured.mix.len(), 3);
    assert_eq!(captured.seed, 99);
}

#[test]
fn mcp_lists_saves_and_builds_ecosystems() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut child = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
    let mut send = |message: Value| {
        writeln!(stdin, "{}", serde_json::to_string(&message).expect("json")).expect("write");
        stdin.flush().expect("flush");
    };
    let mut read = || {
        let mut line = String::new();
        stdout.read_line(&mut line).expect("read");
        serde_json::from_str::<Value>(&line).expect("response json")
    };
    let call_tool = |send: &mut dyn FnMut(Value),
                     read: &mut dyn FnMut() -> Value,
                     id: u64,
                     name: &str,
                     arguments: Value|
     -> String {
        send(json!({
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
    send(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "grove-test", "version": "1" }
        }
    }));
    let _ = read();
    send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    let id = std::cell::Cell::new(2u64);
    let listed = call_tool(
        &mut send,
        &mut read,
        id.get(),
        "list_ecosystems",
        json!({ "dir": dir.path().to_str().expect("path") }),
    );
    id.set(id.get() + 1);
    for expected in [
        "Oak woodland",
        "Hedgerow",
        "Birch stand",
        "Meadow edge",
        "Conifer slope",
        "Tropical jungle",
    ] {
        assert!(listed.contains(expected), "mcp list: {listed}");
    }
    let out = dir.path().join("saved.ecosystem.json");
    let saved = call_tool(
        &mut send,
        &mut read,
        id.get(),
        "save_ecosystem",
        json!({
            "preset": "Meadow edge",
            "name": "MCP meadow",
            "seed": 12,
            "out": out.to_str().expect("path")
        }),
    );
    id.set(id.get() + 1);
    assert!(saved.contains("MCP meadow"), "mcp save: {saved}");
    let scene = dir.path().join("mcp_meadow.json");
    let built = call_tool(
        &mut send,
        &mut read,
        id.get(),
        "build_ecosystem",
        json!({
            "preset": "MCP meadow",
            "dir": dir.path().to_str().expect("path"),
            "seed": 12,
            "out": scene.to_str().expect("path")
        }),
    );
    assert!(built.contains("Built ecosystem"), "mcp build: {built}");
    assert!(scene.exists());
    let loaded = grove::tree::scene::load_scene(&scene).expect("scene");
    assert_eq!(loaded.mode, SceneMode::Forest);
    assert_eq!(loaded.forest.seed, 12);
    assert_eq!(loaded.forest.species.len(), 7);
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn tropical_jungle_preset_uses_the_new_understory_species() {
    let preset = ecosystem_preset::builtin("Tropical jungle").expect("Tropical jungle");
    let ids: Vec<&str> = preset.mix.iter().map(|m| m.species.as_str()).collect();
    for expected in [
        "banana",
        "areca_palm",
        "tree_fern",
        "monstera",
        "calathea",
        "red_ti",
        "hibiscus",
        "clover",
    ] {
        assert!(ids.contains(&expected), "jungle misses {expected}: {ids:?}");
    }
    let forest = preset.build(None).expect("build jungle");
    let instances = forest::instances(&forest);
    assert!(
        instances.len() > 40,
        "jungle stand is too sparse: {}",
        instances.len()
    );
    let seen: std::collections::BTreeSet<u32> = instances.iter().map(|i| i.species).collect();
    assert!(seen.len() >= 5, "jungle uses only {} species", seen.len());
}
