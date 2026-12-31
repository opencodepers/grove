//! The real leaf mesh: shapes, thickness, variation, placement and export.

use grove::export::{export_gltf, export_obj};
use grove::game_export::{GameExportOptions, export_game};
use grove::generator::generate;
use grove::mesh::{Bounds, MeshData, TreeMesh};
use grove::model::{LeafForm, LeafPlacement, LeafShapeKind, Materials, TreeParams};
use grove::tree::leaf::{LeafSpec, LeafVariation, leaf_mesh, outline};
use grove::tree::leaf_atlas::LeafAtlas;
use image::{Rgba, RgbaImage};
use std::collections::HashMap;
use std::path::Path;

// One headless GPU device at a time, as in the other GPU tests.
static GPU: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn solid(kind: LeafShapeKind) -> LeafSpec {
    LeafSpec {
        kind,
        form: LeafForm::Folded,
        length: 0.2,
        width: 0.12,
        fold_degrees: 24.0,
        thickness: 0.004,
        stem: 0.2,
        custom: None,
    }
}

fn edge_counts(mesh: &MeshData) -> HashMap<(u32, u32), usize> {
    let mut edges = HashMap::new();
    for triangle in mesh.indices.chunks_exact(3) {
        for pair in [
            [triangle[0], triangle[1]],
            [triangle[1], triangle[2]],
            [triangle[2], triangle[0]],
        ] {
            let edge = if pair[0] < pair[1] {
                (pair[0], pair[1])
            } else {
                (pair[1], pair[0])
            };
            *edges.entry(edge).or_insert(0) += 1;
        }
    }
    edges
}

#[test]
fn every_shape_writes_a_closed_solid_mesh() {
    for kind in LeafShapeKind::ALL {
        let spec = solid(kind);
        let mesh = leaf_mesh(&spec);
        assert!(
            mesh.vertex_count() > 0,
            "{} wrote no vertices",
            kind.label()
        );
        assert_eq!(
            mesh.vertex_count(),
            spec.vertices(),
            "{} vertex count",
            kind.label()
        );
        assert_eq!(
            mesh.triangle_count(),
            spec.triangles(),
            "{} triangle count",
            kind.label()
        );
        let edges = edge_counts(&mesh);
        assert!(!edges.is_empty(), "{} wrote no edges", kind.label());
        if spec.is_frond() {
            // A compound frond is a fan of folded pinnae around a midrib, not a
            // solid outline: each pinna edge is shared by its two halves or
            // lies on the pinna boundary, never used more than twice.
            for (edge, count) in edges {
                assert!(
                    count <= 2,
                    "{} edge {edge:?} is used {count} times",
                    kind.label()
                );
            }
        } else {
            for (edge, count) in edges {
                assert_eq!(
                    count,
                    2,
                    "{} edge {edge:?} is used {count} times, so the solid is not closed",
                    kind.label()
                );
            }
        }
        let min_x = mesh
            .positions
            .iter()
            .map(|p| p[0])
            .fold(f32::INFINITY, f32::min);
        let max_x = mesh
            .positions
            .iter()
            .map(|p| p[0])
            .fold(f32::NEG_INFINITY, f32::max);
        let min_y = mesh
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);
        let max_y = mesh
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            max_x - min_x > 0.005,
            "{} is too narrow: {}",
            kind.label(),
            max_x - min_x
        );
        assert!(
            max_y - min_y >= spec.length,
            "{} is too short: {}",
            kind.label(),
            max_y - min_y
        );
        assert!(
            outline(kind).len() >= 6,
            "{} has too few outline points",
            kind.label()
        );
    }
}

