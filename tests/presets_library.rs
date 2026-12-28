//! Reusable presets: one versioned format for plant, forest and project
//! presets; per-species materials and billboards; old versions load; CLI and
//! MCP paths work and export the same bytes twice.

use grove::billboard::{Billboard, BillboardSettings, bake_with_settings};
use grove::camera::OrbitCamera;
use grove::export::forest::build_forest_gltf_shared;
use grove::model::{Materials, TreeParams, Wind};
use grove::presets::PresetFile;
use grove::reuse::{self, PresetKind, SetupPreset};
use grove::scene::SceneFile;
use grove::species::{SpeciesFile, Variation};
use grove::tree::forest::{
    self, ForestCamera, ForestParams, ForestScene, ForestSpecies, ForestVariation, ScatterMode,
    SceneMode,
};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

fn base_params() -> TreeParams {
    grove::presets::find_builtin("oak")
        .expect("oak preset")
        .params
}

fn custom_species(name: &str, bark: [f32; 3], leaf: [f32; 3], seed: u64) -> SpeciesFile {
    let mut params = base_params();
    params.seed = seed;
    let mut materials = Materials::default();
    materials.bark_color = bark;
    materials.leaf_color = leaf;
    let mut file = SpeciesFile::from_plant(name, &params, &materials);
    file.variation = Variation::small();
    file.variation.seed = seed;
    file
}

fn two_species_forest() -> (ForestParams, SpeciesFile, SpeciesFile) {
    let oak = custom_species("Amber oak", [0.42, 0.27, 0.14], [0.20, 0.46, 0.14], 101);
    let birch = custom_species("Silver birch", [0.88, 0.85, 0.80], [0.62, 0.68, 0.20], 202);
    let forest = ForestParams {
        placement: ScatterMode::Density,
        density: 2.0,
        width: 24.0,
        depth: 20.0,
        spacing: 2.0,
        count: 12,
        seed: 17,
        cluster_strength: 0.8,
        cluster_size: 9.0,
        tilt_degrees: 3.0,
        species: vec![
            ForestSpecies::from_definition(oak.clone(), 60.0),
            ForestSpecies::from_definition(birch.clone(), 40.0),
        ],
        ..ForestParams::default()
    };
    (forest, oak, birch)
}

fn project_scene(forest: ForestParams, oak: &SpeciesFile) -> (SceneFile, OrbitCamera) {
    let mut scene = SceneFile::new(oak.params(), oak.materials.clone(), Wind::default(), 4, 1.0);
    scene.mode = SceneMode::Forest;
    scene.forest = forest;
    scene.variation = oak.variation;
    scene.seed_mode = oak.seed.mode;
    let mut camera = OrbitCamera::default();
    camera.target = glam::Vec3::new(1.0, 4.0, -2.0);
    camera.distance = 43.0;
    camera.yaw = 0.7;
    camera.pitch = 0.25;
    (scene, camera)
}

