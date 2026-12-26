//! Species files: the format, round trips, old files, deterministic exports
//! and the CLI and MCP paths.

use grove::agent;
use grove::generator::generate;
use grove::model::{Materials, TreeParams};
use grove::presets;
use grove::scene::SceneFile;
use grove::species::{self, SeedBehaviour, SeedMode, SpeciesFile};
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

fn sample_species(id: &str) -> SpeciesFile {
    let preset = presets::find_builtin(id).unwrap_or_else(|| panic!("missing preset {id}"));
    let materials = Materials {
        bark_color: preset.bark_color,
        leaf_color: preset.leaf_color,
        ..Materials::default()
    };
    SpeciesFile::from_plant(format!("Test {id}"), &preset.params, &materials)
}

#[test]
fn a_species_saves_and_reloads_to_the_same_geometry() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("meadow_oak.species.json");
    for id in ["oak", "palm", "grass", "fern", "bush"] {
        let species = sample_species(id);
        species::save_species_file(&path, &species).expect("save species");
        let text = std::fs::read_to_string(&path).expect("read species");
        assert!(text.contains("\"version\": 1"), "version field is missing");
        assert!(text.contains("\"form\""), "form field is missing");
        assert!(
            text.contains("\"generator\""),
            "generator section is missing"
        );
        assert!(
            text.contains("\"materials\""),
            "materials section is missing"
        );
        assert!(text.contains("\"seed\""), "seed section is missing");
        assert!(text.contains("\"name\""), "name field is missing");
        assert!(
            text.contains("\"leaf_size\"") || text.contains("\"leaf_density\""),
            "{id}: leaf settings are missing"
        );

        let loaded = species::load_species_file(&path).expect("load species");
        assert_eq!(loaded.name, species.name);
        assert_eq!(loaded.form, species.form);
        assert_eq!(loaded.materials, species.materials);
        let mut params = TreeParams::default();
        let mut materials = Materials::default();
        loaded.apply(&mut params, &mut materials);
        assert_eq!(materials, species.materials);
        assert_eq!(params, species.params());
        let before = generate(&species.params());
        let after = generate(&params);
        assert_eq!(
            before.bark.positions, after.bark.positions,
            "{id}: bark geometry changed through the species file"
        );
        assert_eq!(
            before.leaves.positions, after.leaves.positions,
            "{id}: leaf geometry changed through the species file"
        );
        assert_eq!(before.triangle_count(), after.triangle_count());
    }
}

#[test]
fn an_old_species_file_with_missing_fields_loads_with_defaults() {
    let json = r#"{
        "version": 1,
        "name": "Old palm"
    }"#;
    let species = SpeciesFile::from_json(json).expect("old species loads");
    assert_eq!(species.name, "Old palm");
    assert_eq!(species.form, grove::model::PlantForm::Tree);
    assert_eq!(species.seed, SeedBehaviour::default());
    assert_eq!(species.seed.mode, SeedMode::Fixed);
    assert_eq!(species.seed.value, TreeParams::default().seed);
    assert_eq!(species.materials, Materials::default());
    assert_eq!(species.generator, TreeParams::default());

    // A hand-written file with form, generator and an unknown field.
    let json = r#"{
        "version": 1,
        "name": "Little palm",
        "form": "palm",
        "seed": { "mode": "fixed", "value": 9 },
        "generator": { "trunk_height": 4.5, "leaf_size": 0.4 },
        "surely_unknown": { "anything": 1 }
    }"#;
    let species = SpeciesFile::from_json(json).expect("partial species loads");
    let params = species.params();
    assert_eq!(params.form, grove::model::PlantForm::Palm);
    assert_eq!(params.seed, 9);
    assert!((params.trunk_height - 4.5).abs() < 1e-6);
    assert!((params.leaf_size - 0.4).abs() < 1e-6);
    assert_eq!(params.trunk_height, 4.5);
    assert_eq!(params.branch_count, TreeParams::default().branch_count);

    // Missing version still loads.
    let json = r#"{ "name": "No version", "form": "grass" }"#;
    let species = SpeciesFile::from_json(json).expect("unversioned species loads");
    assert_eq!(species.version, species::SPECIES_VERSION);
    assert_eq!(species.form, grove::model::PlantForm::Grass);

    // A future version is rejected with a clear line.
    let json = r#"{ "version": 99, "name": "Future" }"#;
    let error = SpeciesFile::from_json(json).expect_err("future version must fail");
    assert!(error.contains("99"), "error was: {error}");
}