#[test]
fn fold_and_thickness_change_the_mesh() {
    let flat = LeafSpec {
        form: LeafForm::Flat,
        fold_degrees: 35.0,
        thickness: 0.0,
        stem: 0.0,
        ..solid(LeafShapeKind::Oval)
    };
    let folded = LeafSpec {
        form: LeafForm::Folded,
        ..flat.clone()
    };
    let flat_mesh = leaf_mesh(&flat);
    let folded_mesh = leaf_mesh(&folded);
    let flat_z = flat_mesh
        .positions
        .iter()
        .map(|p| p[2])
        .fold(0.0f32, |a, b| a.max(b.abs()));
    let folded_z = folded_mesh
        .positions
        .iter()
        .map(|p| p[2])
        .fold(0.0f32, |a, b| a.max(b.abs()));
    assert!(
        folded_z > flat_z + 0.01,
        "the fold did not lift the halves: {flat_z} then {folded_z}"
    );

    let thin = LeafSpec {
        thickness: 0.0,
        stem: 0.0,
        ..solid(LeafShapeKind::Heart)
    };
    let thick = LeafSpec {
        thickness: 0.006,
        ..thin.clone()
    };
    let thin_mesh = leaf_mesh(&thin);
    let thick_mesh = leaf_mesh(&thick);
    assert!(
        thick_mesh.vertex_count() > thin_mesh.vertex_count(),
        "thickness did not add the back surface"
    );
    assert!(
        thick_mesh.triangle_count() > thin_mesh.triangle_count(),
        "thickness did not add the side walls"
    );
    assert!(
        edge_counts(&thick_mesh).values().all(|count| *count == 2),
        "the thick leaf is not closed"
    );
}

#[test]
fn the_same_seed_gives_the_same_leaf_variation() {
    let a = LeafVariation::from_seed(731, 30.0, 20.0, 0.25, 0.2);
    let b = LeafVariation::from_seed(731, 30.0, 20.0, 0.25, 0.2);
    let c = LeafVariation::from_seed(732, 30.0, 20.0, 0.25, 0.2);
    assert_eq!(a, b);
    assert_ne!(a, c);
}

#[test]
fn variation_stays_inside_its_amounts() {
    for seed in 0..200 {
        let variation = LeafVariation::from_seed(seed, 30.0, 20.0, 0.25, 0.2);
        assert!(variation.roll.abs() <= 30.0f32.to_radians() + 1e-5);
        assert!(variation.pitch.abs() <= 20.0f32.to_radians() + 1e-5);
        assert!((0.75..=1.25).contains(&variation.scale));
        for channel in variation.tint {
            assert!((0.8..=1.2).contains(&channel), "tint {channel}");
        }
    }
}

#[test]
fn placement_and_count_change_the_leaf_triangles() {
    let base = TreeParams {
        seed: 44,
        leaf_density: 0.6,
        leaf_count_per_meter: 42.0,
        ..TreeParams::default()
    };
    let mut counts = Vec::new();
    for placement in [
        LeafPlacement::Card,
        LeafPlacement::Mixed,
        LeafPlacement::Mesh,
    ] {
        let params = TreeParams {
            leaf_placement: placement,
            ..base.clone()
        };
        counts.push(generate(&params).leaves.triangle_count());
    }
    assert!(
        counts[0] < counts[1] && counts[1] < counts[2],
        "card, mixed and mesh leaves must differ: {counts:?}"
    );

    let none = TreeParams {
        leaf_count_per_meter: 0.0,
        ..base.clone()
    };
    let some = TreeParams {
        leaf_count_per_meter: 84.0,
        ..base
    };
    assert_eq!(generate(&none).leaves.triangle_count(), 0);
    assert!(
        generate(&some).leaves.triangle_count()
            > generate(&TreeParams {
                leaf_count_per_meter: 42.0,
                ..some.clone()
            })
            .leaves
            .triangle_count()
    );
}

#[test]
fn the_crown_gets_more_than_one_tint() {
    let params = TreeParams {
        seed: 88,
        leaf_density: 0.6,
        leaf_placement: LeafPlacement::Mesh,
        leaf_tint_amount: 0.3,
        ..TreeParams::default()
    };
    let tree = generate(&params);
    let mut tints = std::collections::HashSet::new();
    for color in &tree.leaves.colors {
        for channel in color {
            assert!((0.7..=1.3).contains(channel), "tint {channel}");
        }
        tints.insert(color.map(f32::to_bits));
    }
    assert!(tints.len() > 1, "every leaf has the same tint");
}

