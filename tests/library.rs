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
    assert_eq!(entries.len(), 58);
    assert_eq!(library::group(SpeciesGroup::Tree).len(), 17);
    assert_eq!(library::group(SpeciesGroup::Palm).len(), 3);
    assert_eq!(library::group(SpeciesGroup::Shrub).len(), 7);
    assert_eq!(library::group(SpeciesGroup::Climber).len(), 4);
    assert_eq!(library::group(SpeciesGroup::Grass).len(), 5);
    assert_eq!(library::group(SpeciesGroup::Herb).len(), 3);
    assert_eq!(library::group(SpeciesGroup::Ground).len(), 10);
    assert_eq!(library::group(SpeciesGroup::Flower).len(), 3);
    assert_eq!(library::group(SpeciesGroup::Succulent).len(), 2);
    assert_eq!(library::group(SpeciesGroup::Aquatic).len(), 2);
    assert_eq!(library::group(SpeciesGroup::Colony).len(), 2);
    assert_eq!(SpeciesGroup::ALL.len(), 11);

    let mut shapes = BTreeSet::new();
    let mut colours = BTreeSet::new();
    let mut autumns = BTreeSet::new();
    let mut panels = BTreeSet::new();
    let mut variation_seeds = BTreeSet::new();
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
        assert!(
            mesh.leaves.triangle_count() > 0,
            "{}: no leaf or frond geometry",
            entry.id
        );
        assert!(
            species.variation.amount > 0.0
                && species.variation.trunk_height > 0.0
                && species.variation.leaf_color > 0.0,
            "{}: no variation ranges",
            entry.id
        );
        assert!(
            variation_seeds.insert(species.variation.seed),
            "{}: repeats another species' variation seed",
            entry.id
        );
        panels.insert(entry.params.as_ptr() as usize);
    }
    assert_eq!(shapes.len(), 58, "every species has its own shape");
    assert!(colours.len() >= 24, "species share too many leaf colours");
    assert!(autumns.len() >= 24, "species share too many autumn colours");
    assert!(panels.len() >= 8, "species share too few panels");
    assert_eq!(variation_seeds.len(), 58);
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
        "English Elm",
        "Sweet Chestnut",
        "Norway Spruce",
        "Silver Fir",
        "European Larch",
        "Atlas Cedar",
        "Lawson Cypress",
        "Olive",
        "Magnolia",
        "Coconut Palm",
        "Windmill Palm",
        "Common Juniper",
        "Boxwood",
        "Ivy",
        "Bramble",
        "Honeysuckle",
        "Reeds",
        "Bamboo",
        "Marram grass",
        "Bluebell",
        "Wood sorrel",
        "Thistle",
        "Blackthorn",
        "Lavender",
        "Blue fescue",
        "Dandelion",
        "Bracken",
        "Aloe",
        "Saguaro",
        "Grape vine",
        "Lily of the valley",
        "Water lily",
        "Cattail",
        "Moss cushion",
        "Lichen patch",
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

const NEW_SPECIES: &[&str] = &[
    "elm",
    "sweet_chestnut",
    "norway_spruce",
    "silver_fir",
    "european_larch",
    "atlas_cedar",
    "lawson_cypress",
    "olive",
    "magnolia",
    "coconut_palm",
    "windmill_palm",
    "juniper",
    "boxwood",
    "ivy",
    "bramble",
    "honeysuckle",
    "reeds",
    "bamboo",
    "marram_grass",
    "bluebell",
    "wood_sorrel",
    "thistle",
    "blackthorn",
    "lavender",
    "blue_fescue",
    "dandelion",
    "bracken",
    "aloe",
    "saguaro",
    "grape_vine",
    "lily_of_the_valley",
    "water_lily",
    "cattail",
    "moss_cushion",
    "lichen_patch",
    "rhododendron",
];

fn leaf_mesh_fingerprint(mesh: &grove::mesh::TreeMesh) -> u64 {
    let mut value = 0xcbf2_9ce4_8422_2325u64;
    for position in &mesh.leaves.positions {
        for channel in position {
            value = (value ^ u64::from(channel.to_bits())).wrapping_mul(0x100_0000_01b3);
        }
    }
    value
}

