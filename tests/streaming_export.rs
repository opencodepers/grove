//! Streaming forest export: trees are written tile by tile into one GLB, the
//! merged file is a valid glTF 2.0 binary, and the app builds only the visible
//! stream tiles.

use grove::app::{AppState, UiOptions};
use grove::export::forest::{
    build_forest_gltf_with_ground_and_growth, export_forest_glb_streaming, forest_json_text_with,
};
use grove::gpu;
use grove::model::{Materials, TreeParams};
use grove::theme::ThemeMode;
use grove::tree::forest::{self, ForestParams, ForestScene, ForestVariation, SceneMode};
use grove::tree::paint::{PaintBrush, PaintMode, PaintTarget};
use grove::tree::streaming::{self, Streaming, StreamingForest, TILE_SIZE, tiles_from_instances};
use serde_json::Value;
use std::time::Instant;

fn light_params() -> TreeParams {
    TreeParams {
        branch_count: 3,
        children_per_split: 2,
        levels: 2,
        leaf_density: 0.3,
        radial_segments: 4,
        segments_per_branch: 2,
        ..TreeParams::default()
    }
}

fn streaming_forest(count: u32) -> ForestParams {
    ForestParams {
        count,
        width: 70.0,
        depth: 70.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 23,
        streaming: Streaming {
            on: true,
            tile_size: TILE_SIZE,
            view_distance: 120.0,
        },
        ..ForestParams::default()
    }
}

fn parse_glb(bytes: &[u8]) -> (Value, Vec<u8>) {
    assert!(bytes.len() >= 20, "GLB is too short");
    assert_eq!(&bytes[0..4], b"glTF", "GLB magic");
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 2);
    let total = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    assert_eq!(total, bytes.len(), "GLB header length");
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    assert_eq!(&bytes[16..20], b"JSON");
    let json: Value =
        serde_json::from_slice(&bytes[20..20 + json_len]).expect("GLB JSON chunk parses");
    let mut bin = Vec::new();
    let chunk = 20 + json_len;
    if chunk + 8 <= bytes.len() {
        let bin_len = u32::from_le_bytes(bytes[chunk..chunk + 4].try_into().unwrap()) as usize;
        assert_eq!(&bytes[chunk + 4..chunk + 8], b"BIN\0");
        bin = bytes[chunk + 8..chunk + 8 + bin_len].to_vec();
    }
    (json, bin)
}

