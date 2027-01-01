//! Growth stages: look math and blend endpoints, real generator changes,
//! round-trips in every format, forest stage spread determinism, CLI/MCP
//! flags, headless renders for all five stages and the real-renderer window.

use grove::agent;
use grove::app::AppState;
use grove::export::forest::{
    build_forest_gltf, forest_json_text, forest_json_text_with, forest_obj_text, obj_object_names,
    tree_name_for_age,
};
use grove::gpu;
use grove::model::{Materials, TreeParams, Wind};
use grove::reuse::{self, PresetKind, SetupPreset};
use grove::scene::SceneFile;
use grove::species::SpeciesFile;
use grove::theme::ThemeMode;
use grove::tree::forest::{ForestParams, ForestScene, ForestSpecies, ForestVariation, SceneMode};
use grove::tree::generator;
use grove::tree::growth::{
    GrowthLook, GrowthStage, age_progress, age_to_stage, clamp_age, clamp_growth_rate,
    clamp_lifespan, default_growth_rate, default_lifespan, progress_to_age, progress_to_stage,
    spread_age, spread_stage, stage_age_range, stage_params, stage_progress, stage_to_age,
};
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
    // Forest instance meshes keep the leaf vein strips off to bound stand
    // memory, so compare them against the same plain generator settings.
    let mut forest_base = base.clone();
    forest_base.leaf_vein_relief = 0.0;
    let flat_mesh = generator::generate_level(&forest_base, 0, 1.0);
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

