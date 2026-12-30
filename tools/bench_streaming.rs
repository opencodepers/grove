//! Benchmark: a 20,000-tree forest (1,200 m a side, 80 m view distance, a
//! mid-detail 6-branch 3-level tree) under streaming. It measures the index,
//! the first visible-tile build, a small camera pan, a camera jump across the
//! stand and a one-tile paint edit, then prints key=value lines.
//! `bench_streaming export` measures the streaming GLB and forest.json export
//! of a 2,000-tree forest tile by tile.
//!
//! Run with: `cargo run --release --bin bench_streaming [export]`

use glam::Vec3;
use grove::export::forest::{export_forest_glb_streaming, export_forest_json_streaming_with};
use grove::model::{Materials, TreeParams};
use grove::tree::forest::{self, ForestCamera, ForestParams, ForestScene, ForestVariation};
use grove::tree::paint::{PaintBrush, PaintMode, PaintStroke};
use grove::tree::streaming::{Streaming, StreamingForest, TILE_SIZE, tile_bounds};
use std::time::Instant;

fn bench_params() -> TreeParams {
    TreeParams {
        branch_count: 6,
        children_per_split: 2,
        levels: 3,
        leaf_density: 0.45,
        radial_segments: 6,
        segments_per_branch: 3,
        ..TreeParams::default()
    }
}

fn light_params() -> TreeParams {
    TreeParams {
        branch_count: 3,
        children_per_split: 2,
        levels: 2,
        leaf_density: 0.3,
        radial_segments: 4,
        segments_per_branch: 2,
        ..TreeParams::default()
    }
}

fn large_forest(count: u32, width: f32, view_distance: f32) -> ForestParams {
    ForestParams {
        count,
        width,
        depth: width,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 41,
        streaming: Streaming {
            on: true,
            tile_size: TILE_SIZE,
            view_distance,
        },
        ..ForestParams::default()
    }
}