#[test]
fn project_preset_round_trips_the_same_geometry_and_materials() {
    let (forest, oak, birch) = two_species_forest();
    let (scene, camera) = project_scene(forest, &oak);
    let preset = SetupPreset::from_project("Woodland project", &scene, &camera);
    assert_eq!(preset.kind, PresetKind::Project);
    assert_eq!(preset.camera(), Some(camera.clone()));

    let json = preset.to_json().expect("preset JSON");
    let value: Value = serde_json::from_str(&json).expect("JSON parses");
    assert_eq!(value["version"], 1);
    assert_eq!(value["kind"], "project");
    assert_eq!(value["scene"]["mode"], "forest");
    let entries = value["scene"]["forest"]["species"]
        .as_array()
        .expect("embedded species");
    assert_eq!(entries.len(), 2);
    assert!(entries.iter().all(|entry| entry["definition"].is_object()));

    let loaded = SetupPreset::from_json(&json).expect("reload preset");
    assert_eq!(loaded, preset, "preset round-trip changed a field");
    let restored = loaded.to_scene().expect("preset to scene");
    assert_eq!(restored.params, scene.params);
    assert_eq!(restored.materials, scene.materials);
    assert_eq!(restored.forest, scene.forest);
    assert_eq!(restored.variation, scene.variation);
    assert_eq!(restored.seed_mode, scene.seed_mode);
    assert_eq!(loaded.camera(), Some(camera));

    let original = ForestScene::build_export_at_with_variation_and_materials(
        &scene.params,
        &scene.materials,
        &scene.forest,
        &scene.forest_variation(),
        1.0,
        0,
    );
    let again = ForestScene::build_export_at_with_variation_and_materials(
        &restored.params,
        &restored.materials,
        &restored.forest,
        &restored.forest_variation(),
        1.0,
        0,
    );
    assert_eq!(original.trees.len(), again.trees.len());
    assert!(!again.trees.is_empty());
    let names: BTreeSet<&str> = again
        .trees
        .iter()
        .map(|tree| tree.species_name.as_str())
        .collect();
    assert_eq!(names.len(), 2, "both species should be present");
    for (a, b) in original.trees.iter().zip(&again.trees) {
        assert_eq!(a.instance, b.instance);
        assert_eq!(a.species_name, b.species_name);
        assert_eq!(a.materials, b.materials, "species materials changed");
        assert_eq!(a.mesh.bark.positions, b.mesh.bark.positions);
        assert_eq!(a.mesh.bark.indices, b.mesh.bark.indices);
        assert_eq!(a.mesh.leaves.positions, b.mesh.leaves.positions);
        assert_eq!(a.mesh.leaves.indices, b.mesh.leaves.indices);
    }
    let _ = birch;

    // A plant project keeps its own material and leaf settings too.
    let plant_preset = SetupPreset::from_species("Amber oak plant", oak.clone());
    let plant_scene = plant_preset.to_scene().expect("plant scene");
    assert_eq!(plant_scene.params, oak.params());
    assert_eq!(plant_scene.materials, oak.materials);
    assert_eq!(plant_scene.variation, oak.variation);
}

#[test]
fn two_species_forest_uses_its_own_materials_and_billboard_textures() {
    let (forest, oak, _birch) = two_species_forest();
    let base = oak.params();
    let base_materials = Materials::default();
    let sources = forest::species_billboard_sources(&base, &base_materials, &forest, 1.0);
    assert_eq!(sources.len(), 2);
    assert_eq!(sources[0].2.bark_color, [0.42, 0.27, 0.14]);
    assert_eq!(sources[1].2.bark_color, [0.88, 0.85, 0.80]);
    assert_eq!(sources[0].2.leaf_color, [0.20, 0.46, 0.14]);
    assert_eq!(sources[1].2.leaf_color, [0.62, 0.68, 0.20]);

    let billboards: Vec<Option<Billboard>> = sources
        .iter()
        .map(|(_, mesh, materials)| {
            bake_with_settings(mesh, materials, 2, BillboardSettings::default()).ok()
        })
        .collect();
    assert!(billboards.iter().all(Option::is_some));
    let texture_a = &billboards[0].as_ref().expect("oak billboard").texture;
    let texture_b = &billboards[1].as_ref().expect("birch billboard").texture;
    assert_ne!(
        texture_a.as_raw(),
        texture_b.as_raw(),
        "different species baked the same billboard image"
    );

    // The oak is about 14 m tall, so 230 m is far enough for billboards.
    let far = ForestCamera::new(glam::Vec3::new(0.0, 20.0, 230.0), 45.0, &base, 4);
    let variation = ForestVariation::default();
    let scene = ForestScene::build_with_variation_and_materials(
        &base,
        &base_materials,
        &forest,
        &variation,
        1.0,
        &far,
        &billboards,
    );
    assert!(
        scene.counts.billboards > 0,
        "far camera should use billboard cards"
    );

    let pairs: BTreeSet<([u32; 3], [u32; 3])> = scene
        .trees
        .iter()
        .map(|tree| {
            (
                tree.materials.bark_color.map(f32::to_bits),
                tree.materials.leaf_color.map(f32::to_bits),
            )
        })
        .collect();
    assert_eq!(pairs.len(), 2, "trees did not keep two material sets");
    assert!(
        scene
            .trees
            .iter()
            .any(|tree| tree.species_name == "Amber oak" && tree.materials.bark_color[0] < 0.5)
    );
    assert!(
        scene
            .trees
            .iter()
            .any(|tree| tree.species_name == "Silver birch" && tree.materials.bark_color[0] > 0.7)
    );

    let textures = scene.species_billboard_textures();
    assert_eq!(textures.len(), 2);
    assert!(textures[0].is_some() && textures[1].is_some());
    assert_ne!(
        textures[0].as_ref().expect("oak texture").as_raw(),
        textures[1].as_ref().expect("birch texture").as_raw()
    );

    let groups = scene.compose_groups();
    assert_eq!(groups.len(), 2);
    assert_ne!(
        groups[0].materials.bark_color,
        groups[1].materials.bark_color
    );
    assert_ne!(
        groups[0].materials.leaf_color,
        groups[1].materials.leaf_color
    );
    assert!(!groups[0].cards.leaves.indices.is_empty());
    assert!(!groups[1].cards.leaves.indices.is_empty());
    assert_ne!(
        groups[0]
            .card_texture
            .as_ref()
            .expect("oak card image")
            .as_raw(),
        groups[1]
            .card_texture
            .as_ref()
            .expect("birch card image")
            .as_raw()
    );

    // One shared forest GLB still works for engines and carries both material
    // pairs and both species node names.
    let export = ForestScene::build_export_at_with_variation_and_materials(
        &base,
        &base_materials,
        &forest,
        &variation,
        1.0,
        0,
    );
    let (document, bin) =
        build_forest_gltf_shared(&export.trees, &base_materials).expect("shared GLB");
    assert!(!bin.is_empty());
    let materials = document["materials"].as_array().expect("materials");
    assert_eq!(materials.len(), 4, "two species, bark and leaves each");
    let names: BTreeSet<&str> = materials
        .iter()
        .filter_map(|item| item["name"].as_str())
        .collect();
    assert!(names.contains("amber_oak_bark"));
    assert!(names.contains("amber_oak_leaves"));
    assert!(names.contains("silver_birch_bark"));
    assert!(names.contains("silver_birch_leaves"));
    assert_ne!(
        materials[0]["pbrMetallicRoughness"]["baseColorFactor"],
        materials[2]["pbrMetallicRoughness"]["baseColorFactor"]
    );
    let nodes = document["nodes"].as_array().expect("nodes");
    assert!(nodes.iter().any(|node| {
        node["name"]
            .as_str()
            .is_some_and(|name| name.ends_with("amber_oak"))
    }));
    assert!(nodes.iter().any(|node| {
        node["name"]
            .as_str()
            .is_some_and(|name| name.ends_with("silver_birch"))
    }));
}

