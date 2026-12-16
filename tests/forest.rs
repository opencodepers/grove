//! Forest mode: the scatter, the variation, the scene file, the wind and the
//! export. Every test builds a small tree, so a debug run stays quick.

use glam::{Vec2, Vec3};
use grove::export::forest::{
    export_forest_glb, export_forest_glb_shared, export_forest_obj, obj_object_names, tree_name,
};
use grove::mesh::TreeMesh;
use grove::model::{Materials, SCENE_VERSION, TreeParams, Wind};
use grove::preview::{self, SoupCamera, SoupTriangle};
use grove::scene::SceneFile;
use grove::tree::forest::{
    self, BILLBOARD_LEVEL, ForestCamera, ForestParams, ForestScene, SceneMode, seed_for,
};
use std::collections::BTreeSet;
use std::path::Path;

/// A small tree, so the tests are fast and still use the real generator.
fn params() -> TreeParams {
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

fn forest(count: u32, seed: u64) -> ForestParams {
    ForestParams {
        count,
        seed,
        ..ForestParams::default()
    }
}

#[test]
fn the_same_scatter_seed_gives_the_same_forest() {
    let forest = forest(6, 4242);
    assert_eq!(forest::instances(&forest), forest::instances(&forest));

    let tree = params();
    let a = ForestScene::build_export(&tree, &forest, 1.0);
    let b = ForestScene::build_export(&tree, &forest, 1.0);
    assert_eq!(a.trees.len(), 6);
    assert_eq!(a.triangles, b.triangles);
    for (left, right) in a.trees.iter().zip(&b.trees) {
        assert_eq!(left.instance, right.instance);
        assert_eq!(left.mesh, right.mesh, "one seed must grow one forest");
    }
}

#[test]
fn another_scatter_seed_gives_another_forest() {
    let a = forest::instances(&forest(6, 1));
    let b = forest::instances(&forest(6, 2));
    assert_ne!(a, b, "a different scatter seed must place other trees");
    let places_a: Vec<[f32; 2]> = a.iter().map(|tree| tree.position).collect();
    let places_b: Vec<[f32; 2]> = b.iter().map(|tree| tree.position).collect();
    assert_ne!(places_a, places_b);
    // The trees are built from the scatter too, so the shapes differ.
    let tree = params();
    let scene_a = ForestScene::build_export(&tree, &forest(4, 11), 1.0);
    let scene_b = ForestScene::build_export(&tree, &forest(4, 12), 1.0);
    assert_ne!(
        scene_a.trees[0].mesh.bark.positions,
        scene_b.trees[0].mesh.bark.positions
    );
}

#[test]
fn changing_the_count_changes_the_instance_list_and_nothing_else() {
    let few = forest(8, 900);
    let many = ForestParams {
        count: 20,
        ..few.clone()
    };
    let list_few = forest::instances(&few);
    let list_many = forest::instances(&many);
    assert_eq!(list_few.len(), 8);
    assert_eq!(list_many.len(), 20);
    assert_ne!(list_few, list_many, "the instance list must change");

    // The trees both counts share keep their turn, their scale and their seed.
    for (left, right) in list_few.iter().zip(&list_many) {
        assert_eq!(left.scale, right.scale);
        assert_eq!(left.rotation_degrees, right.rotation_degrees);
        assert_eq!(left.seed_offset, right.seed_offset);
        assert_eq!(left.tree_seed(77, few.seed), right.tree_seed(77, many.seed));
    }
    // Every other forest value is untouched, and the tree is untouched.
    assert_eq!(few.width, many.width);
    assert_eq!(few.depth, many.depth);
    assert_eq!(few.jitter, many.jitter);
    assert_eq!(few.scale_min, many.scale_min);
    assert_eq!(few.scale_max, many.scale_max);
    assert_eq!(few.rotation_degrees, many.rotation_degrees);
    assert_eq!(few.seed_offset, many.seed_offset);

    let tree = params();
    let scene_few = ForestScene::build_export(&tree, &few, 1.0);
    let scene_many = ForestScene::build_export(&tree, &many, 1.0);
    assert_eq!(scene_few.trees[0].mesh, scene_many.trees[0].mesh);
}

#[test]
fn per_tree_variation_stays_inside_its_ranges() {
    let forest = forest(500, 2026);
    let list = forest::instances(&forest);
    assert_eq!(list.len(), 500);
    let mut offsets = BTreeSet::new();
    let mut seeds = BTreeSet::new();
    for tree in &list {
        assert!(
            tree.scale >= forest.scale_min && tree.scale <= forest.scale_max,
            "scale {} is outside {}..={}",
            tree.scale,
            forest.scale_min,
            forest.scale_max
        );
        assert!(
            tree.rotation_degrees >= 0.0 && tree.rotation_degrees <= forest.rotation_degrees,
            "turn {} is outside 0..={}",
            tree.rotation_degrees,
            forest.rotation_degrees
        );
        assert!(
            tree.position[0].abs() <= forest.width * 0.5 + 1e-4
                && tree.position[1].abs() <= forest.depth * 0.5 + 1e-4,
            "a tree left the area at {:?}",
            tree.position
        );
        assert!(
            offsets.insert(tree.seed_offset),
            "two trees share an offset"
        );
        assert!(
            seeds.insert(tree.tree_seed(99, forest.seed)),
            "two trees share a seed"
        );
    }
    assert_eq!(offsets.len(), 500);
    assert_eq!(seeds.len(), 500);

    // A hand-edited file cannot leave the ranges.
    let wild = ForestParams {
        count: 9_000,
        width: -4.0,
        depth: 9_000.0,
        jitter: 12.0,
        scale_min: 0.9,
        scale_max: 0.2,
        rotation_degrees: 720.0,
        seed_offset: 0,
        ..ForestParams::default()
    }
    .clamped();
    assert_eq!(wild.count, forest::MAX_COUNT);
    assert_eq!(wild.width, *ForestParams::AREA.start());
    assert_eq!(wild.depth, *ForestParams::AREA.end());
    assert_eq!(wild.jitter, 1.0);
    assert!(wild.scale_max >= wild.scale_min);
    assert_eq!(wild.rotation_degrees, 360.0);
    assert_eq!(wild.seed_offset, 1);
}

#[test]
fn a_forest_scene_round_trips_through_the_json() {
    let values = ForestParams {
        count: 27,
        width: 31.0,
        depth: 19.0,
        seed: 88,
        jitter: 0.3,
        scale_min: 0.7,
        scale_max: 1.4,
        rotation_degrees: 180.0,
        seed_offset: 11,
        ..ForestParams::default()
    };
    let mut scene = SceneFile::new(params(), Materials::default(), Wind::default(), 3, 1.0);
    scene.mode = SceneMode::Forest;
    scene.forest = values.clone();

    let json = scene.to_json().expect("the scene writes JSON");
    assert!(json.contains("\"mode\": \"forest\""), "the mode is saved");
    assert!(json.contains("\"count\": 27"), "the count is saved");

    let back = SceneFile::from_json(&json).expect("the scene loads");
    assert_eq!(back.version, SCENE_VERSION);
    assert_eq!(back.mode, SceneMode::Forest);
    assert_eq!(back.forest, values);
    assert_eq!(back, scene);
}

#[test]
fn an_old_single_tree_scene_still_loads() {
    let json = r#"{
        "version": 1,
        "params": { "seed": 12, "trunk_height": 6.0 },
        "materials": {}
    }"#;
    let scene = SceneFile::from_json(json).expect("a version 1 scene loads");
    assert_eq!(scene.mode, SceneMode::SingleTree);
    assert_eq!(scene.version, SCENE_VERSION);
    assert_eq!(scene.params.seed, 12);
    assert_eq!(scene.params.trunk_height, 6.0);
    assert_eq!(scene.forest, ForestParams::default());
}

