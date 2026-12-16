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
    Ok(())
}