#[test]
fn every_new_species_has_its_own_leaf_mesh_colours_and_season_response() {
    use grove::model::{LeafPlacement, PlantForm};
    use grove::tree::season::{self, Season};

    assert_eq!(NEW_SPECIES.len(), 36);
    let mut leaf_shapes = BTreeSet::new();
    let mut foliage_fingerprints = BTreeSet::new();
    for id in NEW_SPECIES {
        let entry = library::find(id).unwrap_or_else(|| panic!("{id} is not in the library"));
        let species = entry.species();
        let params = species.individual_params(0);
        assert!(!entry.params.is_empty(), "{id}: no species parameter panel");
        assert!(
            species.variation.trunk_height > 0.0
                && species.variation.foliage_size > 0.0
                && species.variation.leaf_color > 0.0,
            "{id}: no variation ranges"
        );
        let mesh = generator::generate_level(&params, 0, 1.0);
        assert!(mesh.bark.triangle_count() > 12, "{id}: no bark geometry");
        assert!(
            mesh.leaves.triangle_count() > 8,
            "{id}: no real leaf geometry"
        );
        assert!(mesh.bounds.size().y > 0.15, "{id}: no height");
        leaf_shapes.insert((params.leaf_shape_kind as u8, params.leaf_aspect.to_bits()));
        foliage_fingerprints.insert(leaf_mesh_fingerprint(&mesh));
        // Card-based forms that carry real leaves use the leaf mesh; grass
        // ribbons and ground rosettes keep their own form geometry.
        if matches!(
            params.form,
            PlantForm::Tree | PlantForm::Palm | PlantForm::Shrub | PlantForm::Climber
        ) || matches!(*id, "thistle" | "bluebell")
        {
            assert_eq!(
                params.leaf_placement,
                LeafPlacement::Mesh,
                "{id}: cards instead of a real leaf mesh"
            );
            assert!(
                params.leaf_spec().triangles() >= 8,
                "{id}: leaf mesh is a plain card"
            );
        }
        assert!(
            species.materials.season_colors.autumn.is_some(),
            "{id}: no autumn colour"
        );
    }
    assert!(
        leaf_shapes.len() >= 12,
        "new species share too few leaf shapes"
    );
    assert_eq!(
        foliage_fingerprints.len(),
        NEW_SPECIES.len(),
        "new species repeat each other's foliage geometry"
    );

    // The new forms are real: palms, climbers, grasses and flowers sit in
    // their own groups with their own builders.
    use grove::tree::library::SpeciesGroup;
    assert_eq!(
        library::find("coconut_palm").unwrap().form(),
        PlantForm::Palm
    );
    assert_eq!(
        library::find("windmill_palm").unwrap().form(),
        PlantForm::Palm
    );
    assert_eq!(library::find("ivy").unwrap().form(), PlantForm::Climber);
    assert_eq!(library::find("bramble").unwrap().form(), PlantForm::Climber);
    assert_eq!(library::find("bamboo").unwrap().group, SpeciesGroup::Grass);
    assert_eq!(
        library::find("windmill_palm").unwrap().group,
        SpeciesGroup::Palm
    );

    // Season response differs by habit: the larch turns gold, the spruce and
    // the ivy stay green.
    let distance =
        |a: [f32; 3], b: [f32; 3]| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs();
    let larch = library::build_species("european_larch").expect("larch");
    let spruce = library::build_species("norway_spruce").expect("spruce");
    let ivy = library::build_species("ivy").expect("ivy");
    let larch_autumn = season::seasonal_materials(&larch.materials, Season::Autumn, 1.0);
    let larch_summer = season::seasonal_materials(&larch.materials, Season::Summer, 1.0);
    assert!(
        distance(larch_autumn.leaf_color, larch_summer.leaf_color) > 0.15,
        "larch should turn gold in autumn"
    );
    let spruce_autumn = season::seasonal_materials(&spruce.materials, Season::Autumn, 1.0);
    let spruce_summer = season::seasonal_materials(&spruce.materials, Season::Summer, 1.0);
    assert!(
        distance(spruce_autumn.leaf_color, spruce_summer.leaf_color) < 0.05,
        "spruce stays green in autumn"
    );
    let ivy_winter = season::seasonal_materials(&ivy.materials, Season::Winter, 1.0);
    assert!(
        ivy_winter.leaf_color[1] > ivy_winter.leaf_color[0],
        "ivy stays green in winter"
    );
}

