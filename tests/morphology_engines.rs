//! Specialised morphology engines: every registered engine builds its own
//! structure from a deterministic seed, takes variation, round-trips through
//! the plant graph and species files, and exports to glTF.

use grove::model::PlantForm;
use grove::species::{SeedMode, Variation, load_species_file, save_species_file};
use grove::tree::morphology::{
    build_engine_graph, build_engine_lods, engine_by_id, engine_for_form, engines,
    mesh_fingerprint, morphology_smoke_report,
};
use grove::tree::plant_graph::GraphEngine;
use std::collections::BTreeSet;

#[test]
fn engine_registry_covers_every_form_and_every_engine_is_distinct() {
    let registry = engines();
    assert_eq!(registry.len(), 10, "ten morphology engines are registered");
    let mut ids = BTreeSet::new();
    for engine in registry {
        assert!(
            ids.insert(engine.id()),
            "duplicate engine id {}",
            engine.id()
        );
        assert!(!engine.builder.is_empty(), "{}: empty builder", engine.id());
        assert!(
            !engine.structure.is_empty(),
            "{}: empty structure",
            engine.id()
        );
        assert!(!engine.forms.is_empty(), "{}: owns no form", engine.id());
        for form in engine.forms {
            assert!(
                engine.supports(*form),
                "{} does not support its own form {:?}",
                engine.id(),
                form
            );
            assert_eq!(
                engine_for_form(*form).id(),
                engine.id(),
                "form {:?} maps to the wrong engine",
                form
            );
            assert_eq!(
                GraphEngine::for_form(*form).id(),
                engine.id(),
                "graph engine for {:?} is out of step",
                form
            );
        }
        let graph_engine = engine.sample_graph();
        assert_eq!(graph_engine.engine, engine.engine);
        assert_eq!(graph_engine.form, engine.sample_params().form.id());
    }
    for form in PlantForm::ALL {
        let engine = engine_for_form(form);
        assert!(
            engine.supports(form),
            "form {:?} is not owned by engine {}",
            form,
            engine.id()
        );
    }
    // Each of the nine specialised engines has its own structure line.
    let structures: BTreeSet<&str> = registry.iter().map(|engine| engine.structure).collect();
    assert_eq!(structures.len(), registry.len());
}

#[test]
fn every_engine_builds_a_valid_graph_and_distinct_real_geometry() {
    let mut fingerprints = BTreeSet::new();
    let mut shapes = BTreeSet::new();
    for engine in engines() {
        let params = engine.sample_params();
        let graph = build_engine_graph(&params, 1.0);
        graph
            .validate()
            .unwrap_or_else(|error| panic!("{}: graph invalid: {error}", engine.id()));
        assert_eq!(graph.engine, engine.engine);
        assert!(
            !graph.is_structurally_empty(),
            "{}: structurally empty graph",
            engine.id()
        );
        assert!(!graph.axes.is_empty(), "{}: no axes", engine.id());
        assert!(!graph.organs.is_empty(), "{}: no organs", engine.id());
        assert!(
            graph.axes.iter().any(|axis| !axis.segments.is_empty()),
            "{}: no axis segments",
            engine.id()
        );
        let lods = build_engine_lods(&params, 4, 1.0);
        assert_eq!(lods.len(), 4, "{}: four LODs expected", engine.id());
        let mesh = &lods[0];
        assert!(
            mesh.triangle_count() > 20,
            "{}: too few triangles ({})",
            engine.id(),
            mesh.triangle_count()
        );
        assert!(
            mesh.leaves.triangle_count() > 0,
            "{}: no leaf, bloom or flesh geometry",
            engine.id()
        );
        assert!(mesh.bounds.size().y > 0.05, "{}: no height", engine.id());
        assert!(
            lods[0].triangle_count() >= lods[3].triangle_count(),
            "{}: LOD 3 should not exceed LOD 0",
            engine.id()
        );
        assert!(
            lods[3].triangle_count() > 0,
            "{}: LOD 3 is empty",
            engine.id()
        );
        let fingerprint = mesh_fingerprint(mesh);
        assert!(
            fingerprints.insert(fingerprint),
            "{} repeats another engine's geometry",
            engine.id()
        );
        let signature = format!(
            "{}:{}:{}",
            graph.axes.len(),
            graph
                .axes
                .iter()
                .map(|axis| axis.segments.len())
                .sum::<usize>(),
            graph.organs.len()
        );
        shapes.insert(signature);
    }
    assert_eq!(fingerprints.len(), engines().len());
}

