//! Ground-cover painting: the same brush places and erases ground species
//! with falloff, strokes round-trip through `forest.json`, and the painted
//! layer draws in the viewport groups and in the GLB export.

use grove::agent;
use grove::app::{AppState, UiOptions};
use grove::export::forest::build_forest_gltf_with_ground_and_growth;
use grove::gpu;
use grove::model::{Materials, TreeParams};
use grove::theme::ThemeMode;
use grove::tree::forest::{self, ForestParams, ForestScene, SceneMode};
use grove::tree::ground::{self, GroundPlant};
use grove::tree::paint::{GroundPaintStroke, PaintBrush, PaintMode, PaintTarget};

fn bare_forest() -> ForestParams {
    let mut forest = ForestParams {
        count: 16,
        width: 36.0,
        depth: 36.0,
        seed: 41,
        spacing: 0.0,
        cluster_strength: 0.0,
        ..ForestParams::default()
    };
    forest.ground_layer.on = false;
    forest.ground_layer.density = 0.0;
    forest.paint = PaintBrush {
        mode: PaintMode::Add,
        radius: 6.0,
        density: 1.0,
        scale: 1.0,
        rotation: 0.0,
        species: 0,
    };
    forest.paint_target = PaintTarget::Ground;
    forest.ground_paint_species = GroundPlant::Flowers;
    forest
}

