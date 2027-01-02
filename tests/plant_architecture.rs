//! Proof tests for the universal vegetation architecture:
//! 1. the morphology-neutral, versioned plant graph used by two engines and
//!    round-tripped through scenes, species and presets with old-file migration;
//! 2. the composable organ library reused across species and engines, edited,
//!    saved, loaded and exported;
//! 3. the data-driven species descriptor, custom species creation, saving,
//!    reopening, sharing and use in a mixed ecosystem without source changes.

use grove::model::{Materials, PlantForm, TreeParams};
use grove::scene::SceneFile;
use grove::species::{SpeciesFile, Variation};
use grove::tree::forest::{ForestParams, ForestScene, ForestSpecies, ForestVariation};
use grove::tree::organs::{
    OrganKind, OrganModule, builtin_organ_defs, find_organ, organ_library_smoke_report,
};
use grove::tree::plant_graph::{
    PLANT_GRAPH_VERSION, PlantGraph, TraitValue, build_plant_graph, plant_graph_smoke_report,
};
use grove::tree::presets::PresetFile;
use grove::tree::species_def::{
    MorphologyDescriptor, ParameterRanges, Phenology, apply_species_to_plant,
    create_custom_species, custom_forest_species, descriptor_of, ensure_species_graph,
    list_custom_species, load_custom_species, save_custom_species, species_descriptor_smoke_report,
    species_from_descriptor, species_from_descriptor_json, validate_species,
};
use std::path::Path;

fn small_tree() -> TreeParams {
    TreeParams {
        trunk_height: 4.2,
        branch_count: 4,
        levels: 2,
        leaf_density: 0.22,
        radial_segments: 4,
        segments_per_branch: 2,
        seed: 17,
        ..TreeParams::default()
    }
}

fn grass() -> TreeParams {
    TreeParams {
        form: PlantForm::Grass,
        trunk_height: 1.1,
        leaf_density: 0.3,
        seed: 23,
        ..TreeParams::default()
    }
}

fn fern() -> TreeParams {
    TreeParams {
        form: PlantForm::Fern,
        trunk_height: 1.0,
        leaf_density: 0.35,
        seed: 29,
        ..TreeParams::default()
    }
}

fn modules_for_reuse() -> Vec<OrganModule> {
    let specs = [
        ("flower.radial", "blossoms", "petal", 0.065, 4u32),
        ("fruit.berry", "berries", "fruit", 0.045, 4),
        ("leaf.compound", "compound-leaves", "leaf", 0.15, 3),
        ("tendril.coil", "tendrils", "leaf", 0.22, 2),
        ("surface.lenticel", "lenticels", "bark", 0.03, 3),
        ("bark.plates", "bark-module", "bark", 1.0, 1),
    ];
    specs
        .iter()
        .enumerate()
        .map(|(index, (organ, id, slot, size, count))| {
            let def = find_organ(organ).expect("organ definition");
            let mut module = OrganModule::from_def(&def, *id);
            module.material_slot = (*slot).to_owned();
            module.params.size = *size;
            module.params.count = *count;
            module.params.seed = 100 + index as u64;
            module
        })
        .collect()
}

