//! Development tool: time the forest cook at three tree counts.
//!
//! The cook is `ForestScene::build`: it places every tree, picks its level from
//! the camera distance and builds that level. The billboard is baked once,
//! before the timer, because the app bakes it only when the tree changes.
//!
//! Each count runs three times. The tool prints every run and the median, with
//! the level counts, so a slow count has its cause next to the number.
//!
//! Run with: `cargo run --release --bin bench_forest`

use glam::Vec3;
use grove::billboard;
use grove::generator;
use grove::model::{Materials, TreeParams, Wind};
use grove::tree::forest::{ForestCamera, ForestParams, ForestScene};
use std::time::Instant;

/// The wide camera the render tool uses, so the numbers match that shot.
const EYE: Vec3 = Vec3::new(10.0, 22.0, 74.0);
const FOV: f32 = 40.0;

fn main() -> Result<(), String> {
    let params = TreeParams::default();
    let materials = Materials::default();
    let base = generator::generate_level(&params, 0, 1.0);
    let billboard = billboard::bake(&base, &materials)?;
    println!(
        "forest cook, eye {:.0} {:.0} {:.0}, fov {FOV}, billboard {}x{} px",
        EYE.x,
        EYE.y,
        EYE.z,
        billboard.texture_size().0,
        billboard.texture_size().1
    );

    for count in [50u32, 200, 500] {
        let forest = ForestParams {
            count,
            ..ForestParams::default()
        };
        let camera = ForestCamera::new(EYE, FOV, &params, 4);
        let mut runs = Vec::new();
        let mut triangles = 0;
        let mut levels = [0usize; 5];
        for _ in 0..3 {
            let started = Instant::now();
            let scene = ForestScene::build(&params, &forest, 1.0, &camera, Some(&billboard));
            runs.push(started.elapsed().as_secs_f64() * 1000.0);
            triangles = scene.triangles;
            for (level, slot) in levels.iter_mut().enumerate().take(4) {
                *slot = scene.counts.level(level);
            }
            levels[4] = scene.counts.billboards;
        }
        let mut sorted = runs.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        println!(
            "{count:>3} trees: median {:>7.0} ms  runs {:.0} {:.0} {:.0}  {} tris  LOD0 {} LOD1 {} LOD2 {} LOD3 {} billboards {}",
            sorted[1],
            runs[0],
            runs[1],
            runs[2],
            triangles,
            levels[0],
            levels[1],
            levels[2],
            levels[3],
            levels[4]
        );
    }

    // What a frame costs after the cook, at the largest count. The pose moves
    // every tree, and the compose copies it into the viewport mesh.
    let forest = ForestParams {
        count: 500,
        ..ForestParams::default()
    };
    let camera = ForestCamera::new(EYE, FOV, &params, 4);
    let mut scene = ForestScene::build(&params, &forest, 1.0, &camera, Some(&billboard));
    let wind = Wind::default();
    let mut out = grove::mesh::TreeMesh::default();
    let mut cards = grove::mesh::TreeMesh::default();
    let mut pose_runs = Vec::new();
    for _ in 0..3 {
        let started = Instant::now();
        scene.pose(&wind, 0.4);
        scene.compose_posed(&mut out);
        scene.compose_cards(&mut cards);
        pose_runs.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let mut sorted = pose_runs.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    println!(
        "500 trees, one wind frame: median {:.0} ms  runs {:.0} {:.0} {:.0}",
        sorted[1], pose_runs[0], pose_runs[1], pose_runs[2]
    );

    // Instanced drawing: one group per species and LOD, one instance buffer
    // per group, and the per-frame wind is one uniform write.
    let report = scene.perf_report(EYE);
    println!(
        "500 trees instanced: {} groups, {} draw calls vs {} one-per-tree ({:.1}x fewer), instance data {} bytes",
        report.groups,
        report.draw_calls,
        report.draw_calls_one_per_tree,
        report.saved_factor(),
        report.instance_bytes
    );
    let mut group_runs = Vec::new();
    for _ in 0..3 {
        let started = Instant::now();
        let groups = scene.instance_groups(EYE);
        std::hint::black_box(groups);
        group_runs.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    let mut sorted = group_runs.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    println!(
        "500 trees, build instance groups after an edit: median {:.2} ms  runs {:.2} {:.2} {:.2}",
        sorted[1], group_runs[0], group_runs[1], group_runs[2]
    );
    // The per-frame wind work after instancing: clamp the settings and fill
    // the 48-byte uniform the vertex shader reads.
    let mut uniform_runs = Vec::new();
    for _ in 0..400 {
        let started = Instant::now();
        let w = wind.clamped();
        let direction = w.direction();
        let bytes = [
            direction.x,
            direction.z,
            w.strength,
            w.trunk,
            w.gust_amount,
            w.flutter,
            w.gust_strength,
            w.gust_length,
            w.gust_speed,
            0.4,
            w.speed,
            w.gust_scale,
        ];
        std::hint::black_box(bytes);
        uniform_runs.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    uniform_runs.sort_by(|a, b| a.total_cmp(b));
    println!(
        "500 trees, wind frame after instancing (uniform only): median {:.4} ms",
        uniform_runs[uniform_runs.len() / 2]
    );

    // Incremental regeneration: rebuild only the trees in some 8 m tiles,
    // and build only the new trees of one paint stroke.
    let tiles: std::collections::BTreeSet<(i32, i32)> = grove::tree::paint::tiles(&forest)
        .into_keys()
        .filter(|(x, _)| *x >= 0)
        .collect();
    let all_tiles = grove::tree::paint::tiles(&forest).len();
    let started = Instant::now();
    let tile_report = scene.rebuild_tiles(
        &params, &materials, &forest, None, 1.0, &camera, &tiles, None,
    );
    let tile_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!(
        "500 trees, rebuild {} of {} tiles: {} trees rebuilt in {:.0} ms (full cook above)",
        tile_report.tiles, all_tiles, tile_report.trees_rebuilt, tile_ms
    );

    let mut stroked = forest.clone();
    let stroke = grove::tree::paint::PaintStroke::new(
        &grove::tree::paint::PaintBrush {
            mode: grove::tree::paint::PaintMode::Add,
            radius: 5.0,
            density: 0.3,
            species: 0,
            ..Default::default()
        },
        77,
        vec![[0.0, 0.0]],
    );
    stroked.paint_strokes.push(stroke);
    let instances =
        grove::tree::paint::apply_strokes(&stroked, grove::tree::forest::instances(&forest));
    let started = Instant::now();
    let built =
        scene.update_instances(&params, &materials, &stroked, None, 1.0, &camera, instances);
    let paint_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!(
        "500 trees, one paint stroke: {built} new trees built in {:.1} ms, the rest kept",
        paint_ms
    );

    // LOD crossfade cost: the same 500 trees with the band on (0.12, the
    // default) and the old hard switch (0.0). Sweep the camera in from the
    // wide view and keep the camera where the most trees are inside a band;
    // then build both settings from the far view to that camera (the same
    // hysteresis history a real camera move makes) and compare groups, draw
    // calls, instance bytes and the per-frame CPU plan time.
    let inside = |scene: &ForestScene, eye: Vec3| -> usize {
        scene
            .group_plan(eye)
            .iter()
            .filter(|group| group.species != usize::MAX)
            .map(|group| group.fades.iter().filter(|fade| **fade < 0.0).count())
            .sum()
    };
    // A smaller stand keeps the band sweep quick: the cost per tree in a band
    // (bytes, plan time) and the draw-call count are the numbers that matter.
    let with_fade = |fade: f32| ForestParams {
        count: 120,
        lod_fade: fade,
        ..ForestParams::default()
    };
    let far_eye = EYE;
    let far_camera = ForestCamera::new(far_eye, FOV, &params, 4);
    let mut sweep_scene = ForestScene::build(
        &params,
        &with_fade(grove::tree::forest::LOD_FADE_MAX),
        1.0,
        &far_camera,
        Some(&billboard),
    );
    let mut best = (0.0f32, 0usize, far_eye);
    let mut z = 72.0f32;
    while z > 8.0 {
        let eye = Vec3::new(EYE.x, EYE.y, z);
        let camera = ForestCamera::new(eye, FOV, &params, 4);
        sweep_scene.relevel(&camera);
        let count = inside(&sweep_scene, eye);
        if count > best.1 {
            best = (z, count, eye);
        }
        z -= 0.5;
    }
    let (best_z, best_inside, _) = best;
    let band_eye = Vec3::new(EYE.x, EYE.y, best_z);
    let band_camera = ForestCamera::new(band_eye, FOV, &params, 4);
    let mut fade_scene = ForestScene::build(
        &params,
        &with_fade(grove::tree::forest::LOD_FADE_MAX),
        1.0,
        &far_camera,
        Some(&billboard),
    );
    fade_scene.relevel(&band_camera);
    let fade_report = fade_scene.perf_report(band_eye);
    let mut hard_scene =
        ForestScene::build(&params, &with_fade(0.0), 1.0, &far_camera, Some(&billboard));
    hard_scene.relevel(&band_camera);
    let hard_report = hard_scene.perf_report(band_eye);
    let mut plan_runs = Vec::new();
    for _ in 0..51 {
        let started = Instant::now();
        let plan = fade_scene.group_plan(band_eye);
        std::hint::black_box(plan);
        plan_runs.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    plan_runs.sort_by(|a, b| a.total_cmp(b));
    println!(
        "120 trees, LOD crossfade at eye z {:.1} ({} trees inside a band): fade 0.12 {} groups, {} draw calls, {} instance bytes (hard switch {} groups, {} draw calls, {} bytes, +{} bytes); plan median {:.3} ms",
        best_z,
        best_inside,
        fade_report.groups,
        fade_report.draw_calls,
        fade_report.instance_bytes,
        hard_report.groups,
        hard_report.draw_calls,
        hard_report.instance_bytes,
        fade_report.instance_bytes as i64 - hard_report.instance_bytes as i64,
        plan_runs[plan_runs.len() / 2],
    );
    Ok(())
}
