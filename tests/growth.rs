//! Growth stages: look math and blend endpoints, real generator changes,
//! round-trips in every format, forest stage spread determinism, CLI/MCP
//! flags, headless renders for all five stages and the real-renderer window.

use grove::agent;
use grove::app::AppState;
use grove::export::forest::forest_json_text;
use grove::gpu;
use grove::model::{Materials, TreeParams, Wind};
use grove::reuse::{self, PresetKind, SetupPreset};
use grove::scene::SceneFile;
use grove::species::SpeciesFile;
use grove::theme::ThemeMode;
use grove::tree::forest::{ForestParams, ForestScene, ForestSpecies, ForestVariation, SceneMode};
use grove::tree::generator;
use grove::tree::growth::{GrowthLook, GrowthStage, spread_stage, stage_params};
use image::RgbaImage;
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn params() -> TreeParams {
    TreeParams {
        branch_count: 6,
        children_per_split: 2,
        levels: 3,
        leaf_density: 0.8,
        radial_segments: 4,
        segments_per_branch: 2,
        leaf_count_per_meter: 24.0,
        ..TreeParams::default()
    }
}

fn base_materials() -> Materials {
    Materials {
        bark_color: [0.36, 0.27, 0.19],
        leaf_color: [0.31, 0.55, 0.22],
        ..Materials::default()
    }
}

fn base_scene() -> SceneFile {
    SceneFile::new(params(), base_materials(), Wind::default(), 2, 1.0)
}