#[test]
fn streaming_export_writes_tiles_in_order_and_merges_into_one_valid_glb() {
    let params = light_params();
    let forest = streaming_forest(60);
    let materials = Materials::default();
    let variation = ForestVariation::default();
    let plain = ForestScene::build_export_at_with_variation_and_materials(
        &params, &materials, &forest, &variation, 1.0, 0,
    );
    let live = plain.len();
    assert!(live > 10, "the forest holds {live} live trees");

    let index = StreamingForest::new(&forest);
    let peak = index.tiles().values().map(Vec::len).max().unwrap_or(0);
    let non_empty: Vec<(i32, i32)> = tiles_from_instances(
        forest::instances(&forest)
            .into_iter()
            .filter(|tree| tree.survival > 0.5),
        TILE_SIZE,
    )
    .into_keys()
    .collect();
    assert!(
        non_empty.len() > 1,
        "the forest spans {} tiles",
        non_empty.len()
    );

    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("stream.glb");
    let started = Instant::now();
    let report =
        export_forest_glb_streaming(&path, &params, &materials, &forest).expect("streaming export");
    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
    eprintln!(
        "streaming export: {} tiles, {} trees, peak {}, {} bytes, {:.1} ms",
        report.tiles, report.trees, report.peak_trees, report.bytes, report.ms
    );
    assert_eq!(report.tiles, non_empty.len(), "one tile per non-empty tile");
    assert_eq!(report.tile_order, non_empty, "tiles are written in order");
    assert_eq!(report.trees, live, "every live tree is written once");
    assert_eq!(report.peak_trees, peak, "peak is one tile");
    assert!(
        report.peak_trees < report.trees,
        "one tile holds {} of {} trees",
        report.peak_trees,
        report.trees
    );
    let bytes = std::fs::read(&path).expect("glb read");
    assert_eq!(report.bytes, bytes.len() as u64);
    assert!(report.ms > 0.0 && report.ms <= elapsed + 1.0);
    assert!(
        !path.with_extension("glb.tmp").exists(),
        "the temporary file is renamed away"
    );

    // The merged GLB is valid: every index resolves and every view fits.
    let (doc, bin) = parse_glb(&bytes);
    assert!(
        doc["asset"]["generator"]
            .as_str()
            .is_some_and(|text| text.starts_with("Grove "))
    );
    let nodes = doc["nodes"].as_array().expect("nodes");
    let meshes = doc["meshes"].as_array().expect("meshes");
    let materials_list = doc["materials"].as_array().expect("materials");
    let accessors = doc["accessors"].as_array().expect("accessors");
    let views = doc["bufferViews"].as_array().expect("bufferViews");
    let buffer_len = doc["buffers"][0]["byteLength"]
        .as_u64()
        .expect("buffer length");
    assert!(bin.len() >= buffer_len as usize);
    assert!(
        (bin.len() - buffer_len as usize) < 4,
        "buffer is padded to 4 bytes"
    );
    assert_eq!(
        doc["scenes"][0]["nodes"].as_array().map(Vec::len),
        Some(nodes.len())
    );
    for view in views {
        assert_eq!(view["buffer"], 0);
        let offset = view["byteOffset"].as_u64().unwrap_or(0);
        let length = view["byteLength"].as_u64().expect("view length");
        assert!(
            offset + length <= buffer_len,
            "bufferView runs past the buffer"
        );
    }
    for accessor in accessors {
        let view = accessor["bufferView"].as_u64().expect("accessor view") as usize;
        assert!(
            view < views.len(),
            "accessor points at a missing bufferView"
        );
    }
    let mut material_names: Vec<String> = Vec::new();
    for material in materials_list {
        let name = material["name"].as_str().unwrap_or("").to_owned();
        assert!(
            !material_names.contains(&name),
            "material {name} is duplicated in the merged GLB"
        );
        material_names.push(name);
    }
    let mut tree_nodes = 0usize;
    let mut names = std::collections::BTreeSet::new();
    for node in nodes {
        let name = node["name"].as_str().expect("node name").to_owned();
        assert!(names.insert(name.clone()), "node name {name} repeats");
        let mesh_index = node["mesh"].as_u64().expect("node mesh") as usize;
        assert!(mesh_index < meshes.len(), "node points at a missing mesh");
        for primitive in meshes[mesh_index]["primitives"]
            .as_array()
            .expect("primitives")
        {
            let material = primitive["material"].as_u64().expect("material") as usize;
            assert!(
                material < materials_list.len(),
                "mesh material out of range"
            );
            for value in primitive["attributes"]
                .as_object()
                .expect("attributes")
                .values()
            {
                let accessor = value.as_u64().expect("accessor index") as usize;
                assert!(
                    accessor < accessors.len(),
                    "attribute accessor out of range"
                );
            }
            if let Some(index) = primitive["indices"].as_u64() {
                assert!(
                    (index as usize) < accessors.len(),
                    "index accessor out of range"
                );
            }
        }
        if name.contains("_tree_") {
            tree_nodes += 1;
            assert!(
                name.starts_with("tile_"),
                "tree node {name} carries no tile prefix"
            );
        }
    }
    assert_eq!(tree_nodes, live, "one node per exported tree");
    assert_eq!(nodes.len(), live, "no ground nodes without a ground layer");

    // The same tree set as a plain LOD0 export, and the forest JSON still
    // carries the streaming settings.
    let (plain_doc, _plain_bin) =
        build_forest_gltf_with_ground_and_growth(&plain.trees, &materials, None, None)
            .expect("plain gltf");
    // Compare positions to a millimetre: the GLB round-trip through JSON
    // text may move a float by one unit in the last place.
    let positions = |doc: &Value| -> std::collections::BTreeSet<[i64; 3]> {
        doc["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .filter(|node| {
                node["name"]
                    .as_str()
                    .is_some_and(|name| name.contains("tree_"))
            })
            .map(|node| {
                let translation = node["translation"].as_array().expect("translation");
                [
                    (translation[0].as_f64().unwrap() * 1000.0).round() as i64,
                    (translation[1].as_f64().unwrap() * 1000.0).round() as i64,
                    (translation[2].as_f64().unwrap() * 1000.0).round() as i64,
                ]
            })
            .collect()
    };
    assert_eq!(
        positions(&doc),
        positions(&plain_doc),
        "streaming export holds the same trees as a plain export"
    );
    let json = forest_json_text_with(&forest, &plain.trees).expect("forest json");
    let value: Value = serde_json::from_str(&json).expect("json");
    assert_eq!(value["streaming"]["on"], true);
    assert_eq!(value["streaming"]["tile_size"], TILE_SIZE);
}