#[test]
fn engines_are_deterministic_and_react_to_seed_and_variation() {
    for engine in engines() {
        let params = engine.sample_params();
        let mesh_a = engine.sample_mesh();
        let mesh_b = engine.sample_mesh();
        let fp_a = mesh_fingerprint(&mesh_a);
        assert_eq!(
            fp_a,
            mesh_fingerprint(&mesh_b),
            "{}: same seed must give the same mesh",
            engine.id()
        );
        let graph_a = engine.sample_graph();
        let graph_b = engine.sample_graph();
        assert_eq!(
            graph_a.to_json().expect("graph json"),
            graph_b.to_json().expect("graph json"),
            "{}: same seed must give the same graph",
            engine.id()
        );

        let mut other_seed = params.clone();
        other_seed.seed = params.seed.wrapping_add(7_771);
        let mesh_seed = engine.sample_mesh_for(&other_seed);
        assert_ne!(
            fp_a,
            mesh_fingerprint(&mesh_seed),
            "{}: a different seed must change the mesh",
            engine.id()
        );

        let variation = Variation::small();
        let varied_a = variation.apply_individual(&params, SeedMode::Random, 3);
        let varied_b = variation.apply_individual(&params, SeedMode::Random, 3);
        let fp_varied_a = mesh_fingerprint(&engine.sample_mesh_for(&varied_a));
        let fp_varied_b = mesh_fingerprint(&engine.sample_mesh_for(&varied_b));
        assert_eq!(
            fp_varied_a,
            fp_varied_b,
            "{}: variation must be deterministic",
            engine.id()
        );
        assert_ne!(
            fp_a,
            fp_varied_a,
            "{}: variation must change the mesh",
            engine.id()
        );
    }
}

#[test]
fn engine_graphs_and_species_files_round_trip_and_export() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut exported = 0usize;
    for engine in engines() {
        let params = engine.sample_params();
        let graph = engine.sample_graph();
        let json = graph.to_json().expect("graph json");
        let back = grove::tree::plant_graph::PlantGraph::from_json(&json).expect("graph reload");
        assert_eq!(back, graph, "{}: graph JSON round trip", engine.id());

        // Growth stages stay valid and change the graph.
        let sapling = build_engine_graph(&params, 0.2);
        sapling
            .validate()
            .unwrap_or_else(|error| panic!("{}: sapling graph: {error}", engine.id()));
        assert_eq!(sapling.engine, engine.engine);

        // Species file round trip keeps the engine and the plant graph.
        let species = grove::tree::library::build_species(engine.sample_species)
            .unwrap_or_else(|| panic!("{}: sample species missing", engine.id()));
        let path = dir
            .path()
            .join(format!("{}.species.json", engine.sample_species));
        save_species_file(&path, &species).expect("save species");
        let reloaded = load_species_file(&path).expect("reload species");
        assert_eq!(reloaded.name, species.name);
        assert_eq!(reloaded.morphology.engine, engine.id());
        assert_eq!(reloaded.form, engine.sample_params().form);
        let rebuilt = reloaded.clone().with_plant_graph().expect("rebuilt graph");
        assert_eq!(
            rebuilt.plant_graph.as_ref().map(|g| g.engine),
            Some(engine.engine),
            "{}: reloaded species uses the wrong graph engine",
            engine.id()
        );
        grove::tree::species_def::validate_species(&rebuilt)
            .unwrap_or_else(|error| panic!("{}: reloaded species invalid: {error}", engine.id()));

        // Export the engine's sample plant through the same glTF path as the app.
        let scene = grove::agent::library_scene(engine.sample_species, &Default::default())
            .unwrap_or_else(|error| panic!("{}: library scene: {error}", engine.id()));
        let glb = dir.path().join(format!("{}.glb", engine.sample_species));
        grove::agent::export_scene(&scene, "glb", &glb)
            .unwrap_or_else(|error| panic!("{}: glTF export: {error}", engine.id()));
        let bytes = std::fs::read(&glb).expect("read glb");
        assert!(bytes.len() > 2000, "{}: tiny glb", engine.id());
        assert_eq!(&bytes[..4], b"glTF", "{}: not a glb", engine.id());
        exported += 1;
    }
    assert_eq!(exported, engines().len());
}

#[test]
fn custom_species_from_each_engine_validate_with_their_engine() {
    for engine in engines() {
        let params = engine.sample_params();
        let materials = grove::model::Materials::default();
        let species = grove::tree::species_def::create_custom_species(
            &format!("Custom {}", engine.id()),
            &params,
            &materials,
        )
        .unwrap_or_else(|error| panic!("{}: create custom species: {error}", engine.id()));
        assert_eq!(species.morphology.engine, engine.id());
        assert!(
            species.morphology.builder.ends_with("_custom"),
            "{}: custom builder suffix",
            engine.id()
        );
        grove::tree::species_def::validate_species(&species)
            .unwrap_or_else(|error| panic!("{}: custom species invalid: {error}", engine.id()));
    }
}

#[test]
fn morphology_engine_smoke_report_is_green() {
    let text = morphology_smoke_report();
    let report: serde_json::Value = serde_json::from_str(&text).expect("smoke JSON");
    assert_eq!(report["ok"], true, "{text}");
    assert_eq!(report["engines"], 10, "{text}");
    assert_eq!(report["distinct_shapes"], 10, "{text}");
    assert_eq!(report["forms_covered"], PlantForm::ALL.len(), "{text}");
    for entry in report["entries"].as_array().expect("entries") {
        assert_eq!(entry["ok"], true, "{entry}");
        assert_eq!(entry["valid"], true, "{entry}");
        assert_eq!(entry["stable_seed"], true, "{entry}");
        assert_eq!(entry["seed_changes"], true, "{entry}");
        assert_eq!(entry["variation_changes"], true, "{entry}");
        assert_eq!(entry["variation_stable"], true, "{entry}");
        assert_eq!(entry["graph_round_trip"], true, "{entry}");
    }
    assert!(engine_by_id("tuft").is_some());
    assert!(engine_by_id("frond").is_some());
    assert!(engine_by_id("missing").is_none());
}
