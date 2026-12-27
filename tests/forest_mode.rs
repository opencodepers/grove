//! Forest mode proofs: scatter rules, ground height and slope limits, wind
//! stability on every tree, viewport LOD changes and a 200 tree `.glb` export.

use glam::Vec3;
use grove::export::{export_forest_glb, export_forest_glb_shared};
use grove::model::{Materials, TreeParams, Wind};
use grove::tree::forest::{self, ForestCamera, ForestParams, ForestScene, ScatterMode};
use grove::tree::forest_report;
use grove::tree::terrain::GroundKind;
use serde_json::Value;
use std::fs;

fn base_forest() -> ForestParams {
    ForestParams {
        count: 120,
        width: 60.0,
        depth: 60.0,
        spacing: 0.0,
        slope_min: 0.0,
        slope_max: 90.0,
        ..ForestParams::default()
    }
}

#[test]
fn scatter_is_deterministic_and_follows_count_and_seed() {
    let first = base_forest();
    let a = forest::instances(&first);
    let b = forest::instances(&first);
    assert_eq!(a, b, "the same seed must give the same forest");
    assert_eq!(a.len(), first.count as usize);
    assert_eq!(a[0].index, 0);
    let mut offsets: Vec<u64> = a.iter().map(|tree| tree.seed_offset).collect();
    offsets.sort_unstable();
    offsets.dedup();
    assert_eq!(offsets.len(), a.len(), "no two trees share a seed step");

    let mut other = first.clone();
    other.seed = first.seed + 1;
    let changed = forest::instances(&other);
    assert_ne!(a, changed, "another seed must move the forest");

    let mut fewer = first.clone();
    fewer.count = 40;
    let prefix = forest::instances(&fewer);
    assert_eq!(prefix.len(), 40);
    for (small, big) in prefix.iter().zip(&a) {
        assert_eq!(small.seed_offset, big.seed_offset);
        assert_eq!(small.scale, big.scale);
        assert_eq!(small.rotation_degrees, big.rotation_degrees);
    }
}

#[test]
fn density_derives_the_count_from_the_area() {
    let mut params = base_forest();
    params.placement = ScatterMode::Density;
    params.width = 100.0;
    params.depth = 100.0;
    params.density = 4.0;
    assert_eq!(params.resolved_count(), 400);
    let trees = forest::instances(&params);
    assert_eq!(trees.len(), 400);
    assert_eq!(params.count, 120, "count is left alone in Density mode");

    params.width = 20.0;
    params.depth = 20.0;
    params.density = 0.05;
    assert_eq!(params.resolved_count(), forest::MIN_COUNT);

    params.density = 100.0;
    params.width = 200.0;
    params.depth = 200.0;
    assert_eq!(params.resolved_count(), forest::MAX_COUNT);

    let mut by_count = base_forest();
    by_count.placement = ScatterMode::Count;
    assert_eq!(by_count.resolved_count(), by_count.count);
}

#[test]
fn spacing_keeps_tree_bases_apart() {
    let mut params = base_forest();
    params.count = 300;
    params.width = 60.0;
    params.depth = 60.0;
    params.spacing = 4.0;
    params.jitter = 0.9;
    let trees = forest::instances(&params);
    assert!(trees.len() > 100, "the area still holds many trees");
    for (i, a) in trees.iter().enumerate() {
        for b in trees.iter().skip(i + 1) {
            let dx = a.position[0] - b.position[0];
            let dz = a.position[1] - b.position[1];
            let distance = (dx * dx + dz * dz).sqrt();
            assert!(
                distance >= params.spacing - 1e-3,
                "trees {i} and {} overlap at {distance:.3} m",
                b.index
            );
        }
    }

    // A spacing that cannot fit the asked count drops the trees it cannot
    // place instead of overlapping them or hanging.
    params.count = 80;
    params.width = 10.0;
    params.depth = 10.0;
    params.spacing = 8.0;
    let packed = forest::instances(&params);
    assert!(packed.len() < params.count as usize);
    assert!(!packed.is_empty());
}