#[test]
fn the_leaf_atlas_reports_its_packed_size() {
    let a = RgbaImage::from_pixel(32, 32, Rgba([20, 120, 40, 255]));
    let b = RgbaImage::from_pixel(16, 16, Rgba([40, 160, 60, 255]));
    let c = RgbaImage::from_pixel(32, 32, Rgba([60, 180, 80, 255]));
    let atlas = LeafAtlas::pack(&[a, b, c]);
    assert_eq!(atlas.count, 3);
    assert_eq!(atlas.width, 64);
    assert_eq!(atlas.height, 64);
    assert_eq!(atlas.cells.len(), 3);
    assert!(atlas.label().contains("64×64"));
}

#[test]
fn generated_and_posed_leaf_vertices_are_finite() {
    use grove::model::Wind;
    use grove::tree::forest::{ForestParams, ForestScene};
    let params = TreeParams::default();
    let forest = ForestParams {
        count: 2,
        width: 12.0,
        depth: 12.0,
        ..ForestParams::default()
    };
    let mut scene = ForestScene::build_export_at(&params, &forest, 1.0, 1);
    for tree in &scene.trees {
        for (index, position) in tree.mesh.leaves.positions.iter().enumerate() {
            assert!(
                position.iter().all(|value| value.is_finite()),
                "generated leaf vertex {index} is not finite: {position:?}"
            );
        }
    }
    let wind = Wind {
        strength: 0.65,
        speed: 1.25,
        direction_degrees: 35.0,
        gust_amount: 0.5,
        gust_scale: 1.4,
        trunk: 1.2,
        flutter: 1.1,
        ..Wind::default()
    };
    scene.pose(&wind, 0.0);
    for tree in &scene.trees {
        for (index, position) in tree.mesh.leaves.positions.iter().enumerate() {
            assert!(
                position.iter().all(|value| value.is_finite()),
                "posed leaf vertex {index} is not finite: {position:?}"
            );
        }
    }
}

#[test]
fn leaf_meshes_reach_the_glb() {
    let params = TreeParams {
        seed: 51,
        leaf_density: 0.5,
        leaf_placement: LeafPlacement::Mesh,
        ..TreeParams::default()
    };
    let tree = generate(&params);
    assert!(tree.leaves.triangle_count() > 0);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("leaves.glb");
    export_gltf(&path, &tree, &Materials::default()).expect("export glb");
    let (document, buffers, _images) = gltf::import(&path).expect("load glb");
    let leaf_material = document
        .materials()
        .position(|material| material.name() == Some("leaves"))
        .expect("the leaves material");
    let mut leaf_triangles = 0;
    for mesh in document.meshes() {
        for primitive in mesh.primitives() {
            if primitive.material().index() != Some(leaf_material) {
                continue;
            }
            let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
            let indices = reader.read_indices().expect("indices").into_u32();
            leaf_triangles += indices.count() / 3;
        }
    }
    assert!(leaf_triangles > 0, "the glb has no leaf triangles");
}

fn sample_leaf_image() -> RgbaImage {
    let mut image = RgbaImage::from_pixel(64, 64, Rgba([0, 0, 0, 0]));
    for y in 0..64 {
        for x in 0..64 {
            let dx = x as f32 - 31.5;
            let dy = y as f32 - 31.5;
            if dx * dx / (30.0 * 30.0) + dy * dy / (31.0 * 31.0) <= 1.0 {
                // Strong stripes give the normal map clear slopes.
                let level = if (x / 4 + y / 4) % 2 == 0 {
                    60u8
                } else {
                    230u8
                };
                image.put_pixel(x, y, Rgba([level / 2, level, level / 3, 255]));
            }
        }
    }
    image
}

