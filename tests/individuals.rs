//! Captured individuals gallery: capture from a single plant or a forest tree,
//! versioned JSON in grove_individuals/, real-renderer software preview
//! thumbnail, open/edit/rename/delete, and the CLI commands.

use grove::agent::{self, SceneOptions};
use grove::scene::SceneFile;
use grove::tree::forest::{
    self, ForestCamera, ForestParams, ForestScene, ForestVariation, SceneMode,
};
use grove::tree::individual::{
    self, INDIVIDUAL_DIR, INDIVIDUAL_VERSION, IndividualFile, delete_individual, load_individual,
    load_thumbnail, path_in, rename_individual, save_individual, saved_individuals,
    species_id_for_name,
};
use std::path::Path;
use std::process::Command;

fn grove(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(args)
        .output()
        .expect("run grove")
}

fn light_params() -> grove::model::TreeParams {
    grove::model::TreeParams {
        branch_count: 3,
        children_per_split: 2,
        levels: 2,
        leaf_density: 0.3,
        radial_segments: 4,
        segments_per_branch: 2,
        ..grove::model::TreeParams::default()
    }
}

fn oak_scene() -> SceneFile {
    let mut scene = agent::library_scene(
        "oak",
        &SceneOptions {
            seed: Some(17),
            variation_seed: Some(5),
            ..SceneOptions::default()
        },
    )
    .expect("oak scene");
    scene.age = Some(24.0);
    scene.variation.seed = 41;
    scene.growth_rate = 1.2;
    scene
}

#[test]
fn capture_save_open_rename_and_delete_round_trip() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene = oak_scene();
    let individual = agent::individual_from_scene(&scene, "Meadow oak");
    assert_eq!(individual.version, INDIVIDUAL_VERSION);
    assert_eq!(individual.name, "Meadow oak");
    assert_eq!(individual.species_id.as_deref(), Some("oak"));
    assert_eq!(individual.params.seed, scene.individual_params().seed);
    assert_eq!(individual.variation_seed, scene.variation.seed);
    assert_eq!(individual.age, Some(24.0));

    // Versioned JSON.
    let json = individual.to_json().expect("json");
    let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
    assert_eq!(value["version"], 1);
    for key in [
        "name",
        "species_id",
        "species_name",
        "variation_seed",
        "age",
        "lifespan",
        "growth_rate",
        "stage",
        "stage_blend",
        "growth",
        "params",
        "materials",
    ] {
        assert!(value.get(key).is_some(), "individual JSON needs {key}");
    }
    let parsed = IndividualFile::from_json(&json).expect("parse");
    assert_eq!(parsed, individual);
    let newer = json.replace("\"version\": 1", "\"version\": 99");
    assert!(
        IndividualFile::from_json(&newer).is_err(),
        "future versions are refused"
    );

    // Real generator + software renderer thumbnail.
    let opened = individual.to_scene();
    let params = opened.effective_params();
    let mesh = grove::tree::generator::generate_level(&params, 0, opened.growth);
    assert!(!mesh.bark.positions.is_empty());
    let thumb = grove::preview::render_tree_materials(
        &mesh,
        &opened.seasonal_materials(),
        176,
        124,
        mesh.bounds,
    );
    assert_eq!((thumb.width(), thumb.height()), (176, 124));
    let first_pixel = thumb.get_pixel(0, 0);
    let varies = thumb.pixels().any(|pixel| *pixel != *first_pixel);
    assert!(
        varies,
        "the thumbnail must show the plant, not one flat colour"
    );

    // Save into the library folder with versioned JSON and PNG beside it.
    let dir = dir.path().join(INDIVIDUAL_DIR);
    let saved = save_individual(&dir, &individual, Some(&thumb)).expect("save");
    assert_eq!(saved, path_in(&dir, "Meadow oak"));
    assert!(saved.is_file());
    let stored = load_individual(&saved).expect("load");
    assert_eq!(stored.thumbnail.as_deref(), Some("meadow_oak.png"));
    let loaded_thumb = load_thumbnail(&saved, &stored).expect("thumbnail file");
    assert_eq!(loaded_thumb.dimensions(), (176, 124));
    assert_eq!(saved_individuals(&dir).len(), 1);
    assert_eq!(saved_individuals(&dir)[0].individual.name, "Meadow oak");

    // Open again: the same tree shape as when it was captured.
    let reopened = stored.to_scene();
    assert!(!reopened.mode.is_forest(), "opens as one plant");
    assert_eq!(
        reopened.variation.trunk_height, 0.0,
        "variation is already baked in"
    );
    assert_eq!(reopened.variation.crown_spread, 0.0);
    assert_eq!(reopened.stage, stored.stage);
    assert_eq!(reopened.stage_blend, stored.stage_blend);
    assert_eq!(reopened.growth, stored.growth);
    let reopened_params = reopened.effective_params();
    let reopened_mesh =
        grove::tree::generator::generate_level(&reopened_params, 0, reopened.growth);
    assert_eq!(
        reopened_mesh.bark.positions, mesh.bark.positions,
        "opening an individual must rebuild the same plant"
    );
    assert_eq!(reopened_mesh.leaves.positions, mesh.leaves.positions);

    // Edit after opening: age drives stage, generator values are editable.
    let mut edited = reopened.clone();
    edited.age = Some(2.0);
    assert_ne!(edited.effective_stage(), reopened.effective_stage());

    // Rename moves the JSON and keeps the thumbnail beside it.
    let (renamed_path, renamed) = rename_individual(&saved, "Old oak").expect("rename");
    assert_eq!(renamed.name, "Old oak");
    assert!(renamed_path.is_file());
    assert!(!saved.exists());
    assert_eq!(saved_individuals(&dir)[0].individual.name, "Old oak");

    // Delete removes the JSON and its thumbnail.
    delete_individual(&renamed_path).expect("delete");
    assert!(!renamed_path.exists());
    assert!(
        !dir.join("meadow_oak.png").exists()
            || !renamed_path.with_file_name("meadow_oak.png").exists()
    );
    assert!(saved_individuals(&dir).is_empty());
}

