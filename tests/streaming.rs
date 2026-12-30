//! Streaming large forests: 20,000 placed trees, only visible tiles resident,
//! a camera move that enters and leaves tiles, a one-tile edit and the
//! streaming settings round-trip.

use glam::Vec3;
use grove::model::TreeParams;
use grove::tree::forest::{self, ForestCamera, ForestParams};
use grove::tree::paint::{PaintBrush, PaintMode, PaintStroke};
use grove::tree::streaming::{
    self, Streaming, StreamingForest, TILE_SIZE, instance_count, instances_in_tiles, tile_bounds,
    tile_in_view, tile_key, tiles_from_instances, visible_tiles,
};
use std::collections::BTreeSet;
use std::time::Instant;

const WIDTH: f32 = 800.0;
const DEPTH: f32 = 800.0;
const VIEW_DISTANCE: f32 = 250.0;
const ASPECT: f32 = 16.0 / 9.0;

fn large_forest() -> ForestParams {
    ForestParams {
        count: 20_000,
        width: WIDTH,
        depth: DEPTH,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 41,
        streaming: Streaming {
            on: true,
            tile_size: TILE_SIZE,
            view_distance: VIEW_DISTANCE,
        },
        ..ForestParams::default()
    }
}

fn camera(eye: Vec3) -> ForestCamera {
    ForestCamera::new(eye, 55.0, &TreeParams::default(), 4)
}

fn far_camera() -> ForestCamera {
    camera(Vec3::new(0.0, 35.0, 330.0))
}

fn near_camera() -> ForestCamera {
    camera(Vec3::new(0.0, 30.0, 120.0))
}

fn stream_settings() -> Streaming {
    large_forest().streaming
}

fn signature(trees: &[grove::tree::forest::TreeInstance]) -> BTreeSet<(u32, u64)> {
    trees
        .iter()
        .map(|tree| (tree.index, tree.seed_offset))
        .collect()
}

#[test]
fn twenty_thousand_trees_are_indexed_into_tiles_without_building_meshes() {
    let forest = large_forest();
    let placed = forest::instances(&forest);
    assert_eq!(placed.len(), 20_000, "the forest places 20,000 trees");

    let started = Instant::now();
    let streamer = StreamingForest::new(&forest);
    let index_ms = started.elapsed().as_secs_f64() * 1000.0;
    eprintln!(
        "20,000-tree index: {:.1} ms, {} tiles, {} resident",
        index_ms,
        streamer.total_tiles(),
        streamer.resident_tiles()
    );

    assert_eq!(streamer.total_trees(), 20_000);
    assert_eq!(streamer.resident_tiles(), 0, "indexing holds no meshes");
    assert_eq!(streamer.resident_trees(), 0);
    assert_eq!(
        streamer.total_tiles(),
        tiles_from_instances(placed.iter().copied(), TILE_SIZE).len()
    );
    // 800 m / 32 m = 25 columns and 25 rows at most; a full even scatter
    // fills nearly every tile.
    // The area straddles the origin, so a side of 25 tiles spans 26 tile
    // columns and the whole square has 26 x 26 = 676 tiles at most.
    let max_tiles =
        (((WIDTH / TILE_SIZE).ceil() as usize) + 1) * (((DEPTH / TILE_SIZE).ceil() as usize) + 1);
    assert_eq!(max_tiles, 676);
    assert!(
        streamer.total_tiles() > max_tiles * 9 / 10 && streamer.total_tiles() <= max_tiles,
        "tile count {} out of {}",
        streamer.total_tiles(),
        max_tiles
    );
    assert_eq!(
        streaming::tile_count(streamer.tiles()),
        streamer.total_tiles()
    );
    assert_eq!(instance_count(streamer.tiles()), 20_000);

    let mut seen = 0usize;
    for (key, list) in streamer.tiles() {
        assert!(!list.is_empty(), "an empty tile is not indexed");
        let (min, max) = tile_bounds(*key, streamer.tile_size());
        assert!(max[0] > min[0] && max[1] > min[1]);
        for tree in list {
            assert_eq!(tree_key(tree.position), *key, "a tree sits in its tile");
            assert!(tree.position[0] >= min[0] && tree.position[0] <= max[0]);
            assert!(tree.position[1] >= min[1] && tree.position[1] <= max[1]);
            seen += 1;
        }
    }
    assert_eq!(seen, 20_000, "every placed tree is indexed once");
    // Indexing 20,000 trees is bookkeeping only, never tree generation.
    assert!(
        index_ms < 5_000.0,
        "indexing took {index_ms:.1} ms in debug"
    );
}

