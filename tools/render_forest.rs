//! Development tool: render a 50 tree forest with the software renderer, at
//! 1280x720 and 1600x900, in Lit and Wireframe, into `docs/forest/`.
//!
//! It also renders the wind at 0, 0.5 and 1 s, one close shot and one far shot
//! where the billboards take over, writes `forest.glb` and `forest.obj`, and
//! prints the numbers the report needs: triangles, level counts, ground contact
//! and file sizes.
//!
//! Run with: `cargo run --release --bin render_forest`

use glam::Vec3;
use grove::billboard;
use grove::mesh::{Bounds, MeshData, TreeMesh};
use grove::model::{Materials, TreeParams, Wind};
use grove::preview::{self, SoupCamera, SoupTriangle};
use grove::text::draw_text;
use grove::tree::forest::{self, ForestCamera, ForestParams, ForestScene};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/forest";
const EXPORT_DIR: &str = "examples/export";

/// One camera and how its image is drawn.
struct Shot {
    file: &'static str,
    width: usize,
    height: usize,
    eye: Vec3,
    target: Vec3,
    fov: f32,
    wire: bool,
}

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;
    fs::create_dir_all(EXPORT_DIR).map_err(|e| format!("Cannot create {EXPORT_DIR}: {e}"))?;

    let tree = TreeParams::default();
    let materials = Materials::default();
    let settings = ForestParams {
        count: 50,
        width: 60.0,
        depth: 60.0,
        seed: 2026,
        ..ForestParams::default()
    };

    // One baked billboard, shared by every far tree, like a forest atlas.
    let base = grove::generator::generate_level(&tree, 0, 1.0);
    let billboard = billboard::bake(&base, &materials)?;
    println!(
        "billboard: {}x{} px, {} triangles",
        billboard.texture_size().0,
        billboard.texture_size().1,
        billboard.triangle_count()
    );

    let shots = [
        Shot {
            file: "forest_lit_1280x720.png",
            width: 1280,
            height: 720,
            eye: Vec3::new(10.0, 22.0, 74.0),
            target: Vec3::new(0.0, 5.0, 0.0),
            fov: 40.0,
            wire: false,
        },
        Shot {
            file: "forest_wire_1280x720.png",
            width: 1280,
            height: 720,
            eye: Vec3::new(10.0, 22.0, 74.0),
            target: Vec3::new(0.0, 5.0, 0.0),
            fov: 40.0,
            wire: true,
        },
        Shot {
            file: "forest_lit_1600x900.png",
            width: 1600,
            height: 900,
            eye: Vec3::new(10.0, 22.0, 74.0),
            target: Vec3::new(0.0, 5.0, 0.0),
            fov: 40.0,
            wire: false,
        },
        Shot {
            file: "forest_wire_1600x900.png",
            width: 1600,
            height: 900,
            eye: Vec3::new(10.0, 22.0, 74.0),
            target: Vec3::new(0.0, 5.0, 0.0),
            fov: 40.0,
            wire: true,
        },
        Shot {
            file: "forest_close_lit_1280x720.png",
            width: 1280,
            height: 720,
            eye: Vec3::new(4.0, 12.0, 50.0),
            target: Vec3::new(0.0, 4.5, 0.0),
            fov: 45.0,
            wire: false,
        },
        Shot {
            file: "forest_close_wire_1280x720.png",
            width: 1280,
            height: 720,
            eye: Vec3::new(4.0, 12.0, 50.0),
            target: Vec3::new(0.0, 4.5, 0.0),
            fov: 45.0,
            wire: true,
        },
        Shot {
            file: "forest_far_lit_1280x720.png",
            width: 1280,
            height: 720,
            eye: Vec3::new(0.0, 55.0, 215.0),
            target: Vec3::new(0.0, 4.0, 0.0),
            fov: 30.0,
            wire: false,
        },
        // The same far camera at twice the size, so the billboard cards and the
        // baked image on them can be checked.
        Shot {
            file: "forest_far_lit_2560x1440.png",
            width: 2560,
            height: 1440,
            eye: Vec3::new(0.0, 55.0, 215.0),
            target: Vec3::new(0.0, 4.0, 0.0),
            fov: 30.0,
            wire: false,
        },
    ];

    for shot in &shots {
        let camera = ForestCamera::new(shot.eye, shot.fov, &tree, 4);
        let scene = ForestScene::build(&tree, &settings, 1.0, &camera, Some(&billboard));
        let ground = Some(ground_bounds(&scene));
        let triangles = soup(&scene, ground);
        let view = SoupCamera {
            eye: shot.eye,
            target: shot.target,
            fov_degrees: shot.fov,
        };
        let mut image = if shot.wire {
            preview::render_soup_wire(&triangles, shot.width, shot.height, &view)
        } else {
            preview::render_soup(
                &triangles,
                Some(&billboard.texture),
                shot.width,
                shot.height,
                &view,
            )
        };
        // The tool's font carries uppercase letters and digits only.
        let label = format!(
            "{} {} {} {} TREES {} TRIS LOD0 {} LOD1 {} LOD2 {} LOD3 {} BB {}",
            if shot.wire { "WIRE" } else { "LIT" },
            shot.width,
            shot.height,
            scene.len(),
            scene.triangles,
            scene.counts.level(0),
            scene.counts.level(1),
            scene.counts.level(2),
            scene.counts.level(3),
            scene.counts.billboards
        );
        draw_text(&mut image, 14, 12, &label, 2, [238, 242, 246]);
        let path = Path::new(OUTPUT_DIR).join(shot.file);
        image
            .save(&path)
            .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
        println!(
            "{}: {} trees, {} triangles, levels {}/{}/{}/{} and {} billboards, {}",
            shot.file,
            scene.len(),
            scene.triangles,
            scene.counts.level(0),
            scene.counts.level(1),
            scene.counts.level(2),
            scene.counts.level(3),
            scene.counts.billboards,
            path.display()
        );
        report_contact(&scene);
        report_identity(&scene);
    }

    // The wind at three times, from the wide camera.
    let camera = ForestCamera::new(Vec3::new(10.0, 22.0, 74.0), 40.0, &tree, 4);
    let mut scene = ForestScene::build(&tree, &settings, 1.0, &camera, Some(&billboard));
    let wind = Wind {
        strength: 0.55,
        ..Wind::default()
    };
    let view = SoupCamera {
        eye: Vec3::new(10.0, 22.0, 74.0),
        target: Vec3::new(0.0, 5.0, 0.0),
        fov_degrees: 40.0,
    };
    let ground = Some(ground_bounds(&scene));
    for (time, name) in [
        (0.0, "forest_wind_t0.0.png"),
        (0.5, "forest_wind_t0.5.png"),
        (1.0, "forest_wind_t1.0.png"),
    ] {
        scene.pose(&wind, time);
        let triangles = soup(&scene, ground);
        let mut image =
            preview::render_soup(&triangles, Some(&billboard.texture), 1280, 720, &view);
        // T000, T050 and T100 are the time in hundredths of a second.
        draw_text(
            &mut image,
            14,
            12,
            &format!(
                "T{:03} {} TREES GUST",
                (time * 100.0).round() as u32,
                scene.len()
            ),
            2,
            [238, 242, 246],
        );
        let path = Path::new(OUTPUT_DIR).join(name);
        image
            .save(&path)
            .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
        let (low, high) = posed_span(&scene);
        println!(
            "{name}: top of the crown {high:.3} m, lowest crown point {low:.3} m, {}",
            path.display()
        );
    }

    // The export: every tree at LOD0, whatever the camera shows.
    let export = ForestScene::build_export(&tree, &settings, 1.0);
    println!(
        "export: {} trees, {} triangles, built in {:.0} ms",
        export.len(),
        export.triangles,
        export.build_ms
    );
    let glb = Path::new(EXPORT_DIR).join("forest.glb");
    let glb_bytes = grove::export::export_forest_glb(&glb, &export.trees, &materials)?;
    println!(
        "{}: {:.2} MB, {} bytes, {} nodes",
        glb.display(),
        glb_bytes as f64 / (1024.0 * 1024.0),
        glb_bytes,
        export.len()
    );
    let obj = Path::new(EXPORT_DIR).join("forest.obj");
    let obj_bytes = grove::export::export_forest_obj(&obj, &export.trees, &materials)?;
    println!(
        "{}: {:.2} MB with the material library",
        obj.display(),
        obj_bytes as f64 / (1024.0 * 1024.0)
    );

    // The same forest at LOD1, so the level choice has a size next to LOD0.
    let lod1 = ForestScene::build_export_at(&tree, &settings, 1.0, 1);
    let lod1_path = Path::new(EXPORT_DIR).join("forest_lod1.glb");
    let lod1_bytes = grove::export::export_forest_glb(&lod1_path, &lod1.trees, &materials)?;
    println!(
        "{}: {:.2} MB, {} bytes, {} triangles, {} nodes",
        lod1_path.display(),
        lod1_bytes as f64 / (1024.0 * 1024.0),
        lod1_bytes,
        lod1.triangles,
        lod1.len()
    );

    // One tree mesh, one node per tree: the instanced file at LOD0.
    let shared_path = Path::new(EXPORT_DIR).join("forest_shared.glb");
    let shared_bytes =
        grove::export::export_forest_glb_shared(&shared_path, &export.trees, &materials)?;
    println!(
        "{}: {:.2} MB, {} bytes, 1 mesh, {} nodes, LOD0",
        shared_path.display(),
        shared_bytes as f64 / (1024.0 * 1024.0),
        shared_bytes,
        export.len()
    );
    Ok(())
}