#[test]
fn species_names_map_to_library_ids() {
    assert_eq!(species_id_for_name("Oak").as_deref(), Some("oak"));
    assert_eq!(species_id_for_name("Foxglove").as_deref(), Some("foxglove"));
    assert_eq!(species_id_for_name("Not a species"), None);
}

#[test]
fn a_forest_tree_captures_its_varied_values_materials_and_stage() {
    let params = light_params();
    let forest = ForestParams {
        count: 6,
        width: 24.0,
        depth: 24.0,
        spacing: 0.0,
        seed: 12,
        stage: grove::tree::growth::GrowthStage::Young,
        stage_blend: 0.35,
        ..ForestParams::default()
    };
    let variation = ForestVariation {
        variation: grove::species::Variation {
            seed: 3,
            amount: 0.8,
            crown_spread: 0.6,
            ..grove::species::Variation::default()
        },
        seed_mode: grove::species::SeedMode::Random,
        individual_offset: 0,
    };
    let camera = ForestCamera::new(glam::Vec3::new(0.0, 6.0, 30.0), 50.0, &params, 4);
    let scene = ForestScene::build_with_variation_and_materials(
        &params,
        &grove::model::Materials::default(),
        &forest,
        &variation,
        1.0,
        &camera,
        &[],
    );
    let tree = &scene.trees[2];
    let captured = scene.capture_tree(2, "Forest favourite").expect("capture");
    assert_eq!(captured.version, INDIVIDUAL_VERSION);
    assert_eq!(captured.name, "Forest favourite");
    assert_eq!(captured.age, tree.age);
    assert_eq!(captured.params.place, [0.0, 0.0]);
    assert_eq!(captured.materials, tree.materials);
    // The generator values are the varied values of that tree, not the base.
    let fallback = grove::tree::generator::generate_level(&params, 0, 1.0);
    assert!(
        captured.params.trunk_height != params.trunk_height
            || captured.params.leaf_size != params.leaf_size
            || captured.params.seed != params.seed,
        "capture must keep the varied generator values"
    );
    assert!(!fallback.bark.positions.is_empty());

    // Opening the capture is a valid single plant with the tree's stage.
    let opened = captured.to_scene();
    let opened_params = opened.effective_params();
    let mesh = grove::tree::generator::generate_level(&opened_params, 0, opened.growth);
    assert!(!mesh.bark.positions.is_empty());
    assert_eq!(opened.stage, tree.stage);
    assert_eq!(opened.stage_blend, tree.stage_blend);
    assert!(scene.capture_tree(99, "none").is_none());

    // The standalone helper does the same job.
    let helper = individual::capture_forest_tree("Helper", &scene, 2).expect("helper");
    assert_eq!(helper.params, captured.params);
}