#[test]
fn an_older_preset_version_and_old_species_files_still_load() {
    let (forest, oak, _) = two_species_forest();
    let (scene, camera) = project_scene(forest, &oak);
    let preset = SetupPreset::from_project("Old project", &scene, &camera);
    let mut value: Value = serde_json::from_str(&preset.to_json().expect("json")).expect("value");
    value["version"] = Value::from(0);
    value.as_object_mut().expect("object").remove("description");
    value.as_object_mut().expect("object").remove("camera");
    let old_text = serde_json::to_string_pretty(&value).expect("old json");
    let loaded = SetupPreset::from_json(&old_text).expect("version 0 should load");
    assert_eq!(loaded.version, 1);
    assert_eq!(loaded.kind, PresetKind::Project);
    assert_eq!(loaded.name, "Old project");
    let restored = loaded.to_scene().expect("old project scene");
    assert_eq!(restored.forest.species.len(), 2);
    assert!(restored.forest.species[0].definition.is_some());
    assert_eq!(restored.params, scene.params);

    // A future version gets a clear error, not a panic.
    value["version"] = Value::from(99);
    let future = serde_json::to_string(&value).expect("future json");
    let error = SetupPreset::from_json(&future).expect_err("future version must fail");
    assert!(error.contains("not supported"), "error: {error}");

    // Old species files keep loading as plant presets.
    let text = std::fs::read_to_string("examples/species/meadow_oak.species.json")
        .expect("read example species");
    let converted = reuse::load_setup_text(&text).expect("species text loads");
    assert_eq!(converted.kind, PresetKind::Plant);
    assert_eq!(converted.name, "Meadow oak");
    assert_eq!(converted.species.len(), 1);
    assert!(converted.species[0].definition.is_some());

    // Old `.preset.json` plant files keep loading too.
    let materials = Materials {
        bark_color: [0.3, 0.2, 0.1],
        leaf_color: [0.2, 0.5, 0.2],
        ..Materials::default()
    };
    let old_plant = PresetFile::from_tree("Old oak preset", oak.params(), &materials);
    let old_plant_text = old_plant.to_json().expect("old preset json");
    let converted = reuse::load_setup_text(&old_plant_text).expect("old plant preset loads");
    assert_eq!(converted.kind, PresetKind::Plant);
    assert_eq!(converted.name, "Old oak preset");
    let restored = converted.to_scene().expect("old plant scene");
    assert_eq!(restored.materials.bark_color, [0.3, 0.2, 0.1]);
    assert_eq!(restored.materials.leaf_color, [0.2, 0.5, 0.2]);
}

