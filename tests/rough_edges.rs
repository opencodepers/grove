//! Rough edges from the previous batch: Foxglove and Wild garlic petal colours
//! survive glTF, GLB and OBJ export, batch species jobs take a library id, and
//! the variation list carries the shipped presets beside Woodland mix.

use grove::agent::{self, SceneOptions};
use grove::batch::{BatchJob, BatchManifest, SpeciesField};
use grove::gpu;
use grove::scene::SceneFile;
use grove::theme::ThemeMode;
use grove::tree::variation_preset;
use serde_json::json;
use std::path::Path;
use std::process::Command;

fn library_scene(id: &str) -> SceneFile {
    agent::library_scene(id, &SceneOptions::default()).expect("library scene")
}

/// Distinct petal-like tints in the leaf mesh: channels above 1.1 with the
/// blue and red channels clearly above green. This is the pale violet/white
/// flower tint, not a plain leaf or a white multiplier.
fn petal_tints(scene: &SceneFile) -> Vec<[f32; 3]> {
    let params = scene.effective_params();
    let mesh = grove::tree::generator::generate_level(&params, 0, scene.growth);
    mesh.leaves
        .colors
        .iter()
        .copied()
        .filter(|c| c[2] > c[1] + 0.25 && c[0] > c[1] + 0.25 && c[2] > 1.15)
        .collect()
}

fn glb_leaf_colors(path: &Path) -> (usize, Vec<[f32; 4]>) {
    let (document, buffers, _) = gltf::import(path).expect("parse glb");
    let mut count = 0;
    let mut colors = Vec::new();
    for mesh in document.meshes() {
        for primitive in mesh.primitives() {
            let is_leaves = primitive.material().name().is_some_and(|name| {
                name.eq_ignore_ascii_case("leaves") || name.to_ascii_lowercase().contains("leaf")
            });
            if !is_leaves {
                continue;
            }
            let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
            let read: Vec<[f32; 4]> = reader
                .read_colors(0)
                .expect("leaves primitive has COLOR_0")
                .into_rgba_f32()
                .collect();
            count += read.len();
            colors.extend(read);
        }
    }
    (count, colors)
}

#[test]
fn foxglove_and_wild_garlic_petals_keep_their_colour_in_gltf_and_glb() {
    for id in ["foxglove", "wild_garlic"] {
        let scene = library_scene(id);
        let mesh =
            grove::tree::generator::generate_level(&scene.effective_params(), 0, scene.growth);
        let tints = petal_tints(&scene);
        assert!(!tints.is_empty(), "{id}: the leaf mesh carries petal tints");
        assert!(
            mesh.leaves
                .colors
                .iter()
                .any(|c| c[2] > c[1] + 0.25 && c[0] > c[1] + 0.25),
            "{id}: petal tint is not green"
        );
        let dir = tempfile::tempdir().expect("temp dir");
        for format in ["glb", "gltf"] {
            let path = dir.path().join(format!("{id}.{format}"));
            agent::export_scene(&scene, format, &path).expect("export");
            let (count, colors) = glb_leaf_colors(&path);
            assert!(
                count > 0,
                "{id} {format}: leaves primitive has COLOR_0 vertices"
            );
            assert_eq!(colors.len(), count);
            let has_petal = colors
                .iter()
                .any(|c| c[2] > c[1] + 0.25 && c[0] > c[1] + 0.25 && c[2] > 1.15);
            assert!(
                has_petal,
                "{id} {format}: exported COLOR_0 keeps a non-green petal tint (sample {:?})",
                &colors[..colors.len().min(3)]
            );
            // The exported colours match the viewport mesh tints.
            let sample = tints[0];
            assert!(
                colors.iter().any(|c| (c[0] - sample[0]).abs() < 0.01
                    && (c[1] - sample[1]).abs() < 0.01
                    && (c[2] - sample[2]).abs() < 0.01),
                "{id} {format}: petal tint {sample:?} is in COLOR_0"
            );
        }
    }
}

fn obj_vertex_colors(text: &str) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if parts.next() != Some("v") {
            continue;
        }
        let values: Vec<f32> = parts.filter_map(|p| p.parse::<f32>().ok()).collect();
        if values.len() == 6 {
            out.push([values[3], values[4], values[5]]);
        } else {
            assert!(
                values.len() == 3,
                "OBJ vertices must all carry colours or none: {line}"
            );
        }
    }
    out
}

