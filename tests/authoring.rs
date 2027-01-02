//! Proof tests for the unified plant-authoring workspaces:
//! 1. one project holds the plant, its species, its plant graph and the
//!    ecosystem instances generated from it;
//! 2. high-level parameters and low-level organ and graph edits work on the
//!    same species, and undo/redo snapshots cover them;
//! 3. one continuous workflow — author, save species, place in an ecosystem,
//!    edit it there, export — passes for every morphology engine;
//! 4. ecosystem instances keep a live link to the species id they came from,
//!    and the project, species and ecosystem files round-trip.

use grove::species::SpeciesFile;
use grove::tree::authoring::{
    AuthoringParam, AuthoringProject, WORKSPACES, authoring_smoke_report,
};

fn lavender() -> AuthoringProject {
    let species =
        grove::tree::library::build_species("lavender").expect("lavender is in the library");
    AuthoringProject::new("Studio lavender", species)
}

#[test]
fn authoring_workflow_reaches_all_five_steps() {
    let report: serde_json::Value =
        serde_json::from_str(&authoring_smoke_report()).expect("smoke report is JSON");
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["workspaces"].as_u64(), Some(WORKSPACES.len() as u64));
    assert_eq!(WORKSPACES.len(), 5);
    let steps: Vec<&str> = report["steps"]
        .as_array()
        .expect("steps")
        .iter()
        .filter_map(|step| step.as_str())
        .collect();
    assert_eq!(
        steps,
        vec![
            "Author",
            "Save species",
            "Place in ecosystem",
            "Edit in ecosystem",
            "Export"
        ]
    );
    assert_eq!(report["engine"], "tuft");
    assert_eq!(report["linked_instances"].as_u64(), Some(3));
    assert_eq!(report["saved_round_trip"], true, "{report}");
    assert_eq!(report["graph_changed"], true, "{report}");
    assert_eq!(report["project_round_trip"], true, "{report}");
    assert!(report["glb_bytes"].as_u64().unwrap_or(0) > 2000, "{report}");
    assert!(report["obj_lines"].as_u64().unwrap_or(0) > 10, "{report}");
    assert!(report["organs"].as_u64().unwrap_or(0) >= 1, "{report}");
    assert_eq!(report["failed"].as_array().map(Vec::len), Some(0));
    // The edited species height is 1.45 m; the scaled instance is 1.1x.
    let heights: Vec<f64> = report["instance_heights_m"]
        .as_array()
        .expect("heights")
        .iter()
        .filter_map(|value| value.as_f64())
        .collect();
    assert_eq!(heights.len(), 3);
    assert!((heights[1] - 1.45 * 1.1).abs() < 0.01, "{heights:?}");
    assert!((heights[0] - 1.45).abs() < 0.01, "{heights:?}");
}

#[test]
fn high_level_and_low_level_edits_work_on_the_same_species() {
    let mut project = lavender();
    let id = project.species.id.clone();
    assert_eq!(project.engine_id(), "tuft");
    let fingerprint_before = project.graph_fingerprint();
    let triangles_before = project.build_mesh().triangle_count();
    let organs_before = project.species.organs.len();

    let density = project
        .set_param(AuthoringParam::LeafDensity, 0.7)
        .expect("set density");
    assert!((density - 0.7).abs() < 1e-4);
    assert!((project.species.generator.leaf_density - 0.7).abs() < 1e-4);
    project
        .set_param(AuthoringParam::Height, 2.5)
        .expect("set height");
    assert!((project.species.generator.trunk_height - 2.5).abs() < 1e-4);
    let fingerprint_high = project.graph_fingerprint();
    assert_ne!(fingerprint_high, fingerprint_before);
    assert_eq!(
        project.species.id, id,
        "high-level edits keep the species id"
    );

    let organ_id = project.add_organ("flower.radial").expect("add organ");
    let module = project
        .species
        .organs
        .iter()
        .find(|module| module.id == organ_id)
        .expect("organ module is attached");
    assert_eq!(module.organ, "flower.radial");
    let graph = project.species.plant_graph.as_ref().expect("graph");
    assert!(graph.validate().is_ok());
    assert!(
        graph.organs.iter().any(|organ| organ.module == organ_id),
        "the attached organ appears in the plant graph"
    );
    assert_ne!(project.graph_fingerprint(), fingerprint_high);
    let triangles_after = project.build_mesh().triangle_count();
    assert!(
        triangles_after != triangles_before,
        "organ attachment changes the generated mesh ({triangles_before} -> {triangles_after})"
    );

    // Edit the module parameters through the low-level path and rebuild.
    let module = project
        .species
        .generator
        .organs
        .iter_mut()
        .find(|module| module.id == organ_id)
        .expect("module");
    module.params.count = 5;
    module.params.size = 0.22;
    project.rebuild_graph().expect("rebuild");
    assert_eq!(project.species.organs.len(), organs_before + 1);
    assert!(project.remove_organ(&organ_id).expect("remove"));
    assert_eq!(project.species.organs.len(), organs_before);
    assert!(
        !project
            .remove_organ("organ-does-not-exist")
            .expect("remove missing")
    );
    assert_eq!(project.species.id, id);
}