fn tree_key(position: [f32; 2]) -> (i32, i32) {
    tile_key(position, TILE_SIZE)
}

#[test]
fn only_tiles_in_the_camera_view_are_resident() {
    let forest = large_forest();
    let placed = forest::instances(&forest);
    let mut streamer = StreamingForest::new(&forest);
    let cam = far_camera();

    let started = Instant::now();
    let visible = visible_tiles(&cam, &stream_settings(), streamer.tiles(), ASPECT);
    let cull_ms = started.elapsed().as_secs_f64() * 1000.0;

    assert!(!visible.is_empty(), "the camera sees some tiles");
    assert!(
        visible.len() < streamer.total_tiles(),
        "every tile is visible: {} of {}",
        visible.len(),
        streamer.total_tiles()
    );
    // A tile directly in front of the camera is visible.
    let front = tile_key([16.0, 272.0], TILE_SIZE);
    assert!(visible.contains(&front), "front tile {front:?} was culled");
    // A tile fully behind the camera (z spans 352..384, eye z is 330) is not.
    let behind = tile_key([16.0, 368.0], TILE_SIZE);
    assert!(
        !visible.contains(&behind),
        "behind-camera tile {behind:?} is visible"
    );
    // A tile inside the view distance but far off to the side (x spans
    // 224..256, z spans 256..288) is not: its nearest point is about 236 m
    // from the eye, inside the distance, but about 72 degrees off the view
    // axis.
    let side = tile_key([240.0, 272.0], TILE_SIZE);
    assert_eq!(side, (7, 8));
    assert!(!visible.contains(&side), "side tile {side:?} is visible");
    // A tile beyond the view distance (z spans 32..64, about 266 m from an
    // eye at z 330) is not.
    let far = tile_key([16.0, 48.0], TILE_SIZE);
    assert_eq!(far, (0, 1));
    assert!(!visible.contains(&far), "far tile {far:?} is visible");

    // Every visible tile meets the frustum test with its own height box.
    for key in &visible {
        let list = streamer.tiles().get(key).expect("visible tile is indexed");
        let (min, max) = tile_bounds(*key, streamer.tile_size());
        let low = list
            .iter()
            .map(|tree| tree.ground_height)
            .fold(f32::INFINITY, f32::min)
            - 10.0;
        let high = list
            .iter()
            .map(|tree| tree.ground_height)
            .fold(f32::NEG_INFINITY, f32::max)
            + 150.0;
        assert!(
            tile_in_view(
                cam.eye,
                Vec3::new(0.0, 2.0, 0.0),
                cam.fov_degrees,
                ASPECT,
                0.1,
                VIEW_DISTANCE,
                [min[0], low, min[1]],
                [max[0], high, max[1]],
            ),
            "visible tile {key:?} failed the frustum test"
        );
    }

    let step = streamer.update_visibility(visible.clone());
    let expected: Vec<(i32, i32)> = visible.iter().copied().collect();
    assert_eq!(
        step.entered, expected,
        "first update enters every visible tile"
    );
    assert!(step.left.is_empty());
    assert_eq!(step.resident_tiles, visible.len());
    assert_eq!(step.total_tiles, streamer.total_tiles());
    assert_eq!(step.resident_trees, streamer.resident_trees());
    assert_eq!(step.total_trees, 20_000);
    assert!(step.resident_trees > 0, "visible tiles hold trees");
    assert!(
        step.resident_trees * 2 < step.total_trees,
        "most trees are out of view: {} of {}",
        step.resident_trees,
        step.total_trees
    );
    eprintln!(
        "far camera: {:.1} ms cull, {}/{} tiles resident, {}/{} trees resident",
        cull_ms, step.resident_tiles, step.total_tiles, step.resident_trees, step.total_trees
    );
    assert!(cull_ms < 500.0, "culling 20,000 trees took {cull_ms:.1} ms");
    assert!(streamer.resident_trees() < streamer.total_trees());

    // The resident instances are exactly the trees of the resident tiles.
    let resident_instances = streamer.visible_instances();
    assert_eq!(resident_instances.len(), step.resident_trees);
    assert_eq!(
        resident_instances,
        instances_in_tiles(streamer.tiles(), &visible)
    );
    for tree in &resident_instances {
        assert!(
            streamer.resident().contains(&tree_key(tree.position)),
            "resident tree outside the resident tiles"
        );
    }
    let resident_signature = signature(&resident_instances);
    let expected_signature: BTreeSet<(u32, u64)> = placed
        .iter()
        .filter(|tree| visible.contains(&tree_key(tree.position)))
        .map(|tree| (tree.index, tree.seed_offset))
        .collect();
    assert_eq!(resident_signature, expected_signature);
    assert!(
        placed.len() > resident_instances.len(),
        "trees outside the view are not resident"
    );
    // No hidden tile's tree is resident.
    for (key, list) in streamer.tiles() {
        if visible.contains(key) {
            continue;
        }
        for tree in list {
            assert!(
                !resident_signature.contains(&(tree.index, tree.seed_offset)),
                "hidden tile {key:?} leaked a tree into the resident set"
            );
        }
    }

    // The same view again changes nothing.
    let again = streamer.update_visibility(visible);
    assert!(again.entered.is_empty() && again.left.is_empty());
    assert_eq!(again.resident_trees, step.resident_trees);
}