#[test]
fn the_export_writes_one_node_per_tree_with_unique_names() {
    let scene = ForestScene::build_export(&params(), &forest(4, 7), 1.0);
    let dir = tempfile::tempdir().expect("temp dir");

    let glb = dir.path().join("forest.glb");
    let bytes = export_forest_glb(&glb, &scene.trees, &Materials::default()).expect("export glb");
    assert_eq!(
        bytes,
        std::fs::metadata(&glb).expect("the file exists").len(),
        "the size must be the size of the file"
    );
    let document = gltf::Gltf::open(&glb).expect("the glb opens");
    let names: Vec<String> = document
        .document
        .nodes()
        .map(|node| node.name().unwrap_or("").to_owned())
        .collect();
    assert_eq!(names.len(), scene.trees.len(), "one node per tree");
    assert_eq!(
        names,
        vec![
            "tree_0001".to_owned(),
            "tree_0002".to_owned(),
            "tree_0003".to_owned(),
            "tree_0004".to_owned()
        ]
    );
    let unique: BTreeSet<&String> = names.iter().collect();
    assert_eq!(unique.len(), names.len(), "every name is unique");
    for node in document.document.nodes() {
        assert!(node.mesh().is_some(), "every tree node carries its mesh");
        assert!(node.name().unwrap_or("").len() < 64);
    }

    let obj = dir.path().join("forest.obj");
    export_forest_obj(&obj, &scene.trees, &Materials::default()).expect("export obj");
    let text = std::fs::read_to_string(&obj).expect("the obj reads");
    let objects = obj_object_names(&text);
    assert_eq!(objects.len(), scene.trees.len(), "one object per tree");
    assert_eq!(objects[0], tree_name(0));
    let unique: BTreeSet<&String> = objects.iter().collect();
    assert_eq!(unique.len(), objects.len());
    assert!(
        obj.with_extension("mtl").exists(),
        "the material library is written"
    );
}

