//! Multi-species forests: shares, clustering, spacing, deterministic seed,
//! `forest.json`, GLB species names and headless render.

use grove::export::forest::{
    export_forest_glb, export_forest_glb_shared, export_forest_json, forest_json_text,
};
use grove::model::{Materials, TreeParams, Wind};
use grove::scene::SceneFile;
use grove::tree::forest::{
    self, ForestParams, ForestScene, ForestSpecies, ForestVariation, ScatterMode, SceneMode,
};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

const OAK: &str = "examples/species/meadow_oak.species.json";
const PALM: &str = "examples/species/island_palm.species.json";
const GRASS: &str = "examples/species/meadow_grass.species.json";

fn params() -> TreeParams {
    TreeParams {
        branch_count: 3,
        children_per_split: 2,
        levels: 2,
        leaf_density: 0.3,
        radial_segments: 4,
        segments_per_branch: 2,
        ..TreeParams::default()
    }
}

fn two_species(count: u32) -> ForestParams {
    ForestParams {
        count,
        width: 36.0,
        depth: 36.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        species: vec![
            ForestSpecies::from_file(OAK, 60.0),
            ForestSpecies::from_file(PALM, 40.0),
        ],
        ..ForestParams::default()
    }
}

fn species_file(path: &str) -> grove::species::SpeciesFile {
    grove::species::load_any_species_file(Path::new(path)).expect("species file")
}

#[test]
fn two_species_forest_gets_roughly_the_requested_shares() {
    let forest = two_species(20);
    let list = forest::instances(&forest);
    assert_eq!(list.len(), 20);
    let oak = list.iter().filter(|tree| tree.species == 0).count();
    let palm = list.iter().filter(|tree| tree.species == 1).count();
    assert_eq!((oak, palm), (12, 8), "60/40 of 20 trees");

    // An odd count rounds by largest remainder, so the shares stay close.
    let odd = forest::instances(&two_species(19));
    let oak = odd.iter().filter(|tree| tree.species == 0).count();
    let palm = odd.iter().filter(|tree| tree.species == 1).count();
    assert_eq!(oak + palm, 19);
    assert!(
        (oak as f32 / 19.0 - 0.6).abs() <= 0.06,
        "oak share {oak}/19"
    );
    assert!(
        (palm as f32 / 19.0 - 0.4).abs() <= 0.06,
        "palm share {palm}/19"
    );

    // Three species with shares 50/30/20.
    let mut mixed = two_species(30);
    mixed.species = vec![
        ForestSpecies::from_file(OAK, 50.0),
        ForestSpecies::from_file(PALM, 30.0),
        ForestSpecies::from_file(GRASS, 20.0),
    ];
    let list = forest::instances(&mixed);
    let counts =
        [0u32, 1, 2].map(|species| list.iter().filter(|tree| tree.species == species).count());
    assert_eq!(counts, [15, 9, 6]);

    // The built trees carry the species name and come from the species file.
    let built = ForestScene::build_export_at_with_variation(
        &params(),
        &two_species(10),
        &ForestVariation::default(),
        1.0,
        0,
    );
    assert_eq!(built.len(), 10);
    assert!(
        built
            .trees
            .iter()
            .any(|tree| tree.species_name == "Meadow oak")
    );
    assert!(
        built
            .trees
            .iter()
            .any(|tree| tree.species_name == "Island palm")
    );
    assert!(built.trees.iter().any(|tree| tree.instance.species == 0));
    assert!(built.trees.iter().any(|tree| tree.instance.species == 1));
    let palm_height = species_file(PALM).params().trunk_height;
    let oak_height = species_file(OAK).params().trunk_height;
    assert_ne!(palm_height, oak_height, "the two species differ in shape");
}

#[test]
fn the_same_seed_gives_the_same_mixed_clustered_forest() {
    let forest = ForestParams {
        cluster_strength: 0.85,
        cluster_size: 12.0,
        tilt_degrees: 4.0,
        spacing: 1.2,
        species: vec![
            ForestSpecies::from_file(OAK, 50.0),
            ForestSpecies::from_file(PALM, 30.0),
            ForestSpecies::from_file(GRASS, 20.0),
        ],
        ..two_species(24)
    };
    assert_eq!(forest::instances(&forest), forest::instances(&forest));
    let a = ForestScene::build_export_at_with_variation(
        &params(),
        &forest,
        &ForestVariation::default(),
        1.0,
        0,
    );
    let b = ForestScene::build_export_at_with_variation(
        &params(),
        &forest,
        &ForestVariation::default(),
        1.0,
        0,
    );
    assert_eq!(a.len(), b.len());
    for (left, right) in a.trees.iter().zip(&b.trees) {
        assert_eq!(left.instance, right.instance);
        assert_eq!(left.species_name, right.species_name);
        assert_eq!(left.mesh, right.mesh, "one seed must grow one forest");
    }
    let mut another = forest.clone();
    another.seed += 1;
    assert_ne!(forest::instances(&forest), forest::instances(&another));
}