#[test]
fn the_leaf_atlas_has_four_cells_and_two_maps() {
    let atlas = LeafAtlas::from_source(sample_leaf_image());
    assert_eq!(atlas.count, 4, "four cells are packed");
    assert_eq!(atlas.cells.len(), 4);
    assert_eq!((atlas.columns, atlas.rows), (2, 2));
    assert_eq!((atlas.width, atlas.height), (128, 128));
    assert_eq!(atlas.image.dimensions(), (128, 128));
    assert_eq!(atlas.normal.dimensions(), (128, 128));
    assert_eq!(atlas.roughness.dimensions(), (128, 128));

    // The four cells cover four separate UV ranges that do not overlap.
    let ranges: Vec<[f32; 4]> = (0..4)
        .map(|cell| {
            let corners =
                [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]].map(|uv| atlas.cell_uv(cell, uv));
            let u0 = corners.iter().map(|c| c[0]).fold(f32::INFINITY, f32::min);
            let u1 = corners
                .iter()
                .map(|c| c[0])
                .fold(f32::NEG_INFINITY, f32::max);
            let v0 = corners.iter().map(|c| c[1]).fold(f32::INFINITY, f32::min);
            let v1 = corners
                .iter()
                .map(|c| c[1])
                .fold(f32::NEG_INFINITY, f32::max);
            [u0, v0, u1, v1]
        })
        .collect();
    for (index, range) in ranges.iter().enumerate() {
        assert!(range[0] >= 0.0 && range[1] >= 0.0 && range[2] <= 1.0 && range[3] <= 1.0);
        let area = (range[2] - range[0]) * (range[3] - range[1]);
        assert!(
            (area - 0.25).abs() < 1e-5,
            "cell {index} covers {area} of the atlas"
        );
    }
    for a in 0..4 {
        for b in a + 1..4 {
            let apart = ranges[a][2] <= ranges[b][0] + 1e-6
                || ranges[b][2] <= ranges[a][0] + 1e-6
                || ranges[a][3] <= ranges[b][1] + 1e-6
                || ranges[b][3] <= ranges[a][1] + 1e-6;
            assert!(
                apart,
                "cells {a} and {b} overlap: {:?} {:?}",
                ranges[a], ranges[b]
            );
        }
    }
    // Four separate cell pictures: the cells differ in colour.
    let cell_pixel = |cell: u32, x: u32, y: u32| {
        let rect = atlas.cell_rect(cell);
        *atlas.image.get_pixel(rect[0] + x, rect[1] + y)
    };
    assert_ne!(cell_pixel(0, 32, 32), cell_pixel(2, 32, 32));
    assert_ne!(cell_pixel(1, 32, 32), cell_pixel(3, 32, 32));

    // The normal map comes from brightness and is not flat.
    assert!(
        atlas.normal.pixels().any(|p| p[0] != 128 || p[1] != 128),
        "the normal map is completely flat"
    );
    assert!(atlas.normal.pixels().all(|p| p[2] >= 128));
    // The roughness map comes from alpha and colour, so it varies.
    let min_rough = atlas.roughness.pixels().map(|p| p[0]).min().unwrap_or(0);
    let max_rough = atlas.roughness.pixels().map(|p| p[0]).max().unwrap_or(0);
    assert!(
        max_rough > min_rough + 10,
        "the roughness map does not vary: {min_rough}..{max_rough}"
    );
    // A transparent pixel is rougher than the same colour at full alpha.
    let clear = LeafAtlas::pack(&[RgbaImage::from_pixel(8, 8, Rgba([200, 200, 200, 0]))]);
    let solid = LeafAtlas::pack(&[RgbaImage::from_pixel(8, 8, Rgba([200, 200, 200, 255]))]);
    assert!(clear.roughness.get_pixel(1, 1)[0] > solid.roughness.get_pixel(1, 1)[0]);
}

#[test]
fn every_leaf_card_bakes_its_own_atlas_cell() {
    for placement in [LeafPlacement::Card, LeafPlacement::Mesh] {
        let params = TreeParams {
            seed: 44,
            leaf_density: 0.8,
            leaf_count_per_meter: 48.0,
            leaf_placement: placement,
            ..TreeParams::default()
        };
        let tree = generate(&params);
        assert!(!tree.leaves.uvs.is_empty(), "{placement:?}: no leaf UVs");
        let mut seen = [false; 4];
        let mut boxes = [[
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ]; 4];
        for uv in &tree.leaves.uvs {
            assert!(
                (0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1]),
                "{placement:?}: UV {uv:?} is outside the atlas"
            );
            let column = (uv[0] * 2.0).floor().clamp(0.0, 1.0) as usize;
            let row = (uv[1] * 2.0).floor().clamp(0.0, 1.0) as usize;
            let cell = row * 2 + column;
            seen[cell] = true;
            let b = &mut boxes[cell];
            b[0] = b[0].min(uv[0]);
            b[1] = b[1].min(uv[1]);
            b[2] = b[2].max(uv[0]);
            b[3] = b[3].max(uv[1]);
        }
        assert_eq!(
            seen,
            [true, true, true, true],
            "{placement:?}: not every cell is used"
        );
        for (cell, b) in boxes.iter().enumerate() {
            let column = (cell % 2) as f32;
            let row = (cell / 2) as f32;
            assert!(b[0] >= column * 0.5 - 1e-5 && b[2] <= column * 0.5 + 0.5 + 1e-5);
            assert!(b[1] >= row * 0.5 - 1e-5 && b[3] <= row * 0.5 + 0.5 + 1e-5);
        }
        // The four cell boxes are separate ranges.
        for a in 0..4 {
            for c in a + 1..4 {
                let apart = boxes[a][2] <= boxes[c][0] + 1e-5
                    || boxes[c][2] <= boxes[a][0] + 1e-5
                    || boxes[a][3] <= boxes[c][1] + 1e-5
                    || boxes[c][3] <= boxes[a][1] + 1e-5;
                assert!(apart, "{placement:?}: cell UV boxes {a} and {c} overlap");
            }
        }
    }
}

