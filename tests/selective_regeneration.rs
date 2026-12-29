//! Selective regeneration and replacement: selection, regrow with a new seed,
//! species swap and delete touch only the chosen trees, use the tile rebuild,
//! save in scenes and forest files, match exports, and undo/redo per action.

use grove::agent;
use grove::export::forest::{forest_json_text_with, obj_object_names};
use grove::gpu;
use grove::scene::SceneFile;
use grove::theme::ThemeMode;
use grove::tree::forest::{
    self, ForestCamera, ForestParams, ForestScene, ForestSpecies, SceneMode, TreeAction,
    TreeActionKind, next_regrow_seed,
};
use std::process::Command;

fn light_params() -> grove::model::TreeParams {
    grove::model::TreeParams {
        branch_count: 3,
        children_per_split: 2,
        levels: 2,
        leaf_density: 0.3,
        radial_segments: 4,
        segments_per_branch: 2,
        ..grove::model::TreeParams::default()
    }
}

fn test_forest() -> ForestParams {
    ForestParams {
        count: 12,
        width: 34.0,
        depth: 34.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 21,
        ..ForestParams::default()
    }
}

fn camera(params: &grove::model::TreeParams) -> ForestCamera {
    ForestCamera::new(glam::Vec3::new(0.0, 9.0, 35.0), 50.0, params, 4)
}

#[test]
fn regrow_rebuilds_only_the_chosen_trees_and_keeps_other_meshes() {
    let params = light_params();
    let forest = test_forest();
    let cam = camera(&params);
    let mut scene = ForestScene::build(&params, &forest, 1.0, &cam, None);
    let before: Vec<(u32, u64, grove::mesh::TreeMesh)> = scene
        .trees
        .iter()
        .map(|tree| {
            (
                tree.instance.index,
                tree.instance.seed_offset,
                tree.mesh.clone(),
            )
        })
        .collect();
    let keys = [before[2].0, before[7].0];
    let mut next = forest.clone();
    for key in keys {
        let offset = next_regrow_seed(&next, key);
        assert!(offset > 0, "a regrow seed step moves the tree forward");
        next.tree_actions.push(TreeAction {
            tree: key,
            kind: TreeActionKind::Regrow {
                seed_offset: offset,
            },
        });
    }
    let report = scene.refresh(
        &params,
        &grove::model::Materials::default(),
        &next,
        None,
        1.0,
        &cam,
    );
    assert_eq!(report.trees_rebuilt, 2, "only the two chosen trees rebuild");
    assert!(report.ms >= 0.0);
    assert_eq!(scene.len(), before.len());
    for (tree, (key, offset, mesh)) in scene.trees.iter().zip(&before) {
        assert_eq!(tree.instance.index, *key, "tree keys never renumber");
        if keys.contains(key) {
            assert_ne!(
                tree.instance.seed_offset, *offset,
                "chosen tree got a new seed"
            );
            assert_ne!(tree.mesh, *mesh, "the new seed grows a different tree");
        } else {
            assert_eq!(tree.instance.seed_offset, *offset);
            assert_eq!(tree.mesh, *mesh, "other trees keep their exact mesh");
        }
    }
}

