//! Individuals library files: export and import of the whole library as one
//! versioned JSON bundle, and the list, open, rename, delete and place-back
//! cycle that the browser storage mirrors after a reload.

use grove::model::{Materials, TreeParams};
use grove::species::SpeciesFile;
use grove::tree::growth::GrowthStage;
use grove::tree::individual::{
    IndividualFile, IndividualLibrary, delete_individual, load_individual, rename_individual,
    save_individual, saved_individuals,
};

fn individual(name: &str, seed: u64) -> IndividualFile {
    let mut params = TreeParams::default();
    params.seed = seed;
    params.trunk_height = 8.0 + seed as f32 * 0.05;
    IndividualFile::capture(
        name,
        Some("oak".to_owned()),
        "Oak",
        seed,
        Some(40.0 + seed as f32),
        220.0,
        1.0,
        GrowthStage::Young,
        0.25,
        1.0,
        params,
        Materials::default(),
    )
}

#[test]
fn whole_library_round_trips_as_one_file() {
    let source = tempfile::tempdir().expect("source dir");
    let target = tempfile::tempdir().expect("target dir");
    let originals = vec![individual("Old oak", 41), individual("Edge birch", 77)];
    for entry in &originals {
        save_individual(source.path(), entry, None).expect("save individual");
    }
    let listed = saved_individuals(source.path());
    assert_eq!(listed.len(), 2);
    let library = IndividualLibrary::from_individuals(
        &listed
            .iter()
            .map(|saved| saved.individual.clone())
            .collect::<Vec<_>>(),
    );
    assert_eq!(library.format, "grove-individuals");
    assert_eq!(library.version, 1);
    let json = library.to_json().expect("library json");
    let bundle = source.path().join("grove_individuals.library.json");
    std::fs::write(&bundle, &json).expect("write bundle");
    // Import into another library folder: the whole library arrives.
    let text = std::fs::read_to_string(&bundle).expect("read bundle");
    let parsed = IndividualLibrary::from_json(&text).expect("parse library");
    for entry in &parsed.individuals {
        save_individual(target.path(), entry, None).expect("import individual");
    }
    let imported = saved_individuals(target.path());
    assert_eq!(imported.len(), 2);
    assert_eq!(imported[0].individual.name, "Edge birch");
    assert_eq!(imported[1].individual.name, "Old oak");
    assert_eq!(imported[1].individual.params, originals[0].params);
    assert_eq!(
        imported[1].individual.variation_seed,
        originals[0].variation_seed
    );
    assert_eq!(imported[1].individual.age, originals[0].age);

    // Merging into a library with the same name replaces that entry.
    let mut merged = parsed.clone();
    let mut renamed = individual("Old oak", 99);
    merged.individuals.push(renamed.clone());
    renamed.set_name("Young oak");
    merged.individuals = vec![individual("Old oak", 99), individual("Young oak", 44)];
    for entry in &merged.individuals {
        save_individual(target.path(), entry, None).expect("merge");
    }
    assert_eq!(saved_individuals(target.path()).len(), 3);
}

#[test]
fn library_invalid_or_newer_files_are_rejected() {
    assert!(
        IndividualLibrary::from_json("{}").is_ok(),
        "an empty bundle is valid"
    );
    assert!(IndividualLibrary::from_json("not json").is_err());
    let newer = serde_json::json!({
        "format": "grove-individuals",
        "version": 2,
        "individuals": [],
    });
    let error = IndividualLibrary::from_json(&newer.to_string()).expect_err("newer version");
    assert!(error.contains("newer"), "error: {error}");
}

#[test]
fn saved_individuals_open_rename_delete_and_place_back_after_reload() {
    // Simulate a reload: write files, read the folder fresh, then act on them.
    let dir = tempfile::tempdir().expect("dir");
    save_individual(dir.path(), &individual("Reload oak", 5), None).expect("save");
    save_individual(dir.path(), &individual("Reload birch", 6), None).expect("save");
    let reloaded = saved_individuals(dir.path());
    assert_eq!(reloaded.len(), 2);

    // Open: the saved individual gives back a full scene with its seed.
    let oak = load_individual(&reloaded[0].path).expect("load");
    let scene = oak.to_scene();
    assert_eq!(scene.effective_params().seed, oak.params.seed);
    assert_eq!(scene.mode, grove::tree::forest::SceneMode::SingleTree);

    // Rename: the file moves to the new name and the old path is gone.
    let old_path = reloaded[0].path.clone();
    let (new_path, renamed) =
        rename_individual(&old_path, "Reloaded oak").expect("rename after reload");
    assert_eq!(renamed.name, "Reloaded oak");
    assert!(new_path.exists());
    assert!(!old_path.exists());
    assert_eq!(saved_individuals(dir.path()).len(), 2);

    // Place back: the reloaded individual turns into a forest species entry.
    let placed = saved_individuals(dir.path())
        .into_iter()
        .find(|saved| saved.individual.name == "Reloaded oak")
        .expect("renamed entry");
    let definition = SpeciesFile::from_plant(
        placed.individual.name.clone(),
        &placed.individual.params,
        &placed.individual.materials,
    );
    assert_eq!(definition.name, "Reloaded oak");
    assert_eq!(definition.generator.seed, placed.individual.params.seed);

    // Delete: the file is removed and the rest of the library stays.
    let removed = placed.path.clone();
    delete_individual(&removed).expect("delete");
    assert!(!removed.exists());
    let left = saved_individuals(dir.path());
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].individual.name, "Reload oak");
}
