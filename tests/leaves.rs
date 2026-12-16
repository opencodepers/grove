//! The real leaf mesh: shapes, thickness, variation, placement and export.

use grove::export::export_gltf;
use grove::generator::generate;
use grove::mesh::MeshData;
use grove::model::{LeafForm, LeafPlacement, LeafShapeKind, Materials, TreeParams};
use grove::tree::leaf::{LeafSpec, LeafVariation, leaf_mesh, outline};
use grove::tree::leaf_atlas::LeafAtlas;
use image::{Rgba, RgbaImage};
use std::collections::HashMap;

fn solid(kind: LeafShapeKind) -> LeafSpec {
    LeafSpec {
        kind,
        form: LeafForm::Folded,
        length: 0.2,
        width: 0.12,
        fold_degrees: 24.0,
        thickness: 0.004,
        stem: 0.2,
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
        let mesh = leaf_mesh(spec);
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
        for (edge, count) in edges {
            assert_eq!(
                count,
                2,
                "{} edge {edge:?} is used {count} times, so the solid is not closed",
                kind.label()
            );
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
        ..flat
    };
    let flat_mesh = leaf_mesh(flat);
    let folded_mesh = leaf_mesh(folded);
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
        ..thin
    };
    let thin_mesh = leaf_mesh(thin);
    let thick_mesh = leaf_mesh(thick);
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