#[test]
fn streaming_export_carries_the_ground_layer_once() {
    let params = light_params();
    let mut forest = streaming_forest(30);
    forest.ground_layer.on = true;
    forest.ground_layer.density = 0.25;
    forest.paint_target = PaintTarget::Ground;
    forest.paint = PaintBrush {
        mode: PaintMode::Add,
        radius: 6.0,
        density: 0.9,
        scale: 1.0,
        rotation: 0.0,
        species: 0,
    };
    forest
        .ground_paint_strokes
        .push(grove::tree::paint::GroundPaintStroke::new(
            &forest.paint,
            grove::tree::ground::GroundPlant::Flowers,
            515,
            vec![[0.0, 0.0]],
        ));
    let materials = Materials::default();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("ground-stream.glb");
    let report =
        export_forest_glb_streaming(&path, &params, &materials, &forest).expect("streaming export");
    assert!(report.tiles > 1);
    let (doc, _bin) = parse_glb(&std::fs::read(&path).expect("glb read"));
    let names: Vec<String> = doc["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .filter_map(|node| node["name"].as_str().map(str::to_owned))
        .collect();
    let ground_names: Vec<&String> = names
        .iter()
        .filter(|name| name.starts_with("ground_"))
        .collect();
    assert!(
        ground_names.iter().any(|name| *name == "ground_flowers"),
        "painted ground is in the export: {ground_names:?}"
    );
    let mut sorted = ground_names.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(
        sorted.len(),
        ground_names.len(),
        "ground nodes repeat across tiles: {ground_names:?}"
    );
    let expected_kinds = grove::tree::ground::layer(&forest)
        .kinds
        .iter()
        .filter(|kind| !kind.mesh.is_empty())
        .count();
    assert_eq!(
        ground_names.len(),
        expected_kinds,
        "the ground layer is written once, from the first tile: {ground_names:?}"
    );
}

#[test]
fn app_streaming_builds_only_visible_tiles_and_a_small_edit_touches_one_tile() {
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
            file_path: "streaming-test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    {
        let camera = state.camera_mut();
        camera.target = glam::Vec3::new(0.0, 2.0, 0.0);
        camera.distance = 10.0;
        camera.yaw = 0.0;
        camera.pitch = 0.25;
        camera.fov_degrees = 55.0;
    }
    let mut forest = state.forest_params().clone();
    forest.count = 300;
    forest.width = 240.0;
    forest.depth = 240.0;
    forest.spacing = 0.0;
    forest.cluster_strength = 0.0;
    forest.seed = 23;
    forest.streaming = Streaming {
        on: true,
        tile_size: TILE_SIZE,
        view_distance: 85.0,
    };
    state.set_forest_params(forest);
    state.set_scene_mode(SceneMode::Forest);
    let stats = state.stream_stats().expect("streaming stats");
    let forest = state.forest_params();
    let total = streaming::StreamingForest::new(forest).total_trees();
    eprintln!(
        "app streaming: {}/{} tiles resident, {}/{} trees built",
        stats.0, stats.1, stats.2, stats.3
    );
    assert_eq!(stats.3, total, "every tree is indexed");
    assert!(
        stats.0 > 0 && stats.0 < stats.1,
        "resident tiles {}",
        stats.0
    );
    assert!(
        stats.2 > 0 && stats.2 < stats.3,
        "resident trees {} of {}",
        stats.2,
        stats.3
    );
    let scene = state.forest_scene().expect("forest scene");
    assert_eq!(
        scene.trees.len(),
        stats.2,
        "only resident trees hold meshes"
    );
    let built_before: std::collections::BTreeSet<(u32, u64)> = scene
        .trees
        .iter()
        .map(|tree| (tree.instance.index, tree.instance.seed_offset))
        .collect();
    let note = state.last_rebuild_note();
    assert!(
        note.contains("Streaming:"),
        "the status note names streaming: {note}"
    );

    // A camera move that leaves the forest switches the resident set.
    state.camera_mut().distance = 180.0;
    state.set_streaming(state.forest_params().streaming);
    let moved = state.stream_stats().expect("streaming stats");
    let scene = state.forest_scene().expect("forest scene");
    let built_moved: std::collections::BTreeSet<(u32, u64)> = scene
        .trees
        .iter()
        .map(|tree| (tree.instance.index, tree.instance.seed_offset))
        .collect();
    assert_eq!(scene.trees.len(), moved.2);
    assert_ne!(
        built_before, built_moved,
        "the camera move kept every old tree"
    );
    assert!(moved.0 < moved.1, "far camera keeps {} tiles", moved.0);

    // Back to the near camera, then a small dab at the centre of stream tile
    // (0, 0): the edit adds a few trees, rebuilds a few paint tiles and the
    // scene stays limited to the resident tiles.
    state.camera_mut().distance = 10.0;
    state.set_streaming(state.forest_params().streaming);
    let near = state.stream_stats().expect("streaming stats");
    state.set_paint_target(PaintTarget::Trees);
    state.set_paint_brush(PaintBrush {
        mode: PaintMode::Add,
        radius: 4.0,
        density: 0.3,
        scale: 1.0,
        rotation: 0.0,
        species: 0,
    });
    state.set_paint_active(true);
    let trees_before = streaming::StreamingForest::new(state.forest_params()).total_trees();
    assert!(
        state.commit_paint_stroke(vec![[16.0, 16.0]]),
        "the dab committed"
    );
    let after = state.stream_stats().expect("streaming stats");
    let trees_after = streaming::StreamingForest::new(state.forest_params()).total_trees();
    let added = trees_after - trees_before;
    assert!(added > 0 && added < 40, "the dab added {added} trees");
    assert!(
        state.last_paint_tiles() <= 4,
        "a 4 m dab rebuilt {} paint tiles",
        state.last_paint_tiles()
    );
    assert_eq!(
        after.0, near.0,
        "a dab inside the view kept the visible tiles"
    );
    assert_eq!(
        state.forest_scene().expect("scene").trees.len(),
        after.2,
        "the scene still holds only resident trees"
    );
}