#[test]
fn the_same_species_exports_twice_with_the_same_bytes() {
    let dir = tempfile::tempdir().expect("temp dir");
    let species_path = dir.path().join("oak.species.json");
    let species = sample_species("oak");
    species::save_species_file(&species_path, &species).expect("save species");

    for format in ["glb", "obj"] {
        // The same file name in two folders, because OBJ names its .mtl after
        // the file stem.
        let first_dir = dir.path().join(format!("{format}-first"));
        let second_dir = dir.path().join(format!("{format}-second"));
        std::fs::create_dir_all(&first_dir).expect("first folder");
        std::fs::create_dir_all(&second_dir).expect("second folder");
        let first = first_dir.join(format!("oak.{format}"));
        let second = second_dir.join(format!("oak.{format}"));
        for out in [&first, &second] {
            let args = [
                "export",
                "--species",
                species_path.to_str().expect("species path"),
                "--format",
                format,
                "--out",
                out.to_str().expect("export path"),
            ];
            let output = grove(&args);
            assert!(
                output.status.success(),
                "{format}: export failed: {}",
                stderr(&output)
            );
        }
        let a = std::fs::read(&first).expect("read first export");
        let b = std::fs::read(&second).expect("read second export");
        assert!(!a.is_empty(), "{format}: export is empty");
        assert_eq!(a, b, "{format}: two exports of one species differ");
    }

    // Exporting the same species through a scene built from it gives the same
    // GLB bytes too.
    let scene = agent::scene_from_species(&species_path, None).expect("scene from species");
    let from_scene = dir.path().join("third.glb");
    let mut scene_file = scene.clone();
    scene_file.version = grove::model::SCENE_VERSION;
    let scene_path = dir.path().join("scene.json");
    grove::scene::save_scene(&scene_path, &scene_file).expect("save scene");
    let output = grove(&[
        "export",
        scene_path.to_str().expect("scene path"),
        "--format",
        "glb",
        "--out",
        from_scene.to_str().expect("glb path"),
    ]);
    assert!(
        output.status.success(),
        "scene export failed: {}",
        stderr(&output)
    );
    let a = std::fs::read(dir.path().join("glb-first").join("oak.glb")).expect("read species glb");
    let b = std::fs::read(&from_scene).expect("read scene glb");
    assert_eq!(a, b, "a species export and its scene export differ");

    // A scene built from a species round-trips through JSON.
    let back = SceneFile::from_json(&scene_file.to_json().expect("scene json")).expect("load");
    assert_eq!(back.params, scene_file.params);
    assert_eq!(back.materials, scene_file.materials);
}

