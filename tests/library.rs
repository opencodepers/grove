//! The built-in species library: every species has its own shape, materials,
//! season response and panel, and builds through the viewport, the software
//! renderer and the glTF/OBJ exporters.

use grove::agent;
use grove::generator;
use grove::model::Materials;
use grove::tree::library::{self, SpeciesGroup};
use grove::tree::season::{self, Season};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

fn grove(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(args)
        .output()
        .expect("run grove")
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn fingerprint(mesh: &grove::mesh::TreeMesh) -> u64 {
    let mut value = 0xcbf2_9ce4_8422_2325u64;
    for position in &mesh.bark.positions {
        for channel in position {
            value = (value ^ u64::from(channel.to_bits())).wrapping_mul(0x100_0000_01b3);
        }
    }
    for index in &mesh.bark.indices {
        value = (value ^ u64::from(*index)).wrapping_mul(0x100_0000_01b3);
    }
    value
}

#[test]
fn every_library_species_builds_its_own_shape_and_materials() {
    let entries = library::all();
    assert_eq!(entries.len(), 14);
    assert_eq!(library::group(SpeciesGroup::Tree).len(), 7);
    assert_eq!(library::group(SpeciesGroup::Shrub).len(), 3);
    assert_eq!(library::group(SpeciesGroup::Ground).len(), 3);
    assert_eq!(library::group(SpeciesGroup::Flower).len(), 1);

    let mut shapes = BTreeSet::new();
    let mut colours = BTreeSet::new();
    let mut autumns = BTreeSet::new();
    let mut panels = BTreeSet::new();
    for entry in &entries {
        let species = entry.species();
        let params = species.individual_params(0);
        assert_eq!(params.form, species.form);
        assert!(
            parameters_for_form_are_sane(&params),
            "{}: bad params",
            entry.id
        );
        let mesh = generator::generate_level(&params, 0, 1.0);
        assert!(
            mesh.bark.positions.len() > 24 && mesh.bark.indices.len() > 36,
            "{}: empty bark mesh",
            entry.id
        );
        assert!(
            mesh.triangle_count() > 20,
            "{}: too few triangles",
            entry.id
        );
        assert!(mesh.bounds.size().y > 0.1, "{}: no height", entry.id);
        assert!(
            shapes.insert(fingerprint(&mesh)),
            "{} repeats another species' geometry",
            entry.id
        );
        colours.insert(species.materials.leaf_color.map(f32::to_bits));
        let autumn = species
            .materials
            .season_colors
            .autumn
            .as_ref()
            .and_then(|colour| colour.leaf)
            .expect("autumn leaf colour");
        autumns.insert(autumn.map(f32::to_bits));
        assert!(!entry.params.is_empty(), "{}: no species panel", entry.id);
        panels.insert(entry.params.as_ptr() as usize);
    }
    assert_eq!(shapes.len(), 14, "every species has its own shape");
    assert!(colours.len() >= 10, "species share too many leaf colours");
    assert!(autumns.len() >= 10, "species share too many autumn colours");
    assert!(panels.len() >= 4, "species share one generic panel");
}

fn parameters_for_form_are_sane(params: &grove::model::TreeParams) -> bool {
    params.trunk_height > 0.1
        && params.base_radius > 0.005
        && params.taper > 0.02
        && params.leaf_size > 0.02
        && params.leaf_density > 0.2
}

#[test]
fn every_species_renders_headless_and_exports_to_gltf_and_obj() {
    let dir = tempfile::tempdir().expect("temp dir");
    for entry in library::all() {
        let species = entry.species();
        let params = species.individual_params(0);
        let mesh = generator::generate_level(&params, 0, 1.0);
        let image =
            grove::preview::render_tree_materials(&mesh, &species.materials, 160, 120, mesh.bounds);
        assert_eq!(image.dimensions(), (160, 120));
        assert!(
            image
                .as_raw()
                .iter()
                .any(|channel| *channel != image.as_raw()[0]),
            "{}: headless render is blank",
            entry.id
        );

        let scene = agent::library_scene(entry.id, &Default::default())
            .unwrap_or_else(|e| panic!("{}: library scene: {e}", entry.id));
        let glb = dir.path().join(format!("{}.glb", entry.id));
        let obj = dir.path().join(format!("{}.obj", entry.id));
        agent::export_scene(&scene, "glb", &glb)
            .unwrap_or_else(|e| panic!("{}: glTF export: {e}", entry.id));
        agent::export_scene(&scene, "obj", &obj)
            .unwrap_or_else(|e| panic!("{}: OBJ export: {e}", entry.id));
        let glb_bytes = std::fs::read(&glb).expect("glb");
        assert!(glb_bytes.len() > 2000, "{}: tiny glb", entry.id);
        assert_eq!(&glb_bytes[..4], b"glTF", "{}: not a glb", entry.id);
        let obj_text = std::fs::read_to_string(&obj).expect("obj");
        assert!(
            obj_text.lines().any(|line| line.starts_with("v ")),
            "{}: no vertices in OBJ",
            entry.id
        );
        assert!(
            obj_text.lines().any(|line| line.starts_with("f ")),
            "{}: no faces in OBJ",
            entry.id
        );
    }
}

#[test]
fn seasons_change_library_species_by_their_own_palette() {
    let oak = library::build_species("oak").expect("oak");
    let pine = library::build_species("scots_pine").expect("scots pine");
    let oak_autumn = season::seasonal_materials(&oak.materials, Season::Autumn, 1.0);
    let oak_summer = season::seasonal_materials(&oak.materials, Season::Summer, 1.0);
    let pine_autumn = season::seasonal_materials(&pine.materials, Season::Autumn, 1.0);
    let pine_summer = season::seasonal_materials(&pine.materials, Season::Summer, 1.0);
    let distance =
        |a: [f32; 3], b: [f32; 3]| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs();
    assert!(
        distance(oak_autumn.leaf_color, oak_summer.leaf_color) > 0.15,
        "oak should turn strongly in autumn"
    );
    assert!(
        distance(pine_autumn.leaf_color, pine_summer.leaf_color) < 0.05,
        "scots pine stays green in autumn"
    );
    let winter = season::seasonal_materials(&pine.materials, Season::Winter, 1.0);
    assert!(
        winter.leaf_color[1] > winter.leaf_color[0],
        "pine keeps green needles in winter"
    );
}

#[test]
fn the_command_line_builds_library_species_and_saves_them() {
    let dir = tempfile::tempdir().expect("temp dir");
    let list = grove(&["species", "list", "--library"]);
    assert!(list.status.success(), "{}", stderr(&list));
    let text = String::from_utf8_lossy(&list.stdout);
    for name in [
        "English Oak",
        "Ash",
        "Beech",
        "Birch",
        "Scots Pine",
        "Maple",
        "Willow",
        "Hawthorn",
        "Hazel",
        "Gorse",
        "Meadow grass",
        "Fern",
        "Wild garlic",
        "Foxglove",
    ] {
        assert!(text.contains(name), "library list misses {name}");
    }
    let out_json = dir.path().join("foxglove.json");
    let output = grove(&[
        "new",
        "--species-library",
        "foxglove",
        "--out",
        out_json.to_str().expect("path"),
    ]);
    assert!(output.status.success(), "new failed: {}", stderr(&output));
    let scene = grove::scene::load_scene(&out_json).expect("scene");
    assert_eq!(scene.params.form, grove::model::PlantForm::Flower);

    let saved = dir.path().join("willow.species.json");
    let output = grove(&[
        "species",
        "save",
        saved.to_str().expect("path"),
        "--species-library",
        "willow",
    ]);
    assert!(
        output.status.success(),
        "species save failed: {}",
        stderr(&output)
    );
    let file = grove::species::load_species_file(&saved).expect("species file");
    assert_eq!(file.form, grove::model::PlantForm::Tree);
    assert!(file.name.contains("Willow"));
}

#[test]
fn the_sample_batch_manifest_builds_three_species_to_gltf() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = tempfile::tempdir().expect("temp dir");
    let species_dir = dir.path().join("examples").join("species");
    let work = dir.path().join("examples").join("batch");
    std::fs::create_dir_all(&species_dir).expect("species dir");
    std::fs::create_dir_all(&work).expect("batch dir");
    for name in [
        "meadow_oak.species.json",
        "meadow_grass.species.json",
        "island_palm.species.json",
    ] {
        std::fs::copy(
            root.join("examples/species").join(name),
            species_dir.join(name),
        )
        .expect("copy species");
    }
    let text =
        std::fs::read_to_string(root.join("examples/batch/manifest.json")).expect("manifest");
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    let jobs = value["jobs"].as_array().expect("jobs");
    let species_jobs = jobs.iter().filter(|job| job["kind"] == "species").count();
    assert!(
        species_jobs >= 3,
        "sample manifest needs three species jobs"
    );
    let manifest = work.join("manifest.json");
    std::fs::write(&manifest, &text).expect("write manifest");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(["batch", manifest.to_str().expect("path")])
        .output()
        .expect("run batch");
    assert!(
        output.status.success(),
        "batch failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Batch complete"), "{}", stdout);
    let out = work.join("out");
    let mut gltf_files = 0usize;
    for entry in std::fs::read_dir(&out).expect("out dir") {
        let path = entry.expect("entry").path();
        if path
            .extension()
            .is_some_and(|ext| ext == "gltf" || ext == "glb")
        {
            let bytes = std::fs::read(&path).expect("read output");
            assert!(bytes.len() > 1000, "{} is too small", path.display());
            gltf_files += 1;
        }
    }
    assert!(
        gltf_files >= 3,
        "batch should write three species glTF files, found {gltf_files}"
    );
    for name in ["meadow_oak.gltf", "meadow_grass.gltf", "island_palm.gltf"] {
        let path = out.join(name);
        assert!(path.exists(), "missing batch output {}", path.display());
        let text = std::fs::read_to_string(&path).expect("gltf text");
        assert!(text.contains("\"asset\""), "{name} is not a glTF file");
    }
}

#[test]
fn a_library_species_builds_in_every_season() {
    for id in ["oak", "willow", "meadow_grass", "foxglove"] {
        let species = library::build_species(id).expect("species");
        for season in Season::ALL {
            let params = season::seasonal_params(&species.individual_params(0), season, 1.0);
            let materials: Materials = season::seasonal_materials(&species.materials, season, 1.0);
            let mesh = generator::generate_level(&params, 0, 1.0);
            assert!(!mesh.bark.positions.is_empty(), "{id} in {season:?}");
            assert!(materials.leaf_color.iter().all(|c| c.is_finite()));
        }
    }
}