#[test]
fn heightfield_ground_and_slope_limits_hold() {
    let mut params = base_forest();
    params.count = 300;
    params.width = 80.0;
    params.depth = 80.0;
    params.spacing = 0.0;
    params.ground = GroundKind::Heightfield;
    params.hill_height = 12.0;
    params.hill_scale = 34.0;
    params.slope_min = 4.0;
    params.slope_max = 16.0;
    let trees = forest::instances(&params);
    assert!(!trees.is_empty());
    for tree in &trees {
        let (x, z) = (tree.position[0], tree.position[1]);
        let height = params.height_at(x, z);
        let slope = params.slope_at(x, z);
        assert_eq!(tree.ground_height, height, "base follows the heightfield");
        assert!((tree.origin().y - height).abs() < 1e-5);
        assert!(
            (4.0 - 1e-3..=16.0 + 1e-3).contains(&slope),
            "slope {slope:.2} outside the limit at {x:.1}, {z:.1}"
        );
    }
    let mut flat = base_forest();
    flat.ground = GroundKind::Flat;
    let flat_trees = forest::instances(&flat);
    assert!(flat_trees.iter().all(|tree| tree.ground_height == 0.0));
    assert!(
        flat_trees
            .iter()
            .all(|tree| (tree.origin().y - 0.0).abs() < 1e-6)
    );

    // A slope range that no spot reaches leaves the forest empty.
    let mut rejected = flat.clone();
    rejected.slope_min = 5.0;
    rejected.slope_max = 20.0;
    assert!(forest::instances(&rejected).is_empty());

    let mut steep = params.clone();
    steep.slope_min = 89.0;
    steep.slope_max = 90.0;
    assert!(forest::instances(&steep).is_empty());
}

#[test]
fn forest_wind_moves_trunk_and_leaves_smoothly() {
    let params = TreeParams::default();
    let mut forest_params = base_forest();
    forest_params.count = 8;
    forest_params.width = 24.0;
    forest_params.depth = 24.0;
    forest_params.ground = GroundKind::Heightfield;
    forest_params.hill_height = 4.0;
    forest_params.hill_scale = 22.0;
    forest_params.spacing = 3.0;
    let mut scene = ForestScene::build_export_at(&params, &forest_params, 1.0, 1);
    assert_eq!(scene.len(), 8);
    let still: Vec<_> = scene
        .trees
        .iter()
        .map(|tree| {
            (
                tree.mesh.bark.positions.clone(),
                tree.mesh.leaves.positions.clone(),
            )
        })
        .collect();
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
    let mut last_pose: Option<Vec<Vec3>> = None;
    let mut moved_bark = false;
    let mut moved_leaves = false;
    for step in 0..120 {
        let time = step as f32 / 60.0;
        scene.pose(&wind, time);
        let mut flat = Vec::with_capacity(8 * 4000);
        for index in 0..scene.len() {
            let tree = &scene.trees[index];
            let posed = scene.posed_tree(index).expect("posed tree");
            assert_eq!(posed.bark.positions.len(), tree.mesh.bark.positions.len());
            assert_eq!(
                posed.leaves.positions.len(),
                tree.mesh.leaves.positions.len()
            );
            for (slot, position) in posed.bark.positions.iter().enumerate() {
                assert!(
                    position.iter().all(|value| value.is_finite()),
                    "bark vertex {slot} is not finite at t={time}"
                );
                let delta =
                    Vec3::from_array(*position) - Vec3::from_array(tree.mesh.bark.positions[slot]);
                assert!(
                    delta.length() < 3.0,
                    "bark moved {:.3} m at t={time}",
                    delta.length()
                );
                if delta.length() > 1e-4 {
                    moved_bark = true;
                }
            }
            for (slot, position) in posed.leaves.positions.iter().enumerate() {
                assert!(
                    position.iter().all(|value| value.is_finite()),
                    "leaf vertex {slot} is not finite at t={time}"
                );
                let delta = Vec3::from_array(*position)
                    - Vec3::from_array(tree.mesh.leaves.positions[slot]);
                assert!(
                    delta.length() < 6.0,
                    "leaf moved {:.3} m at t={time}",
                    delta.length()
                );
                if delta.length() > 1e-4 {
                    moved_leaves = true;
                }
            }
            for position in posed.leaves.positions.iter().take(400) {
                flat.push(Vec3::from_array(*position));
            }
            for position in posed.bark.positions.iter().take(80) {
                flat.push(Vec3::from_array(*position));
            }
        }
        if let Some(previous) = &last_pose {
            assert_eq!(previous.len(), flat.len());
            for (a, b) in previous.iter().zip(&flat) {
                let jump = (*a - *b).length();
                assert!(
                    jump < 0.8,
                    "wind jumped {jump:.3} m in one 60 Hz frame at t={time}"
                );
            }
        }
        last_pose = Some(flat);
    }
    assert!(moved_bark, "wind must bend the trunk and branches");
    assert!(moved_leaves, "wind must move the leaves");

    scene.reset_pose();
    for (index, tree) in still.iter().enumerate() {
        let posed = scene.posed_tree(index).expect("posed tree");
        assert_eq!(posed.bark.positions, tree.0);
        assert_eq!(posed.leaves.positions, tree.1);
    }
}