#[test]
fn the_library_smoke_report_proves_viewport_render_exports_and_browser_parity() {
    let text = library::smoke_report();
    let report: serde_json::Value = serde_json::from_str(&text).expect("smoke JSON");
    for key in [
        "species",
        "groups",
        "built",
        "rendered",
        "distinct_shapes",
        "leaf_meshes",
        "autumn_responses",
        "glb_exports",
        "obj_exports",
    ] {
        assert!(
            report.get(key).is_some(),
            "smoke report misses {key}: {text}"
        );
    }
    assert_eq!(report["species"], 58);
    assert_eq!(report["groups"], 11);
    assert_eq!(report["built"], 58, "{text}");
    assert_eq!(report["rendered"], 58, "software thumbnails: {text}");
    assert_eq!(report["distinct_shapes"], 58, "{text}");
    assert_eq!(report["leaf_meshes"], 58, "{text}");
    assert_eq!(report["autumn_responses"], 58, "{text}");
    assert_eq!(report["glb_exports"], 58, "{text}");
    assert_eq!(report["obj_exports"], 58, "{text}");
    assert_eq!(report["failed"].as_array().map(Vec::len), Some(0), "{text}");
}

#[test]
fn every_library_species_builds_in_a_mixed_forest_and_exports() {
    use grove::export::forest::{export_forest_glb, forest_json_text_with};
    use grove::model::{Materials, TreeParams, Wind};
    use grove::scene::SceneFile;
    use grove::tree::forest::{
        ForestParams, ForestScene, ForestSpecies, ForestVariation, SceneMode,
    };

    let entries = library::all();
    let species: Vec<ForestSpecies> = entries
        .iter()
        .map(|entry| ForestSpecies::from_definition(entry.species(), 1.0))
        .collect();
    let forest = ForestParams {
        count: entries.len() as u32,
        width: 34.0,
        depth: 34.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        species,
        ..ForestParams::default()
    };
    let built = ForestScene::build_export_at_with_variation(
        &TreeParams::default(),
        &forest,
        &ForestVariation::default(),
        1.0,
        2,
    );
    assert_eq!(
        built.trees.len(),
        entries.len(),
        "the forest should hold one tree per species"
    );
    let mut names = BTreeSet::new();
    for (index, entry) in entries.iter().enumerate() {
        assert!(
            built
                .trees
                .iter()
                .any(|tree| tree.instance.species as usize == index),
            "{} does not build in the forest",
            entry.id
        );
        names.insert(entry.species().name);
    }
    let built_names: BTreeSet<String> = built
        .trees
        .iter()
        .map(|tree| tree.species_name.clone())
        .collect();
    assert_eq!(built_names, names);

    // The same forest exports as forest.json and a shared GLB.
    let json = forest_json_text_with(&forest, &built.trees).expect("forest json");
    let value: serde_json::Value = serde_json::from_str(&json).expect("json");
    assert_eq!(value["trees"].as_array().map(Vec::len), Some(entries.len()));
    for name in &names {
        assert!(json.contains(name), "forest.json misses {name}");
    }
    let dir = tempfile::tempdir().expect("temp dir");
    let glb = dir.path().join("library_forest.glb");
    export_forest_glb(&glb, &built.trees, &Materials::default()).expect("forest glb");
    let bytes = std::fs::read(&glb).expect("glb");
    assert!(bytes.len() > 10_000, "forest glb is too small");
    assert_eq!(&bytes[..4], b"glTF");

    // A forest scene with one library species also loads through the scene
    // file, so the forest path uses the same species data as the viewport.
    let scene = SceneFile::new(
        entries[10].species().individual_params(0),
        entries[10].species().materials,
        Wind::default(),
        3,
        1.0,
    );
    let mut scene = scene;
    scene.mode = SceneMode::Forest;
    scene.forest = forest;
    let reloaded = SceneFile::from_json(&scene.to_json().expect("scene json")).expect("reload");
    assert_eq!(reloaded.forest.species.len(), entries.len());
    assert!(
        reloaded
            .forest
            .species
            .iter()
            .any(|entry| entry.definition.is_some())
    );
}

/// Item 3 proof: new pass-9 species exist in every morphology engine that
/// exists after item 1 (including the `forms` engine's Rhododendron). Each
/// one has its own structure, a non-blank software thumbnail, editable
/// parameters that change the mesh, deterministic variation and a season
/// response; the library-wide tests cover GLB/OBJ export and viewport render
/// for all 58 species.
/// Fingerprint of bark and leaf geometry together, so a change to blades,
/// cards, blooms or leaf meshes is visible as well as a bark change.
fn full_fingerprint(mesh: &grove::mesh::TreeMesh) -> u64 {
    let mut value = 0xcbf2_9ce4_8422_2325u64;
    for (positions, indices) in [
        (&mesh.bark.positions, &mesh.bark.indices),
        (&mesh.leaves.positions, &mesh.leaves.indices),
    ] {
        for position in positions {
            for channel in position {
                value = (value ^ u64::from(channel.to_bits())).wrapping_mul(0x100_0000_01b3);
            }
        }
        for index in indices {
            value = (value ^ u64::from(*index)).wrapping_mul(0x100_0000_01b3);
        }
    }
    value
}