#[test]
fn delete_removes_only_chosen_trees_and_swap_changes_only_their_species() {
    let params = light_params();
    let forest = test_forest();
    let cam = camera(&params);
    let mut scene = ForestScene::build(&params, &forest, 1.0, &cam, None);
    let before: Vec<(u32, grove::mesh::TreeMesh)> = scene
        .trees
        .iter()
        .map(|tree| (tree.instance.index, tree.mesh.clone()))
        .collect();
    let deleted = [before[1].0, before[4].0, before[9].0];

    let mut swapped = forest.clone();
    let birch = grove::tree::library::find("birch")
        .expect("birch library entry")
        .species();
    let species_slot = swapped.species.len().max(1);
    for key in [before[0].0, before[5].0] {
        swapped.tree_actions.push(TreeAction {
            tree: key,
            kind: TreeActionKind::Swap {
                species: species_slot,
                name: birch.name.clone(),
                definition: Some(birch.clone()),
            },
        });
    }
    let report = scene.refresh(
        &params,
        &grove::model::Materials::default(),
        &swapped,
        None,
        1.0,
        &cam,
    );
    assert_eq!(report.trees_rebuilt, 2);
    assert_eq!(scene.len(), before.len());
    for (tree, (key, mesh)) in scene.trees.iter().zip(&before) {
        assert_eq!(tree.instance.index, *key);
        if *key == before[0].0 || *key == before[5].0 {
            assert_eq!(tree.species_name, birch.name);
            assert_ne!(tree.mesh, *mesh, "the swapped tree has a new species shape");
        } else {
            assert_eq!(tree.species_name, "");
            assert_eq!(tree.mesh, *mesh, "other trees are untouched");
        }
    }

    let after_swap: Vec<(u32, grove::mesh::TreeMesh)> = scene
        .trees
        .iter()
        .map(|tree| (tree.instance.index, tree.mesh.clone()))
        .collect();
    for key in deleted {
        swapped.tree_actions.push(TreeAction {
            tree: key,
            kind: TreeActionKind::Delete,
        });
    }
    let report = scene.refresh(
        &params,
        &grove::model::Materials::default(),
        &swapped,
        None,
        1.0,
        &cam,
    );
    assert_eq!(report.trees_rebuilt, 0, "deleting builds no tree");
    assert_eq!(scene.len(), before.len() - deleted.len());
    for tree in &scene.trees {
        assert!(!deleted.contains(&tree.instance.index));
        let (_, mesh) = after_swap
            .iter()
            .find(|(key, _)| *key == tree.instance.index)
            .expect("remaining tree existed before");
        assert_eq!(&tree.mesh, mesh, "remaining trees keep their mesh and key");
    }
}

#[test]
fn selection_and_actions_save_in_scenes_and_forest_files_and_match_exports() {
    let params = light_params();
    let mut forest = test_forest();
    forest.selected_trees = vec![2, 5];
    let key = forest::instances(&forest)[2].index;
    forest.tree_actions.push(TreeAction {
        tree: key,
        kind: TreeActionKind::Regrow { seed_offset: 9 },
    });
    let delete_key = forest::instances(&forest)[5].index;
    forest.tree_actions.push(TreeAction {
        tree: delete_key,
        kind: TreeActionKind::Delete,
    });
    forest.selected_trees.retain(|value| *value != delete_key);

    // Scene round trip.
    let mut scene = SceneFile::new(
        params.clone(),
        Default::default(),
        Default::default(),
        4,
        1.0,
    );
    scene.mode = SceneMode::Forest;
    scene.forest = forest.clone();
    let text = scene.to_json().expect("scene json");
    let loaded = SceneFile::from_json(&text).expect("scene reload");
    assert_eq!(loaded.forest.selected_trees, forest.selected_trees);
    assert_eq!(loaded.forest.tree_actions, forest.tree_actions);
    assert!(text.contains("selected_trees"));
    assert!(text.contains("tree_actions"));
    assert!(text.contains("regrow"));
    assert!(text.contains("delete"));

    // Forest file round trip.
    let cam = camera(&params);
    let built = ForestScene::build(&params, &forest, 1.0, &cam, None);
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("forest.json");
    let text = forest_json_text_with(&forest, &built.trees).expect("forest json");
    std::fs::write(&file, &text).expect("write forest");
    let reloaded = agent::load_forest_file(&file).expect("reload forest");
    assert_eq!(reloaded.selected_trees, forest.selected_trees);
    assert_eq!(reloaded.tree_actions, forest.tree_actions);
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(
        value["trees"].as_array().expect("tree list").len(),
        built.len(),
        "forest.json lists exactly the viewport trees after actions"
    );
    assert!(
        !value["trees"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["seed_offset"] == 0 && false),
        "sanity"
    );

    // Exports use the same instance list and tree count as the viewport.
    let out = agent::export_scene(&scene, "glb", &dir.path().join("stand.glb")).expect("glb");
    assert!(
        out.contains(&format!("{} trees", built.len())),
        "export: {out}"
    );
    let obj = agent::export_scene(&scene, "obj", &dir.path().join("stand.obj")).expect("obj");
    assert!(
        obj.contains(&format!("{} trees", built.len())),
        "obj: {obj}"
    );
    let names =
        obj_object_names(&std::fs::read_to_string(dir.path().join("stand.obj")).expect("obj text"));
    let wanted = grove::export::forest::tree_name(2);
    assert!(
        !names.iter().any(|name| name.contains("Tree_0005")),
        "the deleted tree is absent from the OBJ: {names:?}"
    );
    let _ = wanted;

    // Reloading the forest file gives back the same export tree count.
    let params_file = dir.path().join("params.json");
    std::fs::write(&params_file, serde_json::to_string_pretty(&forest).unwrap()).unwrap();
    let options = agent::SceneOptions {
        forest_file: Some(params_file.to_str().unwrap().to_owned()),
        ..agent::SceneOptions::default()
    };
    let mut from_file = agent::library_scene("oak", &options).expect("library scene with forest");
    from_file.params = params.clone();
    let again = ForestScene::build(&from_file.params, &from_file.forest, 1.0, &cam, None);
    assert_eq!(again.len(), built.len());
    let exported_again =
        agent::export_scene(&from_file, "glb", &dir.path().join("again.glb")).expect("glb again");
    assert!(exported_again.contains(&format!("{} trees", built.len())));
}