#[test]
fn obj_and_gltf_exports_point_at_the_leaf_atlas() {
    let leaf = "assets/textures/leaf.png";
    assert!(
        Path::new(leaf).exists(),
        "the leaf texture asset is missing"
    );
    let atlas = LeafAtlas::from_path(leaf).expect("the leaf atlas");
    assert_eq!((atlas.width, atlas.height), (128, 128));
    let params = TreeParams {
        seed: 51,
        leaf_density: 0.5,
        leaf_placement: LeafPlacement::Mesh,
        ..TreeParams::default()
    };
    let materials = Materials {
        leaf_texture: leaf.to_owned(),
        ..Materials::default()
    };
    let dir = tempfile::tempdir().expect("temp dir");

    // OBJ: the copied leaf image is the atlas, and the leaf UVs fill all four
    // cells.
    let tree = generate(&params);
    let obj_path = dir.path().join("tree.obj");
    export_obj(&obj_path, &tree, &materials).expect("export obj");
    let exported = image::open(dir.path().join("tree_leaves.png"))
        .expect("the exported leaf atlas")
        .to_rgba8();
    assert_eq!(exported.dimensions(), atlas.image.dimensions());
    assert_eq!(exported.as_raw(), atlas.image.as_raw());
    let text = std::fs::read_to_string(&obj_path).expect("read obj");
    let mut in_leaves = false;
    let mut cells = [false; 4];
    let mut leaf_uvs = 0usize;
    for line in text.lines() {
        if line == "o Leaves" {
            in_leaves = true;
            continue;
        }
        if line == "usemtl Leaves" {
            break;
        }
        if !in_leaves {
            continue;
        }
        if let Some(rest) = line.strip_prefix("vt ") {
            let mut parts = rest.split_whitespace();
            let u: f32 = parts.next().unwrap().parse().unwrap();
            let v_obj: f32 = parts.next().unwrap().parse().unwrap();
            let v = 1.0 - v_obj;
            let column = (u * 2.0).floor().clamp(0.0, 1.0) as usize;
            let row = (v * 2.0).floor().clamp(0.0, 1.0) as usize;
            cells[row * 2 + column] = true;
            leaf_uvs += 1;
        }
    }
    assert!(leaf_uvs > 0, "the OBJ has no leaf UVs");
    assert_eq!(cells, [true; 4], "the OBJ leaf UVs do not use all 4 cells");

    // glTF game export: one atlas image in embedded textures, with the leaf
    // normal and roughness maps, and leaf UVs in all four cells.
    let glb_path = dir.path().join("tree_game.glb");
    let mut options = GameExportOptions::new(&glb_path);
    options.lod1 = false;
    options.lod2 = false;
    options.billboard = false;
    export_game(&options, &params, &materials, 1.0).expect("export the game glb");
    let (document, buffers, images) = gltf::import(&glb_path).expect("load glb");
    let leaves = document
        .materials()
        .find(|material| material.name() == Some("leaves"))
        .expect("the leaves material");
    let pbr = leaves.pbr_metallic_roughness();
    let base = pbr.base_color_texture().expect("leaf base color texture");
    let image_index = document
        .textures()
        .nth(base.texture().index())
        .expect("base color texture")
        .source()
        .index();
    let image = &images[image_index];
    assert_eq!(
        (image.width, image.height),
        (128, 128),
        "the embedded leaf image is the atlas"
    );
    assert!(
        leaves.normal_texture().is_some(),
        "the glTF has no leaf normal map"
    );
    assert!(
        pbr.metallic_roughness_texture().is_some(),
        "the glTF has no leaf roughness map"
    );
    let leaf_mesh = document
        .meshes()
        .find(|mesh| mesh.name() == Some("LOD0_leaves"))
        .expect("the LOD0 leaves mesh");
    let primitive = leaf_mesh.primitives().next().expect("a leaf primitive");
    let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
    let uvs: Vec<[f32; 2]> = reader
        .read_tex_coords(0)
        .expect("TEXCOORD_0")
        .into_f32()
        .collect();
    let mut cells = [false; 4];
    for uv in &uvs {
        let column = (uv[0] * 2.0).floor().clamp(0.0, 1.0) as usize;
        let row = (uv[1] * 2.0).floor().clamp(0.0, 1.0) as usize;
        cells[row * 2 + column] = true;
    }
    assert_eq!(cells, [true; 4], "the glTF leaf UVs do not use all 4 cells");
}

