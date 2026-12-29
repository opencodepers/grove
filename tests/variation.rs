//! Variation engine proof: same seed gives the same plant, different seeds
//! and individuals differ, zero ranges give the built-in shape, forest
//! variation is reproducible, old files load, and species files stay tidy.

use grove::agent;
use grove::generator::generate;
use grove::model::{Materials, PlantForm};
use grove::presets;
use grove::scene::SceneFile;
use grove::species::{self, SeedBehaviour, SeedMode, SpeciesFile, Variation};
use grove::tree::forest::{ForestParams, ForestScene, ForestVariation};
use std::path::Path;
use std::process::{Command, Output};

fn grove(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(args)
        .output()
        .expect("run grove")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn oak_species() -> SpeciesFile {
    let preset = presets::find_builtin("oak").expect("oak preset");
    let mut materials = Materials::default();
    materials.bark_color = preset.bark_color;
    materials.leaf_color = preset.leaf_color;
    let mut species = SpeciesFile::from_plant("Varied oak", &preset.params, &materials);
    species.variation = Variation {
        seed: 4242,
        trunk_height: 0.25,
        trunk_radius: 0.20,
        branch_angle: 0.20,
        branch_count: 0.25,
        foliage_size: 0.20,
        lean: 0.30,
        twist: 0.25,
        ..Variation::default()
    };
    species.seed = SeedBehaviour {
        mode: SeedMode::Random,
        value: 77,
    };
    species.generator.seed = 77;
    species
}

#[test]
fn the_same_seed_and_individual_give_identical_geometry() {
    for mode in SeedMode::ALL {
        let mut species = oak_species();
        species.seed.mode = mode;
        let first = species.individual_params(3);
        let second = species.individual_params(3);
        assert_eq!(first, second, "{mode:?}: parameters changed");
        let a = generate(&first);
        let b = generate(&second);
        assert_eq!(a.bark.positions, b.bark.positions, "{mode:?}: bark changed");
        assert_eq!(
            a.leaves.positions, b.leaves.positions,
            "{mode:?}: leaves changed"
        );
    }
}

#[test]
fn different_seeds_and_individuals_give_different_geometry() {
    let species = oak_species();
    let a = generate(&species.individual_params(0));
    let b = generate(&species.individual_params(1));
    assert_ne!(a.bark.positions, b.bark.positions, "individuals are equal");

    let mut other_seed = species;
    other_seed.variation.seed ^= 0xA5A5;
    let c = generate(&other_seed.individual_params(0));
    assert_ne!(
        a.bark.positions, c.bark.positions,
        "variation seed did nothing"
    );

    let mut fixed = oak_species();
    fixed.seed.mode = SeedMode::Fixed;
    let base = generate(&fixed.individual_params(0));
    let mut fixed_seed = fixed.clone();
    fixed_seed.variation.seed ^= 0x1234;
    let moved = generate(&fixed_seed.individual_params(0));
    assert_ne!(base.bark.positions, moved.bark.positions);
}

#[test]
fn random_seed_mode_gives_each_plant_its_own_seed() {
    let mut species = oak_species();
    species.seed.mode = SeedMode::Random;
    let first = species.individual_params(0);
    let second = species.individual_params(1);
    assert_ne!(first.seed, second.seed);
    assert_ne!(first.seed, species.seed.value);

    species.seed.mode = SeedMode::Fixed;
    assert_eq!(species.individual_params(0).seed, species.seed.value);
    assert_eq!(species.individual_params(5).seed, species.seed.value);
}

#[test]
fn zero_ranges_give_the_built_in_shape() {
    let base = presets::find_builtin("oak").expect("oak").params;
    let mut species = SpeciesFile::from_plant("Plain oak", &base, &Materials::default());
    species.variation = Variation::none();
    species.seed.mode = SeedMode::Fixed;
    for index in [0, 1, 7] {
        let params = species.individual_params(index);
        let base_params = species.params();
        assert_eq!(params, base_params);
        let expected = generate(&params);
        let got = generate(&species.params());
        assert_eq!(expected.bark.positions, got.bark.positions);
        assert_eq!(expected.leaves.positions, got.leaves.positions);
        assert_eq!(params.trunk_height, base.trunk_height);
        assert_eq!(params.branch_count, base.branch_count);
        assert_eq!(params.leaf_size, base.leaf_size);
        assert_eq!(params.lean_degrees, base.lean_degrees);
    }
    // The default new species has small ranges, so its base plant differs.
    assert!(!Variation::small().is_zero());
}

#[test]
fn a_forest_with_variation_is_reproducible_from_its_seed() {
    let params = presets::find_builtin("oak").expect("oak").params;
    let forest = ForestParams {
        count: 8,
        seed: 55,
        ..ForestParams::default()
    };
    let variation = ForestVariation {
        variation: oak_species().variation,
        seed_mode: SeedMode::Random,
        individual_offset: 0,
    };
    let a = ForestScene::build_export_with_variation(&params, &forest, &variation, 1.0, 0);
    let b = ForestScene::build_export_with_variation(&params, &forest, &variation, 1.0, 0);
    assert_eq!(a.len(), 8);
    for (left, right) in a.trees.iter().zip(&b.trees) {
        assert_eq!(left.instance.position, right.instance.position);
        assert_eq!(left.mesh.bark.positions, right.mesh.bark.positions);
        assert_eq!(left.mesh.leaves.positions, right.mesh.leaves.positions);
    }
    // Trees in one forest differ in shape.
    assert_ne!(
        a.trees[0].mesh.bark.positions, a.trees[1].mesh.bark.positions,
        "two forest trees share one shape"
    );
    // Another forest seed lays out and shapes the forest differently.
    let other_forest = ForestParams {
        seed: 56,
        ..forest.clone()
    };
    let c = ForestScene::build_export_with_variation(&params, &other_forest, &variation, 1.0, 0);
    assert_ne!(
        a.trees[0].mesh.bark.positions,
        c.trees[0].mesh.bark.positions
    );

    // Another variation seed reshapes the same layout.
    let mut other_variation = variation;
    other_variation.variation.seed ^= 0xBEEF;
    let d = ForestScene::build_export_with_variation(&params, &forest, &other_variation, 1.0, 0);
    assert_eq!(a.trees[0].instance.position, d.trees[0].instance.position);
    assert_ne!(
        a.trees[0].mesh.bark.positions,
        d.trees[0].mesh.bark.positions
    );

    // Zero ranges with a fixed seed keep the built-in shape for every tree.
    let plain_variation = ForestVariation {
        variation: Variation::none(),
        seed_mode: SeedMode::Fixed,
        individual_offset: 0,
    };
    let plain =
        ForestScene::build_export_with_variation(&params, &forest, &plain_variation, 1.0, 0);
    let expected = generate(&params);
    for tree in &plain.trees {
        assert_eq!(tree.mesh.bark.positions, expected.bark.positions);
    }
}

#[test]
fn old_species_and_scene_files_still_load() {
    let json = r#"{
        "version": 1,
        "name": "Old oak",
        "form": "tree",
        "seed": { "mode": "fixed", "value": 12 },
        "generator": { "trunk_height": 6.0, "branch_count": 9 }
    }"#;
    let species = SpeciesFile::from_json(json).expect("old species loads");
    assert_eq!(species.variation, Variation::none());
    assert_eq!(species.individual_params(4).trunk_height, 6.0);
    assert_eq!(species.seed.mode, SeedMode::Fixed);

    let old_varied = r#"{
        "version": 1,
        "name": "Old varied",
        "seed": { "mode": "varied", "value": 12 }
    }"#;
    let species = SpeciesFile::from_json(old_varied).expect("old varied mode loads");
    assert_eq!(species.seed.mode, SeedMode::Random);

    // An old scene has no variation fields and loads with zero ranges.
    let scene_json = r#"{
        "version": 2,
        "params": { "seed": 9, "trunk_height": 5.0 },
        "materials": {}
    }"#;
    let scene = SceneFile::from_json(scene_json).expect("old scene loads");
    assert_eq!(scene.variation, Variation::none());
    assert_eq!(scene.variation_index, 0);
    assert_eq!(scene.individual_params().seed, 9);
}

