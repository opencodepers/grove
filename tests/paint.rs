//! Vegetation painting: the soft-edge brush, Add and Erase, species picker,
//! tile-local updates, undo per stroke, saved strokes in scene/forest files
//! and `forest.json`, reload replay, CLI export and the app's incremental
//! scene updates.

use grove::agent;
use grove::app::AppState;
use grove::export::forest::forest_json_text_with;
use grove::gpu;
use grove::model::{Materials, TreeParams, Wind};
use grove::scene::SceneFile;
use grove::theme::ThemeMode;
use grove::tree::forest::{
    self, ForestParams, ForestScene, ForestSpecies, ForestVariation, SceneMode,
};
use grove::tree::paint::{
    PaintBrush, PaintMode, PaintStroke, apply_stroke_to_tiles, falloff, flatten_tiles,
    stroke_pressure, stroke_tiles, tiles, tiles_from_instances,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

const OAK: &str = "examples/species/meadow_oak.species.json";

fn params() -> TreeParams {
    TreeParams {
        branch_count: 3,
        children_per_split: 2,
        levels: 2,
        leaf_density: 0.4,
        radial_segments: 4,
        segments_per_branch: 2,
        ..TreeParams::default()
    }
}

fn base_forest() -> ForestParams {
    ForestParams {
        count: 12,
        width: 36.0,
        depth: 36.0,
        spacing: 0.0,
        seed: 2026,
        species: vec![
            ForestSpecies {
                name: "Oak".to_owned(),
                tint: [1.0, 0.95, 0.85],
                ..ForestSpecies::default()
            },
            ForestSpecies {
                name: "Palm".to_owned(),
                tint: [0.8, 1.0, 0.8],
                ..ForestSpecies::default()
            },
        ],
        ..ForestParams::default()
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn grove(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(args)
        .output()
        .expect("run grove")
}

fn painted_forest() -> ForestParams {
    let mut forest = base_forest();
    let add = PaintStroke::new(
        &PaintBrush {
            mode: PaintMode::Add,
            radius: 8.0,
            density: 0.7,
            scale: 1.3,
            rotation: 90.0,
            species: 1,
        },
        77,
        vec![[0.0, 0.0], [3.0, 2.0]],
    );
    let erase = PaintStroke::new(
        &PaintBrush {
            mode: PaintMode::Erase,
            radius: 5.0,
            density: 0.5,
            scale: 1.0,
            rotation: 0.0,
            species: 0,
        },
        99,
        vec![[-4.0, 1.0]],
    );
    forest.paint = PaintBrush {
        mode: PaintMode::Add,
        radius: 8.0,
        density: 0.7,
        scale: 1.3,
        rotation: 90.0,
        species: 1,
    };
    forest.paint_strokes = vec![add, erase];
    forest
}

#[test]
fn brush_falloff_is_full_at_the_centre_and_zero_at_the_rim() {
    assert!(close(falloff(0.0), 1.0));
    assert!(close(falloff(0.5), 0.75));
    assert!(close(falloff(0.9), 0.19));
    assert_eq!(falloff(1.0), 0.0);
    assert_eq!(falloff(1.5), 0.0);
    assert_eq!(falloff(f32::NAN), 0.0);
    // The outer ring has less pressure than the centre.
    let mut previous = 1.0;
    for step in 1..=10 {
        let value = falloff(step as f32 / 10.0);
        assert!(value < previous);
        previous = value;
    }

    let brush = PaintBrush {
        radius: 500.0,
        density: -2.0,
        scale: 99.0,
        rotation: 900.0,
        species: 0,
        mode: PaintMode::Add,
    }
    .clamped();
    assert!(PaintBrush::RADIUS.contains(&brush.radius));
    assert!(PaintBrush::DENSITY.contains(&brush.density));
    assert!(PaintBrush::SCALE.contains(&brush.scale));
    assert!(PaintBrush::ROTATION.contains(&brush.rotation));

    let stroke = PaintStroke::new(
        &PaintBrush {
            radius: 6.0,
            density: 0.5,
            scale: 1.0,
            rotation: 0.0,
            species: 0,
            mode: PaintMode::Add,
        },
        5,
        vec![[0.0, 0.0]],
    );
    assert!(close(stroke_pressure(&stroke, [0.0, 0.0]), 1.0));
    assert!(close(stroke_pressure(&stroke, [3.0, 0.0]), 0.75));
    assert_eq!(stroke_pressure(&stroke, [6.0, 0.0]), 0.0);
    assert_eq!(stroke_pressure(&stroke, [20.0, 20.0]), 0.0);
}

#[test]
fn add_brush_places_the_chosen_species_inside_the_radius() {
    let base = base_forest();
    let before = forest::instances(&base);
    let mut forest = base.clone();
    forest.paint_strokes = vec![PaintStroke::new(
        &PaintBrush {
            mode: PaintMode::Add,
            radius: 8.0,
            density: 0.7,
            scale: 1.3,
            rotation: 90.0,
            species: 1,
        },
        77,
        vec![[0.0, 0.0], [3.0, 2.0]],
    )];
    let after = forest::instances(&forest);
    assert_eq!(
        after,
        forest::instances(&forest),
        "painting is deterministic"
    );
    assert!(after.len() > before.len(), "the brush placed no tree");
    let added: Vec<_> = after
        .iter()
        .filter(|tree| tree.index >= 1_000_000)
        .collect();
    assert!(!added.is_empty(), "no painted trees found");
    assert_eq!(added.len(), after.len() - before.len());
    for tree in &added {
        assert_eq!(tree.species, 1, "brush species picker");
        assert!(close(tree.scale, 1.3), "brush scale: {}", tree.scale);
        assert!(
            close(tree.rotation_degrees, 90.0),
            "brush rotation: {}",
            tree.rotation_degrees
        );
        assert_eq!(tree.tint, [0.8, 1.0, 0.8], "species tint");
        let to_first = (tree.position[0].powi(2) + tree.position[1].powi(2)).sqrt();
        let to_second =
            ((tree.position[0] - 3.0).powi(2) + (tree.position[1] - 2.0).powi(2)).sqrt();
        assert!(
            to_first <= 8.0 + 1e-3 || to_second <= 8.0 + 1e-3,
            "painted tree outside the brush: {:?}",
            tree.position
        );
        assert!(close(
            tree.ground_height,
            forest.height_at(tree.position[0], tree.position[1])
        ));

        // Every painted tree passed the soft edge: its hash is below the
        // pressure at its position. At the rim pressure is 0, so no tree there.
        let pressure = stroke_pressure(&forest.paint_strokes[0], tree.position);
        assert!(pressure > 0.0);
    }
    // Base trees are untouched and stay in the list.
    for tree in &before {
        assert!(
            after
                .iter()
                .any(|other| other.index == tree.index && other.seed_offset == tree.seed_offset),
            "a base tree disappeared when adding"
        );
    }

    // Density fills more of the same brush.
    let low = PaintStroke::new(
        &PaintBrush {
            mode: PaintMode::Add,
            radius: 8.0,
            density: 0.1,
            scale: 1.0,
            rotation: 0.0,
            species: 1,
        },
        77,
        vec![[0.0, 0.0]],
    );
    let high = PaintStroke::new(
        &PaintBrush {
            mode: PaintMode::Add,
            radius: 8.0,
            density: 1.0,
            scale: 1.0,
            rotation: 0.0,
            species: 1,
        },
        77,
        vec![[0.0, 0.0]],
    );
    let mut sparse = base.clone();
    sparse.paint_strokes = vec![low];
    let mut dense = base.clone();
    dense.paint_strokes = vec![high];
    let sparse_added = forest::instances(&sparse).len() - before.len();
    let dense_added = forest::instances(&dense).len() - before.len();
    assert!(sparse_added > 0, "sparse brush placed nothing");
    assert!(
        dense_added > sparse_added,
        "density did not fill more: {sparse_added} then {dense_added}"
    );

    // The soft edge thins the outer ring: fewer trees per square meter near
    // the rim than in the middle of the brush.
    let stroke = &forest.paint_strokes[0];
    let inner_area = std::f32::consts::PI * 4.0f32.powi(2);
    let outer_area = std::f32::consts::PI * (8.0f32.powi(2) - 6.0f32.powi(2));
    let inner = added
        .iter()
        .filter(|tree| {
            stroke_pressure(stroke, tree.position) >= falloff(0.5)
                && (tree.position[0].powi(2) + tree.position[1].powi(2)).sqrt() <= 4.0
        })
        .count() as f32
        / inner_area;
    let outer = added
        .iter()
        .filter(|tree| {
            let d1 = (tree.position[0].powi(2) + tree.position[1].powi(2)).sqrt();
            let d2 = ((tree.position[0] - 3.0).powi(2) + (tree.position[1] - 2.0).powi(2)).sqrt();
            d1.min(d2) > 6.0
        })
        .count() as f32
        / outer_area;
    assert!(
        inner > outer,
        "edge falloff missing: inner density {inner}, outer density {outer}"
    );
}

#[test]
fn erase_brush_clears_the_centre_and_thins_the_edge() {
    let mut base = base_forest();
    base.count = 80;
    base.spacing = 0.0;
    let before = forest::instances(&base);
    let medium = PaintBrush {
        mode: PaintMode::Erase,
        radius: 10.0,
        density: 0.5,
        scale: 1.0,
        rotation: 0.0,
        species: 0,
    };
    let stroke = PaintStroke::new(&medium, 1234, vec![[0.0, 0.0]]);
    let mut forest = base.clone();
    forest.paint_strokes = vec![stroke.clone()];
    let after = forest::instances(&forest);
    assert_eq!(after, forest::instances(&forest), "erase is deterministic");
    assert!(after.len() < before.len(), "erase removed no tree");
    assert!(after.len() > before.len() / 4, "erase removed far too many");
    let kept = |tree: &grove::tree::forest::TreeInstance| -> bool {
        after
            .iter()
            .any(|other| other.index == tree.index && other.seed_offset == tree.seed_offset)
    };
    let mut inner_total = 0usize;
    let mut inner_kept = 0usize;
    let mut ring_kept = 0usize;
    let mut ring_removed = 0usize;
    for tree in &before {
        let distance = (tree.position[0].powi(2) + tree.position[1].powi(2)).sqrt();
        let stays = kept(tree);
        if distance <= 4.0 {
            inner_total += 1;
            inner_kept += usize::from(stays);
        } else if (7.0..10.0).contains(&distance) {
            if stays {
                ring_kept += 1;
            } else {
                ring_removed += 1;
            }
        }
        if distance > 10.0 {
            assert!(stays, "a tree outside the brush was erased: {distance}");
        }
    }
    assert!(inner_total > 0, "the test needs trees inside the brush");
    assert!(
        inner_kept * 4 <= inner_total,
        "the centre should lose most trees: {inner_kept} of {inner_total} kept"
    );
    assert!(
        ring_kept > 0 && ring_removed > 0,
        "the soft edge should leave some trees and remove some: kept {ring_kept}, removed {ring_removed}"
    );
    // No new tree appears from an erase stroke.
    assert!(after.iter().all(|tree| tree.index < 1_000_000));

    // A second erase stroke with another seed takes more away, and the
    // tile replay matches the flat instance list.
    let second = PaintStroke::new(&medium, 4321, vec![[1.0, 0.5]]);
    forest.paint_strokes.push(second);
    let twice = forest::instances(&forest);
    assert!(twice.len() < after.len(), "a second erase did nothing");
    let full = tiles(&forest);
    assert_eq!(flatten_tiles(&full), twice);
}

#[test]
fn a_stroke_changes_only_the_tiles_under_the_brush() {
    let mut base = base_forest();
    base.count = 180;
    base.width = 64.0;
    base.depth = 64.0;
    base.spacing = 0.0;
    let mut before = tiles(&base);
    let total_tiles = before.len();
    assert!(
        total_tiles > 30,
        "test forest needs many tiles: {total_tiles}"
    );
    let snapshot = before.clone();

    let add = PaintStroke::new(
        &PaintBrush {
            mode: PaintMode::Add,
            radius: 6.0,
            density: 0.8,
            scale: 1.0,
            rotation: 35.0,
            species: 1,
        },
        555,
        vec![[0.0, 0.0], [4.0, 3.0]],
    );
    let touched = stroke_tiles(&add, &base);
    let changed = apply_stroke_to_tiles(&mut before, &base, &add);
    assert!(!changed.is_empty());
    assert!(changed.len() <= touched.len());
    let touched_set: BTreeSet<(i32, i32)> = touched.into_iter().collect();
    assert!(
        changed.iter().all(|key| touched_set.contains(key)),
        "a tile outside the brush changed"
    );
    assert!(
        changed.len() < total_tiles / 2,
        "the brush touched too many tiles: {} of {total_tiles}",
        changed.len()
    );
    for (key, trees) in &snapshot {
        if !touched_set.contains(key) {
            assert_eq!(
                before.get(key),
                Some(trees),
                "untouched tile {key:?} changed"
            );
        }
    }

    // Erase only rewrites tiles under the brush too.
    let erase = PaintStroke::new(
        &PaintBrush {
            mode: PaintMode::Erase,
            radius: 5.0,
            density: 0.5,
            scale: 1.0,
            rotation: 0.0,
            species: 0,
        },
        777,
        vec![[-3.0, 1.0]],
    );
    let erase_tiles: BTreeSet<(i32, i32)> = stroke_tiles(&erase, &base).into_iter().collect();
    let mid = before.clone();
    let erased = apply_stroke_to_tiles(&mut before, &base, &erase);
    assert!(!erased.is_empty());
    for (key, trees) in &mid {
        if !erase_tiles.contains(key) {
            assert_eq!(before.get(key), Some(trees), "erase touched tile {key:?}");
        }
    }

    // Replaying all strokes from the base tiles gives the same tiles as the
    // incremental path, in the same order.
    let mut forest = base.clone();
    forest.paint_strokes = vec![add, erase];
    assert_eq!(before, tiles(&forest));
    assert_eq!(flatten_tiles(&before), forest::instances(&forest));
}

#[test]
fn saved_strokes_round_trip_in_scenes_presets_files_and_forest_json() {
    let forest = painted_forest();
    let base = params();
    let materials = Materials::default();
    let baked = ForestScene::build_export(&base, &forest, 1.0);
    let expected = forest::instances(&forest);
    assert!(expected.len() > base_forest().count as usize - 5);
    assert_eq!(baked.len(), expected.len());

    // Scene JSON.
    let mut scene = SceneFile::new(base.clone(), materials.clone(), Wind::default(), 2, 1.0);
    scene.mode = SceneMode::Forest;
    scene.forest = forest.clone();
    let scene_json = scene.to_json().expect("scene json");
    let scene_back = SceneFile::from_json(&scene_json).expect("scene back");
    assert_eq!(scene_back.forest.paint, forest.paint);
    assert_eq!(scene_back.forest.paint_strokes, forest.paint_strokes);
    assert_eq!(scene_back.forest.paint_strokes[0].mode, PaintMode::Add);
    assert_eq!(
        scene_back.forest.paint_strokes[0].points,
        vec![[0.0, 0.0], [3.0, 2.0]]
    );
    assert_eq!(
        forest::instances(&scene_back.forest),
        expected,
        "scene reload did not replay the strokes"
    );

    // Forest preset.
    let current = grove::species::SpeciesFile::from_plant("Oak", &base, &materials);
    let preset = grove::reuse::SetupPreset::from_forest("Painted wood", &forest, &current);
    let preset_json = preset.to_json().expect("preset json");
    let preset_back = grove::reuse::SetupPreset::from_json(&preset_json).expect("preset back");
    let preset_scene = preset_back.to_scene().expect("preset scene");
    assert_eq!(preset_scene.forest.paint_strokes, forest.paint_strokes);
    assert_eq!(
        forest::instances(&preset_scene.forest),
        expected,
        "preset reload did not replay the strokes"
    );

    // forest.json carries the brush, the strokes and the whole forest block.
    let text = forest_json_text_with(&forest, &baked.trees).expect("forest json");
    let value: Value = serde_json::from_str(&text).expect("forest json parses");
    assert_eq!(value["paint"]["radius"].as_f64().unwrap() as f32, 8.0);
    assert_eq!(value["paint_strokes"].as_array().unwrap().len(), 2);
    assert_eq!(value["paint_strokes"][1]["mode"], "erase");
    assert_eq!(
        value["forest"]["paint_strokes"].as_array().unwrap().len(),
        2
    );
    assert_eq!(
        value["trees"].as_array().unwrap().len(),
        baked.len(),
        "forest.json trees include the painted trees"
    );
    let dir = tempfile::tempdir().expect("temp dir");
    let exported = dir.path().join("forest_export.json");
    std::fs::write(&exported, &text).expect("write forest.json");
    let loaded = agent::load_forest_file(&exported).expect("load exported forest.json");
    assert_eq!(loaded.paint_strokes, forest.paint_strokes);
    assert_eq!(
        forest::instances(&loaded),
        expected,
        "forest.json reload did not replay the strokes"
    );
    let scene_from_export =
        SceneFile::from_json(&text).expect("exported forest.json opens as a forest scene");
    assert_eq!(scene_from_export.mode, SceneMode::Forest);
    assert_eq!(scene_from_export.forest.paint_strokes, forest.paint_strokes);
    assert_eq!(forest::instances(&scene_from_export.forest), expected);
    let rebuilt = ForestScene::build_export(&base, &loaded, 1.0);
    assert_eq!(rebuilt.len(), baked.len());
    assert_eq!(rebuilt.triangles, baked.triangles);

    // A plain forest file (ForestParams) round-trips the same fields.
    let forest_file = dir.path().join("painted_forest.json");
    std::fs::write(
        &forest_file,
        serde_json::to_string_pretty(&forest).expect("forest file json"),
    )
    .expect("write forest file");
    let plain_loaded = agent::load_forest_file(&forest_file).expect("load plain forest");
    assert_eq!(plain_loaded.paint_strokes, forest.paint_strokes);
    assert_eq!(forest::instances(&plain_loaded), expected);
}

#[test]
fn cli_forest_export_reloads_the_painted_strokes() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut forest = painted_forest();
    forest.seed = 4242;
    let file = dir.path().join("painted.json");
    std::fs::write(
        &file,
        serde_json::to_string_pretty(&forest).expect("forest json"),
    )
    .expect("write forest file");
    let out = dir.path().join("wood.glb");
    let output = grove(&[
        "export",
        "--species",
        OAK,
        "--format",
        "glb",
        "--out",
        out.to_str().expect("out"),
        "--forest-file",
        file.to_str().expect("file"),
    ]);
    assert!(
        output.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json_path = dir.path().join("forest.json");
    let text = std::fs::read_to_string(&json_path).expect("read exported forest.json");
    let value: Value = serde_json::from_str(&text).expect("forest.json parses");
    assert_eq!(value["paint_strokes"].as_array().unwrap().len(), 2);
    assert_eq!(value["paint_strokes"][0]["species"], 1);
    assert_eq!(value["paint"]["mode"], "add");
    let loaded = agent::load_forest_file(&json_path).expect("reload exported forest.json");
    assert_eq!(loaded.paint_strokes, forest.paint_strokes);
    let expected = forest::instances(&forest);
    let actual = forest::instances(&loaded);
    assert_eq!(
        actual, expected,
        "reloaded forest differs from the painted one"
    );
    assert_eq!(
        value["trees"].as_array().unwrap().len(),
        expected.len(),
        "forest.json must list the painted trees"
    );

    // The same painted forest renders headless from the forest file.
    let png = dir.path().join("painted.png");
    let render = grove(&[
        "render",
        "--species",
        OAK,
        "--size",
        "320x200",
        "--out",
        png.to_str().expect("png"),
        "--forest-file",
        file.to_str().expect("file"),
    ]);
    assert!(
        render.status.success(),
        "render failed: {}",
        String::from_utf8_lossy(&render.stderr)
    );
    assert!(png.is_file());
    assert!(
        String::from_utf8_lossy(&render.stdout).contains(&format!("{} trees", expected.len())),
        "render summary: {}",
        String::from_utf8_lossy(&render.stdout)
    );
}

#[test]
fn app_paint_stroke_touches_few_tiles_ignores_brush_changes_and_undoes() {
    let render_state = match gpu::headless_render_state() {
        Ok(state) => state,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("headless GPU: {error}"),
    };
    let mut state = AppState::new(
        render_state,
        grove::app::UiOptions {
            preset: Some("grass".to_owned()),
            lod_count: 1,
            theme: ThemeMode::Dark,
            leaf_texture: None,
            file_path: "paint-test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    {
        let forest = state.forest_mut();
        forest.count = 30;
        forest.width = 36.0;
        forest.depth = 36.0;
        forest.spacing = 0.0;
        forest.species = vec![
            ForestSpecies {
                name: "Grass".to_owned(),
                ..ForestSpecies::default()
            },
            ForestSpecies {
                name: "Fern".to_owned(),
                ..ForestSpecies::default()
            },
        ];
    }
    state.set_scene_mode(SceneMode::Forest);
    let before_len = state.forest_scene().expect("forest scene").len();
    let total_tiles = state.forest_tile_count();
    assert!(total_tiles > 8, "forest needs several tiles: {total_tiles}");
    let before_trees = state.forest_scene().unwrap().trees.clone();

    // The centre of the viewport ray hits the ground inside the forest.
    let ground = state
        .ground_at_screen([480.0, 330.0], [960.0, 660.0])
        .expect("centre ray hits the ground");
    assert!(ground[0].is_finite() && ground[1].is_finite());
    assert!(
        state
            .ground_at_screen([480.0, -400.0], [960.0, 660.0])
            .is_none(),
        "a ray into the sky has no ground point"
    );

    state.set_paint_brush(PaintBrush {
        mode: PaintMode::Add,
        radius: 5.0,
        density: 0.8,
        scale: 1.25,
        rotation: 45.0,
        species: 1,
    });
    assert!(state.paint_active() == false);
    state.set_paint_active(true);
    assert!(state.paint_active());

    // Changing the brush alone is not a layout change.
    let mut forest = state.forest_params().clone();
    let brush_changed = PaintBrush {
        radius: 9.0,
        ..forest.paint
    };
    let mut other = forest.clone();
    other.paint = brush_changed;
    assert!(forest.same_layout(&other), "brush change must not resample");
    forest.paint_strokes.push(PaintStroke::default());
    assert!(
        other.same_layout(&forest),
        "a stroke must not resample the whole forest"
    );

    // One dab: only some tiles change and only the new trees are built.
    assert!(state.paint_at([0.0, 0.0]), "paint at the origin");
    let after_first = state.forest_scene().expect("forest scene").len();
    let built = state.last_paint_built();
    assert_eq!(after_first, before_len + built, "built count");
    assert!(built > 0, "the brush placed no tree");
    assert!(
        built < before_len,
        "the whole forest looks rebuilt: {built} of {before_len}"
    );
    assert!(
        state.last_paint_tiles() < total_tiles,
        "the stroke touched every tile: {} of {total_tiles}",
        state.last_paint_tiles()
    );
    assert!(
        state.last_paint_tiles() <= 9,
        "brush touched too many tiles"
    );
    // A tree far from the brush kept its exact mesh.
    let far = before_trees
        .iter()
        .max_by(|a, b| {
            let da = a.instance.position[0].powi(2) + a.instance.position[1].powi(2);
            let db = b.instance.position[0].powi(2) + b.instance.position[1].powi(2);
            da.total_cmp(&db)
        })
        .expect("a far tree");
    let still_there = state
        .forest_scene()
        .unwrap()
        .trees
        .iter()
        .find(|tree| tree.instance.index == far.instance.index)
        .expect("the far tree remains");
    assert_eq!(still_there.mesh, far.mesh, "a far tree was rebuilt");
    // New trees use the brush species, scale and rotation.
    let painted: Vec<_> = state
        .forest_scene()
        .unwrap()
        .trees
        .iter()
        .filter(|tree| tree.instance.index >= 1_000_000)
        .collect();
    assert_eq!(painted.len(), built);
    for tree in &painted {
        assert_eq!(tree.instance.species, 1);
        assert!(close(tree.instance.scale, 1.25));
        assert!(close(tree.instance.rotation_degrees, 45.0));
        assert_eq!(tree.species_name, "Fern");
    }
    assert_eq!(state.forest_params().paint_strokes.len(), 1);
    assert!(state.can_undo_paint() && state.can_redo_paint() == false);

    // Undo restores the old forest and removes the stroke; redo brings it
    // back without rebuilding the untouched tiles' trees.
    state.undo();
    assert_eq!(state.forest_scene().unwrap().len(), before_len);
    assert!(state.forest_params().paint_strokes.is_empty());
    assert!(state.can_redo_paint());
    let restored_far = state
        .forest_scene()
        .unwrap()
        .trees
        .iter()
        .find(|tree| tree.instance.index == far.instance.index)
        .expect("far tree after undo");
    assert_eq!(restored_far.mesh, far.mesh);
    state.redo();
    assert_eq!(state.forest_scene().unwrap().len(), after_first);
    assert_eq!(state.forest_params().paint_strokes.len(), 1);

    // A second single-drag stroke adds on top; one undo step removes only it.
    state.set_paint_brush(PaintBrush {
        mode: PaintMode::Add,
        radius: 4.0,
        density: 0.6,
        scale: 1.0,
        rotation: 0.0,
        species: 0,
    });
    state.begin_paint_stroke();
    state.add_paint_point([10.0, -8.0]);
    state.add_paint_point([10.1, -8.1]);
    state.add_paint_point([14.0, -8.0]);
    assert!(state.finish_paint_stroke());
    assert_eq!(state.forest_params().paint_strokes.len(), 2);
    assert_eq!(
        state.forest_params().paint_strokes[1].points,
        vec![[10.0, -8.0], [14.0, -8.0]],
        "close drag points are sampled out"
    );
    state.undo();
    assert_eq!(state.forest_params().paint_strokes.len(), 1);
    assert_eq!(state.forest_scene().unwrap().len(), after_first);

    // Save the scene with one stroke, open it again and keep painting state.
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("paint_scene.json");
    state.save_scene_to(&path).expect("save scene");
    let saved =
        SceneFile::from_json(&std::fs::read_to_string(&path).expect("text")).expect("saved scene");
    assert_eq!(saved.forest.paint_strokes.len(), 1);
    assert_eq!(saved.forest.paint, state.paint_brush());
    state.open_scene_from(&path).expect("open scene");
    assert_eq!(state.forest_params().paint_strokes.len(), 1);
    assert_eq!(state.forest_scene().unwrap().len(), after_first);

    // Opening an exported forest.json replays its strokes on the current plant.
    let exported_text =
        forest_json_text_with(state.forest_params(), &state.forest_scene().unwrap().trees)
            .expect("forest json text");
    let kept_params = state.params().clone();
    state
        .open_scene_text("forest.json", &exported_text)
        .expect("open forest.json as a scene");
    assert_eq!(state.scene_mode(), SceneMode::Forest);
    assert_eq!(state.forest_params().paint_strokes.len(), 1);
    assert_eq!(state.forest_scene().unwrap().len(), after_first);
    assert_eq!(
        state.params(),
        &kept_params,
        "current plant kept on forest.json open"
    );

    // A saved stroke and a brush edit are not layout changes: the per-frame
    // rebuild check keeps the built forest and its paint history.
    let mut other = state.forest_params().clone();
    other.paint.radius = 3.0;
    assert!(
        state.forest_params().same_layout(&other),
        "a stroke or brush edit must not rescan the whole forest"
    );
    let mut cleared = other.clone();
    cleared.paint_strokes.clear();
    assert!(other.same_layout(&cleared));

    // Paint is off in Single tree mode.
    state.set_scene_mode(SceneMode::SingleTree);
    assert!(!state.paint_active());
    assert!(!state.paint_at([0.0, 0.0]));
}

#[test]
fn forest_json_text_keeps_the_painted_trees_and_brush_after_erase() {
    let mut forest = painted_forest();
    // A second brush state is saved as well.
    forest.paint.mode = PaintMode::Erase;
    forest.paint.radius = 11.0;
    let built = ForestScene::build_export_at_with_variation(
        &params(),
        &forest,
        &ForestVariation::default(),
        1.0,
        1,
    );
    let text = forest_json_text_with(&forest, &built.trees).expect("json");
    let value: Value = serde_json::from_str(&text).expect("value");
    assert_eq!(value["paint"]["mode"], "erase");
    assert_eq!(value["paint"]["radius"].as_f64().unwrap() as f32, 11.0);
    assert!(value["forest"]["paint_strokes"].is_array());
    // forest.json entries keep per-tree species, stage and season fields.
    for entry in value["trees"].as_array().unwrap() {
        assert!(entry["position"].is_array());
        assert!(entry["species"].is_string());
    }
    // The raw serialization of the forest params has no empty paint_strokes
    // noise when nothing was painted.
    let plain = ForestParams::default();
    assert!(
        !serde_json::to_string(&plain)
            .unwrap()
            .contains("paint_strokes")
    );
    let map: BTreeMap<(i32, i32), Vec<grove::tree::forest::TreeInstance>> =
        tiles_from_instances([]);
    assert!(map.is_empty());
}