#[test]
fn lit_leaf_render_with_the_normal_map_differs_from_flat() {
    let _gpu = GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let dir = tempfile::tempdir().expect("temp dir");
    let leaf_path = dir.path().join("leaf.png");
    sample_leaf_image()
        .save(&leaf_path)
        .expect("save the leaf image");
    let params = TreeParams {
        seed: 51,
        leaf_density: 0.9,
        leaf_count_per_meter: 48.0,
        leaf_placement: LeafPlacement::Mesh,
        ..TreeParams::default()
    };
    let tree = generate(&params);
    let bounds = Bounds::from_meshes(&[&tree.leaves]);
    let leaves_only = TreeMesh {
        bark: MeshData::default(),
        roots: MeshData::default(),
        leaves: tree.leaves.clone(),
        bounds,
        skeleton: Default::default(),
        bark_tube: Vec::new(),
        leaf_tube: Vec::new(),
    };
    let base = Materials {
        leaf_texture: leaf_path.to_string_lossy().into_owned(),
        leaf_roughness: 0.0,
        ..Materials::default()
    };
    let with_normal = Materials {
        leaf_normal: 1.0,
        ..base.clone()
    };
    let flat = Materials {
        leaf_normal: 0.0,
        ..base.clone()
    };
    let size = [360u32, 280u32];
    let view_proj =
        grove::preview::view_projection(bounds, 360, 280, grove::preview::DEFAULT_AZIMUTH);
    let render = |materials: &Materials| match grove::gpu::render(
        &leaves_only,
        materials,
        view_proj,
        size,
        grove::gpu::Backdrop::Transparent,
    ) {
        Ok(frame) => Some(frame.image),
        Err(error) if grove::gpu::is_no_adapter(&error) => None,
        Err(error) => panic!("the GPU render failed: {error}"),
    };
    let Some(mapped) = render(&with_normal) else {
        return;
    };
    let plain = render(&flat).expect("the flat render");
    let mut leaf_pixels = 0usize;
    let mut changed = 0usize;
    for (a, b) in mapped.pixels().zip(plain.pixels()) {
        if a[3] == 0 && b[3] == 0 {
            continue;
        }
        leaf_pixels += 1;
        let diff = (a[0] as i32 - b[0] as i32).abs()
            + (a[1] as i32 - b[1] as i32).abs()
            + (a[2] as i32 - b[2] as i32).abs();
        if diff > 3 {
            changed += 1;
        }
    }
    assert!(leaf_pixels > 100, "the render has no leaf pixels");
    assert!(
        changed > 20,
        "the normal map changed only {changed} of {leaf_pixels} leaf pixels"
    );
}