#[test]
fn species_files_keep_only_the_fields_for_their_form() {
    let dir = tempfile::tempdir().expect("temp dir");
    let grass_preset = presets::find_builtin("grass").expect("grass");
    let grass = SpeciesFile::from_plant("Tidy grass", &grass_preset.params, &Materials::default());
    let path = dir.path().join("grass.species.json");
    species::save_species_file(&path, &grass).expect("save grass");
    let text = std::fs::read_to_string(&path).expect("read grass");
    for tree_field in [
        "\"branch_count\"",
        "\"branch_start\"",
        "\"split_angle\"",
        "\"stems\"",
        "\"levels\"",
        "\"level_overrides\"",
        "\"zones\"",
        "\"forces\"",
        "\"prune\"",
        "\"knots\"",
        "\"taper\"",
        "\"branch_angle\": ",
    ] {
        assert!(
            !text.contains(tree_field),
            "grass file has tree field {tree_field}:\n{text}"
        );
    }
    let loaded = species::load_species_file(&path).expect("load grass");
    assert_eq!(loaded.form, PlantForm::Grass);
    let before = generate(&grass.params());
    let after = generate(&loaded.params());
    assert_eq!(
        before.bark.positions, after.bark.positions,
        "tidying changed grass geometry"
    );
    assert_eq!(before.leaves.positions, after.leaves.positions);

    let palm_preset = presets::find_builtin("palm").expect("palm");
    let palm = SpeciesFile::from_plant("Tidy palm", &palm_preset.params, &Materials::default());
    let palm_path = dir.path().join("palm.species.json");
    species::save_species_file(&palm_path, &palm).expect("save palm");
    let palm_text = std::fs::read_to_string(&palm_path).expect("read palm");
    assert!(palm_text.contains("\"taper\""));
    assert!(!palm_text.contains("\"branch_count\""));
    assert!(!palm_text.contains("\"zones\""));

    let oak = oak_species();
    let oak_path = dir.path().join("oak.species.json");
    species::save_species_file(&oak_path, &oak).expect("save oak");
    let oak_text = std::fs::read_to_string(&oak_path).expect("read oak");
    assert!(oak_text.contains("\"branch_count\""));
    assert!(oak_text.contains("\"zones\""));
    assert!(oak_text.contains("\"variation\""));
    assert!(oak_text.contains("\"mode\": \"random\""));
    assert!(oak_text.contains("\"trunk_height\""));
    let reloaded = species::load_species_file(&oak_path).expect("load oak");
    assert_eq!(reloaded.seed.mode, SeedMode::Random);
    assert_eq!(reloaded.variation, oak.variation);

    // A full old grass file with tree fields still loads and keeps building.
    let old_grass = directory_file(dir.path(), "old_grass.species.json");
    std::fs::write(
        &old_grass,
        r#"{
            "version": 1,
            "name": "Old grass",
            "form": "grass",
            "generator": { "trunk_height": 0.6, "branch_count": 12, "levels": 2, "zones": [] }
        }"#,
    )
    .expect("write old grass");
    let loaded = species::load_species_file(&old_grass).expect("old grass loads");
    assert_eq!(loaded.form, PlantForm::Grass);
    assert!(!generate(&loaded.params()).is_empty());
}