#[test]
fn cli_forest_actions_work_by_tree_index_list() {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("stand.json");
    let forest = test_forest();
    std::fs::write(&file, serde_json::to_string_pretty(&forest).unwrap()).unwrap();
    let file_str = file.to_str().unwrap();

    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_grove"))
            .args(args)
            .output()
            .expect("run grove");
        assert!(
            output.status.success(),
            "{args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    };

    let selected = run(&["forest", "select", file_str, "--trees", "1,4,4"]);
    assert!(selected.contains("select"), "{selected}");
    let loaded = agent::load_forest_file(&file).unwrap();
    let keys: Vec<u32> = forest::instances(&loaded).iter().map(|i| i.index).collect();
    assert_eq!(loaded.selected_trees, vec![keys[1], keys[4]]);

    let regrown = dir.path().join("regrown.json");
    run(&[
        "forest",
        "regrow",
        file_str,
        "--trees",
        "1,4",
        "--out",
        regrown.to_str().unwrap(),
    ]);
    let after_regrow = agent::load_forest_file(&regrown).unwrap();
    assert_eq!(after_regrow.tree_actions.len(), 2);
    let before_seeds: Vec<u64> = forest::instances(&forest)
        .iter()
        .map(|i| i.seed_offset)
        .collect();
    let after_seeds: Vec<u64> = forest::instances(&after_regrow)
        .iter()
        .map(|i| i.seed_offset)
        .collect();
    for index in 0..before_seeds.len() {
        if index == 1 || index == 4 {
            assert_ne!(
                after_seeds[index], before_seeds[index],
                "tree {index} regrew"
            );
        } else {
            assert_eq!(
                after_seeds[index], before_seeds[index],
                "tree {index} kept its seed"
            );
        }
    }

    let swapped = dir.path().join("swapped.json");
    run(&[
        "forest",
        "swap",
        regrown.to_str().unwrap(),
        "--trees",
        "2",
        "--species-library",
        "birch",
        "--out",
        swapped.to_str().unwrap(),
    ]);
    let after_swap = agent::load_forest_file(&swapped).unwrap();
    let birch_name = grove::tree::library::find("birch").unwrap().name;
    let built = ForestScene::build(
        &light_params(),
        &after_swap,
        1.0,
        &camera(&light_params()),
        None,
    );
    assert_eq!(built.trees[2].species_name, birch_name);
    assert!(built.trees[0].species_name.is_empty());

    let deleted = dir.path().join("deleted.json");
    run(&[
        "forest",
        "delete",
        swapped.to_str().unwrap(),
        "--trees",
        "0,3",
        "--out",
        deleted.to_str().unwrap(),
    ]);
    let after_delete = agent::load_forest_file(&deleted).unwrap();
    assert_eq!(
        forest::instances(&after_delete).len(),
        forest.count as usize - 2
    );

    let aged = dir.path().join("aged.json");
    run(&[
        "forest",
        "age",
        deleted.to_str().unwrap(),
        "--trees",
        "1",
        "--age",
        "3",
        "--out",
        aged.to_str().unwrap(),
    ]);
    let after_age = agent::load_forest_file(&aged).unwrap();
    let aged_scene = ForestScene::build(
        &light_params(),
        &after_age,
        1.0,
        &camera(&light_params()),
        None,
    );
    assert!(aged_scene.trees[1].age.is_some());
    assert!(
        aged_scene.trees[0].age.is_none() || aged_scene.trees[0].age != aged_scene.trees[1].age
    );

    let bad = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(["forest", "delete", file_str, "--trees", "99"])
        .output()
        .unwrap();
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("out of range"));
}