#[test]
fn streaming_cli_export_writes_glb_and_forest_json_tile_by_tile() {
    let params = light_params();
    let forest = streaming_forest(30);
    let materials = Materials::default();
    let mut scene =
        grove::scene::SceneFile::new(params, materials, grove::model::Wind::default(), 2, 1.0);
    scene.mode = SceneMode::Forest;
    scene.forest = forest.clone();
    let dir = tempfile::tempdir().expect("temp dir");
    let out = dir.path().join("stream.glb");
    let summary = grove::agent::export_scene(&scene, "glb", &out).expect("export_scene");
    assert!(
        summary.contains("streaming forest glTF"),
        "the export summary names streaming: {summary}"
    );
    let bytes = std::fs::read(&out).expect("glb");
    let (doc, _bin) = parse_glb(&bytes);
    let placed = forest::instances(&forest);
    let live = placed.iter().filter(|tree| tree.survival > 0.5).count();
    assert_eq!(doc["nodes"].as_array().expect("nodes").len(), live);
    let json_text = std::fs::read_to_string(dir.path().join("forest.json")).expect("forest.json");
    let json: Value = serde_json::from_str(&json_text).expect("json");
    assert_eq!(json["streaming"]["on"], true);
    assert_eq!(json["survivors"], live);
    assert_eq!(json["tree_count"], live);
    assert_eq!(json["forest"]["streaming"]["on"], true);
    let trees = json["trees"].as_array().expect("trees");
    assert_eq!(trees.len(), placed.len(), "live and dead trees are listed");
    assert_eq!(
        trees.iter().filter(|tree| tree["survival"] == true).count(),
        live
    );
    let names: Vec<String> = trees
        .iter()
        .map(|tree| tree["name"].as_str().expect("name").to_owned())
        .collect();
    let unique: std::collections::BTreeSet<&String> = names.iter().collect();
    assert_eq!(unique.len(), names.len(), "forest.json tree names repeat");
}