fn interactive() {
    let params = bench_params();
    let materials = Materials::default();
    let variation = ForestVariation::default();
    let forest = large_forest(20_000, 1_200.0, 80.0);

    let started = Instant::now();
    let mut streamer = StreamingForest::new(&forest);
    let index_ms = started.elapsed().as_secs_f64() * 1000.0;
    let total_tiles = streamer.total_tiles();
    let total_trees = streamer.total_trees();

    let near = ForestCamera::new(Vec3::new(0.0, 24.0, 95.0), 55.0, &params, 4);
    let started = Instant::now();
    let step = streamer.update_for_camera(&near, &forest.streaming, 16.0 / 9.0);
    let cull_ms = started.elapsed().as_secs_f64() * 1000.0;
    let resident = streamer.resident().clone();
    let started = Instant::now();
    let mut scene = ForestScene::build_streaming_with_variation_and_materials(
        &params,
        &materials,
        &forest,
        &variation,
        1.0,
        &near,
        &[],
        &resident,
    );
    let build_ms = started.elapsed().as_secs_f64() * 1000.0;
    let built_trees = scene.len();

    // Small camera pan: a few trees enter and leave, the rest keep meshes.
    let pan = ForestCamera::new(Vec3::new(8.0, 24.0, 95.0), 55.0, &params, 4);
    let started = Instant::now();
    let panned = streamer.update_for_camera(&pan, &forest.streaming, 16.0 / 9.0);
    let pan_cull_ms = started.elapsed().as_secs_f64() * 1000.0;
    let started = Instant::now();
    let pan_report = scene.refresh_visible(
        &params,
        &materials,
        &forest,
        Some(&variation),
        1.0,
        &pan,
        Some(streamer.resident()),
    );
    let pan_refresh_ms = started.elapsed().as_secs_f64() * 1000.0;

    // Jump the camera across the stand: new tiles enter, old tiles leave.
    let far = ForestCamera::new(Vec3::new(0.0, 35.0, 330.0), 55.0, &params, 4);
    let started = Instant::now();
    let moved = streamer.update_for_camera(&far, &forest.streaming, 16.0 / 9.0);
    let move_cull_ms = started.elapsed().as_secs_f64() * 1000.0;
    let started = Instant::now();
    let report = scene.refresh_visible(
        &params,
        &materials,
        &forest,
        Some(&variation),
        1.0,
        &far,
        Some(streamer.resident()),
    );
    let move_refresh_ms = started.elapsed().as_secs_f64() * 1000.0;

    // One tiny paint dab in a resident tile, then refresh the scene.
    let key = *streamer.resident().iter().next().unwrap_or(&(0, 0));
    let (min, max) = tile_bounds(key, streamer.tile_size());
    let point = [(min[0] + max[0]) * 0.5, (min[1] + max[1]) * 0.5];
    let brush = PaintBrush {
        mode: PaintMode::Add,
        radius: 3.0,
        density: 0.2,
        scale: 1.0,
        rotation: 0.0,
        species: 0,
    };
    let stroke = PaintStroke::new(&brush, 911, vec![point]);
    let started = Instant::now();
    let touched = streamer.apply_stroke(&forest, &stroke);
    let edit_apply_ms = started.elapsed().as_secs_f64() * 1000.0;
    let mut edited = forest.clone();
    edited.paint_strokes.push(stroke);
    let started = Instant::now();
    let edit_report = scene.refresh_visible(
        &params,
        &materials,
        &edited,
        Some(&variation),
        1.0,
        &far,
        Some(streamer.resident()),
    );
    let edit_refresh_ms = started.elapsed().as_secs_f64() * 1000.0;

    println!("mode=interactive");
    println!("trees={total_trees}");
    println!("tiles={total_tiles}");
    println!("tile_size_m={TILE_SIZE}");
    println!("view_distance_m={}", forest.streaming.view_distance);
    println!("index_ms={index_ms:.1}");
    println!("near_cull_ms={cull_ms:.1}");
    println!("near_visible_tiles={}", step.resident_tiles);
    println!("near_visible_trees={}", step.resident_trees);
    println!("near_build_ms={build_ms:.1}");
    println!("near_built_trees={built_trees}");
    println!("pan_entered={}", panned.entered.len());
    println!("pan_left={}", panned.left.len());
    println!("pan_cull_ms={pan_cull_ms:.1}");
    println!("pan_refresh_ms={pan_refresh_ms:.1}");
    println!("pan_rebuilt_trees={}", pan_report.trees_rebuilt);
    println!("far_entered={}", moved.entered.len());
    println!("far_left={}", moved.left.len());
    println!("far_visible_tiles={}", moved.resident_tiles);
    println!("far_visible_trees={}", moved.resident_trees);
    println!("move_cull_ms={move_cull_ms:.1}");
    println!("move_refresh_ms={move_refresh_ms:.1}");
    println!("move_rebuilt_trees={}", report.trees_rebuilt);
    println!("edit_touched_tiles={}", touched.len());
    println!("edit_apply_ms={edit_apply_ms:.1}");
    println!("edit_refresh_ms={edit_refresh_ms:.1}");
    println!("edit_rebuilt_trees={}", edit_report.trees_rebuilt);
    let _ = forest::instances(&forest);
}

fn export() {
    let params = light_params();
    let materials = Materials::default();
    let forest = large_forest(2_000, 300.0, 250.0);
    let dir = std::env::temp_dir().join("grove-bench-streaming");
    let _ = std::fs::create_dir_all(&dir);
    let glb = dir.join("forest.glb");
    let json = dir.join("forest.json");
    let started = Instant::now();
    let report = export_forest_glb_streaming(&glb, &params, &materials, &forest)
        .expect("streaming glb export");
    let glb_ms = started.elapsed().as_secs_f64() * 1000.0;
    let started = Instant::now();
    let (json_bytes, live) = export_forest_json_streaming_with(&json, &params, &materials, &forest)
        .expect("streaming json export");
    let json_ms = started.elapsed().as_secs_f64() * 1000.0;
    let file_bytes = std::fs::metadata(&glb).map(|m| m.len()).unwrap_or(0);
    println!("mode=export");
    println!("trees={}", report.trees);
    println!("live_json_trees={live}");
    println!("tiles={}", report.tiles);
    println!("peak_trees={}", report.peak_trees);
    println!("glb_bytes={file_bytes}");
    println!("glb_ms={glb_ms:.1}");
    println!("json_bytes={json_bytes}");
    println!("json_ms={json_ms:.1}");
    let _ = std::fs::remove_file(&glb);
    let _ = std::fs::remove_file(&json);
}

fn main() {
    if std::env::args().any(|arg| arg == "export") {
        export();
    } else {
        interactive();
    }
}