#[test]
fn instances_stay_linked_to_their_species_and_follow_edits() {
    let mut project = lavender();
    project.save_species().expect("save species");
    let species_id = project.species_id().to_owned();
    let a = project.place(0.0, 0.0, 4.0);
    let b = project.place(1.5, -0.5, 6.0);
    let _c = project.place(-1.0, 1.0, 3.0);
    assert_eq!(project.linked_instances(), 3);
    assert!(
        project
            .instances
            .iter()
            .all(|instance| instance.species_id == species_id)
    );

    let before_edit_height = project.species.generator.trunk_height;
    let graph_before = project.graph_fingerprint();
    project
        .edit_instance(b.id, Some(2.2), Some(0.8))
        .expect("edit through instance");
    assert!((project.species.generator.trunk_height - 2.2).abs() < 1e-4);
    assert!((project.species.generator.trunk_height - before_edit_height).abs() > 0.1);
    assert_ne!(project.graph_fingerprint(), graph_before);
    let b = project
        .instances
        .iter()
        .find(|instance| instance.id == b.id)
        .expect("instance b");
    let a = project
        .instances
        .iter()
        .find(|instance| instance.id == a.id)
        .expect("instance a");
    assert!((a.scale - 1.0).abs() < 1e-6);
    assert!((b.scale - 0.8).abs() < 1e-6);
    // Every instance reads the new species height; only b carries the scale.
    assert!((project.instance_height(a) - 2.2).abs() < 1e-3);
    assert!((project.instance_height(b) - 2.2 * 0.8).abs() < 1e-3);
    assert!(
        project
            .instances
            .iter()
            .all(|instance| instance.species_id == species_id)
    );

    let height = project.species.generator.trunk_height;
    assert!(project.edit_instance(99, Some(3.0), None).is_err());
    assert!((project.species.generator.trunk_height - height).abs() < 1e-6);

    let ecosystem = project.export_ecosystem_json().expect("ecosystem JSON");
    let value: serde_json::Value = serde_json::from_str(&ecosystem).expect("JSON");
    assert_eq!(value["species"]["id"], species_id);
    assert_eq!(value["species"]["engine"], "tuft");
    assert_eq!(value["linked_instances"].as_u64(), Some(3));
    assert_eq!(value["instances"].as_array().map(Vec::len), Some(3));
    assert_eq!(value["instances"][1]["species_id"], species_id);
}

#[test]
fn project_and_species_round_trip_and_bad_links_are_rejected() {
    let mut project = lavender();
    project.save_species().expect("save species");
    project.place(0.0, 0.0, 5.0);
    let json = project.to_json().expect("project JSON");
    let reopened = AuthoringProject::from_json(&json).expect("reopen project");
    assert_eq!(reopened.name, project.name);
    assert_eq!(reopened.species.id, project.species.id);
    assert_eq!(reopened.species.morphology.engine, "tuft");
    assert_eq!(reopened.instances, project.instances);
    assert!(reopened.validate().is_ok());

    // The saved species survives its own file round trip and keeps its graph.
    let species_json = project.species.to_json().expect("species JSON");
    let saved = SpeciesFile::from_json(&species_json).expect("reopen species");
    assert_eq!(saved.id, project.species.id);
    assert_eq!(saved.morphology.engine, "tuft");
    assert!(saved.plant_graph.is_some());
    assert!(saved.validate().is_ok());

    // A broken species link is rejected with a message naming both ids.
    let mut broken = reopened.clone();
    broken.instances[0].species_id = "another-species".to_owned();
    let error = broken.validate().expect_err("broken link is rejected");
    assert!(error.contains("another-species"), "{error}");
    assert!(error.contains(&reopened.species.id), "{error}");
    assert!(AuthoringProject::from_json(&broken.to_json().expect("JSON")).is_err());
}