#[test]
fn cli_species_save_list_and_export_work_headless() {
    let dir = tempfile::tempdir().expect("temp dir");
    let species_path = dir.path().join("meadow_oak.species.json");
    let scene_path = dir.path().join("scene.json");

    let output = grove(&[
        "species",
        "save",
        species_path.to_str().expect("species path"),
        "--preset",
        "oak",
        "--name",
        "CLI oak",
        "--seed",
        "77",
    ]);
    assert!(
        output.status.success(),
        "species save failed: {}",
        stderr(&output)
    );
    assert!(
        stdout(&output).contains("CLI oak"),
        "save text: {}",
        stdout(&output)
    );
    assert!(species_path.exists());

    // The saved file lists from its folder.
    let output = grove(&[
        "species",
        "list",
        "--dir",
        dir.path().to_str().expect("dir path"),
    ]);
    assert!(
        output.status.success(),
        "species list failed: {}",
        stderr(&output)
    );
    let text = stdout(&output);
    assert!(text.contains("Built-in"), "list text:\n{text}");
    assert!(text.contains("oak"), "list text:\n{text}");
    assert!(text.contains("CLI oak"), "list text:\n{text}");
    assert!(text.contains("Saved: 1"), "list text:\n{text}");

    // new --species writes a scene with the species seed and materials.
    let output = grove(&[
        "new",
        "--species",
        species_path.to_str().expect("species path"),
        "--out",
        scene_path.to_str().expect("scene path"),
    ]);
    assert!(
        output.status.success(),
        "new --species failed: {}",
        stderr(&output)
    );
    let scene = grove::scene::load_scene(&scene_path).expect("load scene from species");
    assert_eq!(scene.params.seed, 77);
    let loaded = species::load_species_file(&species_path).expect("load species");
    assert_eq!(scene.materials.bark_color, loaded.materials.bark_color);
    assert_eq!(scene.materials.leaf_color, loaded.materials.leaf_color);

    // Reload and export GLB, OBJ and a PNG preview straight from the species.
    for format in ["glb", "obj"] {
        let out = dir.path().join(format!("oak.{format}"));
        let output = grove(&[
            "export",
            "--species",
            species_path.to_str().expect("species path"),
            "--format",
            format,
            "--out",
            out.to_str().expect("export path"),
        ]);
        assert!(
            output.status.success(),
            "export {format} failed: {}",
            stderr(&output)
        );
        let bytes = std::fs::read(&out).expect("read export");
        assert!(bytes.len() > 512, "{format}: export is too small");
        if format == "glb" {
            let document = gltf::Gltf::open(&out).expect("the glb opens");
            assert!(document.document.meshes().count() > 0);
            let (document, buffers, _) = gltf::import(&out).expect("load glb");
            let mut min = f32::INFINITY;
            let mut max = f32::NEG_INFINITY;
            for mesh in document.meshes() {
                for primitive in mesh.primitives() {
                    let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
                    for position in reader.read_positions().expect("positions") {
                        min = min.min(position[1]);
                        max = max.max(position[1]);
                    }
                }
            }
            assert!(min.is_finite() && max.is_finite(), "glb has no bounds");
            assert!(max > min, "glb bounds are empty");
            assert!(
                (max - min) > 3.0,
                "oak height {:.2} is too small for the preset",
                max - min
            );
        }
    }
    let png = dir.path().join("oak.png");
    let output = grove(&[
        "render",
        "--species",
        species_path.to_str().expect("species path"),
        "--out",
        png.to_str().expect("png path"),
        "--size",
        "320x200",
    ]);
    assert!(
        output.status.success(),
        "render --species failed: {}",
        stderr(&output)
    );
    let image = image::open(&png).expect("preview PNG").to_rgba8();
    assert_eq!(image.dimensions(), (320, 200));

    // species save from a scene carries its parameters.
    let from_scene = dir.path().join("from_scene.species.json");
    let output = grove(&[
        "species",
        "save",
        from_scene.to_str().expect("species path"),
        "--scene",
        scene_path.to_str().expect("scene path"),
        "--name",
        "From scene",
    ]);
    assert!(
        output.status.success(),
        "species save --scene failed: {}",
        stderr(&output)
    );
    let saved = species::load_species_file(&from_scene).expect("load saved species");
    assert_eq!(saved.name, "From scene");
    assert_eq!(saved.params().seed, 77);
    assert_eq!(saved.params().trunk_height, scene.params.trunk_height);
}

#[test]
fn example_species_files_load_and_build_valid_plants() {
    let expected = [
        ("examples/species/meadow_oak.species.json", "tree"),
        ("examples/species/island_palm.species.json", "palm"),
        ("examples/species/meadow_grass.species.json", "grass"),
    ];
    for (path, form) in expected {
        assert!(Path::new(path).is_file(), "{path} is missing");
        let species = species::load_species_file(Path::new(path))
            .unwrap_or_else(|error| panic!("{path}: {error}"));
        assert_eq!(species.form.id(), form, "{path}: wrong form");
        assert!(!species.name.trim().is_empty());
        let tree = generate(&species.params());
        assert!(tree.bark.positions.len() + tree.leaves.positions.len() > 0);
        assert!(tree.triangle_count() > 0);
        assert!(tree.bounds.is_valid());
    }
}