#[test]
fn viewport_lods_switch_with_distance() {
    let params = TreeParams::default();
    let mut forest_params = base_forest();
    forest_params.count = 120;
    forest_params.width = 60.0;
    forest_params.depth = 60.0;
    let near_camera = ForestCamera::new(Vec3::new(0.0, 5.0, 40.0), 40.0, &params, 4);
    let far_camera = ForestCamera::new(Vec3::new(0.0, 40.0, 190.0), 40.0, &params, 4);
    let near = ForestScene::build(&params, &forest_params, 1.0, &near_camera, None);
    let far = ForestScene::build(&params, &forest_params, 1.0, &far_camera, None);
    assert_eq!(near.len(), forest_params.count as usize);
    assert_eq!(far.len(), near.len());
    assert!(
        near.counts.level(0) > 0,
        "the near camera must show some LOD0 trees"
    );
    assert!(
        far.counts.level(0) < near.counts.level(0),
        "the far camera must drop LOD0 trees"
    );
    assert!(
        far.triangles < near.triangles,
        "LOD switching must cut the drawn triangles (near {}, far {})",
        near.triangles,
        far.triangles
    );
}

struct Glb {
    json: Value,
    bin_len: usize,
}

fn read_glb(path: &std::path::Path) -> Glb {
    let bytes = fs::read(path).expect("read glb");
    assert!(bytes.len() >= 20, "glb header is too short");
    assert_eq!(&bytes[0..4], b"glTF");
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 2);
    let declared = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    assert_eq!(declared, bytes.len(), "glb length field matches the file");
    let mut offset = 12;
    let mut json = None;
    let mut bin_len = 0;
    while offset + 8 <= bytes.len() {
        let length = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        let kind = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap());
        let body = &bytes[offset + 8..offset + 8 + length];
        if kind == 0x4E4F534A {
            json = Some(serde_json::from_slice::<Value>(body).expect("glb json"));
        } else if kind == 0x004E4942 {
            bin_len = body.len();
        }
        offset += 8 + length;
    }
    assert!(bin_len > 0, "glb has a binary buffer");
    Glb {
        json: json.expect("glb has a json chunk"),
        bin_len,
    }
}

fn mesh_triangles(glb: &Glb, mesh: &Value) -> usize {
    let accessors = glb.json["accessors"].as_array().expect("accessors");
    let mut triangles = 0;
    for primitive in mesh["primitives"].as_array().expect("primitives") {
        let count = match primitive.get("indices").and_then(|value| value.as_u64()) {
            Some(index) => accessors[index as usize]["count"].as_u64().unwrap() as usize / 3,
            None => {
                let position = &primitive["attributes"]["POSITION"];
                let index = position.as_u64().expect("position accessor") as usize;
                accessors[index]["count"].as_u64().unwrap() as usize / 3
            }
        };
        triangles += count;
    }
    triangles
}