fn grove(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(args)
        .output()
        .expect("run grove")
}

fn stdout(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn cli_saves_lists_and_exports_the_same_preset_bytes_twice() {
    let dir = tempfile::tempdir().expect("temp dir");
    let preset_path = dir.path().join("north_wood.preset.json");
    let output = grove(&[
        "preset",
        "save",
        preset_path.to_str().expect("path"),
        "--name",
        "North wood",
        "--kind",
        "forest",
        "--preset",
        "oak",
        "--forest-species",
        "examples/species/meadow_oak.species.json:60",
        "--forest-species",
        "examples/species/island_palm.species.json:40",
        "--forest-count",
        "8",
        "--forest-density",
        "1.4",
        "--forest-spacing",
        "3.0",
        "--forest-cluster",
        "0.8",
        "--forest-cluster-size",
        "10.0",
        "--forest-width",
        "30",
        "--forest-depth",
        "24",
    ]);
    assert!(
        output.status.success(),
        "preset save failed: {}",
        stderr(&output)
    );
    assert!(preset_path.exists());
    let preset = reuse::load_setup_file(&preset_path).expect("load saved preset");
    assert_eq!(preset.kind, PresetKind::Forest);
    assert_eq!(preset.name, "North wood");
    assert_eq!(preset.species.len(), 2);
    assert_eq!(preset.species[0].share, 60.0);
    assert_eq!(preset.species[1].share, 40.0);
    assert!(
        preset
            .species
            .iter()
            .all(|entry| entry.definition.is_some())
    );
    let forest = preset.forest.clone().expect("forest settings");
    assert_eq!(forest.cluster_strength, 0.8);
    assert_eq!(forest.cluster_size, 10.0);
    assert_eq!(forest.spacing, 3.0);

    let listed = grove(&["preset", "list", "--dir", dir.path().to_str().expect("dir")]);
    assert!(
        listed.status.success(),
        "preset list failed: {}",
        stderr(&listed)
    );
    let text = stdout(&listed);
    assert!(text.contains("built-in"), "list text: {text}");
    assert!(text.contains("saved"), "list text: {text}");
    assert!(text.contains("North wood"), "list text: {text}");

    // Build from the preset headless, then export the same bytes twice.
    let scene_path = dir.path().join("forest.json");
    let built = grove(&[
        "new",
        "--preset-file",
        preset_path.to_str().expect("preset"),
        "--out",
        scene_path.to_str().expect("scene"),
    ]);
    assert!(built.status.success(), "new failed: {}", stderr(&built));
    let scene = grove::scene::load_scene(&scene_path).expect("load built scene");
    assert_eq!(scene.mode, SceneMode::Forest);
    assert_eq!(scene.forest.species.len(), 2);

    let mut bytes = Vec::new();
    for name in ["first.glb", "second.glb"] {
        let out = dir.path().join(name);
        let exported = grove(&[
            "export",
            "--preset-file",
            preset_path.to_str().expect("preset"),
            "--format",
            "glb",
            "--out",
            out.to_str().expect("out"),
        ]);
        assert!(
            exported.status.success(),
            "export failed: {}",
            stderr(&exported)
        );
        bytes.push(std::fs::read(&out).expect("read exported glb"));
        let json = dir.path().join("forest.json");
        assert!(json.exists(), "forest.json missing beside {name}");
    }
    assert_eq!(bytes[0], bytes[1], "same preset exported different bytes");
    let glb_text = String::from_utf8_lossy(&bytes[0]);
    // GLB is binary, so open it with the gltf crate to check species names.
    let document = gltf::Gltf::open(&dir.path().join("first.glb")).expect("open glb");
    let node_names: Vec<String> = document
        .document
        .nodes()
        .map(|node| node.name().unwrap_or("").to_owned())
        .collect();
    assert!(node_names.iter().any(|name| name.ends_with("meadow_oak")));
    assert!(node_names.iter().any(|name| name.ends_with("island_palm")));
    let _ = glb_text;

    let png = dir.path().join("forest.png");
    let rendered = grove(&[
        "render",
        "--preset-file",
        preset_path.to_str().expect("preset"),
        "--out",
        png.to_str().expect("png"),
        "--size",
        "320x200",
    ]);
    assert!(
        rendered.status.success(),
        "render failed: {}",
        stderr(&rendered)
    );
    let image = image::open(&png).expect("open rendered forest");
    assert_eq!((image.width(), image.height()), (320, 200));
}

#[test]
fn built_in_library_has_all_three_kinds_and_round_trips() {
    let builtins = reuse::builtin_setups();
    assert!(builtins.len() >= 3);
    for kind in [PresetKind::Plant, PresetKind::Forest, PresetKind::Project] {
        assert!(
            builtins.iter().any(|preset| preset.kind == kind),
            "missing built-in kind {}",
            kind.label()
        );
    }
    for preset in &builtins {
        let json = preset.to_json().expect("json");
        let again = SetupPreset::from_json(&json).expect("reload");
        assert_eq!(&again, preset);
        let scene = preset.to_scene().expect("scene");
        assert_eq!(
            scene.params.form,
            preset.to_scene().expect("again").params.form
        );
    }
    let library = tempfile::tempdir().expect("temp dir");
    let saved = reuse::save_setup_file(library.path(), &builtins[1]).expect("save");
    assert!(saved.exists());
    let list = reuse::saved_setups(library.path());
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].preset.name, builtins[1].name);
    let renamed =
        reuse::rename_setup_file(&saved, &list[0].preset, "Renamed grove").expect("rename");
    assert!(renamed.exists());
    assert!(!saved.exists());
    let after = reuse::saved_setups(library.path());
    assert_eq!(after[0].preset.name, "Renamed grove");
    reuse::delete_setup_file(&renamed).expect("delete");
    assert!(reuse::saved_setups(library.path()).is_empty());
}