#[test]
fn zero_cluster_strength_matches_the_old_even_grid() {
    let forest = ForestParams {
        count: 24,
        width: 48.0,
        depth: 24.0,
        spacing: 0.0,
        jitter: 0.4,
        cluster_strength: 0.0,
        cluster_size: 7.0,
        ..ForestParams::default()
    };
    let list = forest::instances(&forest);
    assert_eq!(list.len(), 24);

    // At strength 0, cluster size does nothing and the layout is the old grid.
    let mut other_size = forest.clone();
    other_size.cluster_size = 31.0;
    assert_eq!(list, forest::instances(&other_size));

    let count = forest.count;
    let aspect = forest.width / forest.depth;
    let columns = ((count as f32 * aspect).sqrt().round() as u32).clamp(1, count);
    let rows = count.div_ceil(columns);
    let cell_width = forest.width / columns as f32;
    let cell_depth = forest.depth / rows as f32;
    let mut cells = BTreeSet::new();
    for tree in &list {
        // Jitter stays inside half a cell, so every tree stays in its own cell.
        let column = ((tree.position[0] + forest.width * 0.5) / cell_width).floor() as u32;
        let row = ((tree.position[1] + forest.depth * 0.5) / cell_depth).floor() as u32;
        let column = column.min(columns - 1);
        let row = row.min(rows - 1);
        assert!(cells.insert((column, row)), "two trees share one grid cell");
        let expected_column = tree.index % columns;
        let expected_row = tree.index / columns;
        assert_eq!(
            (column, row),
            (expected_column, expected_row),
            "tree {} left its old grid cell",
            tree.index
        );
        assert_eq!(tree.species, 0, "no species list keeps the implicit tree");
        assert_eq!(tree.tilt_degrees, [0.0, 0.0]);
    }

    // A positive strength groups the trees and leaves clearings, so the
    // layout is no longer the old even grid.
    let mut clustered = forest.clone();
    clustered.cluster_strength = 1.0;
    clustered.cluster_size = 12.0;
    let grouped = forest::instances(&clustered);
    assert_ne!(list, grouped, "cluster strength must change the layout");
    let mut clustered_other_size = clustered.clone();
    clustered_other_size.cluster_size = 18.0;
    assert_ne!(
        grouped,
        forest::instances(&clustered_other_size),
        "cluster size must shape the patches"
    );
}

#[test]
fn spacing_floor_holds_in_a_mixed_clustered_forest() {
    let forest = ForestParams {
        count: 90,
        width: 44.0,
        depth: 44.0,
        spacing: 3.5,
        cluster_strength: 0.9,
        cluster_size: 13.0,
        tilt_degrees: 3.0,
        species: vec![
            ForestSpecies::from_file(OAK, 50.0),
            ForestSpecies::from_file(PALM, 30.0),
            ForestSpecies::from_file(GRASS, 20.0),
        ],
        ..ForestParams::default()
    };
    let list = forest::instances(&forest);
    assert!(
        list.len() >= 20,
        "the forest placed only {} trees",
        list.len()
    );
    for (index, tree) in list.iter().enumerate() {
        for other in &list[index + 1..] {
            let dx = tree.position[0] - other.position[0];
            let dz = tree.position[1] - other.position[1];
            let distance = (dx * dx + dz * dz).sqrt();
            assert!(
                distance >= forest.spacing - 1e-3,
                "trees {:.2} m apart are below the {:.2} m spacing floor",
                distance,
                forest.spacing
            );
        }
    }
}

