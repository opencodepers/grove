//! Dynamic environment updates: moving one obstacle rebuilds only the trees
//! its reach touches, far trees keep byte-identical meshes, the refreshed
//! forest matches a full rebuild, and temperature, sun, slope limit, terrain
//! and ecosystem edits rebuild only what changes.

use grove::model::{Materials, RootObstacle, TreeParams};
use grove::tree::environment::{Environment, TerrainSource};
use grove::tree::forest::{self, ForestCamera, ForestParams, ForestScene};

fn params() -> TreeParams {
    TreeParams {
        branch_count: 4,
        children_per_split: 2,
        levels: 2,
        leaf_density: 0.3,
        radial_segments: 4,
        segments_per_branch: 2,
        ..TreeParams::default()
    }
}

fn env() -> Environment {
    Environment {
        on: true,
        ..Environment::default()
    }
}

fn test_forest() -> ForestParams {
    ForestParams {
        count: 16,
        width: 44.0,
        depth: 44.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 8,
        environment: env(),
        ..ForestParams::default()
    }
}

fn camera(params: &TreeParams) -> ForestCamera {
    ForestCamera::new(glam::Vec3::new(0.0, 16.0, 54.0), 50.0, params, 4)
}

/// Every float and index of a mesh as raw little-endian bytes.
fn mesh_bytes(mesh: &grove::mesh::TreeMesh) -> Vec<u8> {
    fn floats(out: &mut Vec<u8>, values: &[f32]) {
        for value in values {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    fn data(out: &mut Vec<u8>, data: &grove::mesh::MeshData) {
        floats(
            out,
            &data.positions.iter().flatten().copied().collect::<Vec<_>>(),
        );
        floats(
            out,
            &data.normals.iter().flatten().copied().collect::<Vec<_>>(),
        );
        floats(out, &data.uvs.iter().flatten().copied().collect::<Vec<_>>());
        floats(
            out,
            &data.colors.iter().flatten().copied().collect::<Vec<_>>(),
        );
        for index in &data.indices {
            out.extend_from_slice(&index.to_le_bytes());
        }
    }
    let mut out = Vec::new();
    data(&mut out, &mesh.bark);
    data(&mut out, &mesh.roots);
    data(&mut out, &mesh.leaves);
    out
}

#[test]
fn moving_one_obstacle_rebuilds_near_trees_and_keeps_far_trees_byte_identical() {
    let base = params();
    let forest = test_forest();
    let cam = camera(&base);
    let instances = forest::instances(&forest);
    assert_eq!(instances.len(), 16);
    // Put one obstacle right on the first tree and build the forest.
    let home = instances[0].position;
    let mut params_near = base.clone();
    params_near.roots.obstacles = vec![RootObstacle {
        center: home,
        radius: 5.0,
        height: 2.5,
    }];
    let mut scene = ForestScene::build(&params_near, &forest, 1.0, &cam, None);
    let before: Vec<(u32, [f32; 2], Vec<u8>)> = scene
        .trees
        .iter()
        .map(|tree| {
            (
                tree.instance.index,
                tree.instance.position,
                mesh_bytes(&tree.mesh),
            )
        })
        .collect();

    // Move the same obstacle to the far side: near the last tree.
    let far = instances[15].position;
    let mut params_moved = base.clone();
    params_moved.roots.obstacles = vec![RootObstacle {
        center: far,
        radius: 5.0,
        height: 2.5,
    }];
    let report = scene.refresh(
        &params_moved,
        &Materials::default(),
        &forest,
        None,
        1.0,
        &cam,
    );
    assert!(
        report.trees_rebuilt >= 1,
        "the trees around the moved obstacle rebuild: {}",
        report.trees_rebuilt
    );
    assert!(
        report.trees_rebuilt < scene.len(),
        "far trees are not rebuilt: {} of {}",
        report.trees_rebuilt,
        scene.len()
    );
    assert!(report.tiles >= 1 && report.tiles <= report.trees_rebuilt);
    assert!(report.ms >= 0.0);

    // Far trees keep their exact mesh bytes. Distance from the old and new
    // obstacle centre is well past the obstacle radius plus tree reach.
    let mut changed = 0usize;
    let mut unchanged = 0usize;
    for tree in &scene.trees {
        let old = before
            .iter()
            .find(|(key, _, _)| *key == tree.instance.index)
            .expect("tree kept its key");
        let distance = |center: [f32; 2]| {
            ((tree.instance.position[0] - center[0]).powi(2)
                + (tree.instance.position[1] - center[1]).powi(2))
            .sqrt()
        };
        let now = mesh_bytes(&tree.mesh);
        if now == old.2 {
            unchanged += 1;
        } else {
            changed += 1;
            assert!(
                distance(home) < 14.0 || distance(far) < 14.0,
                "only trees near the old or new obstacle may change (tree {})",
                tree.instance.index
            );
        }
        if distance(home) > 26.0 && distance(far) > 26.0 {
            assert_eq!(now, old.2, "a far tree must be byte-identical");
        }
    }
    assert!(changed >= 1, "some tree's mesh changes");
    assert!(
        report.trees_rebuilt >= changed,
        "every changed tree is rebuilt: {} rebuilt, {changed} changed",
        report.trees_rebuilt
    );
    assert!(unchanged > 0);

    // A refresh must equal a full rebuild of the same forest, tree for tree.
    let fresh = ForestScene::build(&params_moved, &forest, 1.0, &cam, None);
    assert_eq!(fresh.len(), scene.len());
    for (left, right) in scene.trees.iter().zip(&fresh.trees) {
        assert_eq!(left.instance, right.instance);
        assert_eq!(left.stage, right.stage);
        assert_eq!(left.species_name, right.species_name);
        assert_eq!(
            mesh_bytes(&left.mesh),
            mesh_bytes(&right.mesh),
            "refreshed tree {} must match a full rebuild",
            left.instance.index
        );
    }
}

#[test]
fn adding_and_removing_an_obstacle_counts_only_trees_in_range() {
    let base = params();
    let forest = test_forest();
    let cam = camera(&base);
    let instances = forest::instances(&forest);
    let mut scene = ForestScene::build(&base, &forest, 1.0, &cam, None);
    let before: Vec<Vec<u8>> = scene
        .trees
        .iter()
        .map(|tree| mesh_bytes(&tree.mesh))
        .collect();

    // Add an obstacle at the centre of the forest.
    let mut added = base.clone();
    added.roots.obstacles = vec![RootObstacle {
        center: instances[7].position,
        radius: 3.5,
        height: 2.0,
    }];
    let report = scene.refresh(&added, &Materials::default(), &forest, None, 1.0, &cam);
    assert!(report.trees_rebuilt >= 1 && report.trees_rebuilt < scene.len());
    for (tree, old) in scene.trees.iter().zip(&before) {
        if mesh_bytes(&tree.mesh) == *old {
            continue;
        }
        let dx = tree.instance.position[0] - instances[7].position[0];
        let dz = tree.instance.position[1] - instances[7].position[1];
        assert!(
            (dx * dx + dz * dz).sqrt() < 12.0,
            "only trees near the added obstacle rebuild"
        );
    }

    // Remove it again: the bent trees rebuild to their original shape and
    // every tree matches its first-build bytes again.
    let report = scene.refresh(&base, &Materials::default(), &forest, None, 1.0, &cam);
    assert!(
        report.trees_rebuilt >= 1 && report.trees_rebuilt < scene.len(),
        "only the trees bent by the obstacle rebuild: {} of {}",
        report.trees_rebuilt,
        scene.len()
    );
    let after: Vec<Vec<u8>> = scene
        .trees
        .iter()
        .map(|tree| mesh_bytes(&tree.mesh))
        .collect();
    assert_eq!(before, after, "removing the obstacle restores every tree");
}

#[test]
fn terrain_sun_temperature_slope_and_ecosystem_changes_rebuild_only_what_changes() {
    let base = params();
    let mut hills = env();
    hills.terrain = TerrainSource::Procedural;
    hills.height_scale = 5.0;
    hills.wavelength = 30.0;
    let forest = ForestParams {
        count: 12,
        width: 36.0,
        depth: 36.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 5,
        environment: hills.clone(),
        ..ForestParams::default()
    };
    let cam = camera(&base);
    let mut scene = ForestScene::build(&base, &forest, 1.0, &cam, None);
    let before: Vec<(u32, Vec<u8>, f32)> = scene
        .trees
        .iter()
        .map(|tree| {
            (
                tree.instance.index,
                mesh_bytes(&tree.mesh),
                tree.growth_speed,
            )
        })
        .collect();

    // Sun: the light on each tree changes, so trees rebuild; hills stay.
    let mut moved_sun = hills.clone();
    moved_sun.sun_azimuth = 300.0;
    moved_sun.sun_elevation = 20.0;
    let mut forest_sun = forest.clone();
    forest_sun.environment = moved_sun;
    let report = scene.refresh(&base, &Materials::default(), &forest_sun, None, 1.0, &cam);
    assert!(report.trees_rebuilt <= scene.len());
    if report.trees_rebuilt < scene.len() {
        let any_same = scene
            .trees
            .iter()
            .zip(&before)
            .any(|(tree, old)| mesh_bytes(&tree.mesh) == old.1);
        assert!(any_same, "trees with the same light keep their bytes");
    }
    // Return to the first sun: the refresh equals a full rebuild.
    let _ = scene.refresh(&base, &Materials::default(), &forest, None, 1.0, &cam);
    let fresh = ForestScene::build(&base, &forest, 1.0, &cam, None);
    for (left, right) in scene.trees.iter().zip(&fresh.trees) {
        assert_eq!(mesh_bytes(&left.mesh), mesh_bytes(&right.mesh));
    }

    // A steeper slope limit on flat or gentle ground rebuilds only the trees
    // whose growth multiplier changes.
    let mut steep = hills.clone();
    steep.slope_limit = 12.0;
    let mut forest_slope = forest.clone();
    forest_slope.environment = steep;
    let _ = scene.refresh(&base, &Materials::default(), &forest_slope, None, 1.0, &cam);
    let fresh_slope = ForestScene::build(&base, &forest_slope, 1.0, &cam, None);
    for (left, right) in scene.trees.iter().zip(&fresh_slope.trees) {
        assert_eq!(mesh_bytes(&left.mesh), mesh_bytes(&right.mesh));
    }

    // Start again from the first sun and the first slope limit.
    let _ = scene.refresh(&base, &Materials::default(), &forest, None, 1.0, &cam);
    // Temperature only changes site growth speed. With a fixed stage and no
    // age there is nothing to rebuild: every mesh stays the same.
    let mut forest_cold = forest.clone();
    let mut cold_env = hills.clone();
    cold_env.temperature = -20.0;
    forest_cold.environment = cold_env;
    let report = scene.refresh(&base, &Materials::default(), &forest_cold, None, 1.0, &cam);
    assert_eq!(
        report.trees_rebuilt, 0,
        "temperature leaves the fixed stage"
    );
    for (tree, old) in scene.trees.iter().zip(&before) {
        assert_eq!(mesh_bytes(&tree.mesh), old.1);
    }

    // Terrain height: raised hills move ground heights and rebuild affected
    // trees; the result matches a full rebuild.
    let mut tall = hills.clone();
    tall.height_scale = 7.5;
    let mut forest_tall = forest.clone();
    forest_tall.environment = tall;
    let report = scene.refresh(&base, &Materials::default(), &forest_tall, None, 1.0, &cam);
    assert!(report.trees_rebuilt >= 1);
    assert!(report.trees_rebuilt <= scene.len());
    let fresh_tall = ForestScene::build(&base, &forest_tall, 1.0, &cam, None);
    for (left, right) in scene.trees.iter().zip(&fresh_tall.trees) {
        assert_eq!(left.instance.ground_height, right.instance.ground_height);
        assert_eq!(mesh_bytes(&left.mesh), mesh_bytes(&right.mesh));
    }

    // Ecosystem edit: an exclusion removes some trees and rebuilds none of
    // the survivors.
    let mut thin = ForestParams {
        ecosystem: grove::tree::ecosystem::Ecosystem {
            on: true,
            spacing: 9.0,
            ..Default::default()
        },
        ..forest.clone()
    };
    thin.environment = hills.clone();
    let start = ForestScene::build(&base, &forest, 1.0, &cam, None);
    let start_bytes: Vec<(u32, Vec<u8>)> = start
        .trees
        .iter()
        .map(|tree| (tree.instance.index, mesh_bytes(&tree.mesh)))
        .collect();
    let start_trees = start.trees.clone();
    let mut eco_scene = start;
    let report = eco_scene.refresh(&base, &Materials::default(), &thin, None, 1.0, &cam);
    assert!(
        eco_scene.len() < start_bytes.len(),
        "competition thins the stand"
    );
    assert!(
        report.trees_rebuilt < eco_scene.len(),
        "some survivors keep their built mesh: {} of {}",
        report.trees_rebuilt,
        eco_scene.len()
    );
    let mut same_place = 0;
    for tree in &eco_scene.trees {
        let Some(start_tree) = start_trees
            .iter()
            .find(|start_tree| start_tree.instance.index == tree.instance.index)
        else {
            continue;
        };
        if start_tree.instance.position == tree.instance.position {
            same_place += 1;
            assert_eq!(
                mesh_bytes(&tree.mesh),
                mesh_bytes(&start_tree.mesh),
                "an unmoved survivor keeps its exact mesh"
            );
        }
    }
    assert!(same_place >= 1, "some trees stay in place after thinning");
}