#[test]
fn foxglove_and_wild_garlic_petals_keep_their_colour_in_obj_and_mtl() {
    for id in ["foxglove", "wild_garlic"] {
        let scene = library_scene(id);
        let tints = petal_tints(&scene);
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join(format!("{id}.obj"));
        agent::export_scene(&scene, "obj", &path).expect("obj export");
        assert!(dir.path().join(format!("{id}.mtl")).is_file());
        let text = std::fs::read_to_string(&path).expect("obj text");
        let colors = obj_vertex_colors(&text);
        assert!(!colors.is_empty(), "{id}: OBJ has vertex colours");
        let sample = tints[0];
        let has_petal = colors
            .iter()
            .any(|c| c[2] > c[1] + 0.25 && c[0] > c[1] + 0.25 && c[2] > 1.15);
        assert!(has_petal, "{id}: OBJ vertex colours keep the petal tint");
        assert!(
            colors.iter().any(|c| (c[0] - sample[0]).abs() < 1e-3
                && (c[1] - sample[1]).abs() < 1e-3
                && (c[2] - sample[2]).abs() < 1e-3),
            "{id}: petal tint {sample:?} is written to the OBJ"
        );
        // Every part of the file has colours, so standard OBJ readers load it.
        let (models, _mats) = tobj::load_obj(
            &path,
            &tobj::LoadOptions {
                triangulate: true,
                single_index: true,
                ..Default::default()
            },
        )
        .unwrap_or_else(|error| panic!("{id}: OBJ loads with vertex colours: {error}"));
        assert!(
            models.len() >= 2,
            "{id}: bark and leaves objects, got {}",
            models.len()
        );
        let leaf_model = models
            .iter()
            .max_by_key(|model| model.mesh.positions.len())
            .expect("leaf object");
        assert!(
            !leaf_model.mesh.vertex_color.is_empty(),
            "{id}: OBJ reader sees vertex colours"
        );
        let mut has_reader_petal = false;
        for model in &models {
            for rgb in model.mesh.vertex_color.chunks_exact(3) {
                if rgb[2] > rgb[1] + 0.25 && rgb[0] > rgb[1] + 0.25 && rgb[2] > 1.15 {
                    has_reader_petal = true;
                }
            }
        }
        assert!(
            has_reader_petal,
            "{id}: loaded vertex colours keep petals: {:?}",
            models
                .iter()
                .map(|m| (m.name.clone(), m.mesh.vertex_color.len()))
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn batch_species_job_accepts_a_species_library_id() {
    let dir = tempfile::tempdir().expect("temp dir");
    let manifest = BatchManifest {
        version: 1,
        jobs: vec![
            BatchJob {
                kind: "species".to_owned(),
                name: Some("Library foxglove".to_owned()),
                species: Some(SpeciesField::One("foxglove".to_owned())),
                format: Some("glb".to_owned()),
                out: Some("out/foxglove.glb".to_owned()),
                seed: Some(3),
                ..BatchJob::default()
            },
            BatchJob {
                kind: "species".to_owned(),
                name: Some("Library grass".to_owned()),
                species: Some(SpeciesField::One("meadow_grass".to_owned())),
                out: Some("out/grass.gltf".to_owned()),
                ..BatchJob::default()
            },
        ],
    };
    let manifest_path = dir.path().join("manifest.json");
    std::fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&json!({
            "version": manifest.version,
            "jobs": manifest.jobs,
        }))
        .unwrap(),
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(["batch", manifest_path.to_str().unwrap()])
        .output()
        .expect("run grove batch");
    let out = String::from_utf8_lossy(&output.stdout);
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "batch failed: {out}\n{err}");
    assert!(out.contains("ok Library foxglove"), "{out}");
    assert!(out.contains("ok Library grass"), "{out}");
    let glb = dir.path().join("out/foxglove.glb");
    assert!(glb.is_file());
    assert!(dir.path().join("out/grass.gltf").is_file());
    let (_, colors) = glb_leaf_colors(&glb);
    assert!(
        colors
            .iter()
            .any(|c| c[2] > c[1] + 0.25 && c[0] > c[1] + 0.25 && c[2] > 1.15),
        "library foxglove through batch keeps its petal colour"
    );

    // A bad id still fails with a clear reason and a good job still runs.
    let bad_path = dir.path().join("bad.json");
    std::fs::write(
        &bad_path,
        serde_json::to_string_pretty(&json!({
            "version": 1,
            "jobs": [
                { "kind": "species", "name": "Unknown", "species": "not_a_species", "out": "out/bad.glb" },
                { "kind": "species", "name": "Good", "species": "birch", "out": "out/birch.glb", "format": "glb" },
            ],
        }))
        .unwrap(),
    )
    .unwrap();
    let bad = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(["batch", bad_path.to_str().unwrap()])
        .output()
        .expect("run grove batch");
    let bad_out = String::from_utf8_lossy(&bad.stdout);
    assert!(!bad.status.success());
    assert!(bad_out.contains("failed Unknown"), "{bad_out}");
    assert!(bad_out.contains("not_a_species"), "{bad_out}");
    assert!(bad_out.contains("ok Good"), "{bad_out}");
    assert!(dir.path().join("out/birch.glb").is_file());
}

#[test]
fn shipped_variation_presets_are_embedded_and_listed() {
    let dir = Path::new(variation_preset::EXAMPLE_DIR);
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .expect("examples/variations")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".variation.json"))
        })
        .map(|path| {
            variation_preset::load_preset(&path)
                .expect("example preset parses")
                .name
        })
        .collect();
    files.sort();
    let mut shipped: Vec<String> = variation_preset::shipped_presets()
        .into_iter()
        .map(|preset| preset.name)
        .collect();
    shipped.sort();
    assert_eq!(
        shipped, files,
        "every example preset is embedded for the browser"
    );
    for wanted in ["Autumn colours", "Dense crowns", "Woodland mix"] {
        assert!(
            shipped.iter().any(|name| name == wanted),
            "{wanted} is shipped"
        );
    }

    // The app list (the same code path runs in the desktop and the browser
    // build) carries every shipped preset beside the built-in Woodland mix.
    let render_state = match gpu::headless_render_state() {
        Ok(state) => state,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("headless GPU: {error}"),
    };
    let mut state = grove::app::AppState::new(
        render_state,
        grove::app::UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 1,
            theme: ThemeMode::Dark,
            leaf_texture: None,
            file_path: "variation-test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    state.refresh_variation_presets();
    let names: Vec<String> = state
        .variation_presets
        .iter()
        .map(|saved| saved.preset.name.clone())
        .collect();
    for wanted in ["Autumn colours", "Dense crowns", "Woodland mix"] {
        assert!(
            names.iter().any(|name| name == wanted),
            "variation tab lists {wanted}: {names:?}"
        );
    }
    assert!(
        names.iter().any(|name| name == "Woodland mix (built-in)"),
        "the built-in Woodland mix stays: {names:?}"
    );
    let mut sorted = names.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(
        names, sorted,
        "the preset list is sorted and free of duplicates"
    );
}
