//! Development tool: render a forest at three gust times with the software
//! renderer, into `docs/shots/wind-gusts/`.
//!
//! The wind blows along +X, which reads left to right from the camera. A
//! travelling gust runs across the forest at gust_speed, so the three frames
//! catch the crest on the left trees, the middle trees and the right trees.
//!
//! Run with: `cargo run --bin render_wind_gusts`

use glam::Vec3;
use grove::billboard;
use grove::mesh::{Bounds, MeshData, TreeMesh};
use grove::model::{Materials, TreeParams, Wind};
use grove::preview::{self, SoupCamera, SoupTriangle};
use grove::text::draw_text;
use grove::tree::forest::{self, ForestCamera, ForestParams, ForestScene};
use grove::wind::{self, WindPlace};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/wind-gusts";
const WIDTH: usize = 1440;
const HEIGHT: usize = 900;

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;

    let tree = TreeParams::default();
    let materials = Materials::default();
    let settings = ForestParams {
        count: 26,
        width: 58.0,
        depth: 20.0,
        seed: 2026,
        ..ForestParams::default()
    };
    let wind = Wind {
        strength: 1.0,
        speed: 0.9,
        direction_degrees: 0.0,
        gust_amount: 0.15,
        gust_scale: 1.0,
        trunk: 1.2,
        flutter: 1.3,
        gust_strength: 1.0,
        gust_length: 18.0,
        gust_speed: 9.0,
    };
    let eye = Vec3::new(0.0, 15.0, 58.0);
    let target = Vec3::new(0.0, 5.0, 0.0);
    let camera = ForestCamera::new(eye, 40.0, &tree, 4);

    let base = grove::generator::generate_level(&tree, 0, 1.0);
    let baked = billboard::bake(&base, &materials)?;
    let mut scene = ForestScene::build(&tree, &settings, 1.0, &camera, Some(&baked));

    // Pick one tree in the left third, one near the middle and one in the right
    // third, and find the time when the crest is on each of them.
    let target_x = [-19.0f32, 0.0, 19.0];
    let labels = ["gust-1-left.png", "gust-2-middle.png", "gust-3-right.png"];
    let names = ["left", "middle", "right"];
    let mut times = Vec::new();
    for x in target_x {
        let index = (0..scene.trees.len())
            .min_by(|a, b| {
                (scene.trees[*a].instance.position[0] - x)
                    .abs()
                    .total_cmp(&(scene.trees[*b].instance.position[0] - x).abs())
            })
            .expect("a tree");
        let instance = &scene.trees[index].instance;
        let place = WindPlace::at(instance.position, instance.seed_offset);
        let mut best = (0.0f32, -1.0f32, index);
        for step in 0..=800 {
            let time = step as f32 * 0.025;
            let value = wind::travelling_gust(&wind, place, time);
            if value > best.1 {
                best = (time, value, index);
            }
        }
        println!(
            "{} tree #{} at x = {:.1} m, crest at t = {:.2} s (gust {:.2})",
            names[times.len()],
            best.2,
            instance.position[0],
            best.0,
            best.1
        );
        times.push(best.0);
    }

    let view = SoupCamera {
        eye,
        target,
        fov_degrees: 40.0,
    };
    let ground = Some(ground_bounds(&scene));
    let mut shots = Vec::new();
    for (index, (&time, file)) in times.iter().zip(labels).enumerate() {
        scene.pose(&wind, time);
        let triangles = soup(&scene, ground);
        let mut image =
            preview::render_soup(&triangles, Some(&baked.texture), WIDTH, HEIGHT, &view);
        let text = format!(
            "TRAVELLING GUST {} OF 3  T = {:.2} S  {} TREES  WIND {} M/S TO THE RIGHT",
            index + 1,
            time,
            scene.len(),
            wind.gust_speed as u32
        );
        draw_text(&mut image, 18, 16, &text, 2, [238, 242, 246]);
        let path = Path::new(OUTPUT_DIR).join(file);
        image
            .save(&path)
            .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
        println!("Wrote {} ({WIDTH}x{HEIGHT}, {})", path.display(), file);
        shots.push(json!({
            "file": file,
            "caption": names[index],
            "time_seconds": time,
            "gust": true,
        }));
    }

    let meta = json!({
        "width": WIDTH,
        "height": HEIGHT,
        "renderer": "software preview (render_soup)",
        "trees": scene.len(),
        "triangles": scene.triangles,
        "wind": wind,
        "camera": { "eye": eye.to_array(), "target": target.to_array(), "fov_degrees": 40.0 },
        "shots": shots,
        "notes": "A travelling gust (waveset plus sharp envelope) moves along +X, left to right in the frame. The three frames show the crest on the left, middle and right trees.",
    });
    let meta_path = Path::new(OUTPUT_DIR).join("scene.json");
    fs::write(
        &meta_path,
        serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Cannot write {}: {e}", meta_path.display()))?;
    println!("Wrote {}", meta_path.display());
    Ok(())
}