#[test]
fn two_engines_use_the_graph_with_stable_ids_and_separate_meshes() {
    // The same tree parameters give the same element ids on every build.
    let tree_a = build_plant_graph(&small_tree());
    let tree_b = build_plant_graph(&small_tree());
    assert_eq!(tree_a.engine.id(), "tree");
    assert_eq!(
        tree_a.engine,
        grove::tree::plant_graph::GraphEngine::BranchingTree
    );
    tree_a.validate().expect("tree graph valid");
    assert_eq!(tree_a.version, PLANT_GRAPH_VERSION);
    assert!(!tree_a.is_structurally_empty());
    assert_eq!(
        tree_a.axes.iter().map(|a| a.id.clone()).collect::<Vec<_>>(),
        tree_b.axes.iter().map(|a| a.id.clone()).collect::<Vec<_>>()
    );
    assert_eq!(
        tree_a
            .organs
            .iter()
            .map(|o| o.id.clone())
            .collect::<Vec<_>>(),
        tree_b
            .organs
            .iter()
            .map(|o| o.id.clone())
            .collect::<Vec<_>>()
    );
    assert!(!tree_a.axes[0].segments.is_empty());
    assert!(!tree_a.branch_links.is_empty());
    assert!(
        tree_a
            .organs
            .iter()
            .any(|o| o.kind == OrganKind::SimpleLeaf)
    );
    assert!(tree_a.surfaces.iter().any(|s| s.slot == "bark"));
    assert!(tree_a.traits.contains_key("form"));
    assert!(tree_a.growth.growth.is_finite());

    // The structurally different forms engine uses the same graph schema and
    // validation pipeline.
    let grass_graph = build_plant_graph(&grass());
    let fern_graph = build_plant_graph(&fern());
    assert_eq!(
        grass_graph.engine,
        grove::tree::plant_graph::GraphEngine::Tuft
    );
    assert_eq!(
        fern_graph.engine,
        grove::tree::plant_graph::GraphEngine::Frond
    );
    assert_ne!(tree_a.engine, grass_graph.engine);
    assert_ne!(grass_graph.engine, fern_graph.engine);
    grass_graph.validate().expect("grass graph valid");
    fern_graph.validate().expect("fern graph valid");
    assert!(!grass_graph.is_structurally_empty());
    assert!(
        grass_graph
            .organs
            .iter()
            .any(|o| o.kind == OrganKind::GrassBlade)
    );
    assert!(
        fern_graph
            .organs
            .iter()
            .any(|o| matches!(o.kind, OrganKind::Frond | OrganKind::SimpleLeaf))
    );

    // Editing is shared: traits and organ removal work on both engines and
    // round-trip through JSON without touching render meshes.
    for mut graph in [tree_a.clone(), grass_graph.clone()] {
        let before = graph.organs.len();
        let organ_id = graph.organs[0].id.clone();
        assert!(graph.remove_organ(&organ_id));
        assert_eq!(graph.organs.len(), before - 1);
        graph.set_trait("edited", TraitValue::Flag(true));
        graph.validate().expect("edited graph valid");
        let json = graph.to_json().expect("graph json");
        let back = PlantGraph::from_json(&json).expect("graph back");
        assert_eq!(back, graph);
        assert_eq!(back.traits.get("edited"), Some(&TraitValue::Flag(true)));
    }

    // The graph is derived from structure, not meshes: adding an organ module
    // changes both graph attachments and generated geometry.
    let mut with_module = small_tree();
    let flower = find_organ("flower.radial").expect("flower");
    let mut module = OrganModule::from_def(&flower, "proof-flower");
    module.params.count = 4;
    with_module.organs.push(module.clone());
    let plain_mesh = grove::generator::generate_level(&small_tree(), 0, 1.0);
    let organ_mesh = grove::generator::generate_level(&with_module, 0, 1.0);
    assert!(
        organ_mesh.leaves.triangle_count() > plain_mesh.leaves.triangle_count(),
        "organ module must add real tree geometry"
    );
    let graph_with = build_plant_graph(&with_module);
    assert!(graph_with.organs.len() > tree_a.organs.len());
    assert!(
        graph_with
            .organs
            .iter()
            .any(|organ| organ.module == "proof-flower" && !organ.engine_geometry)
    );
    graph_with.validate().expect("organ graph valid");

    // The same extra organ module adds geometry in the forms engine too.
    let mut grass_with = grass();
    grass_with.organs.push(module);
    let plain_grass = grove::generator::generate_level(&grass(), 0, 1.0);
    let organ_grass = grove::generator::generate_level(&grass_with, 0, 1.0);
    assert!(
        organ_grass.leaves.triangle_count() > plain_grass.leaves.triangle_count(),
        "organ module must add real form geometry"
    );
    let grass_graph_with = build_plant_graph(&grass_with);
    grass_graph_with
        .validate()
        .expect("grass organ graph valid");
    assert!(
        grass_graph_with
            .organs
            .iter()
            .any(|organ| organ.module == "proof-flower" && !organ.engine_geometry)
    );

    // Graph smoke report covers both engines, stable ids, output, migration.
    let report: serde_json::Value =
        serde_json::from_str(&plant_graph_smoke_report()).expect("smoke report json");
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["distinct_engines"], true);
    assert_eq!(report["stable_ids"], true);
    assert_eq!(report["extra_organ_geometry"], true);
    assert_eq!(report["legacy_migrated"], true);
}