fn grove(args: &[String]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(args)
        .output()
        .expect("run grove")
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn unique_pixels(image: &RgbaImage) -> usize {
    image
        .pixels()
        .map(|pixel| pixel.0)
        .collect::<std::collections::BTreeSet<_>>()
        .len()
}

fn ground_radius(tree: &grove::mesh::TreeMesh) -> f32 {
    let min_y = tree
        .bark
        .positions
        .iter()
        .map(|p| p[1])
        .fold(f32::INFINITY, f32::min);
    tree.bark
        .positions
        .iter()
        .filter(|p| p[1] <= min_y + 1e-4)
        .map(|p| (p[0] * p[0] + p[2] * p[2]).sqrt())
        .fold(0.0f32, f32::max)
}

#[test]
fn growth_look_values_and_blend_math() {
    assert_eq!(GrowthStage::ALL.len(), 5);
    assert_eq!(GrowthStage::default(), GrowthStage::Mature);
    for stage in GrowthStage::ALL {
        assert_eq!(
            GrowthStage::parse(stage.label()).expect("parse label"),
            stage
        );
        assert_eq!(GrowthStage::parse(stage.id()).expect("parse id"), stage);
        assert_eq!(
            GrowthStage::parse(&stage.id().to_uppercase()).expect("case"),
            stage
        );
        assert_eq!(stage.look_at(0.0), stage.look());
        assert_eq!(stage.look_at(1.0), stage.next().look());
        let look = stage.look();
        for value in [
            look.trunk_height_scale,
            look.trunk_girth_scale,
            look.branch_count_scale,
            look.branch_length_scale,
            look.leaf_size_scale,
            look.crown_spread_scale,
            look.leaf_density_factor,
            look.angle_scale,
            look.taper_scale,
            look.crown_taper_scale,
            look.root_flare_scale,
        ] {
            assert!(
                value > 0.0 && value.is_finite(),
                "{} look value",
                stage.label()
            );
        }
    }
    assert_eq!(GrowthStage::Seedling.previous(), GrowthStage::Seedling);
    assert_eq!(GrowthStage::Old.next(), GrowthStage::Old);
    for pair in GrowthStage::ALL.windows(2) {
        assert_eq!(pair[0].next(), pair[1]);
        assert_eq!(pair[1].previous(), pair[0]);
    }
    assert_eq!(GrowthStage::Old.look_at(0.5), GrowthStage::Old.look());
    // Mature is the unchanged reference look.
    assert!(GrowthStage::Mature.look().is_neutral());
    assert_eq!(GrowthLook::default(), GrowthStage::Mature.look());
    assert!(!GrowthStage::Old.look().is_neutral());

    // A half blend sits exactly between the two stage looks.
    let young = GrowthStage::Young.look();
    let mature = GrowthStage::Mature.look();
    let half = GrowthStage::Young.look_at(0.5);
    assert!(close(
        half.trunk_height_scale,
        (young.trunk_height_scale + mature.trunk_height_scale) * 0.5
    ));
    assert!(close(
        half.leaf_density_factor,
        (young.leaf_density_factor + mature.leaf_density_factor) * 0.5
    ));
    assert!(close(
        half.root_flare_scale,
        (young.root_flare_scale + mature.root_flare_scale) * 0.5
    ));
    // The endpoints are exact at the parameter level too.
    let base = params();
    assert_eq!(stage_params(&base, GrowthStage::Mature, 0.0), base);
    for stage in [
        GrowthStage::Seedling,
        GrowthStage::Sapling,
        GrowthStage::Young,
        GrowthStage::Mature,
    ] {
        assert_eq!(
            stage_params(&base, stage, 1.0),
            stage_params(&base, stage.next(), 0.0),
            "{} blend 1 must equal {}",
            stage.label(),
            stage.next().label()
        );
        assert_eq!(
            stage_params(&base, stage, 0.0),
            stage_params(&base, stage, 0.0)
        );
    }

    // The stage carries the required scales and the old tree is thicker,
    // has fewer but longer branches and sparser foliage.
    let old = GrowthStage::Old.look();
    let mature = GrowthStage::Mature.look();
    let seedling = GrowthStage::Seedling.look();
    assert!(old.trunk_girth_scale > mature.trunk_girth_scale);
    assert!(old.trunk_height_scale > mature.trunk_height_scale);
    assert!(old.branch_count_scale < mature.branch_count_scale);
    assert!(old.branch_length_scale > mature.branch_length_scale);
    assert!(old.leaf_density_factor < mature.leaf_density_factor);
    assert!(old.leaf_size_scale > mature.leaf_size_scale);
    assert!(old.crown_spread_scale > mature.crown_spread_scale);
    assert!(old.root_flare_scale > mature.root_flare_scale);
    assert!(seedling.trunk_height_scale < mature.trunk_height_scale);
    assert!(seedling.branch_count_scale < mature.branch_count_scale);
    assert!(seedling.level_offset < mature.level_offset);
}

#[test]
fn mature_stage_matches_the_old_generator_output() {
    let base = params();
    let mature = stage_params(&base, GrowthStage::Mature, 0.0);
    assert_eq!(base, mature);
    let plain = generator::generate_level(&base, 0, 1.0);
    let staged = generator::generate_level(&mature, 0, 1.0);
    assert_eq!(plain.bark, staged.bark);
    assert_eq!(plain.leaves, staged.leaves);
    assert_eq!(plain.bounds, staged.bounds);
    assert_eq!(plain.skeleton, staged.skeleton);

    // The default scene and species load as Mature with no blend, and old
    // JSON without stage fields still loads as Mature.
    assert_eq!(base_scene().stage, GrowthStage::Mature);
    assert_eq!(base_scene().stage_blend, 0.0);
    let mut value: Value =
        serde_json::from_str(&base_scene().to_json().expect("json")).expect("value");
    value.as_object_mut().expect("object").remove("stage");
    value.as_object_mut().expect("object").remove("stage_blend");
    value
        .as_object_mut()
        .expect("object")
        .remove("stage_spread");
    let old_scene = SceneFile::from_json(&value.to_string()).expect("older scene");
    assert_eq!(old_scene.stage, GrowthStage::Mature);
    assert_eq!(old_scene.stage_blend, 0.0);
    assert_eq!(old_scene.stage_spread, 0.0);
    let mut species_value: Value = serde_json::from_str(
        &SpeciesFile::from_plant("Oak", &base, &base_materials())
            .to_json()
            .expect("species json"),
    )
    .expect("species value");
    species_value
        .as_object_mut()
        .expect("object")
        .remove("stage");
    species_value
        .as_object_mut()
        .expect("object")
        .remove("stage_blend");
    let old_species = SpeciesFile::from_json(&species_value.to_string()).expect("older species");
    assert_eq!(old_species.stage, GrowthStage::Mature);
    assert_eq!(old_species.stage_blend, 0.0);
}

#[test]
fn stages_change_the_real_generator_not_a_finished_mesh_scale() {
    let base = params();
    let mut heights = Vec::new();
    let mut stats_by_stage = Vec::new();
    for stage in GrowthStage::ALL {
        let staged = stage_params(&base, stage, 0.0);
        let stats = generator::growth_stats(&staged, 1.0);
        heights.push(stats.height);
        stats_by_stage.push((stage, staged, stats));
        assert!(stats.height > 0.5, "{} builds a real plant", stage.label());
        assert!(stats.leaves > 0, "{} keeps leaves", stage.label());
    }
    for pair in heights.windows(2) {
        assert!(pair[0] < pair[1], "stage heights must grow: {:?}", heights);
    }
    let get = |stage: GrowthStage| {
        stats_by_stage
            .iter()
            .find(|(s, _, _)| *s == stage)
            .expect("stage stats")
    };
    let (_, seedling_params, seedling) = get(GrowthStage::Seedling);
    let (_, mature_params, mature) = get(GrowthStage::Mature);
    let (_, old_params, old) = get(GrowthStage::Old);
    assert!(seedling.height < mature.height);
    assert!(seedling.branches < mature.branches);
    assert!(seedling.leaves < mature.leaves);
    assert!(old.height > mature.height);
    assert!(
        old.branches < mature.branches,
        "old has fewer branches: {} vs {}",
        old.branches,
        mature.branches
    );
    assert!(
        old.leaves < mature.leaves,
        "old has sparser foliage: {} vs {}",
        old.leaves,
        mature.leaves
    );
    assert!(
        old.crown > seedling.crown,
        "old has a wider crown than a seedling: {} vs {}",
        old.crown,
        seedling.crown
    );
    // The stage fields drive generator inputs directly.
    assert!(old_params.branch_count < mature_params.branch_count);
    assert!(old_params.levels <= mature_params.levels);
    assert!(old_params.length_ratio > mature_params.length_ratio);
    assert!(old_params.split_angle > mature_params.split_angle);
    assert!(old_params.taper < mature_params.taper);
    assert!(old_params.root_flare > mature_params.root_flare);
    assert!(old_params.leaf_density < mature_params.leaf_density);
    assert!(old_params.leaf_size > mature_params.leaf_size);
    assert!(old_params.spread > mature_params.spread);
    assert!(old_params.base_radius > mature_params.base_radius);
    assert!(seedling_params.levels < mature_params.levels);
    assert!(seedling_params.split_angle < mature_params.split_angle);
    assert!(seedling_params.root_flare < mature_params.root_flare);

    // A blend of a stage with the next one really sits in between.
    let blended = generator::growth_stats(&stage_params(&base, GrowthStage::Young, 0.5), 1.0);
    assert!(blended.height > get(GrowthStage::Young).2.height);
    assert!(blended.height < mature.height);

    // The root flare is in the generator: the same trunk with a larger flare
    // grows a wider base ring.
    let bare = TreeParams {
        levels: 0,
        branch_count: 0,
        leaf_density: 0.0,
        leaf_mesh: false,
        trunk_height: 6.0,
        base_radius: 0.3,
        ..TreeParams::default()
    };
    let plain = generator::generate_level(&bare, 0, 1.0);
    let mut flared_params = bare.clone();
    flared_params.root_flare = 2.0;
    let flared = generator::generate_level(&flared_params, 0, 1.0);
    let plain_radius = ground_radius(&plain);
    let flared_radius = ground_radius(&flared);
    assert!(
        flared_radius > plain_radius * 1.25,
        "flare widens the trunk base: {plain_radius} vs {flared_radius}"
    );
    let old_trunk = generator::generate_level(
        &TreeParams {
            levels: 0,
            branch_count: 0,
            leaf_density: 0.0,
            leaf_mesh: false,
            ..base.clone()
        },
        0,
        1.0,
    );
    let old_stage_trunk = generator::generate_level(
        &TreeParams {
            levels: 0,
            branch_count: 0,
            leaf_density: 0.0,
            leaf_mesh: false,
            ..stage_params(&base, GrowthStage::Old, 0.0)
        },
        0,
        1.0,
    );
    assert!(
        ground_radius(&old_stage_trunk) > ground_radius(&old_trunk) * 1.5,
        "old gets a thicker trunk and root flare"
    );
}

#[test]
fn stage_round_trips_through_species_scene_presets_forest_files_and_json() {
    let base = params();
    let materials = base_materials();

    // Species file.
    let species =
        SpeciesFile::from_plant("Old oak", &base, &materials).with_stage(GrowthStage::Old, 0.35);
    let species_json = species.to_json().expect("species json");
    assert!(
        species_json.contains("\"stage\": \"Old\""),
        "{species_json}"
    );
    let species_value: Value = serde_json::from_str(&species_json).expect("species value");
    assert!(close(
        species_value["stage_blend"].as_f64().expect("stage blend") as f32,
        0.35
    ));
    let species_back = SpeciesFile::from_json(&species_json).expect("species back");
    assert_eq!(species_back.stage, GrowthStage::Old);
    assert_eq!(species_back.stage_blend, 0.35);
    assert_eq!(species_back, species);
    assert_eq!(
        species_back.effective_params(),
        stage_params(&species_back.seasonal_params(), GrowthStage::Old, 0.35)
    );

    // Scene file.
    let mut scene = base_scene();
    scene.stage = GrowthStage::Sapling;
    scene.stage_blend = 0.25;
    scene.stage_spread = 0.6;
    scene.forest.stage = GrowthStage::Young;
    scene.forest.stage_blend = 0.5;
    scene.forest.stage_spread = 0.6;
    scene.forest.species = vec![ForestSpecies {
        name: "Old pine".to_owned(),
        stage: Some(GrowthStage::Old),
        stage_blend: Some(0.15),
        ..ForestSpecies::default()
    }];
    let scene_json = scene.to_json().expect("scene json");
    let scene_back = SceneFile::from_json(&scene_json).expect("scene back");
    assert_eq!(scene_back.stage, GrowthStage::Sapling);
    assert_eq!(scene_back.stage_blend, 0.25);
    assert_eq!(scene_back.stage_spread, 0.6);
    assert_eq!(scene_back.forest.stage, GrowthStage::Young);
    assert_eq!(scene_back.forest.stage_blend, 0.5);
    assert_eq!(scene_back.forest.stage_spread, 0.6);
    assert_eq!(scene_back.forest.species[0].stage, Some(GrowthStage::Old));
    assert_eq!(scene_back.forest.species[0].stage_blend, Some(0.15));
    assert_eq!(
        scene_back.effective_params(),
        stage_params(&scene_back.seasonal_params(), GrowthStage::Sapling, 0.25)
    );

    // Plant preset round-trip.
    let plant = SetupPreset::from_species("Old oak", species_back.clone());
    let plant_json = plant.to_json().expect("plant preset json");
    assert!(plant_json.contains("\"stage\": \"Old\""));
    let plant_back = SetupPreset::from_json(&plant_json).expect("plant preset back");
    let plant_scene = plant_back.to_scene().expect("plant scene");
    assert_eq!(plant_scene.stage, GrowthStage::Old);
    assert_eq!(plant_scene.stage_blend, 0.35);

    // Forest preset round-trip and the forest file format.
    let mut forest = ForestParams {
        count: 6,
        width: 16.0,
        depth: 16.0,
        stage: GrowthStage::Old,
        stage_blend: 0.3,
        stage_spread: 0.75,
        ..ForestParams::default()
    };
    forest.species = vec![ForestSpecies {
        name: "Old pine".to_owned(),
        stage: Some(GrowthStage::Sapling),
        stage_blend: Some(0.4),
        ..ForestSpecies::default()
    }];
    let forest_file = serde_json::to_string_pretty(&forest).expect("forest file json");
    assert!(forest_file.contains("\"stage\": \"Old\""));
    let loaded_forest: ForestParams = serde_json::from_str(&forest_file).expect("forest file back");
    assert_eq!(loaded_forest.stage, GrowthStage::Old);
    assert_eq!(loaded_forest.stage_blend, 0.3);
    assert_eq!(loaded_forest.stage_spread, 0.75);
    assert_eq!(loaded_forest.species[0].stage, Some(GrowthStage::Sapling));
    assert_eq!(loaded_forest.species[0].stage_blend, Some(0.4));
    let dir = tempfile::tempdir().expect("temp dir");
    let forest_path = dir.path().join("forest.json");
    std::fs::write(&forest_path, &forest_file).expect("write forest file");
    let via_agent = agent::load_forest_file(&forest_path).expect("agent forest load");
    assert_eq!(via_agent.stage_spread, 0.75);
    let forest_preset = SetupPreset::from_forest("Old forest", &loaded_forest, &species_back);
    let forest_preset_json = forest_preset.to_json().expect("forest preset json");
    let forest_preset_back =
        SetupPreset::from_json(&forest_preset_json).expect("forest preset back");
    let forest_scene = forest_preset_back.to_scene().expect("forest scene");
    assert_eq!(forest_scene.forest.stage, GrowthStage::Old);
    assert_eq!(forest_scene.forest.stage_blend, 0.3);
    assert_eq!(forest_scene.forest.stage_spread, 0.75);
    assert_eq!(forest_scene.stage, GrowthStage::Old);
    assert_eq!(forest_scene.stage_spread, 0.75);

    // Project preset round-trip.
    let camera = grove::camera::OrbitCamera::default();
    let project = reuse::preset_from_scene(PresetKind::Project, "Old project", &scene, &camera);
    let project_json = project.to_json().expect("project preset json");
    let project_back = SetupPreset::from_json(&project_json).expect("project preset back");
    let project_scene = project_back.to_scene().expect("project scene");
    assert_eq!(project_scene.stage, GrowthStage::Sapling);
    assert_eq!(project_scene.stage_blend, 0.25);
    assert_eq!(project_scene.stage_spread, 0.6);
    assert_eq!(project_scene.forest.stage, GrowthStage::Young);
    assert_eq!(project_scene.forest.stage_spread, 0.6);

    // forest.json carries the stage top-level and per tree.
    let mut flat = forest.clone();
    flat.stage = GrowthStage::Old;
    flat.stage_blend = 0.3;
    flat.stage_spread = 0.0;
    flat.species.clear();
    let built = ForestScene::build_export_at_with_variation_and_materials(
        &base,
        &materials,
        &flat,
        &ForestVariation::default(),
        1.0,
        0,
    );
    assert!(
        built
            .trees
            .iter()
            .all(|tree| tree.stage == GrowthStage::Old)
    );
    assert!(built.trees.iter().all(|tree| close(tree.stage_blend, 0.3)));
    let text = forest_json_text(&built.trees).expect("forest json");
    let value: Value = serde_json::from_str(&text).expect("forest json value");
    assert_eq!(value["stage"], "old");
    assert!(close(
        value["stage_blend"].as_f64().expect("blend") as f32,
        0.3
    ));
    assert_eq!(value["stage_spread"], 0.0);
    for entry in value["trees"].as_array().expect("trees") {
        assert_eq!(entry["stage"], "old");
        assert!(close(
            entry["stage_blend"].as_f64().expect("tree blend") as f32,
            0.3
        ));
    }
    // With spread on, forest.json records the spread and each tree's own age.
    let spread = ForestParams {
        stage_spread: 0.85,
        ..flat.clone()
    };
    let built = ForestScene::build_export_at_with_variation_and_materials(
        &base,
        &materials,
        &spread,
        &ForestVariation::default(),
        1.0,
        0,
    );
    let value: Value =
        serde_json::from_str(&forest_json_text(&built.trees).expect("spread json")).expect("value");
    assert!(close(
        value["stage_spread"].as_f64().expect("spread") as f32,
        0.85
    ));
    let stages: Vec<&str> = value["trees"]
        .as_array()
        .expect("trees")
        .iter()
        .map(|entry| entry["stage"].as_str().expect("stage"))
        .collect();
    assert!(stages.iter().any(|stage| *stage != "old"));
}

#[test]
fn stage_spread_is_deterministic_and_seeded() {
    let base = params();
    let materials = base_materials();
    let mut forest = ForestParams {
        count: 14,
        width: 24.0,
        depth: 24.0,
        seed: 4242,
        stage: GrowthStage::Mature,
        stage_blend: 0.0,
        stage_spread: 0.85,
        ..ForestParams::default()
    };
    let build = |settings: &ForestParams| {
        ForestScene::build_export_at_with_variation_and_materials(
            &base,
            &materials,
            settings,
            &ForestVariation::default(),
            1.0,
            0,
        )
    };
    let left = build(&forest);
    let right = build(&forest);
    assert_eq!(left.trees.len(), right.trees.len());
    let stages = |scene: &ForestScene| -> Vec<(GrowthStage, f32)> {
        scene
            .trees
            .iter()
            .map(|tree| (tree.stage, tree.stage_blend))
            .collect()
    };
    assert_eq!(stages(&left), stages(&right), "same seed, same stages");
    for (a, b) in left.trees.iter().zip(&right.trees) {
        assert_eq!(a.mesh, b.mesh, "same seed, same meshes");
        assert_eq!(a.stage, b.stage);
        assert!(close(a.stage_blend, b.stage_blend));
    }
    let seen: std::collections::BTreeSet<usize> =
        left.trees.iter().map(|tree| tree.stage.index()).collect();
    assert!(
        seen.len() >= 3,
        "spread 0.85 should mix ages, got {:?}",
        seen
    );
    for tree in &left.trees {
        assert_eq!(tree.stage_spread, 0.85);
    }

    // Spread 0 keeps every tree at the base stage and blend.
    let flat = ForestParams {
        stage_spread: 0.0,
        ..forest.clone()
    };
    let plain = build(&flat);
    assert!(
        plain
            .trees
            .iter()
            .all(|tree| tree.stage == GrowthStage::Mature && tree.stage_blend == 0.0)
    );
    let flat_mesh = generator::generate_level(&base, 0, 1.0);
    for tree in &plain.trees {
        // Same base shape apart from the scatter seed; no stage change.
        assert_eq!(tree.mesh, flat_mesh);
    }

    // Another forest seed gives another mix.
    forest.seed = 99;
    let other = build(&forest);
    let other_stages = stages(&other);
    let first_stages = stages(&left);
    assert_ne!(first_stages, other_stages, "a new seed changes the ages");
    let other_meshes_differ = left
        .trees
        .iter()
        .zip(&other.trees)
        .any(|(a, b)| a.mesh != b.mesh);
    assert!(other_meshes_differ);

    // Old as the base stage still spreads to younger trees.
    let old = ForestParams {
        stage: GrowthStage::Old,
        seed: 4242,
        stage_spread: 0.8,
        ..flat.clone()
    };
    let old_built = build(&old);
    assert!(
        old_built
            .trees
            .iter()
            .any(|tree| tree.stage != GrowthStage::Old)
    );

    // The pure helper is stable and the endpoints are exact.
    for index in 0..20u32 {
        assert_eq!(
            spread_stage(GrowthStage::Young, 0.4, 0.7, 1234, index),
            spread_stage(GrowthStage::Young, 0.4, 0.7, 1234, index)
        );
        assert_eq!(
            spread_stage(GrowthStage::Young, 0.4, 0.0, 1234, index),
            (GrowthStage::Young, 0.4)
        );
        let (stage, blend) = spread_stage(GrowthStage::Mature, 0.0, 1.0, 1234, index);
        assert!((0.0..1.0).contains(&blend));
        assert!(stage.index() <= 4);
    }
}

#[test]
fn forest_species_stage_overrides_resolve_per_tree() {
    let base = params();
    let materials = base_materials();
    let oak = SpeciesFile::from_plant("Oak", &base, &materials);
    let pine = SpeciesFile::from_plant("Pine", &base, &materials);
    let mut forest = ForestParams {
        count: 8,
        width: 20.0,
        depth: 20.0,
        seed: 77,
        stage: GrowthStage::Old,
        stage_blend: 0.0,
        stage_spread: 0.0,
        ..ForestParams::default()
    };
    let mut oak_entry = ForestSpecies::from_definition(oak, 50.0);
    oak_entry.stage = Some(GrowthStage::Seedling);
    oak_entry.stage_blend = Some(0.5);
    let pine_entry = ForestSpecies::from_definition(pine, 50.0);
    forest.species = vec![oak_entry, pine_entry];
    let built = ForestScene::build_export_at_with_variation_and_materials(
        &base,
        &materials,
        &forest,
        &ForestVariation::default(),
        1.0,
        0,
    );
    assert!(built.trees.iter().any(|tree| tree.species_name == "Oak"));
    assert!(built.trees.iter().any(|tree| tree.species_name == "Pine"));
    for tree in &built.trees {
        if tree.species_name == "Oak" {
            assert_eq!(tree.stage, GrowthStage::Seedling);
            assert!(close(tree.stage_blend, 0.5));
        } else {
            assert_eq!(tree.stage, GrowthStage::Old);
            assert_eq!(tree.stage_blend, 0.0);
        }
    }
}

#[test]
fn headless_render_draws_each_of_the_five_stages() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut images = Vec::new();
    for stage in GrowthStage::ALL {
        let mut scene = base_scene();
        scene.stage = stage;
        let path = dir.path().join(format!("{}.png", stage.id()));
        let summary = agent::render_scene(&scene, &path, 280, 220, "lit")
            .unwrap_or_else(|error| panic!("render {}: {error}", stage.label()));
        assert!(summary.contains("280x220"), "{summary}");
        let image = image::open(&path)
            .unwrap_or_else(|error| panic!("open {}: {error}", path.display()))
            .to_rgba8();
        assert_eq!(image.dimensions(), (280, 220));
        let varied: std::collections::BTreeSet<[u8; 4]> = image.pixels().map(|p| p.0).collect();
        assert!(
            varied.len() > 25,
            "{} render looks blank or flat",
            stage.label()
        );
        images.push((stage, image));
    }
    for i in 0..images.len() {
        for j in (i + 1)..images.len() {
            assert_ne!(
                images[i].1.as_raw(),
                images[j].1.as_raw(),
                "{} and {} rendered the same picture",
                images[i].0.label(),
                images[j].0.label()
            );
        }
    }
    // A forest render with spread also works headless.
    let mut forest_scene = base_scene();
    forest_scene.mode = SceneMode::Forest;
    forest_scene.forest.count = 5;
    forest_scene.forest.width = 12.0;
    forest_scene.forest.depth = 12.0;
    forest_scene.forest.stage = GrowthStage::Mature;
    forest_scene.forest.stage_spread = 0.8;
    let path = dir.path().join("forest.png");
    agent::render_scene(&forest_scene, &path, 280, 220, "lit").expect("forest render");
    assert!(path.is_file());
}