fn scene_triangles(glb: &Glb) -> usize {
    let meshes = glb.json["meshes"].as_array().expect("meshes");
    let nodes = glb.json["nodes"].as_array().expect("nodes");
    let mut total = 0;
    for node in nodes {
        if let Some(index) = node.get("mesh").and_then(|value| value.as_u64()) {
            total += mesh_triangles(glb, &meshes[index as usize]);
        }
    }
    if nodes.iter().all(|node| node.get("mesh").is_none()) {
        for mesh in meshes {
            total += mesh_triangles(glb, mesh);
        }
    }
    total
}

#[test]
fn forest_export_of_200_trees_reports_and_writes_the_counts() {
    let params = TreeParams::default();
    let materials = Materials::default();
    let forest_params = ForestParams {
        count: 200,
        width: 80.0,
        depth: 80.0,
        spacing: 2.0,
        ground: GroundKind::Heightfield,
        hill_height: 5.0,
        hill_scale: 40.0,
        slope_max: 90.0,
        ..ForestParams::default()
    };
    let lod = 2usize;
    let report = forest_report::report_at(&params, &forest_params, 1.0, lod);
    assert_eq!(report.trees, 200);
    assert_eq!(report.lod, lod);
    assert_eq!(
        report.triangles,
        report.bark_triangles + report.leaf_triangles
    );
    assert!(report.triangles > 0);
    assert_eq!(report.shared_meshes, 1);
    assert_eq!(report.separate_meshes, 200);

    let export = ForestScene::build_export_at(&params, &forest_params, 1.0, lod);
    assert_eq!(export.len(), 200);
    assert_eq!(export.triangles, report.triangles);
    assert_eq!(
        report.shared_triangles,
        export.trees[0].mesh.bark.indices.len() / 3 + export.trees[0].mesh.leaves.indices.len() / 3
    );
    let expected_y: Vec<f32> = export
        .trees
        .iter()
        .map(|tree| tree.instance.ground_height)
        .collect();

    let dir = tempfile::tempdir().expect("temp dir");
    let shared_path = dir.path().join("forest_shared.glb");
    export_forest_glb_shared(&shared_path, &export.trees, &materials).expect("shared glb");
    let shared = read_glb(&shared_path);
    assert_eq!(shared.json["meshes"].as_array().unwrap().len(), 1);
    assert_eq!(shared.json["nodes"].as_array().unwrap().len(), 200);
    assert_eq!(scene_triangles(&shared), report.shared_triangles * 200);

    let separate_path = dir.path().join("forest_separate.glb");
    export_forest_glb(&separate_path, &export.trees, &materials).expect("separate glb");
    let separate = read_glb(&separate_path);
    assert_eq!(separate.json["meshes"].as_array().unwrap().len(), 200);
    assert_eq!(separate.json["nodes"].as_array().unwrap().len(), 200);
    assert_eq!(scene_triangles(&separate), report.triangles);
    assert!(shared.bin_len > 0 && separate.bin_len > shared.bin_len);

    let nodes = separate.json["nodes"].as_array().unwrap();
    let translations: Vec<f32> = nodes
        .iter()
        .map(|node| node["translation"][1].as_f64().unwrap() as f32)
        .collect();
    assert!(
        translations.iter().any(|y| y.abs() > 0.5),
        "heightfield trees sit on their ground height"
    );
    let mut expected_sorted = expected_y.clone();
    expected_sorted.sort_by(|a, b| a.total_cmp(b));
    let mut actual_sorted = translations.clone();
    actual_sorted.sort_by(|a, b| a.total_cmp(b));
    for (expected, actual) in expected_sorted.iter().zip(&actual_sorted) {
        assert!(
            (expected - actual).abs() < 1e-4,
            "node height {actual} differs from the ground height {expected}"
        );
    }
}