#[test]
fn graphs_round_trip_through_scenes_species_and_presets_and_migrate_old_files() {
    let params = small_tree();
    let mut materials = Materials::default();
    materials.bark_color = [0.31, 0.22, 0.16];
    materials.leaf_color = [0.17, 0.48, 0.21];

    // Scene: new save and reload keeps the graph, shape and materials.
    let mut scene = SceneFile::new(
        params.clone(),
        materials.clone(),
        grove::model::Wind::default(),
        2,
        1.0,
    );
    scene.ensure_plant_graph().expect("scene graph");
    let scene_graph = scene.plant_graph.clone().expect("graph");
    let scene_json = scene.to_json().expect("scene json");
    let scene_back = SceneFile::from_json(&scene_json).expect("scene back");
    assert_eq!(scene_back.plant_graph.as_ref(), Some(&scene_graph));
    assert_eq!(scene_back.materials.bark_color, materials.bark_color);
    assert_eq!(scene_back.materials.leaf_color, materials.leaf_color);
    assert_eq!(scene_back.params.trunk_height, params.trunk_height);

    // Scene: an old file with no graph migrates and never loses materials.
    let old_scene = serde_json::json!({
        "version": 1,
        "params": {"trunk_height": 5.5, "leaf_color": [0.2, 0.5, 0.2]},
        "materials": {
            "bark_color": [0.4, 0.3, 0.2],
            "leaf_color": [0.1, 0.6, 0.15],
            "bark_texture": "bark.png",
            "leaf_texture": "leaf.png"
        }
    });
    let migrated_scene = SceneFile::from_json(&old_scene.to_string()).expect("old scene");
    assert!(migrated_scene.plant_graph.is_some());
    let graph = migrated_scene.plant_graph.as_ref().expect("scene graph");
    assert_eq!(graph.version, PLANT_GRAPH_VERSION);
    graph.validate().expect("migrated scene graph valid");
    assert_eq!(migrated_scene.materials.bark_color, [0.4, 0.3, 0.2]);
    assert_eq!(migrated_scene.materials.leaf_color, [0.1, 0.6, 0.15]);
    assert_eq!(migrated_scene.materials.bark_texture, "bark.png");
    assert!((migrated_scene.params.trunk_height - 5.5).abs() < 1e-6);
    let scene_saved = migrated_scene.to_json().expect("migrated scene save");
    let scene_reloaded = SceneFile::from_json(&scene_saved).expect("reloaded scene");
    assert_eq!(scene_reloaded.plant_graph, migrated_scene.plant_graph);

    // Species: graph round-trip with organ modules.
    let mut plant = params.clone();
    plant.organs = modules_for_reuse();
    let mut species = SpeciesFile::from_plant("Proof tree", &plant, &materials);
    species.ensure_plant_graph().expect("species graph");
    assert!(species.plant_graph.is_some());
    let species_json = species.to_json().expect("species json");
    let species_back = SpeciesFile::from_json(&species_json).expect("species back");
    assert_eq!(species_back.plant_graph, species.plant_graph);
    assert_eq!(species_back.materials, materials);
    assert_eq!(species_back.organs, species.organs);
    assert_eq!(species_back.version, 2);
    species_back.validate().expect("species validates");

    // Species: old version 1 file migrates without rewriting shape or materials.
    let old_species = serde_json::json!({
        "version": 1,
        "name": "Legacy ash",
        "form": "tree",
        "seed": {"mode": "fixed", "value": 44},
        "variation": {"seed": 44, "trunk_height": 0.12, "leaf_color": 0.2},
        "generator": {"trunk_height": 9.5, "leaf_size": 0.19, "leaf_density": 0.4},
        "materials": {
            "bark_color": [0.33, 0.27, 0.2],
            "leaf_color": [0.14, 0.45, 0.19],
            "cutout": 0.42
        },
        "lifespan": 140.0,
        "growth_rate": 1.1,
        "stage": "young"
    });
    let migrated_species =
        SpeciesFile::from_json(&old_species.to_string()).expect("old species migrates");
    assert_eq!(migrated_species.version, 2);
    assert_eq!(migrated_species.id, "legacy-ash");
    assert_eq!(migrated_species.morphology.engine, "tree");
    assert_eq!(migrated_species.morphology.form, PlantForm::Tree);
    assert_eq!(migrated_species.growth.lifespan, 140.0);
    assert_eq!(migrated_species.phenology.leaf_out_month, 4);
    assert!(migrated_species.plant_graph.is_some());
    migrated_species
        .plant_graph
        .as_ref()
        .expect("species graph")
        .validate()
        .expect("migrated species graph valid");
    assert_eq!(migrated_species.materials.bark_color, [0.33, 0.27, 0.2]);
    assert_eq!(migrated_species.materials.leaf_color, [0.14, 0.45, 0.19]);
    assert!((migrated_species.materials.cutout - 0.42).abs() < 1e-6);
    assert!((migrated_species.generator.trunk_height - 9.5).abs() < 1e-6);
    assert!((migrated_species.generator.leaf_size - 0.19).abs() < 1e-6);
    assert_eq!(
        migrated_species.stage,
        grove::tree::growth::GrowthStage::Young
    );
    migrated_species
        .validate()
        .expect("migrated species validates");
    let saved_old = migrated_species.to_json().expect("migrated species save");
    let reloaded_old = SpeciesFile::from_json(&saved_old).expect("migrated species reload");
    assert_eq!(reloaded_old.plant_graph, migrated_species.plant_graph);
    assert_eq!(reloaded_old.materials, migrated_species.materials);

    // Preset: graph round-trip and old preset migration keeping both colours.
    let mut preset = PresetFile::from_tree("Proof preset", params.clone(), &materials);
    preset.ensure_plant_graph().expect("preset graph");
    let preset_back =
        PresetFile::from_json(&preset.to_json().expect("preset json")).expect("preset back");
    assert_eq!(preset_back.plant_graph, preset.plant_graph);
    assert_eq!(preset_back.bark_color, materials.bark_color);
    assert_eq!(preset_back.leaf_color, materials.leaf_color);
    let old_preset = serde_json::json!({
        "version": 1,
        "name": "Old preset",
        "params": {"trunk_height": 6.25, "base_radius": 0.4},
        "bark_color": [0.5, 0.35, 0.25],
        "leaf_color": [0.25, 0.55, 0.18]
    });
    let migrated_preset = PresetFile::from_json(&old_preset.to_string()).expect("old preset");
    assert!(migrated_preset.plant_graph.is_some());
    migrated_preset
        .plant_graph
        .as_ref()
        .expect("preset graph")
        .validate()
        .expect("migrated preset graph valid");
    assert_eq!(migrated_preset.bark_color, [0.5, 0.35, 0.25]);
    assert_eq!(migrated_preset.leaf_color, [0.25, 0.55, 0.18]);
    assert!((migrated_preset.params.trunk_height - 6.25).abs() < 1e-6);
}