#[test]
fn tropical_leaf_shapes_build_real_meshes() {
    use grove::tree::leaf::{FROND_PAIRS, LeafSpec};
    let area = |points: &[[f32; 2]]| {
        let mut sum = 0.0f32;
        for index in 0..points.len() {
            let next = (index + 1) % points.len();
            sum += points[index][0] * points[next][1] - points[next][0] * points[index][1];
        }
        sum * 0.5
    };
    for kind in LeafShapeKind::ALL {
        let points = outline(kind);
        assert!(
            points.len() >= 8,
            "{kind:?}: outline has {} points",
            points.len()
        );
        let spec = solid(kind);
        let mesh = leaf_mesh(&spec);
        assert_eq!(
            mesh.triangle_count(),
            spec.triangles(),
            "{kind:?}: triangle count does not match the mesh"
        );
        assert_eq!(
            mesh.positions.len(),
            spec.vertices(),
            "{kind:?}: vertex count does not match the mesh"
        );
        assert!(
            mesh.positions
                .iter()
                .flatten()
                .all(|value| value.is_finite()),
            "{kind:?}: non-finite vertex"
        );
        let bounds = Bounds::from_meshes(&[&mesh]);
        assert!(
            bounds.size().x > 0.01 && bounds.size().y > 0.09,
            "{kind:?}: flat leaf mesh {:?}",
            bounds.size()
        );
        assert!(area(&points).abs() > 0.05, "{kind:?}: tiny outline");
    }
    // The split monstera outline is concave: it has notches cut toward the
    // midrib, so its area is well below the convex hull of the same points.
    let split = outline(LeafShapeKind::Split);
    let mut reflex = 0usize;
    for index in 0..split.len() {
        let a = split[(index + split.len() - 1) % split.len()];
        let b = split[index];
        let c = split[(index + 1) % split.len()];
        let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if cross < -1e-6 {
            reflex += 1;
        }
    }
    assert!(reflex >= 4, "the split leaf has only {reflex} notches");
    let hull = convex_hull_area(&split);
    assert!(
        area(&split).abs() < hull * 0.72,
        "the split notches cut too little: {} of hull {hull}",
        area(&split).abs()
    );
    // The compound frond is its own mesh: a midrib, paired pinnae and a tip.
    let frond = LeafSpec {
        kind: LeafShapeKind::Frond,
        form: LeafForm::Folded,
        length: 0.6,
        width: 0.26,
        fold_degrees: 10.0,
        thickness: 0.0,
        stem: 0.0,
        custom: None,
    };
    assert!(frond.is_frond());
    let mesh = leaf_mesh(&frond);
    assert_eq!(mesh.triangle_count(), FROND_PAIRS * 2 * 4 + 16 + 4);
    assert_eq!(mesh.triangle_count(), frond.triangles());
    assert_eq!(mesh.positions.len(), frond.vertices());
    let bounds = Bounds::from_meshes(&[&mesh]);
    assert!(bounds.size().y > 0.55, "frond length {:?}", bounds.size());
    assert!(
        bounds.size().x > 0.1,
        "frond pinnae spread {:?}",
        bounds.size()
    );
    // A whole crown of fronds keeps the mesh count exact.
    let mut params = TreeParams {
        leaf_shape_kind: LeafShapeKind::Frond,
        leaf_placement: LeafPlacement::Mesh,
        leaf_mesh: true,
        leaf_size: 0.5,
        leaf_aspect: 0.42,
        leaf_density: 0.7,
        levels: 2,
        ..TreeParams::default()
    };
    params.leaf_count_per_meter = 10.0;
    let tree = generate(&params);
    assert!(tree.leaves.triangle_count() > 0);
    assert_eq!(
        tree.leaves.triangle_count() % mesh.triangle_count(),
        0,
        "every crown leaf is one whole frond mesh"
    );
}

fn convex_hull_area(points: &[[f32; 2]]) -> f32 {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| {
        a[0].partial_cmp(&b[0])
            .unwrap()
            .then(a[1].partial_cmp(&b[1]).unwrap())
    });
    let cross = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut lower: Vec<[f32; 2]> = Vec::new();
    for &p in &sorted {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<[f32; 2]> = Vec::new();
    for &p in sorted.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    let mut area = 0.0f32;
    for index in 0..lower.len() {
        let next = (index + 1) % lower.len();
        area += lower[index][0] * lower[next][1] - lower[next][0] * lower[index][1];
    }
    (area * 0.5).abs()
}