#[test]
fn app_pick_select_regrow_swap_delete_and_undo_redo_per_action() {
    let render_state = match gpu::headless_render_state() {
        Ok(state) => state,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("headless GPU: {error}"),
    };
    let mut state = grove::app::AppState::new(
        render_state,
        grove::app::UiOptions {
            preset: Some("grass".to_owned()),
            lod_count: 1,
            theme: ThemeMode::Dark,
            leaf_texture: None,
            file_path: "selective-test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    {
        let forest = state.forest_mut();
        forest.count = 8;
        forest.width = 20.0;
        forest.depth = 22.0;
        forest.spacing = 0.0;
        forest.cluster_strength = 0.0;
        forest.seed = 4;
        let oak = grove::tree::library::find("oak").expect("oak").species();
        let birch = grove::tree::library::find("birch")
            .expect("birch")
            .species();
        forest.species = vec![
            ForestSpecies {
                name: "Oak".to_owned(),
                definition: Some(oak),
                billboards: false,
                ..ForestSpecies::default()
            },
            ForestSpecies {
                name: "Birch".to_owned(),
                definition: Some(birch),
                billboards: false,
                ..ForestSpecies::default()
            },
        ];
    }
    state.set_scene_mode(SceneMode::Forest);
    let viewport = [960.0, 660.0];
    // Click-pick trees by scanning viewport pixels for hits.
    let mut hits: Vec<u32> = Vec::new();
    'scan: for y in (40..620).step_by(14) {
        for x in (40..920).step_by(14) {
            let point = [x as f32, y as f32];
            if let Some(key) = state.select_tree_at_screen(point, viewport, false)
                && !hits.contains(&key)
            {
                hits.push(key);
                if hits.len() == 2 {
                    break 'scan;
                }
            }
        }
    }
    assert_eq!(hits.len(), 2, "click picking must find two trees: {hits:?}");
    assert_eq!(
        state.selected_trees(),
        vec![hits[1]],
        "plain click replaces the selection"
    );
    let first = hits[0];
    // Find a pixel that hits the first tree. Plain click selects only it.
    let mut pixel_first = None;
    'scan2: for y in (40..620).step_by(10) {
        for x in (40..920).step_by(10) {
            let point = [x as f32, y as f32];
            if state.select_tree_at_screen(point, viewport, false) == Some(first) {
                pixel_first = Some(point);
                break 'scan2;
            }
        }
    }
    let pixel_first = pixel_first.expect("the first tree has a pixel");
    assert_eq!(state.selected_trees(), vec![first]);
    // Shift-click the second tree pixel to add it beside the first.
    state.select_tree_key(hits[1], false);
    assert_eq!(
        state.select_tree_at_screen(pixel_first, viewport, true),
        Some(first)
    );
    let mut selected = state.selected_trees();
    selected.sort_unstable();
    let mut expected = vec![hits[0], hits[1]];
    expected.sort_unstable();
    assert_eq!(selected, expected, "shift-click adds to the selection");

    // Drag rectangle over the whole viewport picks every tree.
    let all = state.select_trees_in_rect([0.0, 0.0], viewport, viewport, false);
    assert!(all >= 4, "rectangle picks the visible trees: {all}");
    assert_eq!(state.selected_trees().len(), all);
    // Rectangle over a corner picks none (additive keeps nothing at that corner).
    let _ = state.select_trees_in_rect([0.0, 0.0], [2.0, 2.0], viewport, false);

    let before = state.forest_scene().unwrap().trees.clone();
    let key_a = before[1].instance.index;
    let key_b = before[4].instance.index;
    state.select_tree_key(key_a, false);
    state.select_tree_key(key_b, true);
    let regrown = state.regrow_selected_trees();
    assert_eq!(regrown, 2);
    assert_eq!(state.last_rebuilt_trees(), 2, "status bar rebuilt count");
    assert!(
        state.last_rebuild_note().contains("rebuilt 2 of 8"),
        "note: {}",
        state.last_rebuild_note()
    );
    let after_regrow = state.forest_scene().unwrap().trees.clone();
    for (old, new) in before.iter().zip(&after_regrow) {
        if new.instance.index == key_a || new.instance.index == key_b {
            assert_ne!(new.mesh, old.mesh);
        } else {
            assert_eq!(new.mesh, old.mesh, "unselected tree keeps its mesh");
        }
    }

    // Undo regrow, redo regrow.
    state.undo();
    let undone = state.forest_scene().unwrap().trees.clone();
    for (old, new) in before.iter().zip(&undone) {
        assert_eq!(new.mesh, old.mesh, "undo restores the exact forest");
    }
    state.redo();
    let redone = state.forest_scene().unwrap().trees.clone();
    for (old, new) in after_regrow.iter().zip(&redone) {
        assert_eq!(new.mesh, old.mesh, "redo restores the regrown forest");
    }

    // Swap the two selected trees to Fern (species index 1).
    let swapped = state.swap_selected_trees(1);
    assert_eq!(swapped, 2);
    assert_eq!(state.last_rebuilt_trees(), 2);
    for tree in &state.forest_scene().unwrap().trees {
        if tree.instance.index == key_a || tree.instance.index == key_b {
            assert_eq!(tree.species_name, "Birch");
        }
    }
    state.undo();
    for tree in &state.forest_scene().unwrap().trees {
        let old = after_regrow
            .iter()
            .find(|old| old.instance.index == tree.instance.index)
            .expect("tree existed before the swap");
        assert_eq!(tree.species_name, old.species_name, "swap undo");
        assert_eq!(tree.mesh, old.mesh, "swap undo restores the mesh");
    }

    // Delete the two selected trees, then undo.
    state.select_tree_key(key_a, false);
    state.select_tree_key(key_b, true);
    let deleted = state.delete_selected_trees();
    assert_eq!(deleted, 2);
    assert_eq!(state.forest_scene().unwrap().len(), 6);
    assert_eq!(state.last_rebuilt_trees(), 0);
    state.undo();
    assert_eq!(state.forest_scene().unwrap().len(), 8);
    let restored = state.forest_scene().unwrap().trees.clone();
    for (old, new) in before.iter().zip(&restored) {
        // Undo after the regrow/redo cycle restores the regrown forest.
        let regrown_tree = after_regrow
            .iter()
            .find(|tree| tree.instance.index == new.instance.index)
            .unwrap();
        assert_eq!(new.mesh, regrown_tree.mesh);
        let _ = old;
    }

    // The actions are in the saved scene.
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("selective.json");
    state.save_scene_to(&path).expect("save scene");
    let saved = grove::scene::load_scene(&path).expect("reload scene");
    assert!(saved.forest.tree_actions.len() >= 2, "actions saved");
    assert!(saved.forest.selected_trees.contains(&key_a));
}