#[test]
fn a_camera_move_enters_and_leaves_tiles_deterministically() {
    let forest = large_forest();
    let rule = stream_settings();
    let mut streamer = StreamingForest::new(&forest);
    let far = far_camera();
    let near = near_camera();

    let first = streamer.update_for_camera(&far, &rule, ASPECT);
    let far_resident = streamer.resident().clone();
    assert!(!first.entered.is_empty());

    // Move the camera 210 m closer to the forest centre.
    let moved = streamer.update_for_camera(&near, &rule, ASPECT);
    assert!(
        !moved.entered.is_empty() || !moved.left.is_empty(),
        "the camera move changed no tile"
    );
    assert!(
        moved.entered.iter().all(|key| !far_resident.contains(key)),
        "an entered tile was already resident"
    );
    assert!(
        moved.left.iter().all(|key| far_resident.contains(key)),
        "a left tile was not resident before"
    );
    let near_resident = streamer.resident().clone();
    assert_ne!(near_resident, far_resident);
    assert!(
        near_resident
            .iter()
            .all(|key| streamer.tiles().contains_key(key))
    );
    assert_eq!(
        streamer.visible_instances(),
        instances_in_tiles(streamer.tiles(), &near_resident)
    );

    // Move back: the same tiles come back and the same tiles leave.
    let back = streamer.update_for_camera(&far, &rule, ASPECT);
    assert_eq!(
        back.entered, moved.left,
        "moving back re-enters the left tiles"
    );
    assert_eq!(
        back.left, moved.entered,
        "moving back leaves the entered tiles"
    );
    assert_eq!(streamer.resident(), &far_resident);

    // The same start and the same moves give the same steps on a fresh index.
    let mut shadow = StreamingForest::new(&forest);
    assert_eq!(shadow.update_for_camera(&far, &rule, ASPECT), first);
    assert_eq!(shadow.update_for_camera(&near, &rule, ASPECT), moved);
    assert_eq!(shadow.update_for_camera(&far, &rule, ASPECT), back);
    assert_eq!(shadow.resident(), &far_resident);
}