#[test]
fn per_tree_species_is_written_to_forest_json_and_glb_node_names() {
    let forest = ForestParams {
        cluster_strength: 0.6,
        cluster_size: 10.0,
        ..two_species(6)
    };
    let scene = ForestScene::build_export_at_with_variation(
        &params(),
        &forest,
        &ForestVariation::default(),
        1.0,
        0,
    );
    assert_eq!(scene.len(), 6);
    let expected: Vec<String> = scene
        .trees
        .iter()
        .map(|tree| tree.species_name.clone())
        .collect();
    assert!(expected.iter().all(|name| !name.is_empty()));

    let dir = tempfile::tempdir().expect("temp dir");
    let glb = dir.path().join("forest.glb");
    export_forest_glb(&glb, &scene.trees, &Materials::default()).expect("export glb");
    let document = gltf::Gltf::open(&glb).expect("open glb");
    let nodes: Vec<(String, usize)> = document
        .document
        .nodes()
        .map(|node| {
            (
                node.name().unwrap_or("").to_owned(),
                node.mesh().map(|mesh| mesh.index()).unwrap_or(usize::MAX),
            )
        })
        .collect();
    assert_eq!(nodes.len(), scene.len(), "one node per tree");
    let names: BTreeSet<String> = nodes.iter().map(|(name, _)| name.clone()).collect();
    assert_eq!(names.len(), nodes.len(), "names are unique");
    for ((name, _), species) in nodes.iter().zip(&expected) {
        let slug = match species.as_str() {
            "Meadow oak" => "meadow_oak",
            "Island palm" => "island_palm",
            other => panic!("unexpected species {other}"),
        };
        assert!(
            name.ends_with(slug),
            "node name {name} must carry species {slug}"
        );
        assert!(
            name.starts_with("tree_"),
            "node name {name} lost its tree prefix"
        );
        assert!(name.len() < 64, "node name {name} is too long");
    }

    // The shared-mesh route also names every node and uses one mesh per species.
    let shared = dir.path().join("forest_shared.glb");
    export_forest_glb_shared(&shared, &scene.trees, &Materials::default()).expect("shared glb");
    let shared_doc = gltf::Gltf::open(&shared).expect("open shared glb");
    let shared_names: BTreeSet<String> = shared_doc
        .document
        .nodes()
        .map(|node| node.name().unwrap_or("").to_owned())
        .collect();
    assert_eq!(shared_names, names);
    assert!(
        shared_doc.document.meshes().count() <= 2,
        "one shared mesh per species"
    );

    let json_path = dir.path().join("forest.json");
    export_forest_json(&json_path, &scene.trees).expect("export forest json");
    let json: Value =
        serde_json::from_str(&std::fs::read_to_string(&json_path).expect("read json"))
            .expect("forest json parses");
    let entries = json["trees"].as_array().expect("trees array");
    assert_eq!(entries.len(), scene.len());
    let json_names: BTreeSet<String> = entries
        .iter()
        .map(|entry| entry["name"].as_str().expect("name").to_owned())
        .collect();
    assert_eq!(json_names, names, "forest.json names match the GLB nodes");
    for (entry, tree) in entries.iter().zip(&scene.trees) {
        assert_eq!(
            entry["species"].as_str().expect("species"),
            tree.species_name
        );
        assert_eq!(entry["position"].as_array().expect("position").len(), 3);
        assert_eq!(entry["rotation"].as_array().expect("rotation").len(), 4);
        assert!(entry["scale"].as_f64().expect("scale") > 0.0);
        assert!(entry["rotation_degrees"].as_f64().is_some());
        assert!(entry["tilt_degrees"].as_array().is_some());
    }
    assert!(
        forest_json_text(&scene.trees)
            .expect("text")
            .contains("Meadow oak")
    );
}

#[test]
fn headless_render_draws_a_forest_scene() {
    let forest = ForestParams {
        count: 6,
        width: 18.0,
        depth: 18.0,
        spacing: 1.0,
        cluster_strength: 0.8,
        cluster_size: 8.0,
        tilt_degrees: 4.0,
        species: vec![
            ForestSpecies::from_file(OAK, 50.0),
            ForestSpecies::from_file(PALM, 50.0),
        ],
        ..ForestParams::default()
    };
    let mut scene = SceneFile::new(params(), Materials::default(), Wind::default(), 3, 1.0);
    scene.mode = SceneMode::Forest;
    scene.forest = forest;
    let dir = tempfile::tempdir().expect("temp dir");
    let out = dir.path().join("forest_preview.png");
    let summary = grove::agent::render_scene(&scene, &out, 480, 300, "lit").expect("render forest");
    assert!(summary.contains("forest preview"), "summary: {summary}");
    assert!(summary.contains("6 trees"), "summary: {summary}");
    let image = image::open(&out).expect("open rendered forest");
    assert_eq!((image.width(), image.height()), (480, 300));
    // The frame must not be a blank background: tree pixels differ from the corner.
    let rgb = image.to_rgb8();
    let background = rgb.get_pixel(0, 0);
    let changed = rgb.pixels().filter(|pixel| *pixel != background).count();
    assert!(
        changed > 500,
        "the forest preview has only {changed} non-background pixels"
    );
}

