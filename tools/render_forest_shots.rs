//! Offscreen shots for the Forest mode report, at 1600x1000 in
//! `docs/shots/forest/`: a hillside of trees and the same forest at a distance
//! where the nearer trees and the far trees are at different LODs.
//!
//! Run with: `cargo run --release --bin render_forest_shots`

use glam::Vec3;
use grove::billboard;
use grove::mesh::{MeshData, TreeMesh};
use grove::model::{Materials, TreeParams};
use grove::preview::{self, SoupCamera, SoupTriangle};
use grove::text::draw_text;
use grove::tree::forest::{self, ForestCamera, ForestParams, ForestScene, ScatterMode};
use grove::tree::terrain::{GroundKind, Heightfield};
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/forest";

struct Shot {
    file: &'static str,
    label: &'static str,
    eye: Vec3,
    target: Vec3,
    fov: f32,
}

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;

    let tree = TreeParams::default();
    let materials = Materials::default();
    let settings = ForestParams {
        count: 120,
        width: 110.0,
        depth: 100.0,
        seed: 2026,
        jitter: 0.62,
        scale_min: 0.75,
        scale_max: 1.3,
        rotation_degrees: 360.0,
        seed_offset: 97,
        ground: GroundKind::Heightfield,
        hill_height: 11.0,
        hill_scale: 42.0,
        placement: ScatterMode::Count,
        density: 1.4,
        slope_min: 0.0,
        slope_max: 28.0,
        spacing: 3.2,
        ..ForestParams::default()
    };

    let base = grove::generator::generate_level(&tree, 0, 1.0);
    let billboard = billboard::bake(&base, &materials)?;

    let shots = [
        Shot {
            file: "forest_hillside_1600x1000.png",
            label: "FOREST",
            eye: Vec3::new(12.0, 17.0, 76.0),
            target: Vec3::new(0.0, 6.0, 0.0),
            fov: 42.0,
        },
        Shot {
            file: "forest_lod_1600x1000.png",
            label: "FAR",
            eye: Vec3::new(0.0, 46.0, 205.0),
            target: Vec3::new(0.0, 5.0, 0.0),
            fov: 30.0,
        },
    ];

    for shot in &shots {
        let camera = ForestCamera::new(shot.eye, shot.fov, &tree, 4);
        let scene = ForestScene::build(&tree, &settings, 1.0, &camera, Some(&billboard));
        let triangles = soup(&scene, &settings);
        println!(
            "{}: {} trees, {} triangles, LOD0 {} LOD1 {} LOD2 {} LOD3 {} BB {}",
            shot.file,
            scene.len(),
            scene.triangles,
            scene.counts.level(0),
            scene.counts.level(1),
            scene.counts.level(2),
            scene.counts.level(3),
            scene.counts.billboards
        );
        let view = SoupCamera {
            eye: shot.eye,
            target: shot.target,
            fov_degrees: shot.fov,
        };
        let mut image =
            preview::render_soup(&triangles, Some(&billboard.texture), 1600, 1000, &view);
        // The tool's font carries uppercase letters and digits only.
        let label = format!(
            "{} 1600 1000 {} TREES {} TRIS LOD0 {} LOD1 {} LOD2 {} LOD3 {} BB {}",
            shot.label,
            scene.len(),
            scene.triangles,
            scene.counts.level(0),
            scene.counts.level(1),
            scene.counts.level(2),
            scene.counts.level(3),
            scene.counts.billboards
        );
        draw_text(&mut image, 18, 14, &label, 2, [238, 242, 246]);
        let path = Path::new(OUTPUT_DIR).join(shot.file);
        image
            .save(&path)
            .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
        println!("  saved {}", path.display());
    }
    Ok(())
}

/// Every triangle of the forest on its heightfield, in world space.
fn soup(scene: &ForestScene, settings: &ForestParams) -> Vec<SoupTriangle> {
    let mut out = Vec::with_capacity(scene.triangles + 8192);
    terrain_soup(&mut out, settings);
    let mut world = TreeMesh::default();
    for (index, tree) in scene.trees.iter().enumerate() {
        if tree.is_billboard() {
            continue;
        }
        let Some(mesh) = scene.posed_tree(index) else {
            continue;
        };
        forest::compose(
            std::slice::from_ref(tree),
            std::slice::from_ref(mesh),
            &mut world,
        );
        push_mesh(&mut out, &world.bark, [0.33, 0.25, 0.19], false);
        push_mesh(&mut out, &world.leaves, [0.31, 0.55, 0.22], false);
    }
    let mut cards = TreeMesh::default();
    scene.compose_cards(&mut cards);
    push_mesh(&mut out, &cards.leaves, [1.0, 1.0, 1.0], true);
    out
}

/// The heightfield as a lit surface, so the hills read in the image.
fn terrain_soup(out: &mut Vec<SoupTriangle>, settings: &ForestParams) {
    let value = settings.clamped();
    let field = Heightfield::new(
        value.ground,
        value.hill_height,
        value.hill_scale,
        value.seed,
    );
    let columns = 64usize;
    let rows = 56usize;
    let half_w = value.width * 0.5 + 4.0;
    let half_d = value.depth * 0.5 + 4.0;
    let mut triangle = |a: [f32; 3], b: [f32; 3], c: [f32; 3]| {
        let top = a[1].max(b[1]).max(c[1]);
        let bottom = a[1].min(b[1]).min(c[1]);
        let shade =
            ((top + bottom) * 0.5 / value.hill_height.max(1.0) * 0.25 + 0.5).clamp(0.2, 0.9);
        out.push(SoupTriangle {
            points: [
                Vec3::from_array(a),
                Vec3::from_array(b),
                Vec3::from_array(c),
            ],
            uvs: None,
            color: [
                0.20 + shade * 0.08,
                0.29 + shade * 0.08,
                0.17 + shade * 0.04,
            ],
            lit: true,
        });
    };
    let point = |ix: usize, iz: usize| -> [f32; 3] {
        let x = -half_w + half_w * 2.0 * ix as f32 / columns as f32;
        let z = -half_d + half_d * 2.0 * iz as f32 / rows as f32;
        [x, field.height(x, z) - 0.02, z]
    };
    for iz in 0..rows {
        for ix in 0..columns {
            let a = point(ix, iz);
            let b = point(ix + 1, iz);
            let c = point(ix + 1, iz + 1);
            let d = point(ix, iz + 1);
            triangle(a, b, c);
            triangle(a, c, d);
        }
    }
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