#[test]
fn a_paint_stroke_changes_only_the_stream_tiles_under_the_brush() {
    let forest = large_forest();
    let mut streamer = StreamingForest::new(&forest);
    let cam = far_camera();
    streamer.update_for_camera(&cam, &stream_settings(), ASPECT);
    let snapshot = streamer.tiles().clone();
    let total_before = streamer.total_trees();

    // One small Add dab at the origin, radius 5 m on 32 m tiles: at most the
    // four tiles around the origin meet the brush.
    let add = PaintStroke::new(
        &PaintBrush {
            mode: PaintMode::Add,
            radius: 5.0,
            density: 0.35,
            scale: 1.0,
            rotation: 0.0,
            species: 0,
            ..PaintBrush::default()
        },
        911,
        vec![[0.0, 0.0]],
    );
    let changed = streamer.apply_stroke(&forest, &add);
    assert!(!changed.is_empty(), "the Add brush changed no tile");
    assert!(
        changed.len() <= 4,
        "a 5 m brush touched {} stream tiles",
        changed.len()
    );
    let expected: BTreeSet<(i32, i32)> = {
        let mut set = BTreeSet::new();
        for sx in tile_key([-5.0, 0.0], TILE_SIZE).0..=tile_key([5.0, 0.0], TILE_SIZE).0 {
            for sz in tile_key([0.0, -5.0], TILE_SIZE).1..=tile_key([0.0, 5.0], TILE_SIZE).1 {
                set.insert((sx, sz));
            }
        }
        set
    };
    assert!(
        changed.iter().all(|key| expected.contains(key)),
        "changed tiles {changed:?} are outside the brush tiles {expected:?}"
    );
    for (key, list) in &snapshot {
        if changed.contains(key) {
            continue;
        }
        assert_eq!(
            streamer.tiles().get(key),
            Some(list),
            "untouched tile {key:?} changed"
        );
    }
    assert!(
        streamer.total_trees() > total_before,
        "the brush placed no tree"
    );
    let mut painted = 0usize;
    let mut max_painted = 0usize;
    for (key, list) in streamer.tiles() {
        let before = snapshot.get(key).map_or(0usize, |old| {
            old.iter().filter(|tree| tree.index >= 1_000_000).count()
        });
        let now = list.iter().filter(|tree| tree.index >= 1_000_000).count();
        assert!(now >= before, "a painted tree vanished from {key:?}");
        if now > before {
            assert!(
                changed.contains(key),
                "painted trees sit in unchanged tile {key:?}"
            );
            max_painted += now - before;
        }
        for tree in list.iter().filter(|tree| tree.index >= 1_000_000) {
            let distance = (tree.position[0].powi(2) + tree.position[1].powi(2)).sqrt();
            assert!(
                distance <= 5.0 + 1e-3,
                "painted tree outside the brush: {:?}",
                tree.position
            );
        }
    }
    painted += max_painted;
    assert!(painted > 0, "no painted tree found in the changed tiles");
    assert_eq!(streamer.total_trees(), total_before + painted);

    // Applying the exact same stroke again is idempotent: no tile changes.
    let repeat = streamer.apply_stroke(&forest, &add);
    assert!(
        repeat.is_empty(),
        "the same stroke changed tiles twice: {repeat:?}"
    );

    // An Erase stroke touches only the tiles under its brush as well.
    let snapshot = streamer.tiles().clone();
    let before_erase = streamer.total_trees();
    let erase = PaintStroke::new(
        &PaintBrush {
            mode: PaintMode::Erase,
            radius: 8.0,
            density: 0.5,
            scale: 1.0,
            rotation: 0.0,
            species: 0,
            ..PaintBrush::default()
        },
        177,
        vec![[0.0, 0.0]],
    );
    let erased = streamer.apply_stroke(&forest, &erase);
    let erase_expected: BTreeSet<(i32, i32)> = {
        let mut set = BTreeSet::new();
        for sx in tile_key([-8.0, 0.0], TILE_SIZE).0..=tile_key([8.0, 0.0], TILE_SIZE).0 {
            for sz in tile_key([0.0, -8.0], TILE_SIZE).1..=tile_key([0.0, 8.0], TILE_SIZE).1 {
                set.insert((sx, sz));
            }
        }
        set
    };
    assert!(!erased.is_empty(), "the Erase brush removed no tree");
    assert!(
        erased.iter().all(|key| erase_expected.contains(key)),
        "erase changed tiles {erased:?} outside {erase_expected:?}"
    );
    for (key, list) in &snapshot {
        if erased.contains(key) {
            continue;
        }
        assert_eq!(
            streamer.tiles().get(key),
            Some(list),
            "erase touched tile {key:?}"
        );
    }
    assert!(
        streamer.total_trees() < before_erase,
        "erase removed no tree"
    );
    assert_eq!(streamer.total_trees(), instance_count(streamer.tiles()));

    // Resident tiles stay consistent: every resident tile still exists and
    // removed empty tiles left the resident set.
    for key in streamer.resident() {
        assert!(
            streamer.tiles().contains_key(key),
            "resident tile {key:?} no longer exists"
        );
    }
}

#[test]
fn frustum_culling_keeps_tiles_in_view_and_culls_the_rest() {
    let eye = Vec3::new(0.0, 30.0, 200.0);
    let target = Vec3::new(0.0, 2.0, 0.0);
    let in_view = |min: [f32; 3], max: [f32; 3]| {
        tile_in_view(eye, target, 55.0, ASPECT, 0.1, 250.0, min, max)
    };
    // Directly in front and close.
    assert!(in_view([-10.0, 0.0, 100.0], [10.0, 20.0, 130.0]));
    // Directly in front, near the far plane but inside the distance.
    assert!(in_view([-10.0, 0.0, -35.0], [10.0, 20.0, -5.0]));
    // Behind the camera.
    assert!(!in_view([-10.0, 0.0, 215.0], [10.0, 20.0, 245.0]));
    // Far off to the side.
    assert!(!in_view([400.0, 0.0, 100.0], [420.0, 20.0, 130.0]));
    // Beyond the far distance.
    assert!(!in_view([-10.0, 0.0, -150.0], [10.0, 20.0, -120.0]));
    // A broad box that spans the view is visible even when its corners are
    // outside the side planes.
    assert!(in_view([-400.0, 0.0, 100.0], [400.0, 20.0, 130.0]));
    // A wide box entirely to the left is culled.
    assert!(!in_view([-260.0, 0.0, 100.0], [-180.0, 20.0, 130.0]));
    // A camera sitting on its target keeps the distance test only.
    assert!(tile_in_view(
        eye,
        eye,
        55.0,
        ASPECT,
        0.1,
        250.0,
        [-10.0, 0.0, 190.0],
        [10.0, 20.0, 210.0]
    ));
    assert!(!tile_in_view(
        eye,
        eye,
        55.0,
        ASPECT,
        0.1,
        250.0,
        [-10.0, 0.0, 500.0],
        [10.0, 20.0, 520.0]
    ));
}