#[test]
fn cli_takes_stage_stage_blend_and_stage_spread() {
    let dir = tempfile::tempdir().expect("temp dir");
    let out = dir.path().join("staged.json");
    let output = grove(&[
        "new".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--stage".to_owned(),
        "young".to_owned(),
        "--stage-blend".to_owned(),
        "0.4".to_owned(),
        "--out".to_owned(),
        out.display().to_string(),
    ]);
    assert!(
        output.status.success(),
        "grove new failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let scene =
        SceneFile::from_json(&std::fs::read_to_string(&out).expect("scene text")).expect("scene");
    assert_eq!(scene.stage, GrowthStage::Young);
    assert!(close(scene.stage_blend, 0.4));
    // Exporting a staged scene writes a real file.
    let glb = dir.path().join("staged.glb");
    let output = grove(&[
        "export".to_owned(),
        out.display().to_string(),
        "--format".to_owned(),
        "glb".to_owned(),
        "--stage".to_owned(),
        "old".to_owned(),
        "--stage-blend".to_owned(),
        "0.2".to_owned(),
        "--out".to_owned(),
        glb.display().to_string(),
    ]);
    assert!(
        output.status.success(),
        "grove export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(std::fs::metadata(&glb).expect("glb metadata").len() > 1000);
    // Rendering the mature stage with a blend works too.
    let png = dir.path().join("mature.png");
    let output = grove(&[
        "render".to_owned(),
        out.display().to_string(),
        "--stage".to_owned(),
        "mature".to_owned(),
        "--stage-blend".to_owned(),
        "0.4".to_owned(),
        "--out".to_owned(),
        png.display().to_string(),
    ]);
    assert!(
        output.status.success(),
        "grove render failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(png.is_file());

    // A forest scene with stage spread.
    let forest_out = dir.path().join("spread.json");
    let output = grove(&[
        "new".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--forest".to_owned(),
        "--forest-count".to_owned(),
        "8".to_owned(),
        "--stage".to_owned(),
        "mature".to_owned(),
        "--stage-spread".to_owned(),
        "0.75".to_owned(),
        "--out".to_owned(),
        forest_out.display().to_string(),
    ]);
    assert!(
        output.status.success(),
        "grove new forest failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let forest_scene =
        SceneFile::from_json(&std::fs::read_to_string(&forest_out).expect("forest text"))
            .expect("forest scene");
    assert!(forest_scene.mode.is_forest());
    assert!(close(forest_scene.stage_spread, 0.75));
    assert!(close(forest_scene.forest.stage_spread, 0.75));
    assert_eq!(forest_scene.forest.stage, GrowthStage::Mature);

    // A bad stage name fails clearly.
    let bad = grove(&[
        "new".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--stage".to_owned(),
        "ancient".to_owned(),
        "--out".to_owned(),
        dir.path().join("bad.json").display().to_string(),
    ]);
    assert!(!bad.status.success(), "an unknown stage must fail");
    let stderr = String::from_utf8_lossy(&bad.stderr);
    assert!(stderr.contains("--stage"), "{stderr}");
}

#[test]
fn mcp_takes_stage_options() {
    struct Client {
        child: std::process::Child,
        stdin: std::process::ChildStdin,
        stdout: BufReader<std::process::ChildStdout>,
    }
    impl Client {
        fn start() -> Self {
            let mut child = Command::new(env!("CARGO_BIN_EXE_grove"))
                .arg("--mcp")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .expect("start grove --mcp");
            let stdin = child.stdin.take().expect("stdin");
            let stdout = BufReader::new(child.stdout.take().expect("stdout"));
            Self {
                child,
                stdin,
                stdout,
            }
        }
        fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
            let line = serde_json::to_string(&serde_json::json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": method,
                "params": params
            }))
            .expect("json");
            writeln!(self.stdin, "{line}").expect("write");
            self.stdin.flush().expect("flush");
            let mut reply = String::new();
            self.stdout.read_line(&mut reply).expect("read");
            serde_json::from_str(&reply).expect("response")
        }
        fn call(&mut self, id: u64, name: &str, arguments: Value) -> String {
            let response = self.request(
                id,
                "tools/call",
                serde_json::json!({ "name": name, "arguments": arguments }),
            );
            let result = &response["result"];
            assert_eq!(result["isError"], false, "tool {name} failed: {result}");
            result["content"][0]["text"]
                .as_str()
                .expect("text")
                .to_owned()
        }
    }
    impl Drop for Client {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    let dir = tempfile::tempdir().expect("temp dir");
    let mut client = Client::start();
    client.request(
        1,
        "initialize",
        serde_json::json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "grove-growth-test", "version": "1" }
        }),
    );
    let list = client.request(2, "tools/list", serde_json::json!({}));
    let new_tree = list["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .find(|tool| tool["name"] == "new_tree")
        .expect("new_tree tool");
    assert!(new_tree["inputSchema"]["properties"].get("stage").is_some());
    assert!(
        new_tree["inputSchema"]["properties"]
            .get("stage_blend")
            .is_some()
    );
    assert!(
        new_tree["inputSchema"]["properties"]
            .get("stage_spread")
            .is_some()
    );

    let out = dir.path().join("mcp_stage.json");
    client.call(
        3,
        "new_tree",
        serde_json::json!({
            "preset": "oak",
            "stage": "old",
            "stage_blend": 0.4,
            "out": out.display().to_string()
        }),
    );
    let scene =
        SceneFile::from_json(&std::fs::read_to_string(&out).expect("scene text")).expect("scene");
    assert_eq!(scene.stage, GrowthStage::Old);
    assert!(close(scene.stage_blend, 0.4));

    let forest_out = dir.path().join("mcp_forest_stage.json");
    client.call(
        4,
        "new_tree",
        serde_json::json!({
            "preset": "oak",
            "forest": true,
            "forest_count": 6,
            "stage": "mature",
            "stage_spread": 0.8,
            "out": forest_out.display().to_string()
        }),
    );
    let forest_scene =
        SceneFile::from_json(&std::fs::read_to_string(&forest_out).expect("forest text"))
            .expect("forest scene");
    assert!(forest_scene.mode.is_forest());
    assert!(close(forest_scene.stage_spread, 0.8));
    assert!(close(forest_scene.forest.stage_spread, 0.8));
}