fn directory_file(dir: &Path, name: &str) -> std::path::PathBuf {
    dir.join(name)
}

#[test]
fn cli_takes_variation_seed_and_individual_for_one_plant_and_forest() {
    let dir = tempfile::tempdir().expect("temp dir");
    let species_path = dir.path().join("oak.species.json");
    let species = oak_species();
    species::save_species_file(&species_path, &species).expect("save species");
    let species_arg = species_path.to_str().expect("species path");

    // Same individual twice gives identical files; two individuals differ.
    let first = dir.path().join("first.glb");
    let again = dir.path().join("again.glb");
    let second = dir.path().join("second.glb");
    for (out, individual) in [(&first, "2"), (&again, "2"), (&second, "3")] {
        let output = grove(&[
            "export",
            "--species",
            species_arg,
            "--format",
            "glb",
            "--out",
            out.to_str().expect("out"),
            "--variation-seed",
            "99",
            "--individual",
            individual,
            "--seed-mode",
            "random",
        ]);
        assert!(
            output.status.success(),
            "export failed: {}",
            stderr(&output)
        );
    }
    let first_bytes = std::fs::read(&first).expect("first");
    let again_bytes = std::fs::read(&again).expect("again");
    let second_bytes = std::fs::read(&second).expect("second");
    assert_eq!(first_bytes, again_bytes, "same individual changed bytes");
    assert_ne!(first_bytes, second_bytes, "two individuals are equal");

    // Another variation seed changes the same individual.
    let other_seed = dir.path().join("other_seed.glb");
    let output = grove(&[
        "export",
        "--species",
        species_arg,
        "--format",
        "glb",
        "--out",
        other_seed.to_str().expect("out"),
        "--variation-seed",
        "100",
        "--individual",
        "2",
        "--seed-mode",
        "random",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_ne!(
        first_bytes,
        std::fs::read(&other_seed).expect("other seed"),
        "variation seed did not reach the export"
    );

    // Forest export: reproducible from the forest seed, different across seeds.
    let forest_a = dir.path().join("forest_a.glb");
    let forest_b = dir.path().join("forest_b.glb");
    let forest_c = dir.path().join("forest_c.glb");
    for (out, forest_seed) in [(&forest_a, "11"), (&forest_b, "11"), (&forest_c, "12")] {
        let output = grove(&[
            "export",
            "--species",
            species_arg,
            "--format",
            "glb",
            "--out",
            out.to_str().expect("out"),
            "--forest",
            "--forest-seed",
            forest_seed,
            "--forest-count",
            "4",
            "--variation-seed",
            "7",
            "--individual",
            "1",
            "--seed-mode",
            "random",
        ]);
        assert!(
            output.status.success(),
            "forest export failed: {}",
            stderr(&output)
        );
    }
    let forest_a_bytes = std::fs::read(&forest_a).expect("forest a");
    assert_eq!(
        forest_a_bytes,
        std::fs::read(&forest_b).expect("forest b"),
        "same forest seed changed the forest"
    );
    assert_ne!(
        forest_a_bytes,
        std::fs::read(&forest_c).expect("forest c"),
        "another forest seed gave the same forest"
    );

    // `grove new` stores the chosen individual, variation seed and seed mode.
    let scene_path = dir.path().join("plant.json");
    let output = grove(&[
        "new",
        "--species",
        species_arg,
        "--variation-seed",
        "123",
        "--individual",
        "4",
        "--seed-mode",
        "random",
        "--out",
        scene_path.to_str().expect("scene"),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let scene = grove::scene::load_scene(&scene_path).expect("load scene");
    assert_eq!(scene.variation.seed, 123);
    assert_eq!(scene.variation_index, 4);
    assert_eq!(scene.seed_mode, SeedMode::Random);

    // The agent helper builds the same geometry for the same individual.
    let scene_a = agent::scene_from_species_with(
        &species_path,
        &agent::SceneOptions {
            variation_seed: Some(99),
            individual: Some(2),
            seed_mode: Some(SeedMode::Random),
            ..agent::SceneOptions::default()
        },
    )
    .expect("scene a");
    let scene_b = agent::scene_from_species_with(
        &species_path,
        &agent::SceneOptions {
            variation_seed: Some(99),
            individual: Some(2),
            seed_mode: Some(SeedMode::Random),
            ..agent::SceneOptions::default()
        },
    )
    .expect("scene b");
    assert_eq!(
        agent::tree_for(&scene_a).bark.positions,
        agent::tree_for(&scene_b).bark.positions
    );
    let _ = stdout(&output);
}

#[test]
fn amount_scales_every_range_and_zero_makes_identical_copies() {
    let base = oak_species().params();
    let mut variation = oak_species().variation;
    variation.seed = 777;
    variation.amount = 0.0;
    let fixed = variation.apply_individual(&base, SeedMode::Fixed, 3);
    assert!((fixed.trunk_height - base.trunk_height).abs() < 1e-5);
    assert_eq!(fixed.split_angle, base.split_angle);
    assert_eq!(fixed.spread, base.spread);

    variation.amount = 0.5;
    let half = variation.apply_individual(&base, SeedMode::Fixed, 3);
    variation.amount = 1.0;
    let full = variation.apply_individual(&base, SeedMode::Fixed, 3);
    variation.amount = 2.0;
    let double = variation.apply_individual(&base, SeedMode::Fixed, 3);
    let half_dev = (half.trunk_height - base.trunk_height).abs();
    let full_dev = (full.trunk_height - base.trunk_height).abs();
    let double_dev = (double.trunk_height - base.trunk_height).abs();
    assert!(full_dev > 1e-4, "amount 1 should vary the height");
    assert!(
        half_dev < full_dev,
        "half amount should vary less than full"
    );
    assert!(
        double_dev > full_dev,
        "double amount should vary more than full"
    );
    assert!(full.spread >= 0.0 && full.spread <= 1.0);
}

#[test]
fn leaf_colour_and_mutation_are_reproducible_and_visible() {
    let species = oak_species();
    let mut variation = species.variation;
    variation.seed = 4242;
    variation.leaf_color = 0.25;
    variation.mutation = 0.1;
    let base_colour = species.materials.leaf_color;
    let first = variation.apply_leaf_colour(base_colour, 5);
    let again = variation.apply_leaf_colour(base_colour, 5);
    let other = variation.apply_leaf_colour(base_colour, 6);
    assert_eq!(
        first, again,
        "leaf colour must repeat for the same seed and plant"
    );
    assert_ne!(
        first, other,
        "different plants should differ in leaf colour"
    );
    assert_ne!(first, base_colour);

    // Mutation changes geometry, stays bounded and repeats exactly.
    let base = species.params();
    let mut plain = variation;
    plain.mutation = 0.0;
    let plain_params = variation.apply_individual(&base, SeedMode::Random, 2);
    let mutated = {
        let mut grown = variation;
        grown.mutation = 0.15;
        grown.apply_individual(&base, SeedMode::Random, 2)
    };
    let confirm = variation.apply_individual(&base, SeedMode::Random, 2);
    assert_eq!(plain_params.seed, mutated.seed);
    assert_eq!(confirm.trunk_height, plain_params.trunk_height);
    let mut changed = false;
    for index in 0..12u64 {
        let a = plain.apply_individual(&base, SeedMode::Random, index);
        let b = mutated_variation_for(mutated_variation(&variation), &base, index);
        if (a.split_angle - b.split_angle).abs() > 1e-3
            || (a.branch_droop - b.branch_droop).abs() > 1e-3
            || (a.gnarl - b.gnarl).abs() > 1e-3
            || (a.trunk_height - b.trunk_height).abs() > 1e-3
        {
            changed = true;
            break;
        }
    }
    assert!(
        changed,
        "mutation should change at least one plant in a group"
    );
    assert!((mutated.gnarl - base.gnarl).abs() < 0.6);
}

fn mutated_variation(variation: &Variation) -> Variation {
    let mut copy = *variation;
    copy.mutation = 0.15;
    copy
}

fn mutated_variation_for(
    variation: Variation,
    base: &grove::model::TreeParams,
    index: u64,
) -> grove::model::TreeParams {
    variation.apply_individual(base, SeedMode::Random, index)
}

#[test]
fn variation_presets_save_edit_load_and_reuse_in_a_scene() {
    use grove::tree::variation_preset::{self, VariationPreset};
    let dir = tempfile::tempdir().expect("temp dir");
    let mut variation = oak_species().variation;
    variation.seed = 9001;
    variation.amount = 1.2;
    variation.crown_spread = 0.2;
    variation.leaf_color = 0.22;
    variation.mutation = 0.07;
    let preset = VariationPreset::new("Wide grove", variation);
    let path = variation_preset::path_in(dir.path(), "Wide grove");
    variation_preset::save_preset(&path, &preset).expect("save preset");
    assert!(path.exists());
    let saved = variation_preset::saved_presets(dir.path());
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].preset.name, "Wide grove");
    assert_eq!(saved[0].preset.variation, variation.clamped());

    // Edit the preset: change the amount and the mutation, save again.
    let mut edited = saved[0].preset.clone();
    edited.variation.amount = 0.8;
    edited.variation.mutation = 0.12;
    variation_preset::save_preset(&path, &edited).expect("update preset");
    let loaded = variation_preset::load_preset(&path).expect("load preset");
    assert_eq!(loaded.variation.amount, 0.8);
    assert_eq!(loaded.variation.mutation, 0.12);
    assert_eq!(variation_preset::saved_presets(dir.path()).len(), 1);

    // Reuse the preset in a scene: the scene keeps both the name and values.
    let mut scene = agent::library_scene("oak", &Default::default()).expect("oak scene");
    scene.variation = loaded.variation;
    scene.variation_preset = Some(loaded.name.clone());
    scene.seed_mode = SeedMode::Random;
    let json = scene.to_json().expect("scene json");
    let reopened = SceneFile::from_json(&json).expect("reopen scene");
    assert_eq!(reopened.variation_preset.as_deref(), Some("Wide grove"));
    assert_eq!(reopened.variation, loaded.variation.clamped());
    let trees: Vec<_> = (0..4)
        .map(|index| {
            reopened
                .variation
                .apply_individual(&reopened.params, reopened.seed_mode, index)
        })
        .collect();
    for pair in trees.windows(2) {
        assert_ne!(pair[0].seed, pair[1].seed);
        assert_ne!(pair[0].trunk_height, pair[1].trunk_height);
    }

    variation_preset::delete_preset(&path).expect("delete preset");
    assert!(variation_preset::saved_presets(dir.path()).is_empty());
}

#[test]
fn forests_and_the_instanced_viewport_show_real_shape_and_colour_variation() {
    use glam::Vec3;
    use grove::tree::forest::{ForestCamera, ForestSpecies};
    let species = grove::tree::library::build_species("scots_pine").expect("pine");
    let mut params = species.individual_params(0);
    params.levels = 2;
    params.branch_count = 10;
    let mut variation = species.variation;
    variation.seed = 4242;
    variation.amount = 1.3;
    variation.leaf_color = 0.3;
    variation.mutation = 0.12;
    let forest = ForestParams {
        count: 10,
        width: 22.0,
        depth: 16.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 5,
        species: vec![ForestSpecies::from_definition(species.clone(), 100.0)],
        ..ForestParams::default()
    };
    let settings = ForestVariation {
        variation,
        seed_mode: SeedMode::Random,
        individual_offset: 0,
    };
    let camera = ForestCamera::new(Vec3::new(0.0, 9.0, 42.0), 42.0, &params, 2);
    let scene = ForestScene::build_with_variation_and_materials(
        &params,
        &species.materials,
        &forest,
        &settings,
        1.0,
        &camera,
        &[None],
    );
    assert_eq!(scene.trees.len(), 10);

    // Neighbouring trees differ in bark shape, not just in scale or rotation.
    let mut shape_hashes = std::collections::BTreeSet::new();
    for tree in &scene.trees {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for position in &tree.mesh.bark.positions {
            for channel in position {
                hash = (hash ^ u64::from(channel.to_bits())).wrapping_mul(0x100_0000_01b3);
            }
        }
        shape_hashes.insert(hash);
    }
    assert!(
        shape_hashes.len() >= 5,
        "ten varied pine trees made only {} distinct shapes",
        shape_hashes.len()
    );

    // Per-tree leaf colour differs as well.
    let colours: std::collections::BTreeSet<[u32; 3]> = scene
        .trees
        .iter()
        .map(|tree| tree.materials.leaf_color.map(f32::to_bits))
        .collect();
    assert!(
        colours.len() >= 5,
        "leaf colours did not vary: {}",
        colours.len()
    );

    // The instanced viewport splits each species into shape variants with
    // their own canonical mesh and materials, so it is not one shape repeated.
    let groups = scene.instance_groups(camera.eye);
    let variant_groups: Vec<_> = groups
        .iter()
        .filter(|group| group.view == 0 && group.level != grove::tree::forest::BILLBOARD_LEVEL)
        .collect();
    assert!(
        variant_groups.len() >= 2,
        "instanced forest should have several shape variants, got {}",
        variant_groups.len()
    );
    let group_colours: std::collections::BTreeSet<[u32; 3]> = variant_groups
        .iter()
        .map(|group| group.materials.leaf_color.map(f32::to_bits))
        .collect();
    assert!(
        group_colours.len() >= 2,
        "instanced groups share one leaf colour"
    );
    let mut meshes = std::collections::BTreeSet::new();
    for group in &variant_groups {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for position in &group.bark.positions {
            for channel in position {
                hash = (hash ^ u64::from(channel.to_bits())).wrapping_mul(0x100_0000_01b3);
            }
        }
        meshes.insert(hash);
    }
    assert!(
        meshes.len() >= 2,
        "instanced groups share one canonical shape"
    );
}

#[test]
fn the_command_line_lists_and_saves_variation_presets_and_applies_them() {
    let dir = tempfile::tempdir().expect("temp dir");
    let preset_path = dir.path().join("wide_grove.variation.json");
    let output = grove(&[
        "variation",
        "save",
        preset_path.to_str().expect("path"),
        "--name",
        "Wide grove",
        "--summary",
        "Wide varied trees",
        "--species-library",
        "oak",
        "--amount",
        "1.4",
        "--mutation",
        "0.09",
        "--crown-spread",
        "0.21",
        "--leaf-color",
        "0.25",
        "--variation-seed",
        "321",
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let saved = grove::tree::variation_preset::load_preset(&preset_path).expect("preset file");
    assert_eq!(saved.name, "Wide grove");
    assert_eq!(saved.variation.seed, 321);
    assert_eq!(saved.variation.amount, 1.4);
    assert_eq!(saved.variation.mutation, 0.09);
    assert_eq!(saved.variation.crown_spread, 0.21);
    assert_eq!(saved.variation.leaf_color, 0.25);

    let list = grove(&["variation", "list"]);
    assert!(list.status.success(), "{}", stderr(&list));
    assert!(stdout(&list).contains("Woodland mix"), "{}", stdout(&list));

    let scene_path = dir.path().join("scene.json");
    let output = grove(&[
        "new",
        "--species-library",
        "birch",
        "--variation-file",
        preset_path.to_str().expect("path"),
        "--out",
        scene_path.to_str().expect("path"),
    ]);
    assert!(output.status.success(), "{}", stderr(&output));
    let scene = grove::scene::load_scene(&scene_path).expect("scene");
    assert_eq!(scene.params.form, PlantForm::Tree);
    assert_eq!(scene.variation_preset.as_deref(), Some("Wide grove"));
    assert_eq!(scene.variation, saved.variation.clamped());
    assert_eq!(scene.seed_mode, SeedMode::Random);
}