#[test]
fn organ_library_is_reused_across_species_and_engines_and_edits_save_export() {
    let report: serde_json::Value =
        serde_json::from_str(&organ_library_smoke_report()).expect("organ report");
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["kinds"], 23);
    assert_eq!(report["kinds_covered"], 23);
    assert_eq!(report["empty_geometry"].as_array().unwrap().len(), 0);
    let defs = builtin_organ_defs();
    for kind in OrganKind::ALL {
        assert!(
            defs.iter().any(|def| def.kind == kind),
            "missing organ kind {}",
            kind.id()
        );
    }
    for def in &defs {
        assert!(
            !def.material_slots.is_empty(),
            "{} has no material slot",
            def.id
        );
        assert!(!def.attachment.hosts.is_empty(), "{} has no host", def.id);
        assert!(
            !def.geometry_rule.is_empty(),
            "{} has no geometry rule",
            def.id
        );
        assert!(def.params.size > 0.0, "{} has no size", def.id);
    }

    // One organ module list is reused on a tree, grass and fern plants.
    let modules = modules_for_reuse();
    let mut tree_params = small_tree();
    tree_params.organs = modules.clone();
    let mut grass_params = grass();
    grass_params.organs = modules.clone();
    let mut fern_params = fern();
    fern_params.organs = modules.clone();
    for params in [&tree_params, &grass_params, &fern_params] {
        let graph = build_plant_graph(params);
        graph.validate().expect("graph with reused modules");
        for module in &modules {
            if module.organ == "bark.plates" {
                assert!(
                    graph
                        .surfaces
                        .iter()
                        .any(|surface| surface.id.contains(module.id.as_str()))
                );
                continue;
            }
            let attached: Vec<_> = graph
                .organs
                .iter()
                .filter(|organ| organ.module == module.id && !organ.engine_geometry)
                .collect();
            let rule = module.attachment_rule().expect("attachment rule");
            let compatible = graph
                .axes
                .iter()
                .any(|axis| rule.accepts_host(axis.kind.host(), axis.level));
            let expected = if compatible {
                module.params.count as usize
            } else {
                0
            };
            assert_eq!(
                attached.len(),
                expected,
                "{} attached {} times on {:?}",
                module.id,
                attached.len(),
                params.form
            );
            if ["compound-leaves", "tendrils", "lenticels"].contains(&module.id.as_str()) {
                assert!(compatible, "{} must attach on {:?}", module.id, params.form);
                assert_eq!(attached.len(), module.params.count as usize);
            }
            let kind = module.kind().expect("module kind");
            assert!(attached.iter().all(|organ| organ.kind == kind));
            assert!(
                attached
                    .iter()
                    .all(|organ| organ.material_slot == module.material_slot)
            );
        }
        let mesh = grove::generator::generate_level(params, 0, 1.0);
        assert!(mesh.leaves.triangle_count() > 0);
    }

    // Modules own their parameters: editing one instance does not touch the
    // library default or another plant's module.
    let flower = find_organ("flower.radial").expect("flower");
    let mut edited = OrganModule::from_def(&flower, "edited-flower");
    edited.params.size = 0.14;
    edited.params.count = 7;
    edited.params.color = [0.9, 0.2, 0.5];
    edited.params.variation = 0.6;
    edited.material_slot = "petal".to_owned();
    let mut edited_params = small_tree();
    edited_params.organs.push(edited.clone());
    let before_graph = build_plant_graph(&small_tree());
    let graph = build_plant_graph(&edited_params);
    let attached: Vec<_> = graph
        .organs
        .iter()
        .filter(|organ| organ.module == "edited-flower" && !organ.engine_geometry)
        .collect();
    assert_eq!(attached.len(), 7);
    assert!(attached.iter().all(|organ| organ.material_slot == "petal"));
    assert!(
        attached
            .iter()
            .any(|organ| (organ.size - 0.14).abs() < 0.05)
    );
    assert_eq!(graph.organs.len(), before_graph.organs.len() + 7);
    assert_eq!(find_organ("flower.radial").unwrap().params.size, 0.075);

    // Edit -> save species -> reload -> graph and parameters are identical.
    let mut materials = Materials::default();
    materials.leaf_color = [0.2, 0.5, 0.2];
    let mut species = SpeciesFile::from_plant("Edited organs", &edited_params, &materials);
    species.organs = edited_params.organs.clone();
    species.sync_descriptor();
    ensure_species_graph(&mut species).expect("species graph");
    let json = species.to_json().expect("species json");
    let back = SpeciesFile::from_json(&json).expect("species reload");
    assert_eq!(back.organs, species.organs);
    assert_eq!(back.plant_graph, species.plant_graph);
    let back_graph = build_plant_graph(&back.params());
    assert!(
        back_graph
            .organs
            .iter()
            .any(|organ| organ.module == "edited-flower" && !organ.engine_geometry)
    );

    // Export pipeline: GLB export of a mesh with organs is larger than the
    // plain plant, proving organ geometry reaches the output file.
    let dir = tempfile::tempdir().expect("temp dir");
    let plain_mesh = grove::generator::generate_level(&small_tree(), 0, 1.0);
    let organ_mesh = grove::generator::generate_level(&edited_params, 0, 1.0);
    let plain_path = dir.path().join("plain.glb");
    let organ_path = dir.path().join("organs.glb");
    grove::export::gltf::export_gltf(&plain_path, &plain_mesh, &materials).expect("plain export");
    grove::export::gltf::export_gltf(&organ_path, &organ_mesh, &materials).expect("organ export");
    let plain_bytes = std::fs::metadata(&plain_path).expect("plain glb").len();
    let organ_bytes = std::fs::metadata(&organ_path).expect("organ glb").len();
    assert!(
        organ_bytes > plain_bytes,
        "organ export {organ_bytes} must be larger than plain export {plain_bytes}"
    );
    let magic = std::fs::read(&organ_path).expect("read glb");
    assert_eq!(&magic[..4], b"glTF");
}