#[test]
fn the_wind_moves_every_tree_from_the_same_time() {
    let mut scene = ForestScene::build_export(&params(), &forest(5, 31), 1.0);
    let wind = Wind {
        strength: 0.6,
        ..Wind::default()
    };
    let mut now = TreeMesh::default();
    let mut later = TreeMesh::default();
    scene.pose(&wind, 0.0);
    scene.compose_posed(&mut now);
    scene.pose(&wind, 0.5);
    scene.compose_posed(&mut later);

    assert_eq!(
        now.bark.indices, later.bark.indices,
        "the pose keeps the shape"
    );
    assert_eq!(
        now.bark.positions.len(),
        later.bark.positions.len(),
        "the pose keeps the vertex count"
    );
    assert_ne!(
        now.bark.positions, later.bark.positions,
        "the forest must move between two times"
    );
    // Every tree moved, not only the first one.
    let per_tree = now.bark.positions.len() / scene.trees.len();
    for index in 0..scene.trees.len() {
        let start = index * per_tree;
        let end = (start + per_tree).min(now.bark.positions.len());
        assert_ne!(
            now.bark.positions[start..end],
            later.bark.positions[start..end],
            "tree {index} did not move"
        );
    }
}

#[test]
fn the_distance_picks_the_level_and_the_billboard() {
    let tree = params();
    let camera = ForestCamera::new(glam::Vec3::new(0.0, 10.0, 0.0), 45.0, &tree, 4);
    // Close to the eye keeps the full tree; a long way off drops to a billboard.
    assert_eq!(camera.level_for(2.0, 8.0), 0);
    assert_eq!(camera.level_for(400.0, 8.0), BILLBOARD_LEVEL);
    let near = camera.level_for(20.0, 8.0);
    let far = camera.level_for(120.0, 8.0);
    assert!(near < far, "a far tree must use a coarser level");
}

/// The triangles a glb holds, read back from the file.
fn exported_triangles(path: &Path) -> usize {
    let (document, buffers, _) = gltf::import(path).expect("load the glb");
    let mut triangles = 0;
    for mesh in document.meshes() {
        for primitive in mesh.primitives() {
            let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
            triangles += reader
                .read_indices()
                .expect("every primitive has indices")
                .into_u32()
                .count()
                / 3;
        }
    }
    triangles
}

#[test]
fn the_instanced_export_has_one_mesh_and_one_node_per_tree() {
    let scene = ForestScene::build_export(&params(), &forest(5, 12), 1.0);
    let dir = tempfile::tempdir().expect("temp dir");
    let shared = dir.path().join("forest_shared.glb");
    let shared_bytes =
        export_forest_glb_shared(&shared, &scene.trees, &Materials::default()).expect("export");

    let document = gltf::Gltf::open(&shared).expect("the glb opens").document;
    assert_eq!(document.meshes().count(), 1, "one shared mesh");
    assert_eq!(document.nodes().count(), scene.len(), "one node per tree");
    // Every node reads the same mesh and carries its own place, turn and scale.
    let mut places = BTreeSet::new();
    for node in document.nodes() {
        let mesh = node.mesh().expect("every tree node carries the mesh");
        assert_eq!(mesh.index(), 0, "every node reads the one mesh");
        let (translation, _, scale) = node.transform().decomposed();
        places.insert([
            (translation[0] * 1000.0).round() as i64,
            (translation[2] * 1000.0).round() as i64,
            (scale[0] * 1000.0).round() as i64,
        ]);
    }
    assert_eq!(
        places.len(),
        scene.len(),
        "two trees share a place and a scale"
    );
    let instance = scene.trees[0].instance;
    let node = document.nodes().next().expect("a node");
    let (translation, _, scale) = node.transform().decomposed();
    assert!((translation[0] - instance.position[0]).abs() < 1e-4);
    assert!((translation[2] - instance.position[1]).abs() < 1e-4);
    assert!((scale[0] - instance.scale).abs() < 1e-4);

    // The shared file holds the mesh once, so it is much smaller.
    let full = dir.path().join("forest.glb");
    let full_bytes = export_forest_glb(&full, &scene.trees, &Materials::default()).expect("export");
    assert!(
        shared_bytes < full_bytes / 2,
        "the shared file is {shared_bytes} bytes and the per-tree file {full_bytes}"
    );
}