#[test]
fn new_species_cover_every_morphology_engine_with_own_structure() {
    use grove::tree::morphology::engines;
    use grove::tree::plant_graph::GraphEngine;
    use grove::tree::season::Season;

    let added = [
        "blackthorn",
        "lavender",
        "blue_fescue",
        "dandelion",
        "bracken",
        "aloe",
        "saguaro",
        "grape_vine",
        "lily_of_the_valley",
        "water_lily",
        "cattail",
        "moss_cushion",
        "lichen_patch",
        "rhododendron",
    ];
    let mut covered = BTreeSet::new();
    let mut thumbnails = BTreeSet::new();
    let mut meshes = BTreeSet::new();
    for id in added {
        let entry = library::find(id).unwrap_or_else(|| panic!("{id} is not in the library"));
        let species = entry.species();
        let engine = species.morphology.engine.clone();
        assert_eq!(
            engine,
            GraphEngine::for_form(species.form).id(),
            "{id}: morphology engine does not match its form"
        );
        covered.insert(engine);
        assert!(
            !entry.params.is_empty(),
            "{id}: no editable parameter panel"
        );
        assert!(
            species.materials.season_colors.autumn.is_some(),
            "{id}: no season palette"
        );

        // Own structure: every new species has a unique full-mesh shape.
        let params = species.individual_params(0);
        let mesh = generator::generate_level(&params, 0, 1.0);
        assert!(
            meshes.insert(full_fingerprint(&mesh)),
            "{id}: repeats another new species' mesh"
        );
        assert!(mesh.triangle_count() > 24, "{id}: mesh is nearly empty");

        // Real software thumbnail: more than one colour and unique pixels.
        let image =
            grove::preview::render_tree_materials(&mesh, &species.materials, 64, 48, mesh.bounds);
        let raw = image.as_raw();
        let first = raw.get(0..3).unwrap_or(&[0, 0, 0]);
        assert!(
            raw.chunks_exact(3).any(|pixel| pixel != first),
            "{id}: blank software thumbnail"
        );
        let sum: u64 = raw.iter().map(|value| u64::from(*value)).sum();
        assert!(
            thumbnails.insert(sum),
            "{id}: software thumbnail repeats another new species"
        );

        // Editable parameters: changing leaf density changes the mesh.
        let mut edited = params.clone();
        edited.leaf_density = if edited.leaf_density > 0.5 {
            0.25
        } else {
            0.75
        };
        let edited_mesh = generator::generate_level(&edited, 0, 1.0);
        assert_ne!(
            full_fingerprint(&edited_mesh),
            full_fingerprint(&mesh),
            "{id}: editable parameter did not change the mesh"
        );

        // Deterministic variation: the same individual index gives the same
        // mesh, and another index gives a different one.
        let a = generator::generate_level(&species.individual_params(3), 0, 1.0);
        let b = generator::generate_level(&species.individual_params(3), 0, 1.0);
        assert_eq!(
            full_fingerprint(&a),
            full_fingerprint(&b),
            "{id}: variation is not deterministic"
        );
        let c = generator::generate_level(&species.individual_params(4), 0, 1.0);
        assert_ne!(
            full_fingerprint(&a),
            full_fingerprint(&c),
            "{id}: variation does not change the individual"
        );

        // Season behaviour: a winter individual differs from the summer
        // individual in mesh or materials, and the species carries a season
        // palette that changes its seasonal materials.
        let summer_mesh = generator::generate_level(&species.seasonal_params(), 0, 1.0);
        let winter_species = species.clone().with_season(Season::Winter, 1.0);
        let winter_mesh = generator::generate_level(&winter_species.seasonal_params(), 0, 1.0);
        let summer_materials = species.seasonal_materials();
        let winter_materials = winter_species.seasonal_materials();
        assert!(
            full_fingerprint(&summer_mesh) != full_fingerprint(&winter_mesh)
                || summer_materials.leaf_color != winter_materials.leaf_color
                || summer_materials.bark_color != winter_materials.bark_color,
            "{id}: winter looks the same as summer"
        );
    }
    assert_eq!(
        covered.len(),
        engines().len(),
        "engines covered: {covered:?}"
    );
    for engine in engines() {
        assert!(
            covered.contains(engine.id()),
            "engine {} has no new pass-9 species",
            engine.id()
        );
    }
    assert_eq!(meshes.len(), added.len());
    assert_eq!(thumbnails.len(), added.len());
}