fn distance_to_segment(point: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let ap = [point[0] - a[0], point[1] - a[1]];
    let length2 = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if length2 > 1e-9 {
        ((ap[0] * ab[0] + ap[1] * ab[1]) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let closest = [a[0] + ab[0] * t, a[1] + ab[1] * t];
    ((point[0] - closest[0]).powi(2) + (point[1] - closest[1]).powi(2)).sqrt()
}

fn distance_to_stroke(point: [f32; 2], stroke: &GroundPaintStroke) -> f32 {
    let mut best = f32::INFINITY;
    for pair in stroke.points.windows(2) {
        best = best.min(distance_to_segment(point, pair[0], pair[1]));
    }
    if let Some(last) = stroke.points.last() {
        best = best.min(distance_to_segment(point, *last, *last));
    }
    best
}

#[test]
fn ground_brush_adds_species_with_falloff_and_erases() {
    let mut forest = bare_forest();
    let trees_before = forest::instances(&forest);
    assert_eq!(
        ground::instances(&forest).len(),
        0,
        "bare ground starts empty"
    );

    let seeds = [0x41_1001u64, 0x41_1002, 0x41_1003];
    let add = GroundPaintStroke::new(
        &forest.paint,
        forest.ground_paint_species,
        seeds[0],
        vec![[-3.0, 0.0], [3.0, 0.0]],
    );
    forest.ground_paint_strokes.push(add.clone());
    let planted = ground::instances(&forest);
    assert!(
        planted.len() > 40,
        "the Add brush placed {} plants",
        planted.len()
    );
    assert!(
        planted
            .iter()
            .all(|plant| plant.kind == GroundPlant::Flowers),
        "the brush placed a species it was not asked for"
    );
    assert!(
        planted
            .iter()
            .all(|plant| distance_to_stroke(plant.position, &add) <= 6.02),
        "a painted plant sits outside the brush radius"
    );
    assert!(
        planted
            .iter()
            .all(|plant| plant.position[0].abs() <= 18.0 && plant.position[1].abs() <= 18.0),
        "a painted plant sits outside the forest"
    );

    // Falloff: plants are denser near the stroke than near the rim.
    let inner = planted
        .iter()
        .filter(|plant| distance_to_stroke(plant.position, &add) <= 1.5)
        .count() as f32;
    let ring = planted
        .iter()
        .filter(|plant| distance_to_stroke(plant.position, &add) > 4.5)
        .count() as f32;
    // Area of a 6 m capsule around a 6 m stroke: 6 * 12 + pi * 36 = 185 m2.
    // Inner 1.5 m capsule: 1.5 * 12 + pi * 2.25 = 25 m2. Rim band = rest.
    let inner_density = inner / 25.0;
    let ring_density = ring
        / (6.0 * 12.0 + std::f32::consts::PI * 36.0 - (4.5 * 12.0 + std::f32::consts::PI * 20.25));
    assert!(
        inner_density > ring_density * 1.5,
        "falloff is missing: centre {inner_density:.2}/m2, rim {ring_density:.2}/m2"
    );

    // A ground stroke never touches trees, and repeats exactly from the seed.
    assert_eq!(forest::instances(&forest), trees_before);
    assert_eq!(ground::instances(&forest), planted);

    // A second stroke with another species leaves the first plants alone.
    let mut fern_forest = forest.clone();
    fern_forest.ground_paint_species = GroundPlant::Ferns;
    let fern = GroundPaintStroke::new(
        &fern_forest.paint,
        GroundPlant::Ferns,
        seeds[1],
        vec![[9.0, 9.0]],
    );
    fern_forest.ground_paint_strokes.push(fern);
    let mixed = ground::instances(&fern_forest);
    let flowers = mixed
        .iter()
        .filter(|plant| plant.kind == GroundPlant::Flowers)
        .count();
    let ferns = mixed
        .iter()
        .filter(|plant| plant.kind == GroundPlant::Ferns)
        .count();
    assert_eq!(flowers, planted.len(), "the fern stroke moved flowers");
    assert!(ferns > 20, "the fern stroke placed {ferns} ferns");

    // Erase: the same brush with Erase mode thins the plants under it and
    // leaves the rest of the stand.
    let mut erased_forest = forest.clone();
    let mut erase_brush = forest.paint.clone();
    erase_brush.mode = PaintMode::Erase;
    erase_brush.radius = 3.0;
    let erase = GroundPaintStroke::new(
        &erase_brush,
        GroundPlant::Flowers,
        seeds[2],
        vec![[0.0, 0.0]],
    );
    erased_forest.ground_paint_strokes.push(erase.clone());
    let erased = ground::instances(&erased_forest);
    assert!(
        erased.len() < planted.len(),
        "the Erase brush removed nothing: {} to {}",
        planted.len(),
        erased.len()
    );
    assert!(
        erased.len() > planted.len() * 3 / 5,
        "the Erase brush wiped the whole stand: {} to {}",
        planted.len(),
        erased.len()
    );
    let erased_ids: std::collections::BTreeSet<(u64, u32)> = erased
        .iter()
        .map(|plant| (plant.seed, plant.position[0].to_bits()))
        .collect();
    let removed: Vec<_> = planted
        .iter()
        .filter(|plant| !erased_ids.contains(&(plant.seed, plant.position[0].to_bits())))
        .collect();
    assert!(!removed.is_empty(), "the erase stroke removed no plant");
    assert!(
        removed
            .iter()
            .all(|plant| distance_to_stroke(plant.position, &erase) <= 3.02),
        "the erase stroke removed a plant outside its radius"
    );
    // Removing every plant is impossible for a soft erase: the rim thins.
    let outer_original = planted
        .iter()
        .filter(|plant| distance_to_stroke(plant.position, &erase) > 2.0)
        .count();
    let outer_left = erased
        .iter()
        .filter(|plant| distance_to_stroke(plant.position, &erase) > 2.0)
        .count();
    assert!(
        outer_left > outer_original / 2,
        "erase is not soft at the rim: {outer_left} of {outer_original} left"
    );
}

#[test]
fn ground_paint_strokes_round_trip_through_forest_json_and_load() {
    let mut forest = bare_forest();
    let add = GroundPaintStroke::new(
        &forest.paint,
        GroundPlant::Flowers,
        101,
        vec![[-2.0, 0.0], [2.0, 0.0]],
    );
    forest.ground_paint_strokes.push(add);
    let mut erase_brush = forest.paint.clone();
    erase_brush.mode = PaintMode::Erase;
    erase_brush.radius = 2.5;
    let erase = GroundPaintStroke::new(&erase_brush, GroundPlant::Flowers, 202, vec![[0.0, 0.0]]);
    forest.ground_paint_strokes.push(erase);
    forest.ground_paint_species = GroundPlant::Ferns;

    let params = TreeParams::default();
    let trees = ForestScene::build_export(&params, &forest, 1.0);
    let dir = tempfile::tempdir().expect("temp dir");
    let model = dir.path().join("forest.glb");
    grove::export::export_forest_json_beside_with(&model, &forest, &trees.trees)
        .expect("write forest.json");
    let text = std::fs::read_to_string(dir.path().join("forest.json")).expect("forest.json");
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(
        value["ground_paint_strokes"]
            .as_array()
            .map(|list| list.len()),
        Some(2),
        "top-level ground_paint_strokes must list both strokes"
    );
    assert_eq!(value["paint_target"], "ground");
    assert_eq!(value["ground_paint_species"], "ferns");
    assert_eq!(value["forest"]["paint_target"], "ground");
    assert_eq!(
        value["forest"]["ground_paint_strokes"]
            .as_array()
            .map(|list| list.len()),
        Some(2)
    );

    let loaded = agent::load_forest_file(&dir.path().join("forest.json")).expect("load forest");
    assert_eq!(loaded.ground_paint_strokes.len(), 2);
    assert_eq!(loaded.ground_paint_strokes[0].species, GroundPlant::Flowers);
    assert_eq!(loaded.ground_paint_strokes[1].mode, PaintMode::Erase);
    assert_eq!(loaded.ground_paint_species, GroundPlant::Ferns);
    assert_eq!(loaded.paint_target, PaintTarget::Ground);
    assert_eq!(
        ground::instances(&loaded),
        ground::instances(&forest),
        "reloaded strokes rebuild the same ground plants"
    );

    // Scene files carry the strokes too.
    let mut scene = grove::scene::SceneFile::new(
        TreeParams::default(),
        Materials::default(),
        grove::model::Wind::default(),
        2,
        1.0,
    );
    scene.mode = SceneMode::Forest;
    scene.forest = forest.clone();
    let back = grove::scene::SceneFile::from_json(&scene.to_json().expect("scene json"))
        .expect("scene back");
    assert_eq!(
        back.forest.ground_paint_strokes,
        forest.ground_paint_strokes
    );
    assert_eq!(back.forest.ground_paint_species, GroundPlant::Ferns);
    assert_eq!(back.forest.paint_target, PaintTarget::Ground);
}

#[test]
fn painted_ground_draws_in_viewport_groups_and_glb_export() {
    let mut forest = bare_forest();
    forest.ground_paint_strokes.push(GroundPaintStroke::new(
        &forest.paint,
        GroundPlant::Flowers,
        303,
        vec![[0.0, 0.0]],
    ));
    forest.ground_paint_species = GroundPlant::Moss;
    forest.ground_paint_strokes.push(GroundPaintStroke::new(
        &forest.paint,
        GroundPlant::Moss,
        404,
        vec![[8.0, 4.0]],
    ));
    let params = TreeParams::default();
    let scene = ForestScene::build_export(&params, &forest, 1.0);
    let groups = scene.instance_groups(glam::Vec3::new(0.0, 20.0, 40.0));
    let flowers = groups
        .iter()
        .find(|group| group.name == "ground_flowers")
        .expect("ground_flowers group");
    assert_eq!(flowers.species, usize::MAX, "ground groups are marked");
    assert!(!flowers.leaves.is_empty(), "the painted group has a mesh");
    assert!(flowers.materials.two_sided);
    assert_eq!(flowers.instances.len(), 1);
    assert!(
        groups.iter().any(|group| group.name == "ground_moss"),
        "the second painted species has its own group"
    );
    let layer = ground::layer(&forest);
    let ground_groups = groups
        .iter()
        .filter(|group| group.species == usize::MAX)
        .count();
    assert_eq!(
        ground_groups,
        layer
            .kinds
            .iter()
            .filter(|kind| !kind.mesh.is_empty())
            .count()
    );

    // The GLB export carries one node and material per painted kind.
    let materials = Materials::default();
    let (doc, _bin) =
        build_forest_gltf_with_ground_and_growth(&scene.trees, &materials, Some(&layer), None)
            .expect("gltf");
    let names: Vec<String> = doc["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .filter_map(|node| node["name"].as_str().map(str::to_owned))
        .collect();
    assert!(names.iter().any(|name| name == "ground_flowers"));
    assert!(names.iter().any(|name| name == "ground_moss"));
    let material_names: Vec<String> = doc["materials"]
        .as_array()
        .expect("materials")
        .iter()
        .filter_map(|material| material["name"].as_str().map(str::to_owned))
        .collect();
    assert!(material_names.iter().any(|name| name == "ground_flowers"));
}

#[test]
fn app_paints_ground_with_the_brush_updates_the_viewport_and_undoes() {
    let render_state = match gpu::headless_render_state() {
        Ok(state) => state,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("headless GPU: {error}"),
    };
    let mut state = AppState::new(
        render_state,
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 2,
            theme: ThemeMode::Dark,
            leaf_texture: Some("assets/textures/leaf.png".to_owned()),
            file_path: "ground-paint-test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    let mut forest = state.forest_params().clone();
    forest.count = 16;
    forest.width = 36.0;
    forest.depth = 36.0;
    forest.spacing = 0.0;
    forest.cluster_strength = 0.0;
    forest.ground_paint_strokes.clear();
    forest.streaming.on = false;
    forest.timeline.on = false;
    state.set_forest_params(forest);
    let mut ground = state.forest_params().ground_layer.clone();
    ground.on = false;
    ground.density = 0.0;
    state.set_ground(ground);
    state.set_scene_mode(SceneMode::Forest);
    assert!(state.forest_scene().is_some(), "forest scene built");
    assert_eq!(state.paint_target(), PaintTarget::Trees);

    // The brush switches to ground and keeps its radius, density and scale.
    state.set_paint_target(PaintTarget::Ground);
    state.set_ground_paint_species(GroundPlant::Flowers);
    state.set_paint_brush(PaintBrush {
        mode: PaintMode::Add,
        radius: 5.0,
        density: 0.85,
        scale: 1.0,
        rotation: 0.0,
        species: 0,
    });
    state.set_paint_active(true);
    let tree_before = state
        .forest_scene()
        .expect("scene")
        .trees
        .first()
        .map(|tree| tree.mesh.clone());
    let before_ground = ground::instances(state.forest_params()).len();
    assert!(
        state.commit_paint_stroke(vec![[0.0, 0.0]]),
        "the ground stroke committed"
    );
    let after_ground = ground::instances(state.forest_params()).len();
    assert!(
        after_ground > before_ground,
        "the brush placed ground plants"
    );
    assert_eq!(state.forest_params().ground_paint_strokes.len(), 1);
    assert_eq!(
        state.forest_params().paint_strokes.len(),
        0,
        "no tree stroke"
    );
    let eye = glam::Vec3::new(0.0, 20.0, 40.0);
    let scene = state.forest_scene().expect("scene");
    let groups = scene.instance_groups(eye);
    assert!(
        groups
            .iter()
            .any(|group| group.name == "ground_flowers" && !group.leaves.is_empty()),
        "the viewport groups carry the painted ground"
    );
    assert_eq!(
        scene.trees.first().map(|tree| tree.mesh.clone()),
        tree_before,
        "a ground stroke must not rebuild trees"
    );
    assert_eq!(
        state
            .forest_scene()
            .expect("scene")
            .forest
            .ground_paint_strokes
            .len(),
        1,
        "the line scene mirrors the strokes for redraws"
    );

    // Undo removes the stroke and its ground group; redo brings both back.
    assert!(state.can_undo_paint());
    assert!(state.undo_paint_stroke());
    assert_eq!(state.forest_params().ground_paint_strokes.len(), 0);
    assert_eq!(
        ground::instances(state.forest_params()).len(),
        before_ground
    );
    let groups = state.forest_scene().expect("scene").instance_groups(eye);
    assert!(
        !groups.iter().any(|group| group.name == "ground_flowers"),
        "undo left the painted group in the viewport"
    );
    assert!(state.redo_paint_stroke());
    assert_eq!(state.forest_params().ground_paint_strokes.len(), 1);
    assert_eq!(ground::instances(state.forest_params()).len(), after_ground);
    let groups = state.forest_scene().expect("scene").instance_groups(eye);
    assert!(
        groups
            .iter()
            .any(|group| group.name == "ground_flowers" && !group.leaves.is_empty()),
        "redo did not bring the ground group back"
    );
}