#[test]
fn age_curve_drives_stage_and_blend() {
    // Defaults and clamping.
    assert_eq!(default_lifespan(), 400.0);
    assert_eq!(default_growth_rate(), 1.0);
    assert_eq!(clamp_lifespan(f32::NAN), 400.0);
    assert_eq!(clamp_lifespan(0.0), 1.0);
    assert_eq!(clamp_lifespan(99_999.0), 5000.0);
    assert_eq!(clamp_lifespan(250.0), 250.0);
    assert_eq!(clamp_growth_rate(f32::INFINITY), 1.0);
    assert_eq!(clamp_growth_rate(0.0), 0.05);
    assert_eq!(clamp_growth_rate(500.0), 10.0);
    assert_eq!(clamp_growth_rate(1.4), 1.4);
    assert_eq!(clamp_age(-20.0, 400.0), 0.0);
    assert_eq!(clamp_age(900.0, 400.0), 400.0);
    assert_eq!(clamp_age(f32::NAN, 400.0), 0.0);

    // Progress runs from 0 at birth to 1 at the lifespan, whatever the rate.
    assert_eq!(age_progress(0.0, 400.0, 1.0), 0.0);
    assert_eq!(age_progress(400.0, 400.0, 1.0), 1.0);
    assert_eq!(age_progress(-5.0, 400.0, 1.0), 0.0);
    assert_eq!(age_progress(900.0, 400.0, 1.0), 1.0);
    assert!(close(age_progress(400.0, 400.0, 2.5), 1.0));
    assert!(close(progress_to_age(1.0, 400.0, 2.5), 400.0));
    for rate in [0.05, 0.5, 1.0, 1.4, 3.0, 10.0] {
        for fraction in [0.0, 0.06, 0.16, 0.38, 0.65, 0.9, 1.0] {
            let age = fraction * 400.0;
            let progress = age_progress(age, 400.0, rate);
            if progress < 0.99 {
                assert!(
                    (progress_to_age(progress, 400.0, rate) - age).abs() < 0.01,
                    "progress_to_age inverts age_progress at rate {rate}, age {age}"
                );
            }
        }
    }

    // A growth rate above 1 reaches every stage earlier in life: fast early,
    // slow late. Rate 1 is the standard curve; below 1 is slower.
    let fast = age_progress(100.0, 400.0, 2.0);
    let standard = age_progress(100.0, 400.0, 1.0);
    let slow = age_progress(100.0, 400.0, 0.5);
    assert!(fast > standard && standard > slow);
    assert!(close(fast, 1.0 - 0.75 * 0.75));
    assert!(close(slow, 1.0 - 0.75_f32.sqrt()));
    // With a rate above 1 the first quarter of life adds more progress than
    // the last quarter.
    let early = age_progress(100.0, 400.0, 2.0) - age_progress(0.0, 400.0, 2.0);
    let late = age_progress(400.0, 400.0, 2.0) - age_progress(300.0, 400.0, 2.0);
    assert!(early > late * 3.0, "early {early} vs late {late}");

    // The stage thresholds are the stage band starts.
    let oak = (400.0, 1.0);
    assert_eq!(
        age_to_stage(0.0, oak.0, oak.1),
        (GrowthStage::Seedling, 0.0)
    );
    assert_eq!(age_to_stage(400.0, oak.0, oak.1), (GrowthStage::Old, 0.0));
    for (before, after, stage) in [
        (23.0_f32, 25.0_f32, GrowthStage::Sapling),
        (63.0, 65.0, GrowthStage::Young),
        (151.0, 153.0, GrowthStage::Mature),
        (259.0, 261.0, GrowthStage::Old),
    ] {
        let (earlier, _) = age_to_stage(before, oak.0, oak.1);
        assert_eq!(earlier.next(), stage, "just before {after} yr");
        let (later, blend) = age_to_stage(after, oak.0, oak.1);
        assert_eq!(later, stage, "just after {after} yr");
        assert!(
            blend < 0.05,
            "age {after} starts the {} band: {blend}",
            stage.label()
        );
    }
    let (stage, blend) = age_to_stage(100.0, 400.0, 1.0);
    assert_eq!(stage, GrowthStage::Young);
    assert!(
        blend > 0.6 && blend < 0.7,
        "blend inside the Young band: {blend}"
    );

    // The stage name and its age range. The bands tile 0..lifespan in order.
    let mut from_expected = 0.0;
    for stage in GrowthStage::ALL {
        let (from, to) = stage_age_range(stage, oak.0, oak.1);
        assert!(
            close(from, from_expected),
            "{} starts at {from}",
            stage.label()
        );
        assert!(to > from, "{} band is empty", stage.label());
        let mid = (from + to) * 0.5;
        assert_eq!(
            age_to_stage(mid, oak.0, oak.1).0,
            stage,
            "the middle of the {} band is {}",
            stage.label(),
            mid
        );
        from_expected = to;
    }
    assert!(close(from_expected, 400.0), "Old ends at the lifespan");
    assert!(close(
        stage_age_range(GrowthStage::Seedling, 400.0, 1.0).1,
        24.0
    ));
    assert!(close(
        stage_age_range(GrowthStage::Mature, 400.0, 1.0).0,
        152.0
    ));
    let (old_from, old_to) = stage_age_range(GrowthStage::Old, 250.0, 1.0);
    assert!(close(old_from, 162.5) && close(old_to, 250.0));
    // A faster rate moves every band start to an earlier age.
    let (young_fast, _) = stage_age_range(GrowthStage::Young, 400.0, 2.0);
    let (young_standard, _) = stage_age_range(GrowthStage::Young, 400.0, 1.0);
    assert!(young_fast < young_standard);
    assert!(close(young_fast, 400.0 * (1.0 - (1.0 - 0.16_f32).sqrt())));

    // Every stage blend round-trips through its age for every rate. Blends
    // inside a band come back exact; blend 0 sits on a band boundary where
    // the stage before with blend 1 is the same look.
    for rate in [0.5, 1.0, 1.4, 2.0] {
        for stage in GrowthStage::ALL {
            for blend in [0.15, 0.3, 0.75] {
                let age = stage_to_age(stage, blend, 300.0, rate);
                let (back, back_blend) = age_to_stage(age, 300.0, rate);
                if stage == GrowthStage::Old {
                    assert_eq!(back, GrowthStage::Old);
                    continue;
                }
                assert_eq!(back, stage, "rate {rate} blend {blend} age {age}");
                assert!(
                    (back_blend - blend).abs() < 1e-3,
                    "rate {rate} {} blend {blend} came back {back_blend}",
                    stage.label()
                );
            }
        }
    }
    // Progress to stage is continuous and never moves backwards.
    let mut last_index = 0;
    let mut last_blend = 0.0;
    for step in 0..=200 {
        let progress = step as f32 / 200.0;
        let (stage, blend) = progress_to_stage(progress);
        assert!(stage.index() >= last_index, "stage went back at {progress}");
        if stage.index() == last_index {
            assert!(blend + 1e-6 >= last_blend, "blend went back at {progress}");
        }
        last_index = stage.index();
        last_blend = blend;
        if stage == GrowthStage::Old {
            assert_eq!(blend, 0.0, "Old holds its look at every age");
            assert!(progress >= 0.649);
        } else {
            assert!(
                close(stage_progress(stage, blend), progress),
                "stage_progress inverts progress_to_stage at {progress}"
            );
        }
    }

    // The same age gives the same oak a different stage at a different rate.
    assert_eq!(age_to_stage(100.0, 400.0, 1.0).0, GrowthStage::Young);
    assert_eq!(age_to_stage(100.0, 400.0, 2.0).0, GrowthStage::Mature);
    assert_eq!(age_to_stage(100.0, 400.0, 0.5).0, GrowthStage::Sapling);

    // The real generator follows the curve: a trunk-only tree grows taller
    // with age, without ever going back. Most height arrives early in life
    // and the last quarter adds almost nothing.
    let trunk = TreeParams {
        levels: 0,
        branch_count: 0,
        leaf_density: 0.0,
        leaf_mesh: false,
        trunk_height: 6.0,
        base_radius: 0.3,
        ..TreeParams::default()
    };
    let height_at = |age: f32| {
        let (stage, blend) = age_to_stage(age, 400.0, 1.0);
        let staged = stage_params(&trunk, stage, blend);
        let mesh = generator::generate_level(&staged, 0, 1.0);
        mesh.bounds.max.y - mesh.bounds.min.y
    };
    let heights: Vec<f32> = (0..=8).map(|step| height_at(step as f32 * 50.0)).collect();
    for pair in heights.windows(2) {
        assert!(
            pair[1] >= pair[0] - 1e-4,
            "the tree shrank with age: {:?}",
            heights
        );
    }
    assert!(
        heights[8] > heights[0] * 5.0,
        "age 400 is much taller than age 0"
    );
    let early_gain = heights[2] - heights[0];
    let late_gain = heights[8] - heights[6];
    assert!(
        early_gain > late_gain * 20.0,
        "growth is fast early and slow late: early {early_gain}, late {late_gain}"
    );
    // Ages close together blend smoothly: two nearby ages differ, but only a
    // little, and both sit between their neighbours.
    let (stage_a, blend_a) = age_to_stage(100.0, 400.0, 1.0);
    let (stage_b, blend_b) = age_to_stage(104.0, 400.0, 1.0);
    let staged_a = stage_params(&trunk, stage_a, blend_a);
    let staged_b = stage_params(&trunk, stage_b, blend_b);
    assert_ne!(staged_a, staged_b, "4 years changes the tree");
    assert!(
        (staged_a.trunk_height - staged_b.trunk_height).abs() < trunk.trunk_height * 0.05,
        "4 years is a small step, not a jump"
    );
}