#[test]
fn gpu_growth_window_and_state_round_trip() {
    let base = base_materials();
    let frames = match gpu::render_stages(&params(), &base, 1.0, [140, 170]) {
        Ok(frames) => frames,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("render stages: {error}"),
    };
    assert_eq!(frames.len(), 5);
    for (stage, image) in &frames {
        assert_eq!(image.dimensions(), (140, 170), "{} size", stage.label());
        assert!(
            unique_pixels(image) > 40,
            "{} stage looks flat",
            stage.label()
        );
    }
    for i in 0..frames.len() {
        for j in (i + 1)..frames.len() {
            assert_ne!(
                frames[i].1.as_raw(),
                frames[j].1.as_raw(),
                "{} and {} are identical",
                frames[i].0.label(),
                frames[j].0.label()
            );
        }
    }

    let options = grove::ui_render::RenderOptions {
        width: 1280,
        height: 800,
        preset: "oak".to_owned(),
        theme: ThemeMode::Dark,
        stage: Some(GrowthStage::Young),
        stage_blend: Some(0.4),
        growth_window: true,
        ..Default::default()
    };
    let rendered = match grove::ui_render::render(&options) {
        Ok(rendered) => rendered,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("render the Growth window: {error}"),
    };
    assert_eq!(rendered.growth_previews.len(), 5);
    let labels: Vec<GrowthStage> = rendered
        .growth_previews
        .iter()
        .map(|(stage, _)| *stage)
        .collect();
    assert_eq!(labels, GrowthStage::ALL.to_vec());
    for (stage, image) in &rendered.growth_previews {
        assert!(
            unique_pixels(image) > 40,
            "{} preview looks flat",
            stage.label()
        );
    }
    for i in 0..5 {
        for j in (i + 1)..5 {
            assert_ne!(
                rendered.growth_previews[i].1.as_raw(),
                rendered.growth_previews[j].1.as_raw(),
                "{} and {} previews are identical",
                labels[i].label(),
                labels[j].label()
            );
        }
    }

    // App state applies a stage to the real tree, saves it and reads it back,
    // including the forest stage spread.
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
            file_path: "growth-test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    let mature_vertices = state.tree().vertex_count();
    state.set_stage(GrowthStage::Old);
    state.set_stage_blend(0.35);
    assert_eq!(state.stage(), GrowthStage::Old);
    assert!(close(state.stage_blend(), 0.35));
    state.set_scene_mode(SceneMode::Forest);
    state.set_stage_spread(0.7);
    assert!(close(state.stage_spread(), 0.7));
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("growth-scene.json");
    state.save_scene_to(&path).expect("save scene");
    let saved = SceneFile::from_json(&std::fs::read_to_string(&path).expect("saved text"))
        .expect("saved scene");
    assert_eq!(saved.stage, GrowthStage::Old);
    assert!(close(saved.stage_blend, 0.35));
    assert!(close(saved.stage_spread, 0.7));
    assert_eq!(saved.forest.stage, GrowthStage::Old);
    assert!(close(saved.forest.stage_blend, 0.35));
    assert!(close(saved.forest.stage_spread, 0.7));
    state.set_stage(GrowthStage::Seedling);
    state.set_stage_spread(0.0);
    state.open_scene_from(&path).expect("reopen scene");
    assert_eq!(state.stage(), GrowthStage::Old);
    assert!(close(state.stage_blend(), 0.35));
    assert!(close(state.stage_spread(), 0.7));
    assert_eq!(state.forest_params().stage, GrowthStage::Old);
    assert!(close(state.forest_params().stage_spread, 0.7));
    state.set_scene_mode(SceneMode::SingleTree);
    assert_eq!(state.stage(), GrowthStage::Old);
    assert_ne!(
        mature_vertices, 0,
        "the oak builds a real mesh before the stage change"
    );
    // The Growth window previews refresh from the app state too.
    state.growth_window = true;
    state.refresh_growth_window();
    assert_eq!(state.growth_previews().len(), 5);
    assert!(state.growth_window_error().is_none());

    // A species saved with a stage loads that stage into the app.
    let species = SpeciesFile::from_plant("Sapling oak", &params(), &base)
        .with_stage(GrowthStage::Sapling, 0.6);
    let species_path = dir.path().join("sapling.species.json");
    grove::species::save_species_file(&species_path, &species).expect("save species");
    state
        .open_species_from(&species_path)
        .expect("open species");
    assert_eq!(state.stage(), GrowthStage::Sapling);
    assert!(close(state.stage_blend(), 0.6));
    assert!(close(state.stage_spread(), 0.0));
}