#[test]
fn every_builtin_and_custom_species_uses_the_validated_descriptor_format() {
    // Built-in species validate through the same descriptor checks.
    let builtins = grove::tree::library::all();
    assert!(builtins.len() >= 36);
    for entry in &builtins {
        let species = entry.species();
        assert_eq!(species.version, 2, "{} version", entry.id);
        assert_eq!(
            species.morphology.engine,
            grove::tree::species_def::MorphologyDescriptor::expected_engine(species.form)
        );
        assert!(!species.id.is_empty());
        assert_eq!(species.parameter_ranges.ranges().len(), 10);
        validate_species(&species).unwrap_or_else(|error| panic!("{}: {error}", entry.id));
        let descriptor = descriptor_of(&species);
        let rebuilt = species_from_descriptor(descriptor)
            .unwrap_or_else(|error| panic!("{} descriptor: {error}", entry.id));
        assert_eq!(rebuilt, species, "{} descriptor round-trip", entry.id);
    }
    // Bad descriptors are rejected with clear errors.
    let mut bad = builtins[0].species();
    bad.morphology.engine = "forms".to_owned();
    assert!(validate_species(&bad).is_err());
    let mut bad = builtins[0].species();
    bad.phenology.leaf_drop_month = 13;
    assert!(validate_species(&bad).is_err());
    let mut bad = builtins[0].species();
    bad.parameter_ranges.trunk_height = grove::tree::species_def::Range::new(0.5, 0.1);
    assert!(validate_species(&bad).is_err());
    let mut bad = builtins[0].species();
    bad.organs.push(OrganModule::from_def(
        &find_organ("flower.radial").unwrap(),
        "bad-unknown",
    ));
    bad.organs.last_mut().unwrap().organ = "missing.organ".to_owned();
    assert!(validate_species(&bad).is_err());
    let mut newer = species_from_descriptor(descriptor_of(&builtins[0].species())).unwrap();
    newer.version = 99;
    assert!(newer.validate().is_err());
}