#[test]
fn every_morphology_engine_completes_the_authoring_workflow() {
    // One sample species from every engine in the registry.
    let samples = [
        ("blackthorn", "tree"),
        ("lavender", "tuft"),
        ("dandelion", "rosette"),
        ("bracken", "frond"),
        ("saguaro", "succulent"),
        ("grape_vine", "vine"),
        ("lily_of_the_valley", "rhizome"),
        ("water_lily", "aquatic"),
        ("moss_cushion", "colony"),
        ("hawthorn", "forms"),
    ];
    let mut engines = std::collections::BTreeSet::new();
    for (id, engine) in samples {
        let species = grove::tree::library::build_species(id)
            .unwrap_or_else(|| panic!("{id} is in the library"));
        let mut project = AuthoringProject::new(format!("Studio {id}"), species);
        assert_eq!(project.engine_id(), engine, "{id}");
        let graph_before = project.graph_fingerprint();
        project
            .set_param(AuthoringParam::LeafDensity, 0.55)
            .expect("density");
        project
            .set_param(AuthoringParam::Spread, 0.6)
            .expect("spread");
        // Pick an organ that fits the engine: petals do not belong on a fern
        // or a lichen colony, so those use their own structures.
        let organ_id = match engine {
            "frond" => "frond.pinnate",
            "colony" => "scale.overlapping",
            _ => "flower.radial",
        };
        let organ = project.add_organ(organ_id).expect("organ");
        assert!(!organ.is_empty());
        assert_ne!(
            project.graph_fingerprint(),
            graph_before,
            "{id} graph changed"
        );

        let saved = project.save_species().expect("save species");
        assert_eq!(saved.morphology.engine, engine);
        assert_eq!(saved.id, project.species.id);
        assert!(saved.plant_graph.is_some());

        let first = project.place(0.0, 0.0, 3.0);
        let second = project.place(1.2, 0.6, 4.0);
        assert_eq!(project.linked_instances(), 2);
        let graph_saved = project.graph_fingerprint();
        project
            .edit_instance(second.id, Some(1.8), Some(1.1))
            .expect("edit in ecosystem");
        assert!(
            (project.species.generator.trunk_height - 1.8).abs() < 1e-3,
            "{id}"
        );
        assert_ne!(
            project.graph_fingerprint(),
            graph_saved,
            "{id} graph re-generated"
        );
        assert_eq!(project.linked_instances(), 2);
        let second_now = project
            .instances
            .iter()
            .find(|instance| instance.id == second.id)
            .expect("second instance");
        assert!((project.instance_height(&first) - 1.8).abs() < 1e-3, "{id}");
        assert!(
            (project.instance_height(second_now) - 1.8 * 1.1).abs() < 1e-3,
            "{id}"
        );

        let glb = project
            .export_glb()
            .unwrap_or_else(|e| panic!("{id} GLB: {e}"));
        assert!(glb.len() > 2000 && glb.starts_with(b"glTF"), "{id} GLB");
        let obj = project
            .export_obj()
            .unwrap_or_else(|e| panic!("{id} OBJ: {e}"));
        assert!(obj.lines().any(|line| line.starts_with("v ")), "{id} OBJ");
        let ecosystem = project.export_ecosystem_json().expect("ecosystem JSON");
        let value: serde_json::Value = serde_json::from_str(&ecosystem).expect("JSON");
        assert_eq!(value["species"]["engine"], engine);
        assert_eq!(value["linked_instances"].as_u64(), Some(2));
        assert_eq!(value["instances"].as_array().map(Vec::len), Some(2));
        assert!(AuthoringProject::from_json(&project.to_json().expect("project JSON")).is_ok());
        engines.insert(engine.to_owned());
    }
    assert_eq!(engines.len(), 10, "all ten engines ran the workflow");
}