#[test]
fn age_saves_and_reloads_in_every_format_cli_and_mcp() {
    let base = params();
    let materials = base_materials();

    // Species file: age, lifespan and growth rate round-trip, and the age
    // drives the stage and blend.
    let species = SpeciesFile::from_plant("Young oak", &base, &materials)
        .with_lifespan(250.0)
        .with_growth_rate(1.3)
        .with_age_state(Some(150.0));
    let species_json = species.to_json().expect("species json");
    let value: Value = serde_json::from_str(&species_json).expect("species value");
    assert!(close(
        value["lifespan"].as_f64().expect("lifespan") as f32,
        250.0
    ));
    assert!(close(
        value["growth_rate"].as_f64().expect("rate") as f32,
        1.3
    ));
    assert!(close(value["age"].as_f64().expect("age") as f32, 150.0));
    let species_back = SpeciesFile::from_json(&species_json).expect("species back");
    assert_eq!(species_back, species);
    assert_eq!(species_back.age, Some(150.0));
    assert_eq!(species_back.lifespan, 250.0);
    assert_eq!(species_back.growth_rate, 1.3);
    let (stage, blend) = age_to_stage(150.0, 250.0, 1.3);
    assert_eq!(species_back.effective_stage(), (stage, blend));
    assert_eq!(
        species_back.effective_params(),
        stage_params(&species_back.seasonal_params(), stage, blend)
    );
    // An old species file with no age keeps its stage and blend, and takes
    // the default lifespan and rate.
    let mut old_value: Value = serde_json::from_str(&species_json).expect("value");
    let object = old_value.as_object_mut().expect("object");
    object.remove("age");
    object.remove("lifespan");
    object.remove("growth_rate");
    object.insert("stage".to_owned(), Value::String("old".to_owned()));
    object.insert("stage_blend".to_owned(), Value::from(0.35));
    let old_species = SpeciesFile::from_json(&serde_json::to_string(&old_value).expect("old json"))
        .expect("old species");
    assert_eq!(old_species.age, None);
    assert_eq!(old_species.lifespan, 400.0);
    assert_eq!(old_species.growth_rate, 1.0);
    // Old with a blend still looks Old, like the stage editor always did.
    assert_eq!(old_species.effective_stage(), (GrowthStage::Old, 0.35));
    assert_eq!(
        old_species.effective_params(),
        stage_params(&old_species.seasonal_params(), GrowthStage::Old, 0.35)
    );
    // Picking a stage clears the age, so stage edits win over a saved age.
    let staged = species_back.clone().with_stage(GrowthStage::Sapling, 0.4);
    assert_eq!(staged.age, None);
    assert_eq!(staged.effective_stage(), (GrowthStage::Sapling, 0.4));

    // Scene file.
    let mut scene = base_scene();
    scene.age = Some(120.0);
    scene.lifespan = 300.0;
    scene.growth_rate = 1.2;
    let scene_json = scene.to_json().expect("scene json");
    let scene_value: Value = serde_json::from_str(&scene_json).expect("scene value");
    assert!(close(
        scene_value["age"].as_f64().expect("scene age") as f32,
        120.0
    ));
    let scene_back = SceneFile::from_json(&scene_json).expect("scene back");
    assert_eq!(scene_back.age, Some(120.0));
    assert_eq!(scene_back.lifespan, 300.0);
    assert_eq!(scene_back.growth_rate, 1.2);
    let (stage, blend) = age_to_stage(120.0, 300.0, 1.2);
    assert_eq!(scene_back.effective_stage(), (stage, blend));
    assert_eq!(
        scene_back.effective_params(),
        stage_params(&scene_back.seasonal_params(), stage, blend)
    );

    // Plant preset file.
    let preset = grove::presets::PresetFile::from_tree("Aged oak", base.clone(), &materials)
        .with_age_details(260.0, 1.5, Some(90.0));
    let preset_json = serde_json::to_string_pretty(&preset).expect("preset json");
    let preset_back: grove::presets::PresetFile =
        serde_json::from_str(&preset_json).expect("preset back");
    assert!(close(preset_back.lifespan, 260.0));
    assert!(close(preset_back.growth_rate, 1.5));
    assert_eq!(preset_back.age, Some(90.0));
    // Out-of-range values in a preset file are clamped on load.
    let mut bad_preset: Value = serde_json::from_str(&preset_json).expect("value");
    bad_preset["lifespan"] = Value::from(-4.0);
    bad_preset["growth_rate"] = Value::from(99.0);
    bad_preset["age"] = Value::from(900.0);
    let clamped = grove::presets::PresetFile::from_json(
        &serde_json::to_string(&bad_preset).expect("bad json"),
    )
    .expect("clamped preset");
    assert_eq!(clamped.lifespan, 1.0);
    assert_eq!(clamped.growth_rate, 10.0);
    assert_eq!(clamped.age, Some(1.0));

    // Forest settings in a forest file.
    let forest = ForestParams {
        count: 6,
        seed: 11,
        width: 14.0,
        depth: 14.0,
        age: Some(150.0),
        lifespan: 320.0,
        growth_rate: 1.1,
        ..ForestParams::default()
    };
    let forest_file = serde_json::to_string_pretty(&forest).expect("forest json");
    let loaded_forest: ForestParams = serde_json::from_str(&forest_file).expect("forest back");
    assert_eq!(loaded_forest.age, Some(150.0));
    assert_eq!(loaded_forest.lifespan, 320.0);
    assert_eq!(loaded_forest.growth_rate, 1.1);

    // forest.json carries the age per tree and at the top.
    let mut flat = forest.clone();
    flat.species.clear();
    let built = ForestScene::build_export_at_with_variation_and_materials(
        &base,
        &materials,
        &flat,
        &ForestVariation::default(),
        1.0,
        0,
    );
    assert!(built.trees.iter().all(|tree| tree.age == Some(150.0)));
    let (stage, blend) = age_to_stage(150.0, 320.0, 1.1);
    assert!(built.trees.iter().all(|tree| tree.stage == stage));
    assert!(
        built
            .trees
            .iter()
            .all(|tree| close(tree.stage_blend, blend))
    );
    let text =
        grove::export::forest::forest_json_text_with(&flat, &built.trees).expect("forest.json");
    let value: Value = serde_json::from_str(&text).expect("forest.json value");
    assert!(close(value["age"].as_f64().expect("top age") as f32, 150.0));
    assert!(close(
        value["lifespan"].as_f64().expect("lifespan") as f32,
        320.0
    ));
    for entry in value["trees"].as_array().expect("trees") {
        assert!(close(
            entry["age"].as_f64().expect("tree age") as f32,
            150.0
        ));
        assert_eq!(entry["stage"], stage.id());
    }
    // The same file loads back through the agent's forest loader.
    let dir = tempfile::tempdir().expect("temp dir");
    let forest_path = dir.path().join("aged_forest.json");
    std::fs::write(&forest_path, &text).expect("write forest.json");
    let via_agent = agent::load_forest_file(&forest_path).expect("load forest.json");
    assert_eq!(via_agent.age, Some(150.0));
    assert_eq!(via_agent.lifespan, 320.0);
    assert_eq!(via_agent.growth_rate, 1.1);

    // CLI: --age, --max-age and --growth-rate build the same state.
    let out = dir.path().join("aged.json");
    let output = grove(&[
        "new".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--age".to_owned(),
        "150".to_owned(),
        "--max-age".to_owned(),
        "250".to_owned(),
        "--growth-rate".to_owned(),
        "1.25".to_owned(),
        "--out".to_owned(),
        out.display().to_string(),
    ]);
    assert!(
        output.status.success(),
        "grove new --age failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let scene =
        SceneFile::from_json(&std::fs::read_to_string(&out).expect("scene text")).expect("scene");
    assert_eq!(scene.age, Some(150.0));
    assert_eq!(scene.lifespan, 250.0);
    assert_eq!(scene.growth_rate, 1.25);
    let (stage, blend) = age_to_stage(150.0, 250.0, 1.25);
    assert_eq!(scene.stage, stage);
    assert!(
        close(scene.stage_blend, blend),
        "{} vs {blend}",
        scene.stage_blend
    );
    assert_eq!(scene.forest.age, Some(150.0));
    assert_eq!(scene.forest.lifespan, 250.0);
    // Exporting an aged scene with a new age writes a real file.
    let glb = dir.path().join("aged.glb");
    let output = grove(&[
        "export".to_owned(),
        out.display().to_string(),
        "--age".to_owned(),
        "20".to_owned(),
        "--format".to_owned(),
        "glb".to_owned(),
        "--out".to_owned(),
        glb.display().to_string(),
    ]);
    assert!(
        output.status.success(),
        "grove export --age failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(std::fs::metadata(&glb).expect("glb metadata").len() > 1000);
    // An aged forest scene keeps the age on the forest.
    let forest_out = dir.path().join("aged_forest_scene.json");
    let output = grove(&[
        "new".to_owned(),
        "--preset".to_owned(),
        "birch".to_owned(),
        "--forest".to_owned(),
        "--forest-count".to_owned(),
        "6".to_owned(),
        "--age".to_owned(),
        "55".to_owned(),
        "--out".to_owned(),
        forest_out.display().to_string(),
    ]);
    assert!(
        output.status.success(),
        "grove new forest --age failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let forest_scene =
        SceneFile::from_json(&std::fs::read_to_string(&forest_out).expect("forest text"))
            .expect("forest scene");
    assert!(forest_scene.mode.is_forest());
    assert_eq!(forest_scene.age, Some(55.0));
    assert_eq!(forest_scene.forest.age, Some(55.0));
    assert_eq!(forest_scene.forest.lifespan, 110.0, "birch lifespan");
    let (stage, blend) = age_to_stage(55.0, 110.0, 1.4);
    assert_eq!(forest_scene.forest.stage, stage);
    assert!(close(forest_scene.forest.stage_blend, blend));
    // A bad age or lifespan fails clearly.
    let bad = grove(&[
        "new".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--age".to_owned(),
        "-3".to_owned(),
        "--out".to_owned(),
        dir.path().join("bad.json").display().to_string(),
    ]);
    assert!(!bad.status.success(), "a negative age must fail");
    assert!(String::from_utf8_lossy(&bad.stderr).contains("--age"));
    let bad = grove(&[
        "new".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--max-age".to_owned(),
        "0".to_owned(),
        "--out".to_owned(),
        dir.path().join("bad2.json").display().to_string(),
    ]);
    assert!(!bad.status.success(), "a zero lifespan must fail");
    assert!(String::from_utf8_lossy(&bad.stderr).contains("--max-age"));

    // MCP: the age arguments are in the schema and drive the new_tree result.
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
    let mut client = Client::start();
    client.request(
        1,
        "initialize",
        serde_json::json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "grove-age-test", "version": "1" }
        }),
    );
    let list = client.request(2, "tools/list", serde_json::json!({}));
    let new_tree = list["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .find(|tool| tool["name"] == "new_tree")
        .expect("new_tree tool");
    for key in ["age", "max_age", "growth_rate"] {
        assert!(
            new_tree["inputSchema"]["properties"].get(key).is_some(),
            "new_tree schema has {key}"
        );
    }
    let mcp_out = dir.path().join("mcp_age.json");
    client.call(
        3,
        "new_tree",
        serde_json::json!({
            "preset": "pine",
            "age": 150,
            "max_age": 300,
            "out": mcp_out.display().to_string()
        }),
    );
    let scene = SceneFile::from_json(&std::fs::read_to_string(&mcp_out).expect("scene text"))
        .expect("scene");
    assert_eq!(scene.age, Some(150.0));
    assert_eq!(scene.lifespan, 300.0);
    let (stage, blend) = age_to_stage(150.0, 300.0, 0.9);
    assert_eq!(scene.stage, stage);
    assert!(close(scene.stage_blend, blend));
    let mcp_forest = dir.path().join("mcp_forest_age.json");
    client.call(
        4,
        "new_tree",
        serde_json::json!({
            "preset": "oak",
            "forest": true,
            "forest_count": 5,
            "age": 310,
            "out": mcp_forest.display().to_string()
        }),
    );
    let forest_scene =
        SceneFile::from_json(&std::fs::read_to_string(&mcp_forest).expect("forest text"))
            .expect("forest scene");
    assert!(forest_scene.mode.is_forest());
    assert_eq!(forest_scene.forest.age, Some(310.0));
    assert_eq!(forest_scene.forest.stage, GrowthStage::Old);
}

#[test]
fn gpu_age_preview_strip_and_state() {
    let base = base_materials();
    let frames = match gpu::render_ages(&params(), &base, 400.0, 1.0, 1.0, [140, 156]) {
        Ok(frames) => frames,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("render ages: {error}"),
    };
    assert_eq!(frames.len(), gpu::AGE_PREVIEW_SAMPLES);
    assert_eq!(frames.len(), 6);
    let ages: Vec<f32> = frames.iter().map(|(age, _)| *age).collect();
    // Birth, the middle of the Seedling, Sapling, Young and Mature bands, and
    // the lifespan. The first age is 0, the last is the lifespan, and every
    // age falls in its own stage band (so every preview is a different look).
    assert_eq!(gpu::age_preview_ages(400.0, 1.0, 6), ages);
    assert!(close(ages[0], 0.0));
    assert!(close(ages[5], 400.0));
    let stages: Vec<GrowthStage> = ages
        .iter()
        .map(|age| age_to_stage(*age, 400.0, 1.0).0)
        .collect();
    assert_eq!(
        stages,
        vec![
            GrowthStage::Seedling,
            GrowthStage::Seedling,
            GrowthStage::Sapling,
            GrowthStage::Young,
            GrowthStage::Mature,
            GrowthStage::Old,
        ]
    );
    for (index, age) in ages.iter().enumerate() {
        if index == 1 {
            continue;
        }
        let (from, to) = stage_age_range(stages[index], 400.0, 1.0);
        assert!(
            *age >= from && *age <= to,
            "age {age} sits in its {} band {from}..{to}",
            stages[index].label()
        );
    }
    for (age, image) in &frames {
        assert_eq!(image.dimensions(), (140, 156), "age {age} size");
        assert!(unique_pixels(image) > 40, "age {age} preview looks flat");
    }
    for i in 0..frames.len() {
        for j in (i + 1)..frames.len() {
            assert_ne!(
                frames[i].1.as_raw(),
                frames[j].1.as_raw(),
                "ages {} and {} are identical",
                ages[i],
                ages[j]
            );
        }
    }
    // A different growth rate changes the strip.
    let fast = gpu::render_ages(&params(), &base, 400.0, 2.0, 1.0, [140, 156]).expect("fast ages");
    assert_ne!(frames[1].1.as_raw(), fast[1].1.as_raw());

    // A rendered Growth window carries both the five stages and the age strip.
    let options = grove::ui_render::RenderOptions {
        width: 1440,
        height: 900,
        preset: "oak".to_owned(),
        theme: ThemeMode::Dark,
        age: Some(150.0),
        growth_window: true,
        ..Default::default()
    };
    let rendered = match grove::ui_render::render(&options) {
        Ok(rendered) => rendered,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("render the aged Growth window: {error}"),
    };
    assert_eq!(rendered.growth_previews.len(), 5);
    assert_eq!(rendered.age_previews.len(), 6);
    assert!(close(rendered.age_previews[0].0, 0.0));
    assert!(close(rendered.age_previews[5].0, 400.0));
    for (age, image) in &rendered.age_previews {
        assert!(unique_pixels(image) > 40, "age {age} preview looks flat");
    }
    let plain = grove::ui_render::RenderOptions {
        age: None,
        growth_window: false,
        ..options.clone()
    };
    let plain = grove::ui_render::render(&plain).expect("plain oak");
    assert_ne!(
        rendered.image.as_raw(),
        plain.image.as_raw(),
        "age 150 looks different from the default mature oak"
    );

    // App state: the Age control moves the real tree through the stages.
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
            file_path: "age-test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    assert_eq!(state.age_max(), 400.0, "oak lifespan");
    assert_eq!(state.growth_rate, 1.0);
    let height = |state: &AppState| {
        let bounds = state.tree().bounds;
        bounds.max.y - bounds.min.y
    };
    state.set_age(30.0);
    assert_eq!(state.age(), 30.0);
    assert_eq!(state.effective_stage(), age_to_stage(30.0, 400.0, 1.0));
    assert_eq!(state.stage(), GrowthStage::Sapling);
    let (from, to) = state.age_stage_range();
    assert!(from <= 30.0 && 30.0 <= to);
    let sapling_height = height(&state);
    state.set_age(150.0);
    assert_eq!(state.stage(), GrowthStage::Young);
    let young_height = height(&state);
    assert!(
        young_height > sapling_height * 1.3,
        "age 150 is taller than age 15: {young_height} vs {sapling_height}"
    );
    assert_eq!(state.forest_params().age, Some(150.0));
    // Changing the growth rate moves the same age to an older stage.
    state.set_growth_rate(2.0);
    assert_eq!(state.growth_rate, 2.0);
    assert_eq!(state.stage(), GrowthStage::Mature);
    assert_eq!(state.effective_stage(), age_to_stage(150.0, 400.0, 2.0));
    let fast_height = height(&state);
    assert!(
        fast_height > young_height,
        "a faster rate grows taller by 150"
    );
    state.set_growth_rate(1.0);
    assert_eq!(state.stage(), GrowthStage::Young);
    // Lowering the lifespan clamps the age and moves the tree to Old at the end.
    state.set_lifespan(200.0);
    assert_eq!(state.age(), 150.0);
    assert_eq!(state.age_max(), 200.0);
    assert_eq!(state.stage(), GrowthStage::Old);
    state.set_age(500.0);
    assert_eq!(state.age(), 200.0, "the age stops at the lifespan");

    // Save and reopen the scene: age, lifespan and rate come back.
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("aged-scene.json");
    state.set_lifespan(300.0);
    state.set_age(140.0);
    state.save_scene_to(&path).expect("save scene");
    let saved_text = std::fs::read_to_string(&path).expect("saved text");
    let saved = SceneFile::from_json(&saved_text).expect("saved scene");
    assert_eq!(saved.age, Some(140.0));
    assert_eq!(saved.lifespan, 300.0);
    assert_eq!(saved.forest.age, Some(140.0));
    assert_eq!(saved.forest.lifespan, 300.0);
    state.set_age(30.0);
    assert_eq!(state.stage(), GrowthStage::Sapling);
    state.open_scene_from(&path).expect("reopen scene");
    assert_eq!(state.age(), 140.0);
    assert_eq!(state.age_max(), 300.0);
    assert_eq!(state.effective_stage(), age_to_stage(140.0, 300.0, 1.0));
    assert_eq!(state.forest_params().age, Some(140.0));

    // The Growth window age strip refreshes from the app state.
    state.growth_window = true;
    state.refresh_growth_window();
    assert!(state.growth_window_error().is_none());
    assert_eq!(state.age_previews().len(), 6);
    assert!(close(state.age_previews()[0].0, 0.0));
    assert!(close(state.age_previews()[5].0, 300.0));
    for (age, image) in state.age_previews() {
        assert!(unique_pixels(image) > 40, "age {age} preview looks flat");
    }

    // Age spread: forest trees get their own ages in years from the forest seed.
    state.set_age(150.0);
    state.set_lifespan(400.0);
    state.set_scene_mode(SceneMode::Forest);
    state.forest_mut().count = 16;
    state.set_age_spread(Some([10.0, 350.0]));
    assert_eq!(state.age_spread(), Some([10.0, 350.0]));
    assert_eq!(state.forest_params().age_spread, Some([10.0, 350.0]));
    let built = state
        .forest_scene()
        .expect("forest built by set_age_spread");
    let ages: Vec<f32> = built
        .trees
        .iter()
        .map(|tree| tree.age.expect("every forest tree has an age"))
        .collect();
    assert_eq!(ages.len(), 16);
    assert!(ages.iter().all(|age| (10.0..=350.0).contains(age)));
    assert!(ages.iter().any(|age| *age < 100.0));
    assert!(ages.iter().any(|age| *age > 250.0));
    for tree in &built.trees {
        let age = tree.age.unwrap();
        let (stage, blend) = age_to_stage(age, 400.0, 1.0);
        assert_eq!(tree.stage, stage, "tree stage follows its age {age}");
        assert!(close(tree.stage_blend, blend));
    }
    // The base Age field turns Age spread off again and sets one age for all.
    state.set_age(150.0);
    assert_eq!(state.age_spread(), None);
    assert_eq!(state.forest_params().age, Some(150.0));
    state.set_age_spread(None);
    assert_eq!(state.age_spread(), None);
}

#[test]
fn forest_age_spread_mixes_ages_from_the_seed() {
    let base = params();
    let materials = base_materials();
    let forest = ForestParams {
        count: 24,
        width: 36.0,
        depth: 36.0,
        seed: 4242,
        stage: GrowthStage::Mature,
        stage_blend: 0.0,
        stage_spread: 0.0,
        age_spread: Some([10.0, 350.0]),
        lifespan: 350.0,
        growth_rate: 1.0,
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
    assert_eq!(left.trees.len(), 24);
    let ages = |scene: &ForestScene| -> Vec<f32> {
        scene
            .trees
            .iter()
            .map(|tree| tree.age.expect("every tree has an age"))
            .collect()
    };
    let left_ages = ages(&left);
    let mut shortest = f32::INFINITY;
    let mut tallest = 0.0f32;
    for (index, tree) in left.trees.iter().enumerate() {
        let age = tree.age.expect("aged tree");
        assert!(
            (10.0..=350.0).contains(&age),
            "tree {index} age {age} is inside 10 to 350"
        );
        // Each tree's age comes from the forest seed inside the range.
        assert!(
            close(
                age,
                spread_age([10.0, 350.0], 350.0, 4242, tree.instance.index)
            ),
            "tree {index} age {age} follows the seed"
        );
        // Age drives the stage and blend; the old stage spread stays off.
        let (stage, blend) = age_to_stage(age, 350.0, 1.0);
        assert_eq!(tree.stage, stage, "tree {index} stage follows age {age}");
        assert!(close(tree.stage_blend, blend));
        assert_eq!(tree.stage_spread, 0.0);
        let height = tree.mesh.bounds.size().y;
        shortest = shortest.min(height);
        tallest = tallest.max(height);
    }
    assert!(
        left_ages.iter().any(|age| *age < 100.0),
        "saplings are present: {left_ages:?}"
    );
    assert!(
        left_ages.iter().any(|age| *age > 250.0),
        "old trees are present: {left_ages:?}"
    );
    let stages: std::collections::BTreeSet<usize> =
        left.trees.iter().map(|tree| tree.stage.index()).collect();
    assert!(stages.len() >= 3, "the stand mixes stages: {stages:?}");
    assert!(
        tallest > shortest * 1.5,
        "young and old trees differ in height: {shortest} vs {tallest}"
    );

    // Same seed gives the same ages and meshes; another seed gives another mix.
    let right = build(&forest);
    assert_eq!(left_ages, ages(&right));
    for (a, b) in left.trees.iter().zip(&right.trees) {
        assert_eq!(a.mesh, b.mesh, "same seed, same aged trees");
    }
    let other = build(&ForestParams {
        seed: 99,
        ..forest.clone()
    });
    assert_ne!(left_ages, ages(&other), "a new seed changes the age mix");

    // The range is clamped to the lifespan and stays ordered.
    let mut flipped = forest.clone();
    flipped.age_spread = Some([350.0, 10.0]);
    assert_eq!(
        flipped.clamped().age_spread,
        Some([10.0, 350.0]),
        "min and max are ordered"
    );
    let mut tiny = forest.clone();
    tiny.lifespan = 100.0;
    tiny.age_spread = Some([20.0, 900.0]);
    assert_eq!(
        tiny.clamped().age_spread,
        Some([20.0, 100.0]),
        "the range stops at the lifespan"
    );

    // forest.json: top-level age spread and each tree's own age and name.
    let text = forest_json_text_with(&forest, &left.trees).expect("forest json");
    let value: Value = serde_json::from_str(&text).expect("json value");
    assert_eq!(value["age_spread"], serde_json::json!([10.0, 350.0]));
    assert_eq!(value["stage_spread"], 0.0);
    assert!(close(value["lifespan"].as_f64().unwrap() as f32, 350.0));
    for (index, tree) in left.trees.iter().enumerate() {
        let entry = &value["trees"][index];
        let age = tree.age.unwrap();
        assert!(close(entry["age"].as_f64().unwrap() as f32, age));
        let name = entry["name"].as_str().expect("tree name");
        assert!(
            name.ends_with(&format!("_age{:.0}", age.round())),
            "name {name} carries age {age}"
        );
        assert_eq!(
            name,
            tree_name_for_age(index, &tree.species_name, Some(age))
        );
        assert!(name.chars().count() <= 63);
    }
    // Reloading the forest part of forest.json keeps the age spread.
    let reloaded: ForestParams =
        serde_json::from_value(value["forest"].clone()).expect("forest params");
    assert_eq!(reloaded.age_spread, Some([10.0, 350.0]));

    // GLB node names carry each tree's age.
    let (doc, _bin) = build_forest_gltf(&left.trees, &materials).expect("glb");
    let nodes = doc["nodes"].as_array().expect("nodes");
    assert_eq!(nodes.len(), left.trees.len());
    for (index, tree) in left.trees.iter().enumerate() {
        let name = nodes[index]["name"].as_str().expect("node name");
        let age = tree.age.unwrap();
        assert!(
            name.ends_with(&format!("_age{:.0}", age.round())),
            "node {name} carries age {age}"
        );
    }
    // OBJ object names carry the age too; a tree without an age keeps the old name.
    let obj = forest_obj_text(&left.trees, "forest.mtl");
    let names = obj_object_names(&obj);
    assert_eq!(names.len(), left.trees.len());
    assert!(names.iter().all(|name| name.contains("_age")));
    assert_eq!(tree_name_for_age(3, "oak", None), "tree_0004_oak");
    assert_eq!(
        tree_name_for_age(3, "oak", Some(150.4)),
        "tree_0004_oak_age150"
    );

    // CLI: --age-spread sets the range, turns Forest mode on and saves it.
    let dir = tempfile::tempdir().expect("temp dir");
    let out = dir.path().join("spread_cli.json");
    let output = grove(&[
        "new".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--forest-count".to_owned(),
        "12".to_owned(),
        "--age-spread".to_owned(),
        "10,350".to_owned(),
        "--out".to_owned(),
        out.display().to_string(),
    ]);
    assert!(
        output.status.success(),
        "grove new --age-spread failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let scene =
        SceneFile::from_json(&std::fs::read_to_string(&out).expect("scene text")).expect("scene");
    assert!(scene.mode.is_forest());
    assert_eq!(scene.forest.age_spread, Some([10.0, 350.0]));
    assert_eq!(scene.forest.lifespan, 400.0, "oak lifespan");
    // Exporting the aged stand to GLB writes aged node names and forest.json.
    let glb = dir.path().join("aged_stand.glb");
    let output = grove(&[
        "export".to_owned(),
        out.display().to_string(),
        "--format".to_owned(),
        "glb".to_owned(),
        "--out".to_owned(),
        glb.display().to_string(),
    ]);
    assert!(
        output.status.success(),
        "grove export aged stand failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let exported = std::fs::read(&glb).expect("glb bytes");
    assert_eq!(&exported[..4], b"glTF");
    let beside = glb.with_file_name("forest.json");
    let beside_text = std::fs::read_to_string(&beside).expect("forest.json beside the glb");
    let beside_value: Value = serde_json::from_str(&beside_text).expect("forest.json value");
    assert_eq!(beside_value["age_spread"], serde_json::json!([10.0, 350.0]));
    let beside_trees = beside_value["trees"].as_array().expect("trees");
    assert_eq!(beside_trees.len(), 12);
    assert!(beside_trees.iter().all(|entry| {
        let age = entry["age"].as_f64().expect("tree age");
        (10.0..=350.0).contains(&age) && entry["name"].as_str().unwrap().contains("_age")
    }));
    // A range with min above max is refused.
    let bad = grove(&[
        "new".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--age-spread".to_owned(),
        "350,10".to_owned(),
        "--out".to_owned(),
        dir.path().join("bad.json").display().to_string(),
    ]);
    assert!(!bad.status.success(), "min above max must fail");

    // MCP: age_spread is listed in the schema and sets the range on new_tree.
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
    let mut client = Client::start();
    client.request(
        1,
        "initialize",
        serde_json::json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "grove-age-spread-test", "version": "1" }
        }),
    );
    let list = client.request(2, "tools/list", serde_json::json!({}));
    let new_tree = list["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .find(|tool| tool["name"] == "new_tree")
        .expect("new_tree tool");
    assert!(
        new_tree["inputSchema"]["properties"]
            .get("age_spread")
            .is_some(),
        "MCP schema lists age_spread"
    );
    let mcp_out = dir.path().join("mcp_spread.json");
    client.call(
        3,
        "new_tree",
        serde_json::json!({
            "preset": "oak",
            "forest": true,
            "forest_count": 8,
            "age_spread": [15, 250],
            "out": mcp_out.display().to_string()
        }),
    );
    let mcp_scene = SceneFile::from_json(&std::fs::read_to_string(&mcp_out).expect("mcp text"))
        .expect("mcp scene");
    assert!(mcp_scene.mode.is_forest());
    assert_eq!(mcp_scene.forest.age_spread, Some([15.0, 250.0]));
}
