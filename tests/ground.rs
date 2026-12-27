//! Ground ecosystems: seeds, kinds, density, height, colour variation,
//! patches, clearings, scene and preset saves, the app's ground update, CLI
//! and MCP flags and the forest GLB ground meshes with their own materials.

use grove::agent;
use grove::app::AppState;
use grove::gpu;
use grove::model::{Materials, TreeParams, Wind};
use grove::scene::SceneFile;
use grove::species::SpeciesFile;
use grove::theme::ThemeMode;
use grove::tree::forest::{ForestParams, SceneMode};
use grove::tree::ground::{
    GroundParams, GroundPlant, GroundSpecies, ground_cell_size, instances, layer,
};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

const OAK: &str = "examples/species/meadow_oak.species.json";

fn ground() -> GroundParams {
    GroundParams {
        on: true,
        seed: 2718,
        density: 0.65,
        height: 1.0,
        color_variation: 0.4,
        patches: 0.5,
        clearings: 0.2,
        ..GroundParams::default()
    }
}

fn forest_with(ground: GroundParams) -> ForestParams {
    ForestParams {
        count: 6,
        width: 28.0,
        depth: 28.0,
        spacing: 0.0,
        seed: 4242,
        ground_layer: ground,
        ..ForestParams::default()
    }
}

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