/// A ground plane a little wider than the forest, so the contact is visible.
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

/// Every triangle of the forest, in world space, with the ground under it.
/// The billboard cards keep their UVs, so they sample the baked image.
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

/// Print how far the lowest point of every tree is from the ground.
fn report_contact(scene: &ForestScene) {
    let mut lowest_bark = f32::INFINITY;
    let mut lowest_leaf = f32::INFINITY;
    let mut floats = 0;
    for tree in &scene.trees {
        let bark = lowest_y(&tree.mesh.bark).map(|y| y * tree.instance.scale);
        let leaf = lowest_y(&tree.mesh.leaves).map(|y| y * tree.instance.scale);
        if let Some(bark) = bark {
            lowest_bark = lowest_bark.min(bark);
            // The trunk base ring is the ground contact. A millimetre is noise.
            if bark > 0.001 {
                floats += 1;
            }
        }
        if let Some(leaf) = leaf {
            lowest_leaf = lowest_leaf.min(leaf);
        }
    }
    println!(
        "  ground: lowest bark {lowest_bark:.4} m, lowest leaf {lowest_leaf:.4} m, {floats} floating trees"
    );
}

fn lowest_y(data: &MeshData) -> Option<f32> {
    data.positions
        .iter()
        .map(|position| position[1])
        .fold(None, |low, y| Some(low.map_or(y, |low: f32| low.min(y))))
}