#[test]
fn cli_individual_save_list_open_and_forest_capture() {
    let dir = tempfile::tempdir().expect("temp dir");
    let library = dir.path().join("grove_individuals");
    let library_str = library.to_str().expect("path");

    let out = dir.path().join("old_oak.individual.json");
    let saved = grove(&[
        "individual",
        "save",
        out.to_str().expect("path"),
        "--species-library",
        "oak",
        "--name",
        "Old oak",
        "--seed",
        "5",
        "--age",
        "30",
        "--variation-seed",
        "11",
    ]);
    assert!(
        saved.status.success(),
        "individual save failed: {}",
        String::from_utf8_lossy(&saved.stderr)
    );
    assert!(out.is_file());
    let thumbnail = dir.path().join("old_oak.png");
    assert!(
        thumbnail.is_file(),
        "save writes a software-rendered thumbnail"
    );
    let individual = load_individual(&out).expect("load saved");
    assert_eq!(individual.name, "Old oak");
    assert_eq!(individual.species_id.as_deref(), Some("oak"));
    assert_eq!(individual.variation_seed, 11);
    assert_eq!(individual.age, Some(30.0));
    assert_eq!(individual.thumbnail.as_deref(), Some("old_oak.png"));

    // Save a forest tree into a library folder.
    let forest_save = grove(&[
        "individual",
        "save",
        library_str,
        "--preset",
        "oak",
        "--forest",
        "on",
        "--forest-count",
        "5",
        "--forest-seed",
        "4",
        "--tree",
        "2",
        "--name",
        "Standing oak",
    ]);
    assert!(
        forest_save.status.success(),
        "forest individual save failed: {}",
        String::from_utf8_lossy(&forest_save.stderr)
    );
    let listed = grove(&["individual", "list", "--dir", library_str]);
    let listing = String::from_utf8_lossy(&listed.stdout);
    assert!(listed.status.success());
    assert!(listing.contains("Standing oak"), "list: {listing}");
    assert!(listing.contains("sculpt dabs"), "list: {listing}");
    assert!(library.join("standing_oak.individual.json").is_file());
    assert!(library.join("standing_oak.png").is_file());
    assert_eq!(saved_individuals(&library).len(), 1);

    // Open by name into a scene file.
    let opened = dir.path().join("opened.json");
    let open = grove(&[
        "individual",
        "open",
        "Standing oak",
        "--dir",
        library_str,
        "--out",
        opened.to_str().expect("path"),
    ]);
    assert!(
        open.status.success(),
        "individual open failed: {}",
        String::from_utf8_lossy(&open.stderr)
    );
    let scene = grove::scene::load_scene(&opened).expect("scene");
    assert!(!scene.mode.is_forest());
    assert_eq!(scene.variation.trunk_height, 0.0);

    // --individual-capture on a forest scene turns a forest tree into one plant.
    let captured = dir.path().join("captured.json");
    let capture = grove(&[
        "new",
        "--preset",
        "oak",
        "--forest",
        "on",
        "--forest-count",
        "6",
        "--forest-seed",
        "9",
        "--individual-capture",
        "3",
        "--out",
        captured.to_str().expect("path"),
    ]);
    assert!(
        capture.status.success(),
        "individual capture failed: {}",
        String::from_utf8_lossy(&capture.stderr)
    );
    let scene = grove::scene::load_scene(&captured).expect("captured scene");
    assert_eq!(scene.mode, SceneMode::SingleTree);
    assert_eq!(scene.variation.trunk_height, 0.0);
    assert_ne!(scene.params.seed, 1, "captured from a scattered tree");

    let bad = grove(&[
        "new",
        "--preset",
        "oak",
        "--forest",
        "on",
        "--forest-count",
        "4",
        "--individual-capture",
        "9",
        "--out",
        dir.path().join("bad.json").to_str().expect("path"),
    ]);
    assert!(!bad.status.success(), "out of range tree index must fail");
    assert!(String::from_utf8_lossy(&bad.stderr).contains("out of range"));

    let single = grove(&[
        "new",
        "--preset",
        "oak",
        "--individual-capture",
        "0",
        "--out",
        dir.path().join("single.json").to_str().expect("path"),
    ]);
    assert!(!single.status.success(), "capture needs a forest scene");

    // Export and render accept the same flag through the shared scene options.
    let glb = dir.path().join("captured.glb");
    let export = grove(&[
        "export",
        "--preset",
        "oak",
        "--forest",
        "on",
        "--forest-count",
        "4",
        "--individual-capture",
        "1",
        "--format",
        "glb",
        "--out",
        glb.to_str().expect("path"),
    ]);
    assert!(
        export.status.success(),
        "export with capture failed: {}",
        String::from_utf8_lossy(&export.stderr)
    );
    assert!(glb.is_file());
    let _ = forest::instances(&forest::ForestParams::default().clamped());
    let _ = Path::new(".");
}