fn ground_bounds(scene: &ForestScene) -> Bounds {
    let bounds = scene.bounds();
    let size = bounds.size().max(Vec3::splat(4.0)) * 0.62;
    Bounds {
        min: Vec3::new(
            bounds.center().x - size.x,
            -0.004,
            bounds.center().z - size.z,
        ),
        max: Vec3::new(
            bounds.center().x + size.x,
            -0.004,
            bounds.center().z + size.z,
        ),
    }
}

fn soup(scene: &ForestScene, ground: Option<Bounds>) -> Vec<SoupTriangle> {
    let mut out = Vec::with_capacity(scene.triangles + 2);
    let mut world = TreeMesh::default();
    for (index, tree) in scene.trees.iter().enumerate() {
        let Some(mesh) = scene.posed_tree(index) else {
            continue;
        };
        forest::compose(
            std::slice::from_ref(tree),
            std::slice::from_ref(mesh),
            &mut world,
        );
        let cards = tree.is_billboard();
        push_mesh(&mut out, &world.bark, [0.33, 0.25, 0.19], cards);
        push_mesh(&mut out, &world.roots, [0.30, 0.23, 0.17], cards);
        push_mesh(&mut out, &world.leaves, [0.31, 0.55, 0.22], cards);
    }
    if let Some(ground) = ground {
        let colour = [0.19, 0.21, 0.18];
        let corners = [
            Vec3::new(ground.min.x, ground.max.y, ground.min.z),
            Vec3::new(ground.max.x, ground.max.y, ground.min.z),
            Vec3::new(ground.max.x, ground.max.y, ground.max.z),
            Vec3::new(ground.min.x, ground.max.y, ground.max.z),
        ];
        for triangle in [[0, 1, 2], [0, 2, 3]] {
            out.push(SoupTriangle {
                points: triangle.map(|slot| corners[slot]),
                uvs: None,
                color: colour,
                lit: false,
            });
        }
    }
    out
}

fn push_mesh(out: &mut Vec<SoupTriangle>, data: &MeshData, color: [f32; 3], textured: bool) {
    for triangle in data.indices.chunks_exact(3) {
        let mut points = [Vec3::ZERO; 3];
        let mut uvs = [glam::Vec2::ZERO; 3];
        let mut visible = true;
        for slot in 0..3 {
            let index = triangle[slot] as usize;
            match (data.positions.get(index), data.uvs.get(index)) {
                (Some(position), Some(uv)) => {
                    points[slot] = Vec3::from_array(*position);
                    uvs[slot] = glam::Vec2::from_array(*uv);
                }
                _ => visible = false,
            }
        }
        if !visible {
            continue;
        }
        out.push(SoupTriangle {
            points,
            uvs: textured.then_some(uvs),
            color,
            lit: !textured,
        });
    }
}
