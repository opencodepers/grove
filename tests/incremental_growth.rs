//! Incremental growth updates: age, max age, growth rate, stage, blend and
//! site growth speed update the forest without rebuilding trees whose stored
//! generator output stays the same, and a 500-tree age update of a few trees
//! answers in well under 100 ms.

use grove::model::{Materials, TreeParams};
use grove::tree::forest::{ForestCamera, ForestParams, ForestScene, TreeAction, TreeActionKind};
use std::time::Instant;

fn light_params() -> TreeParams {
    TreeParams {
        branch_count: 2,
        children_per_split: 2,
        levels: 1,
        leaf_density: 0.1,
        radial_segments: 3,
        segments_per_branch: 2,
        ..TreeParams::default()
    }
}

fn large_forest() -> ForestParams {
    ForestParams {
        count: 500,
        width: 110.0,
        depth: 90.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 7,
        ..ForestParams::default()
    }
}

#[test]
fn age_change_of_three_trees_in_a_500_tree_forest_is_under_100_ms() {
    let params = light_params();
    let forest = large_forest();
    let camera = ForestCamera::new(glam::Vec3::new(0.0, 14.0, 78.0), 55.0, &params, 4);
    let mut scene = ForestScene::build(&params, &forest, 1.0, &camera, None);
    assert_eq!(scene.len(), 500);
    let before_build_ms = scene.build_ms;
    let fingerprints: Vec<(u32, Vec<u8>)> = scene
        .trees
        .iter()
        .map(|tree| {
            let mut bytes = Vec::new();
            for value in tree.mesh.bark.positions.iter().flatten() {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            for value in tree.mesh.leaves.positions.iter().flatten() {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            (tree.instance.index, bytes)
        })
        .collect();

    // Only three trees get a new age: seedlings instead of mature trees.
    let keys: Vec<u32> = [3usize, 250, 497]
        .iter()
        .map(|index| scene.trees[*index].instance.index)
        .collect();
    let mut next = forest.clone();
    for key in &keys {
        next.tree_actions.push(TreeAction {
            tree: *key,
            kind: TreeActionKind::Age { age: Some(0.2) },
        });
    }
    // Warm the species list once, then time the real refresh call.
    let started = Instant::now();
    let report = scene.refresh(&params, &Materials::default(), &next, None, 1.0, &camera);
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    eprintln!(
        "incremental growth: full build {before_build_ms:.2} ms (500 trees); refresh with 3 age changes {:.2} ms (refresh.ms {:.2} ms, rebuilt {})",
        elapsed_ms, report.ms, report.trees_rebuilt
    );
    assert_eq!(report.trees_rebuilt, 3, "only the three aged trees rebuild");
    assert_eq!(scene.len(), 500);
    assert!(
        elapsed_ms < 100.0,
        "incremental age update took {:.2} ms, over the 100 ms budget",
        elapsed_ms
    );
    assert!(
        elapsed_ms < before_build_ms,
        "incremental is faster than the full build"
    );

    let mut rebuilt = 0;
    for tree in &scene.trees {
        let old = fingerprints
            .iter()
            .find(|(key, _)| *key == tree.instance.index)
            .expect("key kept");
        if keys.contains(&tree.instance.index) {
            rebuilt += 1;
            assert!(!tree.mesh.bark.positions.is_empty());
            assert_eq!(tree.stage, grove::tree::growth::GrowthStage::Seedling);
            let mut bytes = Vec::new();
            for value in tree.mesh.bark.positions.iter().flatten() {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            for value in tree.mesh.leaves.positions.iter().flatten() {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            assert_ne!(bytes, old.1, "the aged tree grows a new mesh");
        } else {
            let mut bytes = Vec::new();
            for value in tree.mesh.bark.positions.iter().flatten() {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            for value in tree.mesh.leaves.positions.iter().flatten() {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            assert_eq!(bytes, old.1, "untouched trees keep byte-identical meshes");
        }
    }
    assert_eq!(rebuilt, 3);

    // Clearing the ages restores the original trees; the three come back to
    // exactly the bytes of the first build.
    let report = scene.refresh(&params, &Materials::default(), &forest, None, 1.0, &camera);
    assert_eq!(report.trees_rebuilt, 3);
    for tree in &scene.trees {
        let old = fingerprints
            .iter()
            .find(|(key, _)| *key == tree.instance.index)
            .unwrap();
        let mut bytes = Vec::new();
        for value in tree.mesh.bark.positions.iter().flatten() {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for value in tree.mesh.leaves.positions.iter().flatten() {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        assert_eq!(bytes, old.1);
    }
}

#[test]
fn growth_values_that_keep_stage_and_blend_do_not_rebuild_the_meshes() {
    let params = light_params();
    let forest = ForestParams {
        count: 24,
        width: 40.0,
        depth: 40.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 3,
        stage: grove::tree::growth::GrowthStage::Mature,
        stage_blend: 0.25,
        stage_spread: 0.0,
        ..ForestParams::default()
    };
    let camera = ForestCamera::new(glam::Vec3::new(0.0, 12.0, 44.0), 50.0, &params, 4);
    let mut scene = ForestScene::build(&params, &forest, 1.0, &camera, None);
    let before: Vec<Vec<u8>> = scene
        .trees
        .iter()
        .map(|tree| {
            let mut bytes = Vec::new();
            for value in tree.mesh.bark.positions.iter().flatten() {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            bytes
        })
        .collect();

    // Max age and growth rate change, but the stage and blend are pinned and
    // no tree has an age, so every stored generator output is unchanged.
    let mut changed = forest.clone();
    changed.lifespan = 140.0;
    changed.growth_rate = 1.6;
    let report = scene.refresh(&params, &Materials::default(), &changed, None, 1.0, &camera);
    assert_eq!(
        report.trees_rebuilt, 0,
        "max age and growth rate without an age rebuild nothing"
    );
    assert_eq!(report.tiles, 0);
    for (tree, old) in scene.trees.iter().zip(&before) {
        let mut bytes = Vec::new();
        for value in tree.mesh.bark.positions.iter().flatten() {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        assert_eq!(&bytes, old, "stored meshes stay byte-identical");
    }
    assert_eq!(scene.forest.lifespan, 140.0);
}

#[test]
fn stage_spread_and_site_speed_rebuild_only_trees_whose_stage_changes() {
    let params = light_params();
    let forest = ForestParams {
        count: 40,
        width: 48.0,
        depth: 48.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 9,
        stage: grove::tree::growth::GrowthStage::Mature,
        stage_blend: 0.0,
        stage_spread: 0.5,
        ..ForestParams::default()
    };
    let camera = ForestCamera::new(glam::Vec3::new(0.0, 12.0, 50.0), 50.0, &params, 4);
    let mut scene = ForestScene::build(&params, &forest, 1.0, &camera, None);
    let stages_before: Vec<(u32, grove::tree::growth::GrowthStage, f32)> = scene
        .trees
        .iter()
        .map(|tree| (tree.instance.index, tree.stage, tree.stage_blend))
        .collect();

    // Raise the stage one step: only trees whose blended stage actually
    // changes rebuild.
    let mut next = forest.clone();
    next.stage = grove::tree::growth::GrowthStage::Old;
    let report = scene.refresh(&params, &Materials::default(), &next, None, 1.0, &camera);
    assert!(
        report.trees_rebuilt > 0 && report.trees_rebuilt < scene.len(),
        "stage spread means only some trees change stage: {} of {}",
        report.trees_rebuilt,
        scene.len()
    );
    let mut changed = 0;
    for tree in &scene.trees {
        let (_, stage, blend) = stages_before
            .iter()
            .find(|(key, _, _)| *key == tree.instance.index)
            .unwrap();
        if tree.stage != *stage || (tree.stage_blend - blend).abs() > 1e-5 {
            changed += 1;
        }
    }
    assert_eq!(
        report.trees_rebuilt, changed,
        "rebuilt count equals the trees whose resolved stage or blend changed"
    );

    // Environmental site speed (temperature, snow) folds into the adaptive
    // age curve when a tree has an age, and stays a readout when the stage is
    // fixed. With a fixed stage every mesh stays exactly as it was.
    let mut warm_forest = forest.clone();
    warm_forest.environment = grove::tree::environment::Environment {
        on: true,
        temperature: 15.0,
        ..Default::default()
    };
    let mut speed_scene = ForestScene::build(&params, &warm_forest, 1.0, &camera, None);
    let before_bytes: Vec<(u32, Vec<u8>)> = speed_scene
        .trees
        .iter()
        .map(|tree| {
            let mut bytes = Vec::new();
            for value in tree.mesh.leaves.positions.iter().flatten() {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            (tree.instance.index, bytes)
        })
        .collect();
    let mut cold = warm_forest.clone();
    cold.environment.temperature = -25.0;
    let report = speed_scene.refresh(&params, &Materials::default(), &cold, None, 1.0, &camera);
    assert_eq!(
        report.trees_rebuilt, 0,
        "temperature changes site speed but not the fixed stage, so nothing rebuilds"
    );
    assert!(speed_scene.trees.iter().all(|tree| tree.growth_speed < 1.0));
    assert!(
        speed_scene.forest.environment.temperature == -25.0,
        "the environment value is kept"
    );
    for tree in &speed_scene.trees {
        let (_, old) = before_bytes
            .iter()
            .find(|(key, _)| *key == tree.instance.index)
            .unwrap();
        let mut bytes = Vec::new();
        for value in tree.mesh.leaves.positions.iter().flatten() {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        assert_eq!(&bytes, old, "nothing rebuilt means identical meshes");
    }
}