#[test]
fn the_lod_choice_changes_the_exported_triangle_count() {
    let tree = params();
    let forest = forest(4, 5);
    let lod0 = ForestScene::build_export_at(&tree, &forest, 1.0, 0);
    let lod1 = ForestScene::build_export_at(&tree, &forest, 1.0, 1);
    let lod2 = ForestScene::build_export_at(&tree, &forest, 1.0, 2);
    assert!(
        lod0.triangles > lod1.triangles && lod1.triangles > lod2.triangles,
        "LOD0 {} must be above LOD1 {} and LOD1 above LOD2 {}",
        lod0.triangles,
        lod1.triangles,
        lod2.triangles
    );

    // The files carry the choice, not only the scene.
    let dir = tempfile::tempdir().expect("temp dir");
    let mut counts = Vec::new();
    for (name, scene) in [("lod0", &lod0), ("lod2", &lod2)] {
        let path = dir.path().join(format!("forest_{name}.glb"));
        export_forest_glb(&path, &scene.trees, &Materials::default()).expect("export");
        counts.push(exported_triangles(&path));
    }
    assert_eq!(counts[0], lod0.triangles, "LOD0 writes its triangles");
    assert_eq!(counts[1], lod2.triangles, "LOD2 writes its triangles");
    assert!(counts[1] * 2 < counts[0], "LOD2 must be far smaller");
}

/// The cards of a far forest, as triangles that sample the baked image.
fn card_soup(cards: &TreeMesh) -> Vec<SoupTriangle> {
    let data = &cards.leaves;
    let mut out = Vec::with_capacity(data.indices.len() / 3);
    for triangle in data.indices.chunks_exact(3) {
        let mut points = [Vec3::ZERO; 3];
        let mut uvs = [Vec2::ZERO; 3];
        for slot in 0..3 {
            let index = triangle[slot] as usize;
            points[slot] = Vec3::from_array(data.positions[index]);
            uvs[slot] = Vec2::from_array(data.uvs[index]);
        }
        out.push(SoupTriangle {
            points,
            uvs: Some(uvs),
            color: [1.0, 1.0, 1.0],
            lit: false,
        });
    }
    out
}

#[test]
fn the_billboard_texture_on_a_viewport_card_is_not_empty() {
    let tree = params();
    let base = grove::generator::generate_level(&tree, 0, 1.0);
    let billboard = grove::billboard::bake(&base, &Materials::default()).expect("bake");
    // The far camera drops every tree to a card, as the viewport does.
    let eye = Vec3::new(0.0, 55.0, 215.0);
    let camera = ForestCamera::new(eye, 30.0, &tree, 4);
    let scene = ForestScene::build(&tree, &forest(20, 2026), 1.0, &camera, Some(&billboard));
    assert!(
        scene.counts.billboards > 0,
        "the far camera must drop a tree to a card"
    );

    let mut cards = TreeMesh::default();
    scene.compose_cards(&mut cards);
    assert!(
        !cards.leaves.is_empty(),
        "the cards are a mesh of their own"
    );
    assert_eq!(cards.bark.positions.len(), 0, "a card has no bark");
    assert_eq!(
        cards.leaves.uvs.len(),
        cards.leaves.positions.len(),
        "every card corner has a texture coordinate"
    );

    // Frame one card and draw it with the baked image, as the viewport does.
    let index = scene
        .trees
        .iter()
        .position(|tree| tree.is_billboard())
        .expect("a billboard tree");
    let mut one = TreeMesh::default();
    forest::compose(
        std::slice::from_ref(&scene.trees[index]),
        std::slice::from_ref(scene.posed_tree(index).expect("the tree is posed")),
        &mut one,
    );
    let soup = card_soup(&one);
    let bounds = grove::mesh::Bounds::from_meshes(&[&one.leaves]);
    let centre = bounds.center();
    let view = SoupCamera {
        eye: centre + Vec3::new(0.0, 0.0, bounds.size().y.max(1.0) * 2.5),
        target: centre,
        fov_degrees: 40.0,
    };
    let image = preview::render_soup(&soup, Some(&billboard.texture), 640, 480, &view);
    let leaves = image
        .pixels()
        .filter(|pixel| {
            let [r, g, b] = pixel.0;
            g > 60 && g > r && g > b
        })
        .count();
    assert!(
        leaves > 200,
        "the card shows {leaves} leaf pixels, so the image is not drawn"
    );
}

#[test]
fn one_seed_offset_makes_one_seed() {
    let a = seed_for(5, 9, 0);
    let b = seed_for(5, 9, 97);
    assert_ne!(a, b);
    assert_eq!(a, seed_for(5, 9, 0));
    assert_ne!(seed_for(5, 10, 0), seed_for(5, 9, 0));
}