#[test]
fn custom_species_is_created_saved_reopened_shared_and_used_in_mixed_ecosystem() {
    // A custom species is created from a live plant with organ modules and
    // custom materials, using the same descriptor format as the built-ins.
    let mut params = small_tree();
    params.organs = modules_for_reuse();
    params.trunk_height = 5.75;
    let mut materials = Materials::default();
    materials.bark_color = [0.28, 0.2, 0.14];
    materials.leaf_color = [0.22, 0.56, 0.24];
    let mut custom = create_custom_species("Garden birch", &params, &materials).expect("create");
    custom.id = "garden-birch".to_owned();
    custom.seed = grove::species::SeedBehaviour {
        mode: grove::species::SeedMode::Fixed,
        value: 51,
    };
    custom.generator.seed = 51;
    custom.variation = Variation::small();
    custom.phenology = Phenology {
        deciduous: true,
        leaf_out_month: 3,
        leaf_drop_month: 11,
        flowering_month: 5,
        fruiting_month: 8,
        autumn_color: [0.9, 0.5, 0.15],
    };
    custom.tolerances.moisture = [0.25, 0.85];
    custom.growth.vigour = 0.8;
    custom.growth.apical_dominance = 0.7;
    custom.morphology.builder = "branching_tree_custom".to_owned();
    ensure_species_graph(&mut custom).expect("custom graph");
    validate_species(&custom).expect("custom validates");
    assert!(custom.plant_graph.is_some());

    // Save into a user folder, reopen it, and compare every block.
    let dir = tempfile::tempdir().expect("temp dir");
    let (path, saved) =
        save_custom_species(dir.path(), "Garden birch", &params, &materials).expect("save");
    assert!(path.exists());
    let reopened = load_custom_species(dir.path(), &saved.id).expect("reopen");
    assert_eq!(reopened.id, saved.id);
    assert_eq!(reopened.name, "Garden birch");
    assert_eq!(reopened.organs, saved.organs);
    assert_eq!(reopened.materials.bark_color, materials.bark_color);
    assert_eq!(reopened.materials.leaf_color, materials.leaf_color);
    assert!(reopened.plant_graph.is_some());
    reopened.validate().expect("reopened validates");
    let listed = list_custom_species(dir.path());
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].as_ref().expect("listed").id, saved.id);

    // Save descriptor edits, reopen, and confirm the changes persisted.
    let mut edited = custom.clone();
    edited.name = "Garden birch".to_owned();
    edited.id = "garden-birch".to_owned();
    edited.phenology.leaf_drop_month = 9;
    edited.tolerances.light = [0.4, 1.0];
    edited.organs[0].params.count = 9;
    edited.generator.organs = edited.organs.clone();
    let path = dir.path().join("garden-birch.species.json");
    edited.plant_graph = None;
    ensure_species_graph(&mut edited).expect("edited graph");
    grove::species::save_species_file(&path, &edited).expect("save edited");
    let edited_back = load_custom_species(dir.path(), "garden-birch").expect("load edited");
    assert_eq!(edited_back.phenology.leaf_drop_month, 9);
    assert_eq!(edited_back.tolerances.light, [0.4, 1.0]);
    assert_eq!(edited_back.organs[0].params.count, 9);
    assert_eq!(edited_back.plant_graph, edited.plant_graph);

    // Share: a standalone descriptor JSON is enough to reopen it on another
    // machine, and the descriptor view round-trips too.
    let shared_json = reopened.to_json().expect("share json");
    let shared = species_from_descriptor_json(&shared_json).expect("shared reopen");
    assert_eq!(shared.id, reopened.id);
    assert_eq!(shared.organs, reopened.organs);
    assert_eq!(shared.materials, reopened.materials);
    assert_eq!(shared.plant_graph, reopened.plant_graph);
    let from_view =
        species_from_descriptor(descriptor_of(&reopened)).expect("descriptor view reopen");
    assert_eq!(from_view, reopened);

    // Apply the reopened custom species to a live plant without source code.
    let mut live = TreeParams::default();
    let mut live_materials = Materials::default();
    apply_species_to_plant(&shared, &mut live, &mut live_materials).expect("apply");
    assert_eq!(live.form, PlantForm::Tree);
    assert_eq!(live.organs, reopened.organs);
    assert_eq!(live_materials.leaf_color, materials.leaf_color);
    let live_graph = build_plant_graph(&live);
    live_graph.validate().expect("applied plant graph");
    let live_mesh = grove::generator::generate_level(&live, 0, 1.0);
    assert!(live_mesh.triangle_count() > 0);

    // Mixed ecosystem: Oak from a built-in species file plus the custom
    // species, with shares, builds a forest scene containing both.
    let oak_path = Path::new("examples/species/meadow_oak.species.json");
    let oak = grove::species::load_any_species_file(oak_path).expect("oak species file");
    assert_eq!(oak.version, 2, "old example oak migrated to v2");
    assert_eq!(
        oak.materials.leaf_color,
        grove::species::load_any_species_file(oak_path)
            .unwrap()
            .materials
            .leaf_color
    );
    let custom_entry = custom_forest_species(shared.clone(), 40.0);
    assert!(custom_entry.definition.is_some());
    let mut forest = ForestParams {
        count: 12,
        width: 24.0,
        depth: 24.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        species: vec![ForestSpecies::from_definition(oak, 60.0), custom_entry],
        ..ForestParams::default()
    };
    let instances = grove::tree::forest::instances(&forest);
    assert_eq!(instances.len(), 12);
    let oak_count = instances.iter().filter(|tree| tree.species == 0).count();
    let custom_count = instances.iter().filter(|tree| tree.species == 1).count();
    assert_eq!((oak_count, custom_count), (7, 5), "60/40 of 12 trees");
    let built = ForestScene::build_export_at_with_variation(
        &params,
        &forest,
        &ForestVariation::default(),
        1.0,
        0,
    );
    assert_eq!(built.len(), 12);
    assert!(
        built
            .trees
            .iter()
            .any(|tree| tree.species_name == "Garden birch")
    );
    assert!(
        built
            .trees
            .iter()
            .any(|tree| tree.species_name.to_ascii_lowercase().contains("oak"))
    );
    // The custom trees carry the custom organ geometry and materials.
    let custom_tree = built
        .trees
        .iter()
        .find(|tree| tree.species_name == "Garden birch")
        .expect("custom tree built");
    assert!(custom_tree.mesh.triangle_count() > 0);
    assert_eq!(
        custom_tree.materials.leaf_color,
        shared.materials.leaf_color
    );

    // A forest preset also round-trips the embedded custom descriptor.
    forest.species[1].definition = Some(shared.clone());
    let forest_json = serde_json::to_string(&forest).expect("forest json");
    let forest_back: ForestParams = serde_json::from_str(&forest_json).expect("forest back");
    let embedded = forest_back.species[1]
        .definition
        .as_ref()
        .expect("embedded custom species");
    assert_eq!(embedded.id, shared.id);
    assert_eq!(embedded.organs, shared.organs);
    assert_eq!(embedded.plant_graph, shared.plant_graph);

    // Smoke report used by the browser build covers the whole path.
    let report: serde_json::Value =
        serde_json::from_str(&species_descriptor_smoke_report()).expect("descriptor report");
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["created"], true);
    assert_eq!(report["reopened"], true);
    assert_eq!(report["migration_v1"], true);
    assert_eq!(report["shared_mixed_ecosystem"], true);
}

#[test]
fn descriptor_defaults_cover_morphology_ranges_tolerances_growth_phenology() {
    let morphology = MorphologyDescriptor::for_form(PlantForm::Fern);
    assert_eq!(morphology.engine, "frond");
    assert!(morphology.builder.contains("frond"));
    for form in PlantForm::ALL {
        let descriptor = MorphologyDescriptor::for_form(form);
        assert_eq!(
            descriptor.engine,
            MorphologyDescriptor::expected_engine(form)
        );
        assert!(!descriptor.builder.is_empty());
    }
    let ranges = ParameterRanges::from_variation(&Variation::small(), &TreeParams::default());
    assert_eq!(ranges.ranges().len(), 10);
    ranges.validate().expect("ranges valid");
    let phenology = Phenology::for_plant(true, PlantForm::Tree);
    assert!(!phenology.deciduous);
    phenology.validate().expect("phenology valid");
}
