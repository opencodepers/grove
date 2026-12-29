//! Benchmark incremental forest growth updates against a full rebuild.
//! Run with `cargo run --release --bin bench_incremental`.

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

fn aged_forest(keys: &[u32], age: f32) -> ForestParams {
    let mut forest = large_forest();
    for key in keys {
        forest.tree_actions.push(TreeAction {
            tree: *key,
            kind: TreeActionKind::Age { age: Some(age) },
        });
    }
    forest
}

fn main() {
    let params = light_params();
    let forest = large_forest();
    let camera = ForestCamera::new(glam::Vec3::new(0.0, 14.0, 78.0), 55.0, &params, 4);
    let materials = Materials::default();

    let mut scene = ForestScene::build(&params, &forest, 1.0, &camera, None);
    let keys: Vec<u32> = [3usize, 250, 497]
        .iter()
        .map(|index| scene.trees[*index].instance.index)
        .collect();
    let three = aged_forest(&keys, 0.2);
    println!("forest: {} trees, light oak LOD0 mesh", scene.len());
    println!("full build: {:.2} ms", scene.build_ms);

    // Warm the generator and species cache once, then time the real refresh.
    let _ = scene.refresh(&params, &materials, &forest, None, 1.0, &camera);
    let started = Instant::now();
    let report = scene.refresh(&params, &materials, &three, None, 1.0, &camera);
    let three_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!(
        "incremental age, 3 of 500 changed: {:.2} ms wall, {:.2} ms reported, {} rebuilt",
        three_ms, report.ms, report.trees_rebuilt
    );

    let started = Instant::now();
    let full_three = ForestScene::build(&params, &three, 1.0, &camera, None);
    let full_three_ms = started.elapsed().as_secs_f64() * 1000.0;
    let _ = full_three;
    println!(
        "full rebuild for the same 3 changed trees: {:.2} ms",
        full_three_ms
    );

    let every: Vec<u32> = scene.trees.iter().map(|tree| tree.instance.index).collect();
    let all = aged_forest(&every, 0.2);
    let mut all_scene = ForestScene::build(&params, &forest, 1.0, &camera, None);
    let _ = all_scene.refresh(&params, &materials, &forest, None, 1.0, &camera);
    let started = Instant::now();
    let report = all_scene.refresh(&params, &materials, &all, None, 1.0, &camera);
    let all_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!(
        "incremental age, all 500 changed: {:.2} ms wall, {} rebuilt",
        all_ms, report.trees_rebuilt
    );
    let started = Instant::now();
    let full_all = ForestScene::build(&params, &all, 1.0, &camera, None);
    let full_all_ms = started.elapsed().as_secs_f64() * 1000.0;
    let _ = full_all;
    println!("full rebuild with all 500 changed: {:.2} ms", full_all_ms);

    // Pure site growth speed: fixed stage, so the mesh does not change.
    let mut warm_forest = forest.clone();
    warm_forest.environment = grove::tree::environment::Environment {
        on: true,
        temperature: 15.0,
        ..Default::default()
    };
    let mut speed_scene = ForestScene::build(&params, &warm_forest, 1.0, &camera, None);
    let mut cold = warm_forest.clone();
    cold.environment.temperature = -25.0;
    let started = Instant::now();
    let report = speed_scene.refresh(&params, &materials, &cold, None, 1.0, &camera);
    let speed_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!(
        "site growth speed (temperature 15 to -25 C), fixed stage: {:.2} ms wall, {} rebuilt",
        speed_ms, report.trees_rebuilt
    );
}