/// Count trees that share the same bark vertices, which would be a duplicate
/// trunk.
fn report_identity(scene: &ForestScene) {
    let mut seen: BTreeMap<u64, usize> = BTreeMap::new();
    for tree in &scene.trees {
        if tree.is_billboard() {
            continue;
        }
        let hash = hash(&tree.mesh.bark);
        *seen.entry(hash).or_insert(0) += 1;
    }
    let shared = seen.values().filter(|count| **count > 1).count();
    println!(
        "  trunks: {} distinct trunks, {shared} identical pairs",
        scene
            .trees
            .iter()
            .filter(|tree| !tree.is_billboard())
            .count()
    );
}

/// FNV-1a over the bark positions and indices of one tree.
fn hash(data: &MeshData) -> u64 {
    let mut value = 0xcbf2_9ce4_8422_2325u64;
    for position in &data.positions {
        for channel in position {
            value = (value ^ u64::from(channel.to_bits())).wrapping_mul(0x100_0000_01b3);
        }
    }
    for index in &data.indices {
        value = (value ^ u64::from(*index)).wrapping_mul(0x100_0000_01b3);
    }
    value
}

/// The lowest and highest leaf of the posed forest, so the wind is measurable.
fn posed_span(scene: &ForestScene) -> (f32, f32) {
    let mut low = f32::INFINITY;
    let mut high = f32::NEG_INFINITY;
    for (index, tree) in scene.trees.iter().enumerate() {
        if let Some(mesh) = scene.posed_tree(index) {
            let scale = tree.instance.scale;
            for position in &mesh.leaves.positions {
                low = low.min(position[1] * scale);
                high = high.max(position[1] * scale);
            }
        }
    }
    (low, high)
}