fn grove(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(args)
        .output()
        .expect("run grove")
}

#[test]
fn cli_exports_and_renders_a_mixed_forest_with_flags() {
    let dir = tempfile::tempdir().expect("temp dir");
    let model = dir.path().join("forest.glb");
    let oak_arg = format!("{OAK}:60");
    let palm_arg = format!("{PALM}:40");
    let output = grove(&[
        "export",
        "--species",
        OAK,
        "--format",
        "glb",
        "--out",
        model.to_str().expect("out"),
        "--forest-species",
        &oak_arg,
        "--forest-species",
        &palm_arg,
        "--forest-width",
        "30",
        "--forest-depth",
        "20",
        "--forest-density",
        "2.0",
        "--forest-spacing",
        "2.0",
        "--forest-cluster",
        "0.8",
        "--forest-cluster-size",
        "10",
        "--forest-tilt",
        "4",
        "--forest-seed",
        "19",
    ]);
    assert!(
        output.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json_path = dir.path().join("forest.json");
    assert!(
        json_path.exists(),
        "forest.json must sit next to forest.glb"
    );
    let json: Value =
        serde_json::from_str(&std::fs::read_to_string(&json_path).expect("read json"))
            .expect("json parses");
    let trees = json["trees"].as_array().expect("trees");
    assert_eq!(trees.len(), 12, "density 2.0 over 30x20 m gives 12 trees");
    let species: BTreeSet<&str> = trees
        .iter()
        .map(|entry| entry["species"].as_str().expect("species"))
        .collect();
    assert!(species.contains("Meadow oak"));
    assert!(species.contains("Island palm"));
    for entry in trees {
        let name = entry["name"].as_str().expect("name");
        assert!(
            name.ends_with("meadow_oak") || name.ends_with("island_palm"),
            "bad node name {name}"
        );
    }
    let document = gltf::Gltf::open(&model).expect("open glb");
    let node_names: BTreeSet<String> = document
        .document
        .nodes()
        .map(|node| node.name().unwrap_or("").to_owned())
        .collect();
    let json_names: BTreeSet<String> = trees
        .iter()
        .map(|entry| entry["name"].as_str().expect("name").to_owned())
        .collect();
    assert_eq!(node_names, json_names);

    // CLI render draws a forest without opening the app.
    let png = dir.path().join("forest.png");
    let render = grove(&[
        "render",
        "--species",
        OAK,
        "--out",
        png.to_str().expect("png"),
        "--size",
        "320x200",
        "--forest-species",
        &oak_arg,
        "--forest-species",
        &palm_arg,
        "--forest-count",
        "5",
        "--forest-cluster",
        "0.8",
        "--forest-seed",
        "5",
    ]);
    assert!(
        render.status.success(),
        "render failed: {}",
        String::from_utf8_lossy(&render.stderr)
    );
    let image = image::open(&png).expect("open png");
    assert_eq!((image.width(), image.height()), (320, 200));
    assert!(
        String::from_utf8_lossy(&render.stdout).contains("forest preview"),
        "render output: {}",
        String::from_utf8_lossy(&render.stdout)
    );

    // A forest JSON file names species, density and cluster settings too.
    let forest_file = dir.path().join("mixed.json");
    let settings = ForestParams {
        width: 24.0,
        depth: 24.0,
        placement: ScatterMode::Density,
        density: 1.5,
        spacing: 1.5,
        cluster_strength: 0.7,
        cluster_size: 9.0,
        tilt_degrees: 2.0,
        species: vec![
            ForestSpecies::from_file(OAK, 1.0),
            ForestSpecies::from_file(PALM, 1.0),
        ],
        ..ForestParams::default()
    };
    std::fs::write(
        &forest_file,
        serde_json::to_string_pretty(&settings).expect("write forest file"),
    )
    .expect("forest file");
    let via_file = dir.path().join("via_file.glb");
    let output = grove(&[
        "export",
        "--species",
        OAK,
        "--format",
        "glb",
        "--out",
        via_file.to_str().expect("out"),
        "--forest-file",
        forest_file.to_str().expect("forest file"),
    ]);
    assert!(
        output.status.success(),
        "forest-file export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.path().join("forest.json")).expect("read json"),
    )
    .expect("json parses");
    let count = json["trees"].as_array().expect("trees").len();
    assert!(
        (count as i64 - 9).abs() <= 2,
        "density 1.5 over 24x24 m should give about 9 trees, got {count}"
    );
}