fn materials() -> Materials {
    Materials::default()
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

fn material_names(doc: &Value) -> Vec<String> {
    doc["materials"]
        .as_array()
        .expect("materials")
        .iter()
        .filter_map(|m| m["name"].as_str().map(str::to_owned))
        .collect()
}

fn node_names(doc: &Value) -> Vec<String> {
    doc["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .filter_map(|n| n["name"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn ground_is_deterministic_and_seeded() {
    let forest = forest_with(ground());
    let first = instances(&forest);
    let second = instances(&forest);
    assert!(!first.is_empty(), "the ground layer grew nothing");
    assert_eq!(
        first, second,
        "same seed and settings gave different ground"
    );

    let mut other = forest.clone();
    other.ground_layer.seed += 1;
    let different = instances(&other);
    assert_ne!(first, different, "another seed gave the same ground");

    // Turning the layer off or dropping density to zero grows nothing.
    let mut off = forest.clone();
    off.ground_layer.on = false;
    assert!(instances(&off).is_empty());
    let mut empty = forest.clone();
    empty.ground_layer.density = 0.0;
    assert!(instances(&empty).is_empty());
    assert!(layer(&off).is_empty());

    // A heightfield forest still places every plant on its ground height and
    // gives the same ground for the same seed.
    let hill = ForestParams {
        ground: grove::tree::terrain::GroundKind::Heightfield,
        hill_height: 5.0,
        ..forest
    };
    let on_hill = instances(&hill);
    assert_eq!(on_hill, instances(&hill));
    assert!(on_hill.iter().any(|plant| plant.ground_height.abs() > 0.05));
    for plant in &on_hill {
        let expected = hill.height_at(plant.position[0], plant.position[1]);
        assert!((plant.ground_height - expected).abs() < 1e-4);
    }
}

#[test]
fn ground_grows_five_kinds_from_species_settings_and_variation() {
    let forest = forest_with(ground());
    let ground_layer = layer(&forest);
    assert_eq!(ground_layer.len(), instances(&forest).len());
    assert_eq!(ground_layer.kinds.len(), 5, "every kind should have a mesh");
    assert!(ground_layer.triangle_count() > 100);
    let mut kinds: Vec<GroundPlant> = ground_layer.kinds.iter().map(|k| k.kind).collect();
    kinds.sort();
    let mut expected = GroundPlant::ALL.to_vec();
    expected.sort();
    assert_eq!(kinds, expected);
    for kind in &ground_layer.kinds {
        let mesh = &kind.mesh;
        assert!(!mesh.positions.is_empty());
        assert_eq!(mesh.positions.len(), mesh.normals.len());
        assert_eq!(mesh.positions.len(), mesh.uvs.len());
        assert_eq!(mesh.positions.len(), mesh.colors.len());
        assert!(mesh.indices.len() % 3 == 0 && !mesh.indices.is_empty());
        assert!(
            mesh.indices
                .iter()
                .all(|i| (*i as usize) < mesh.positions.len())
        );
        for color in &mesh.colors {
            for c in color {
                assert!((0.0..=1.0).contains(c), "colour multiplier out of range");
            }
        }
    }
    // Each kind has its own material colour on its mesh.
    for kind in &ground_layer.kinds {
        assert_eq!(kind.color, kind.kind.base_color());
    }
    for index in 1..ground_layer.kinds.len() {
        assert_ne!(
            ground_layer.kinds[index].mesh.positions, ground_layer.kinds[0].mesh.positions,
            "two kinds share one mesh"
        );
    }

    // Only grasses, one size, a custom colour and one seed.
    let mut species = vec![
        GroundSpecies {
            kind: GroundPlant::Grass,
            share: 1.0,
            seed: 5,
            size: 1.4,
            color: [0.5, 0.8, 0.2],
        },
        GroundSpecies {
            kind: GroundPlant::Flowers,
            share: 0.0,
            ..GroundSpecies::of(GroundPlant::Flowers)
        },
        GroundSpecies {
            kind: GroundPlant::Moss,
            share: 0.0,
            ..GroundSpecies::of(GroundPlant::Moss)
        },
        GroundSpecies {
            kind: GroundPlant::Ferns,
            share: 0.0,
            ..GroundSpecies::of(GroundPlant::Ferns)
        },
        GroundSpecies {
            kind: GroundPlant::Bushes,
            share: 0.0,
            ..GroundSpecies::of(GroundPlant::Bushes)
        },
    ];
    let mut grass_only = ground();
    grass_only.species = species.clone();
    grass_only.color_variation = 0.0;
    let grass_forest = forest_with(grass_only.clone());
    let grass_layer = layer(&grass_forest);
    assert_eq!(grass_layer.kinds.len(), 1);
    assert_eq!(grass_layer.kinds[0].kind, GroundPlant::Grass);
    assert_eq!(grass_layer.kinds[0].color, [0.5, 0.8, 0.2]);
    assert!(
        grass_layer
            .plants
            .iter()
            .all(|plant| plant.kind == GroundPlant::Grass)
    );
    assert!(
        grass_layer
            .plants
            .iter()
            .all(|plant| plant.color == [1.0, 1.0, 1.0])
    );

    // Height multiplies every plant's height; kind size multiplies it too.
    let taller_ground = GroundParams {
        height: 2.0,
        ..grass_only.clone()
    };
    let taller = instances(&forest_with(taller_ground));
    let base = instances(&grass_forest);
    assert_eq!(base.len(), taller.len());
    for (short, tall) in base.iter().zip(&taller) {
        assert!(
            (tall.scale - short.scale * 2.0).abs() < 1e-4,
            "height did not scale the plant"
        );
    }
    let smaller = GroundParams {
        height: 1.0,
        species: {
            species[0].size = 0.6;
            species
        },
        ..grass_only.clone()
    };
    let small = instances(&forest_with(smaller));
    let mean = |list: &[grove::tree::ground::GroundPlantInstance]| {
        list.iter().map(|p| p.scale).sum::<f32>() / list.len().max(1) as f32
    };
    assert!(mean(&small) < mean(&base) * 0.6);

    // Colour variation darkens plants in different ways; at 0 all are white.
    let varied = GroundParams {
        color_variation: 1.0,
        ..grass_only
    };
    let varied_plants = instances(&forest_with(varied));
    assert_eq!(varied_plants.len(), base.len());
    let mut distinct = std::collections::BTreeSet::new();
    for (plain, varied) in base.iter().zip(&varied_plants) {
        assert_eq!(plain.kind, varied.kind);
        assert_eq!(plain.position, varied.position);
        assert_eq!(plain.scale, varied.scale);
        assert_ne!(plain.color, varied.color);
        for (plain_c, varied_c) in plain.color.iter().zip(&varied.color) {
            assert!(*varied_c <= 1.0 && *varied_c >= 0.35);
            assert!(*plain_c > *varied_c, "variation did not change the colour");
        }
        distinct.insert((
            (varied.color[0] * 1000.0) as i32,
            (varied.color[1] * 1000.0) as i32,
            (varied.color[2] * 1000.0) as i32,
        ));
    }
    assert!(distinct.len() > 3, "colour variation gave too few colours");
}

#[test]
fn density_patches_and_clearings_shape_the_ground() {
    let sparse = instances(&forest_with(GroundParams {
        density: 0.15,
        ..ground()
    }));
    let dense = instances(&forest_with(GroundParams {
        density: 0.95,
        ..ground()
    }));
    assert!(
        sparse.len() * 2 < dense.len(),
        "density did not fill the ground"
    );
    let cell = ground_cell_size(&forest_with(ground()));
    assert!(cell > 0.0 && cell.is_finite());

    // Patches gather plants into beds: the count between 4x4 quadrants varies
    // more when patches are on than when the density is even.
    let bucket_spread = |patches: f32| -> f64 {
        let forest = forest_with(GroundParams {
            patches,
            clearings: 0.0,
            density: 0.75,
            ..ground()
        });
        let plants = instances(&forest);
        let mut buckets = [0usize; 16];
        for plant in &plants {
            let col = (((plant.position[0] + 14.0) / 7.0).floor() as i32).clamp(0, 3) as usize;
            let row = (((plant.position[1] + 14.0) / 7.0).floor() as i32).clamp(0, 3) as usize;
            buckets[row * 4 + col] += 1;
        }
        let mean = plants.len() as f64 / 16.0;
        let variance = buckets
            .iter()
            .map(|count| {
                let d = *count as f64 - mean;
                d * d
            })
            .sum::<f64>()
            / 16.0;
        variance.sqrt() / mean.max(1.0)
    };
    let even = bucket_spread(0.0);
    let patched = bucket_spread(1.0);
    assert!(
        patched > even * 1.35,
        "patches did not gather the ground: even {even:.3}, patched {patched:.3}"
    );

    // Clearings leave open ground: fewer plants and more empty 2 m cells.
    let open = forest_with(GroundParams {
        clearings: 0.0,
        density: 0.7,
        ..ground()
    });
    let cleared = forest_with(GroundParams {
        clearings: 0.75,
        density: 0.7,
        ..ground()
    });
    let open_plants = instances(&open);
    let cleared_plants = instances(&cleared);
    assert!(!cleared_plants.is_empty());
    assert!(
        cleared_plants.len() * 10 < open_plants.len() * 8,
        "clearings did not remove enough plants: {} vs {}",
        cleared_plants.len(),
        open_plants.len()
    );
    let empty_cells = |plants: &[grove::tree::ground::GroundPlantInstance]| -> usize {
        let mut occupied = std::collections::BTreeSet::new();
        for plant in plants {
            let cx = (plant.position[0] / 2.0).floor() as i32;
            let cz = (plant.position[1] / 2.0).floor() as i32;
            occupied.insert((cx, cz));
        }
        let total = 14 * 14;
        total - occupied.len().min(total)
    };
    assert!(
        empty_cells(&cleared_plants) > empty_cells(&open_plants) + 8,
        "clearings did not open bare patches"
    );
}

#[test]
fn ground_saves_in_scenes_presets_and_cli_exports_its_own_materials() {
    let dir = tempfile::tempdir().expect("temp dir");
    let base = params();
    let materials = materials();
    let ground = GroundParams {
        seed: 777,
        density: 0.8,
        height: 1.3,
        color_variation: 0.5,
        patches: 0.4,
        clearings: 0.15,
        ..ground()
    };
    let forest = forest_with(ground.clone());

    // Scene JSON keeps the whole ground layer.
    let mut scene = SceneFile::new(base.clone(), materials.clone(), Wind::default(), 2, 1.0);
    scene.mode = SceneMode::Forest;
    scene.forest = forest.clone();
    let scene_back =
        SceneFile::from_json(&scene.to_json().expect("scene json")).expect("load scene");
    assert_eq!(
        scene_back.forest.ground_layer,
        forest.ground_layer.clamped()
    );

    // A reusable forest preset keeps the ground layer too.
    let current = SpeciesFile::from_plant("Oak", &base, &materials);
    let preset = grove::reuse::SetupPreset::from_forest("Ground wood", &forest, &current);
    let preset_scene = preset.to_scene().expect("preset scene");
    assert_eq!(
        preset_scene.forest.ground_layer,
        forest.ground_layer.clamped()
    );

    // CLI export from a forest file with ground on writes ground nodes and
    // materials into forest.glb and the ground settings into forest.json.
    let file = dir.path().join("ground_forest.json");
    std::fs::write(
        &file,
        serde_json::to_string_pretty(&forest).expect("forest json"),
    )
    .expect("write forest file");
    let glb = dir.path().join("wood.glb");
    let output = grove(&[
        "export",
        "--species",
        OAK,
        "--format",
        "glb",
        "--out",
        glb.to_str().expect("glb"),
        "--forest-file",
        file.to_str().expect("forest"),
    ]);
    assert!(
        output.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("ground plants"), "summary: {text}");
    let json_path = dir.path().join("forest.json");
    let json_text = std::fs::read_to_string(&json_path).expect("forest.json");
    let value: Value = serde_json::from_str(&json_text).expect("forest.json parses");
    let block = &value["forest"]["ground_layer"];
    assert_eq!(block["on"], true);
    assert_eq!(block["seed"], 777);
    assert!((block["density"].as_f64().unwrap() - 0.8).abs() < 1e-5);
    assert_eq!(block["species"].as_array().unwrap().len(), 5);
    let loaded = agent::load_forest_file(&json_path).expect("reload forest.json");
    assert_eq!(loaded.ground_layer, forest.ground_layer.clamped());
    assert_eq!(
        instances(&loaded),
        instances(&forest),
        "reload grew other ground"
    );

    let bytes = std::fs::read(&glb).expect("glb");
    let doc = glb_json(&bytes);
    let names = material_names(&doc);
    for kind in GroundPlant::ALL {
        let material = format!("ground_{}", kind.id());
        assert!(
            names.iter().any(|name| name == &material),
            "missing material {material} in {names:?}"
        );
        assert!(
            node_names(&doc).iter().any(|name| name == &material),
            "missing ground node {material}"
        );
    }
    // Ground materials carry the kind colour and the ground primitive has
    // per-vertex colours, so the exported ground varies like the viewport.
    let grass = doc["materials"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "ground_grass")
        .expect("grass material");
    let expected = GroundPlant::Grass.base_color();
    let factor = grass["pbrMetallicRoughness"]["baseColorFactor"]
        .as_array()
        .unwrap();
    assert!((factor[0].as_f64().unwrap() - expected[0] as f64).abs() < 1e-4);
    assert_eq!(grass["doubleSided"], true);
    let ground_mesh = doc["meshes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "ground_grass")
        .expect("grass mesh");
    assert!(ground_mesh["primitives"][0]["attributes"]["COLOR_0"].is_number());

    // The shared-mesh route also carries the ground nodes and materials.
    let trees = grove::tree::forest::ForestScene::build_export_at_with_variation_and_materials(
        &base,
        &materials,
        &forest,
        &Default::default(),
        1.0,
        0,
    );
    let layer = layer(&forest);
    let (shared_doc, _) = grove::export::forest::build_forest_gltf_shared_with_ground(
        &trees.trees,
        &materials,
        Some(&layer),
    )
    .expect("shared gltf with ground");
    let shared_names = material_names(&shared_doc);
    assert!(shared_names.iter().any(|name| name == "ground_ferns"));
    assert!(
        node_names(&shared_doc)
            .iter()
            .any(|name| name == "ground_bushes")
    );

    // Ground off keeps the old forest export without ground nodes.
    let mut plain = forest.clone();
    plain.ground_layer = GroundParams::default();
    let plain_file = dir.path().join("plain.json");
    std::fs::write(
        &plain_file,
        serde_json::to_string_pretty(&plain).expect("plain json"),
    )
    .expect("write plain");
    let plain_glb = dir.path().join("plain.glb");
    let plain_out = grove(&[
        "export",
        "--species",
        OAK,
        "--format",
        "glb",
        "--out",
        plain_glb.to_str().expect("glb"),
        "--forest-file",
        plain_file.to_str().expect("forest"),
    ]);
    assert!(plain_out.status.success());
    let plain_doc = glb_json(&std::fs::read(&plain_glb).expect("plain glb"));
    assert!(
        !material_names(&plain_doc)
            .iter()
            .any(|name| name.starts_with("ground_"))
    );
    let plain_text = String::from_utf8_lossy(&plain_out.stdout);
    assert!(
        !plain_text.contains("ground plants"),
        "plain summary: {plain_text}"
    );
    let plain_json: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.path().join("forest.json")).expect("plain forest json"),
    )
    .expect("plain json parses");
    assert!(plain_json["forest"]["ground_layer"].is_null());
}

#[test]
fn cli_and_mcp_take_ground_flags_and_default_off() {
    let dir = tempfile::tempdir().expect("temp dir");
    let glb = dir.path().join("flags.glb");
    let output = grove(&[
        "export",
        "--species",
        OAK,
        "--format",
        "glb",
        "--out",
        glb.to_str().expect("glb"),
        "--forest",
        "--forest-count",
        "5",
        "--forest-width",
        "18",
        "--forest-depth",
        "18",
        "--ground",
        "on",
        "--ground-seed",
        "321",
        "--ground-density",
        "0.77",
        "--ground-height",
        "1.4",
        "--ground-color",
        "0.3",
        "--ground-patches",
        "0.4",
        "--ground-clearings",
        "0.15",
    ]);
    assert!(
        output.status.success(),
        "cli export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc = glb_json(&std::fs::read(&glb).expect("flags glb"));
    let names = material_names(&doc);
    assert!(names.iter().any(|name| name == "ground_flowers"));
    let json_path = dir.path().join("forest.json");
    let value: Value =
        serde_json::from_str(&std::fs::read_to_string(&json_path).expect("forest json"))
            .expect("json");
    let block = &value["forest"]["ground_layer"];
    assert_eq!(block["on"], true);
    assert_eq!(block["seed"], 321);
    assert!((block["density"].as_f64().unwrap() - 0.77).abs() < 1e-4);
    assert!((block["height"].as_f64().unwrap() - 1.4).abs() < 1e-4);
    assert!((block["color_variation"].as_f64().unwrap() - 0.3).abs() < 1e-4);
    assert!((block["patches"].as_f64().unwrap() - 0.4).abs() < 1e-4);
    assert!((block["clearings"].as_f64().unwrap() - 0.15).abs() < 1e-4);

    // Headless render from the same file works with the ground layer on.
    let png = dir.path().join("ground.png");
    let render = grove(&[
        "render",
        "--species",
        OAK,
        "--size",
        "320x200",
        "--out",
        png.to_str().expect("png"),
        "--forest-file",
        json_path.to_str().expect("forest"),
    ]);
    assert!(
        render.status.success(),
        "render failed: {}",
        String::from_utf8_lossy(&render.stderr)
    );
    assert!(png.is_file());

    // MCP: new_tree and export take the same ground fields.
    let scene_path = dir.path().join("mcp_scene.json");
    let mcp_glb = dir.path().join("mcp.glb");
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
    let init = read();
    assert_eq!(init["result"]["serverInfo"]["name"], "grove");
    send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    send(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "new_tree",
            "arguments": {
                "species": OAK,
                "forest": true,
                "forest_count": 5,
                "forest_width": 18,
                "forest_depth": 18,
                "ground": true,
                "ground_seed": 555,
                "ground_density": 0.6,
                "ground_height": 1.2,
                "ground_color": 0.25,
                "ground_patches": 0.5,
                "ground_clearings": 0.1,
                "out": scene_path.to_str().expect("scene"),
            },
        },
    }));
    let created = read();
    assert_eq!(created["result"]["isError"], false, "{created}");
    send(json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": "export",
            "arguments": {
                "format": "glb",
                "out": mcp_glb.to_str().expect("glb"),
            },
        },
    }));
    let exported = read();
    assert_eq!(exported["result"]["isError"], false, "{exported}");
    let text = exported["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or("");
    assert!(text.contains("ground plants"), "mcp export text: {text}");
    let scene: Value =
        serde_json::from_str(&std::fs::read_to_string(&scene_path).expect("mcp scene"))
            .expect("scene json");
    let block = &scene["forest"]["ground_layer"];
    assert_eq!(block["on"], true);
    assert_eq!(block["seed"], 555);
    assert!((block["density"].as_f64().unwrap() - 0.6).abs() < 1e-4);
    let mcp_doc = glb_json(&std::fs::read(&mcp_glb).expect("mcp glb"));
    assert!(
        material_names(&mcp_doc)
            .iter()
            .any(|name| name == "ground_moss")
    );
    let _ = child.kill();
    let _ = child.wait();

    // The MCP tool list shows the ground fields.
    let mut list_child = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start grove --mcp");
    let mut list_stdin = list_child.stdin.take().expect("stdin");
    let mut list_stdout = BufReader::new(list_child.stdout.take().expect("stdout"));
    writeln!(
        list_stdin,
        "{}",
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "grove-test", "version": "1" },
            },
        })
    )
    .expect("write init");
    list_stdin.flush().expect("flush");
    let mut line = String::new();
    list_stdout.read_line(&mut line).expect("read init");
    writeln!(
        list_stdin,
        "{}",
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
    )
    .expect("write initialized");
    writeln!(
        list_stdin,
        "{}",
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} })
    )
    .expect("write list");
    list_stdin.flush().expect("flush");
    line.clear();
    list_stdout.read_line(&mut line).expect("read list");
    let listed: Value = serde_json::from_str(&line).expect("tools json");
    let tools = listed["result"]["tools"].as_array().expect("tools");
    let export_tool = tools
        .iter()
        .find(|tool| tool["name"] == "export")
        .expect("export tool");
    let properties = export_tool["inputSchema"]["properties"]
        .as_object()
        .expect("export properties");
    for key in [
        "ground",
        "ground_seed",
        "ground_density",
        "ground_height",
        "ground_color",
        "ground_patches",
        "ground_clearings",
    ] {
        assert!(
            properties.contains_key(key),
            "MCP export schema lacks {key}"
        );
    }
    let _ = list_child.kill();
    let _ = list_child.wait();
}