#[test]
fn streaming_settings_clamp_and_round_trip() {
    let default = Streaming::default();
    assert!(!default.on);
    assert_eq!(default.tile_size, TILE_SIZE);
    assert!(default.is_default());

    let clamped = Streaming {
        on: true,
        tile_size: 0.5,
        view_distance: 1.0,
    }
    .clamped();
    assert_eq!(clamped.tile_size, *Streaming::TILE_SIZE_RANGE.start());
    assert_eq!(
        clamped.view_distance,
        *Streaming::VIEW_DISTANCE_RANGE.start()
    );
    let high = Streaming {
        on: false,
        tile_size: 900.0,
        view_distance: 99_999.0,
    }
    .clamped();
    assert_eq!(high.tile_size, *Streaming::TILE_SIZE_RANGE.end());
    assert_eq!(high.view_distance, *Streaming::VIEW_DISTANCE_RANGE.end());
    let broken = Streaming {
        on: true,
        tile_size: f32::NAN,
        view_distance: f32::INFINITY,
    }
    .clamped();
    assert_eq!(broken.tile_size, TILE_SIZE);
    assert_eq!(broken.view_distance, streaming::DEFAULT_VIEW_DISTANCE);
    assert!(!broken.is_default(), "on is not the default");
    assert!(!clamped.is_default());

    // The default forest skips the field; an enabled forest round-trips.
    let plain = ForestParams::default();
    let text = serde_json::to_string(&plain).expect("forest json");
    assert!(
        !text.contains("\"streaming\""),
        "default streaming is skipped"
    );
    let mut enabled = plain.clone();
    enabled.streaming = Streaming {
        on: true,
        tile_size: 24.0,
        view_distance: 300.0,
    };
    let text = serde_json::to_string(&enabled).expect("forest json");
    assert!(text.contains("\"streaming\""));
    let back: ForestParams = serde_json::from_str(&text).expect("parse forest");
    assert_eq!(back.streaming, enabled.streaming.clamped());
    assert_eq!(back, enabled.clamped());

    // Classic forests keep the old count and area caps.
    let classic = ForestParams {
        count: 9_000,
        width: 5_000.0,
        depth: 5_000.0,
        ..ForestParams::default()
    }
    .clamped();
    assert_eq!(classic.count, forest::MAX_COUNT);
    assert_eq!(classic.width, *ForestParams::AREA.end());
    assert_eq!(classic.depth, *ForestParams::AREA.end());

    // Streaming forests open the count and area limits.
    let big = ForestParams {
        count: 20_000,
        width: 800.0,
        depth: 800.0,
        streaming: Streaming {
            on: true,
            ..Streaming::default()
        },
        ..ForestParams::default()
    }
    .clamped();
    assert_eq!(big.count, 20_000);
    assert_eq!(big.width, 800.0);
    assert_eq!(big.resolved_count(), 20_000);
    let huge = ForestParams {
        count: 300_000,
        width: 50_000.0,
        depth: 50_000.0,
        streaming: Streaming {
            on: true,
            ..Streaming::default()
        },
        ..ForestParams::default()
    }
    .clamped();
    assert_eq!(huge.count, streaming::MAX_STREAM_COUNT);
    assert_eq!(huge.width, streaming::MAX_STREAM_AREA);
    assert_eq!(huge.depth, streaming::MAX_STREAM_AREA);

    // Area-scale water crossing: a 10 km side covers 100 km², and the
    // streaming density places the same count at that scale.
    assert!(streaming::MAX_STREAM_AREA * streaming::MAX_STREAM_AREA >= 100_000_000.0);
    let dense = ForestParams {
        placement: forest::ScatterMode::Density,
        density: 0.2,
        width: 10_000.0,
        depth: 10_000.0,
        streaming: Streaming {
            on: true,
            ..Streaming::default()
        },
        ..ForestParams::default()
    };
    assert_eq!(dense.resolved_count(), 200_000);
}