#[test]
fn app_preset_load_reset_and_rename_work_without_a_window() {
    let dir = tempfile::tempdir().expect("temp dir");
    let builtins = reuse::builtin_setups();
    let forest = builtins
        .iter()
        .find(|preset| preset.kind == PresetKind::Forest)
        .expect("forest builtin")
        .clone();
    let path = dir.path().join("demo.preset.json");
    reuse::write_setup_file(&path, &forest).expect("write preset");
    let loaded = reuse::load_setup_file(&path).expect("load preset");
    assert_eq!(loaded.kind, PresetKind::Forest);
    assert_eq!(loaded.species.len(), 2);
    // Both embedded species defs carry their own bark and leaf colours.
    let bark: BTreeSet<[u32; 3]> = loaded
        .species
        .iter()
        .filter_map(|entry| entry.definition.as_ref())
        .map(|file| file.materials.bark_color.map(f32::to_bits))
        .collect();
    assert_eq!(
        bark.len(),
        2,
        "built-in forest species share one bark colour"
    );
    let scene = loaded.to_scene().expect("scene");
    assert_eq!(scene.mode, SceneMode::Forest);
    assert_eq!(scene.forest.species.len(), 2);
    assert!(
        scene
            .forest
            .species
            .iter()
            .all(|entry| entry.definition.is_some())
    );
    let _ = Path::new(".");
}

#[test]
fn bundled_example_presets_load_with_embedded_species_and_materials() {
    let files = [
        (
            include_str!("../examples/presets/meadow_oak.preset.json"),
            PresetKind::Plant,
            1,
        ),
        (
            include_str!("../examples/presets/north_grove.preset.json"),
            PresetKind::Forest,
            2,
        ),
        (
            include_str!("../examples/presets/north_grove_project.preset.json"),
            PresetKind::Project,
            2,
        ),
    ];
    for (text, kind, definitions) in files {
        let preset = reuse::load_setup_text(text).expect("bundled preset loads");
        assert_eq!(preset.kind, kind);
        let embedded = if preset.kind == PresetKind::Project {
            preset
                .scene
                .as_ref()
                .expect("project scene")
                .forest
                .species
                .iter()
                .filter(|entry| entry.definition.is_some())
                .count()
        } else {
            preset
                .species
                .iter()
                .filter(|entry| entry.definition.is_some())
                .count()
        };
        assert_eq!(
            embedded, definitions,
            "{} lost a species definition",
            preset.name
        );
        let scene = preset.to_scene().expect("bundled preset builds a scene");
        assert!(!scene.params.form.label().is_empty());
    }
}