#[test]
fn app_ground_changes_update_the_scene_without_resampling_trees() {
    let render_state = match gpu::headless_render_state() {
        Ok(state) => state,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("headless GPU: {error}"),
    };
    let mut state = AppState::new(
        render_state,
        grove::app::UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 2,
            theme: ThemeMode::Dark,
            leaf_texture: Some("assets/textures/leaf.png".to_owned()),
            file_path: "ground_scene.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    state.set_scene_mode(SceneMode::Forest);
    let before = state.forest_scene().expect("forest scene").trees[0]
        .mesh
        .clone();
    let mut ground = GroundParams {
        on: true,
        density: 0.7,
        ..GroundParams::default()
    };
    ground.seed = 1234;
    state.set_ground(ground.clone());
    assert_eq!(state.ground_params(), ground.clamped());
    let scene = state.forest_scene().expect("forest scene");
    assert_eq!(scene.forest.ground_layer, ground.clamped());
    assert_eq!(
        scene.trees[0].mesh, before,
        "changing the ground layer resampled the trees"
    );
    assert!(
        state.forest_params().same_layout(&ForestParams {
            ground_layer: GroundParams::default(),
            ..state.forest_params().clone()
        }),
        "a ground change must not resample the whole forest"
    );
    // The layer is grown for the current settings.
    let grown = layer(state.forest_params());
    assert_eq!(grown.len(), instances(state.forest_params()).len());
    assert!(!grown.is_empty());
    state.set_ground_on(false);
    assert!(!state.ground_params().on);
    assert!(layer(state.forest_params()).is_empty());
}
