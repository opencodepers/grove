use grove::billboard::bake;
use grove::export::lods::LodManifest;
use grove::export::{export_gltf, export_lod_set, export_obj};
use grove::generator::{
    generate, generate_at, generate_at_grown, generate_grown, generate_lods, generate_lods_grown,
    growth_stats,
};
use grove::mesh::MeshData;
use grove::model::{Materials, TreeParams, Wind};
use grove::presets::{PresetFile, builtin_presets, load_preset_file, save_preset_file};
use grove::preview;
use grove::scene::{SceneFile, load_scene, save_scene};
use grove::wind;
use image::{Rgb, RgbImage, Rgba, RgbaImage};
use std::path::Path;

fn params() -> TreeParams {
    TreeParams {
        branch_count: 8,
        children_per_split: 2,
        levels: 3,
        leaf_density: 0.6,
        ..TreeParams::default()
    }
}

fn assert_mesh_finite(mesh: &MeshData, label: &str) {
    for (i, p) in mesh.positions.iter().enumerate() {
        assert!(
            p.iter().all(|c| c.is_finite()),
            "{label} position {i} is not finite: {p:?}"
        );
    }
    for (i, n) in mesh.normals.iter().enumerate() {
        assert!(
            n.iter().all(|c| c.is_finite()),
            "{label} normal {i} is not finite: {n:?}"
        );
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        assert!(
            (length - 1.0).abs() < 0.01,
            "{label} normal {i} is not unit length: {length}"
        );
    }
    for (i, uv) in mesh.uvs.iter().enumerate() {
        assert!(
            uv.iter().all(|c| c.is_finite()),
            "{label} uv {i} is not finite: {uv:?}"
        );
    }
}

#[test]
fn same_seed_gives_the_same_tree() {
    let mut p = params();
    p.seed = 731;
    let a = generate(&p);
    let b = generate(&p);
    assert!(!a.is_empty());
    assert_eq!(a, b, "two runs with one seed must be identical");
}

#[test]
fn different_seeds_give_different_trees() {
    let mut p = params();
    p.seed = 1;
    let a = generate(&p);
    p.seed = 2;
    let b = generate(&p);
    assert_ne!(a.bark.positions, b.bark.positions);
}

#[test]
fn triangle_count_grows_with_level_count() {
    let mut p = params();
    p.branch_count = 6;
    p.leaf_density = 0.4;
    let mut previous = 0;
    for levels in 1..=4 {
        p.levels = levels;
        let tree = generate(&p);
        let triangles = tree.triangle_count();
        assert!(
            triangles > previous,
            "level {levels} gave {triangles} triangles, previous level gave {previous}"
        );
        assert!(triangles > 0);
        previous = triangles;
    }
}

#[test]
fn vertices_are_always_finite() {
    let seeds = [0, 1, 7, 42, 9_999, u64::MAX];
    let extreme = [
        TreeParams {
            trunk_height: 40.0,
            base_radius: 2.0,
            taper: 0.02,
            curve: -1.0,
            lean_degrees: 45.0,
            branch_count: 24,
            split_angle: 85.0,
            spread: 1.0,
            children_per_split: 3,
            length_ratio: 0.9,
            levels: 4,
            leaf_density: 1.0,
            leaf_size: 0.8,
            radial_segments: 12,
            segments_per_branch: 8,
            ..TreeParams::default()
        },
        TreeParams {
            trunk_height: 1.0,
            base_radius: 0.02,
            taper: 1.0,
            curve: 1.0,
            lean_degrees: -45.0,
            branch_count: 0,
            split_angle: 5.0,
            spread: 0.0,
            children_per_split: 0,
            length_ratio: 0.3,
            levels: 1,
            leaf_density: 0.0,
            leaf_size: 0.05,
            radial_segments: 3,
            segments_per_branch: 2,
            ..TreeParams::default()
        },
    ];

    for mut p in extreme {
        for seed in seeds {
            p.seed = seed;
            let tree = generate(&p);
            assert!(!tree.is_empty(), "a tree must have bark");
            assert_mesh_finite(&tree.bark, "bark");
            assert_mesh_finite(&tree.leaves, "leaves");
            assert!(
                tree.bounds.is_valid(),
                "bounds must be finite and ordered: {:?}",
                tree.bounds
            );
        }
    }
}

#[test]
fn scene_json_round_trip() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("tree.json");
    let mut p = params();
    p.seed = 55;
    let materials = Materials {
        bark_color: [0.4, 0.3, 0.2],
        leaf_color: [0.2, 0.6, 0.25],
        bark_texture: "bark.png".to_owned(),
        leaf_texture: "leaf.png".to_owned(),
        ..Materials::default()
    };
    let wind = Wind {
        strength: 0.6,
        speed: 1.4,
        direction_degrees: 210.0,
        gust_amount: 0.5,
        gust_scale: 1.2,
        trunk: 1.0,
        flutter: 1.0,
        ..Wind::default()
    };
    let scene = SceneFile::new(p, materials, wind, 3, 1.0);
    save_scene(&path, &scene).expect("save scene");

    let text = std::fs::read_to_string(&path).expect("read scene");
    assert!(text.contains("\"version\": 2"), "version field is missing");
    assert!(text.contains("\"seed\": 55"), "seed is missing");
    assert!(text.contains("\"wind\""), "wind settings are missing");
    assert!(text.contains("\"lod_count\": 3"), "LOD count is missing");

    let loaded = load_scene(&path).expect("load scene");
    assert_eq!(scene, loaded);
}

#[test]
fn newer_scene_version_is_rejected() {
    let text = r#"{
        "version": 99,
        "params": {},
        "materials": {}
    }"#;
    let error = SceneFile::from_json(text).expect_err("version 99 must be rejected");
    assert!(
        error.contains("99"),
        "error should name the version: {error}"
    );
}

#[test]
fn obj_loads_back_with_two_materials() {
    let mut p = params();
    p.seed = 91;
    let tree = generate(&p);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("tree.obj");
    export_obj(&path, &tree, &Materials::default()).expect("export obj");

    let mtl = dir.path().join("tree.mtl");
    assert!(mtl.exists(), "the material library must be written");

    let options = tobj::LoadOptions {
        triangulate: true,
        ..Default::default()
    };
    let (models, materials) = tobj::load_obj(&path, &options).expect("load obj");
    assert_eq!(models.len(), 2, "bark and leaves are separate objects");
    let materials = materials.expect("materials load");
    let names: Vec<&str> = materials.iter().map(|m| m.name.as_str()).collect();
    assert!(names.contains(&"Bark"));
    assert!(names.contains(&"Leaves"));

    let triangles: usize = models.iter().map(|m| m.mesh.indices.len() / 3).sum();
    assert_eq!(triangles, tree.triangle_count());
    for model in &models {
        assert!(
            model.mesh.material_id.is_some(),
            "every object has a material"
        );
        assert!(!model.mesh.positions.is_empty());
    }
}

#[test]
fn glb_loads_back_with_two_materials() {
    let mut p = params();
    p.seed = 92;
    let tree = generate(&p);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("tree.glb");
    export_gltf(&path, &tree, &Materials::default()).expect("export glb");

    let bytes = std::fs::read(&path).expect("read glb");
    assert_eq!(&bytes[0..4], b"glTF");

    let (document, buffers, _images) = gltf::import(&path).expect("load glb");
    check_gltf_document(&document, &buffers, &tree);
}

#[test]
fn gltf_with_bin_loads_back() {
    let mut p = params();
    p.seed = 93;
    let tree = generate(&p);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("tree.gltf");
    export_gltf(&path, &tree, &Materials::default()).expect("export gltf");

    assert!(path.exists());
    assert!(
        dir.path().join("tree.bin").exists(),
        "sidecar .bin is missing"
    );

    let (document, buffers, _images) = gltf::import(&path).expect("load gltf");
    check_gltf_document(&document, &buffers, &tree);
}

fn check_gltf_document(
    document: &gltf::Document,
    buffers: &[gltf::buffer::Data],
    tree: &grove::mesh::TreeMesh,
) {
    let materials: Vec<String> = document
        .materials()
        .map(|m| m.name().unwrap_or("").to_owned())
        .collect();
    assert_eq!(materials.len(), 2, "two materials must be present");
    assert!(materials.iter().any(|n| n == "bark"));
    assert!(materials.iter().any(|n| n == "leaves"));

    let mesh_names: Vec<String> = document
        .meshes()
        .map(|m| m.name().unwrap_or("").to_owned())
        .collect();
    assert!(mesh_names.iter().any(|n| n == "bark"));
    assert!(mesh_names.iter().any(|n| n == "leaves"));

    let root = document
        .default_scene()
        .and_then(|scene| scene.nodes().next())
        .expect("a root node");
    assert_eq!(root.name(), Some("LOD0"));
    let mut children: Vec<&str> = root
        .children()
        .map(|node| node.name().unwrap_or(""))
        .collect();
    children.sort_unstable();
    assert_eq!(children, vec!["bark", "leaves"]);

    let mut triangles = 0usize;
    let mut verts = 0usize;
    for mesh in document.meshes() {
        for primitive in mesh.primitives() {
            let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
            let positions: Vec<[f32; 3]> = reader.read_positions().expect("positions").collect();
            assert!(!positions.is_empty());
            assert!(positions.iter().flatten().all(|c| c.is_finite()));
            assert!(reader.read_normals().is_some());
            assert!(reader.read_tex_coords(0).is_some());
            let indices: Vec<u32> = reader.read_indices().expect("indices").into_u32().collect();
            assert_eq!(indices.len() % 3, 0);
            assert!(indices.iter().all(|&i| (i as usize) < positions.len()));
            triangles += indices.len() / 3;
            verts += positions.len();
        }
    }
    assert_eq!(triangles, tree.triangle_count());
    assert_eq!(verts, tree.vertex_count());
    assert!(document.nodes().next().is_some(), "a node must be present");
    assert!(Path::new(".").exists());
}

#[test]
fn twenty_thousand_triangles_generate_quickly() {
    let p = TreeParams {
        seed: 404,
        trunk_height: 9.0,
        base_radius: 0.4,
        branch_count: 14,
        children_per_split: 2,
        levels: 4,
        length_ratio: 0.7,
        leaf_density: 0.95,
        radial_segments: 8,
        segments_per_branch: 6,
        ..TreeParams::default()
    };
    let started = std::time::Instant::now();
    let tree = generate(&p);
    let elapsed = started.elapsed();
    println!(
        "generated {} triangles in {:.2} ms",
        tree.triangle_count(),
        elapsed.as_secs_f64() * 1000.0
    );
    assert!(
        tree.triangle_count() >= 15_000,
        "test tree should be dense, got {} triangles",
        tree.triangle_count()
    );
    // Release builds are far quicker; this generous limit still catches a
    // runaway generator in a debug test run.
    assert!(
        elapsed.as_secs_f64() < 2.0,
        "generation took {elapsed:?}, too slow"
    );
}

#[test]
fn shader_parses_and_validates() {
    let module =
        naga::front::wgsl::parse_str(grove::renderer::SHADER).expect("viewport shader must parse");
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    validator
        .validate(&module)
        .expect("viewport shader must validate");
}

fn preset(id: &str) -> grove::presets::Preset {
    builtin_presets()
        .into_iter()
        .find(|p| p.id == id)
        .unwrap_or_else(|| panic!("missing preset {id}"))
}

fn write_test_png(path: &Path) {
    let image = RgbImage::from_fn(8, 8, |x, y| Rgb([(x * 30) as u8, (y * 30) as u8, 128]));
    image.save(path).expect("write test png");
}

#[test]
fn presets_generate_valid_distinct_trees() {
    let presets = builtin_presets();
    assert_eq!(presets.len(), 8, "eight built-in presets are expected");

    for entry in &presets {
        let tree = generate(&entry.params);
        assert!(!tree.bark.is_empty(), "{} has no bark", entry.name);
        assert!(tree.bounds.is_valid(), "{} has bad bounds", entry.name);
        assert_mesh_finite(&tree.bark, entry.id);
        assert_mesh_finite(&tree.leaves, entry.id);

        let mut other = entry.params.clone();
        other.seed = other.seed.wrapping_add(1);
        let varied = generate(&other);
        assert_ne!(
            tree.bark.positions, varied.bark.positions,
            "{} ignores the seed",
            entry.name
        );
    }

    let oak = generate(&preset("oak").params);
    let pine = generate(&preset("pine").params);
    let palm = generate(&preset("palm").params);
    let bush = generate(&preset("bush").params);
    let dead = generate(&preset("dead").params);

    let oak_size = oak.bounds.size();
    let pine_size = pine.bounds.size();
    let bush_size = bush.bounds.size();
    println!(
        "oak {:.1}x{:.1}  pine {:.1}x{:.1}  bush {:.1}x{:.1}  palm height {:.1}  dead leaves {}",
        oak_size.y,
        oak_size.x.max(oak_size.z),
        pine_size.y,
        pine_size.x.max(pine_size.z),
        bush_size.y,
        bush_size.x.max(bush_size.z),
        palm.bounds.size().y,
        dead.leaves.triangle_count()
    );

    assert!(
        pine_size.y > oak_size.y * 1.3,
        "pine must be taller than oak: {pine_size:?} vs {oak_size:?}"
    );
    let pine_slenderness = pine_size.x.max(pine_size.z) / pine_size.y;
    let oak_slenderness = oak_size.x.max(oak_size.z) / oak_size.y;
    assert!(
        pine_slenderness < oak_slenderness * 0.8,
        "pine must be narrower for its height: {pine_size:?} vs {oak_size:?}"
    );
    assert!(bush_size.y < 2.5, "bush must be low: {bush_size:?}");
    assert!(
        bush_size.x.max(bush_size.z) > 1.0,
        "bush must be wide: {bush_size:?}"
    );
    assert!(dead.leaves.is_empty(), "dead tree must have no leaves");
    assert!(!oak.leaves.is_empty());
    assert!(!pine.leaves.is_empty());
    assert!(!palm.leaves.is_empty());

    // Palm cards make a crown at the top, not foliage along the trunk.
    let lowest_leaf = palm
        .leaves
        .positions
        .iter()
        .map(|p| p[1])
        .fold(f32::INFINITY, f32::min);
    assert!(
        lowest_leaf > palm.bounds.size().y * 0.55,
        "palm leaves must be a crown, lowest leaf at {lowest_leaf:.2}"
    );
    assert_eq!(preset("birch").params.stems, 2, "birch is a two-stem clump");
}

#[test]
fn preset_file_round_trip() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("my_tree.preset.json");
    let mut params = params();
    params.seed = 4321;
    let materials = Materials {
        bark_color: [0.1, 0.2, 0.3],
        leaf_color: [0.4, 0.5, 0.6],
        ..Default::default()
    };
    let file = PresetFile::from_tree("My tree", params.clone(), &materials);
    save_preset_file(&path, &file).expect("save preset");

    let text = std::fs::read_to_string(&path).expect("read preset");
    assert!(text.contains("\"version\": 1"), "version field is missing");
    assert!(text.contains("\"name\": \"My tree\""));

    let loaded = load_preset_file(&path).expect("load preset");
    assert_eq!(file, loaded);

    let mut params2 = TreeParams::default();
    let mut materials2 = Materials::default();
    loaded.apply(&mut params2, &mut materials2);
    assert_eq!(params2, params);
    assert_eq!(materials2.bark_color, materials.bark_color);
    assert_eq!(materials2.leaf_color, materials.leaf_color);
}

#[test]
fn randomize_changes_only_the_seed() {
    let mut params = params();
    let before = params.clone();
    params.randomize_seed(0xDEAD_BEEF_1234_5678);
    assert_ne!(params.seed, before.seed, "the seed must change");
    params.seed = before.seed;
    assert_eq!(params, before, "no other value may change");
}

#[test]
fn gltf_embeds_bark_and_leaf_textures() {
    let dir = tempfile::tempdir().expect("temp dir");
    let bark = dir.path().join("bark.png");
    let leaf = dir.path().join("leaf.png");
    write_test_png(&bark);
    write_test_png(&leaf);
    let materials = Materials {
        bark_texture: bark.display().to_string(),
        leaf_texture: leaf.display().to_string(),
        ..Default::default()
    };
    let tree = generate(&params());

    for name in ["tree.glb", "tree.gltf"] {
        let path = dir.path().join(name);
        export_gltf(&path, &tree, &materials).expect("export with textures");
        let (document, _buffers, images) = gltf::import(&path).expect("load gltf with textures");
        assert_eq!(images.len(), 2, "{name}: two embedded images");
        assert_eq!(document.images().count(), 2);
        assert_eq!(document.textures().count(), 2);
        for material in document.materials() {
            assert!(
                material
                    .pbr_metallic_roughness()
                    .base_color_texture()
                    .is_some(),
                "{name}: material has no base color texture"
            );
        }
        for image in &images {
            assert!(!image.pixels.is_empty(), "{name}: image data is empty");
        }
    }
}

#[test]
fn obj_copies_textures_and_writes_maps() {
    let dir = tempfile::tempdir().expect("temp dir");
    let bark = dir.path().join("bark.png");
    let leaf = dir.path().join("leaf.png");
    write_test_png(&bark);
    write_test_png(&leaf);
    let materials = Materials {
        bark_texture: bark.display().to_string(),
        leaf_texture: leaf.display().to_string(),
        ..Default::default()
    };
    let tree = generate(&params());
    let path = dir.path().join("tree.obj");
    export_obj(&path, &tree, &materials).expect("export obj with textures");

    let mtl = std::fs::read_to_string(dir.path().join("tree.mtl")).expect("read mtl");
    assert!(mtl.contains("map_Kd -s 1.000 1.000 1 tree_bark.png"));
    assert!(mtl.contains("map_Kd -s 1.000 1.000 1 tree_leaves.png"));
    assert!(mtl.contains("map_d tree_leaves.png"));
    assert!(dir.path().join("tree_bark.png").exists());
    assert!(dir.path().join("tree_leaves.png").exists());
}

#[test]
fn wind_is_repeatable_and_strength_zero_is_still() {
    let params = preset("oak").params;
    let still = generate(&params);
    let wind = Wind::default();

    let first = generate_at(&params, &wind, 1.25);
    let second = generate_at(&params, &wind, 1.25);
    assert_eq!(first, second, "the same time must give the same pose");

    let later = generate_at(&params, &wind, 2.0);
    assert_ne!(
        first.bark.positions, later.bark.positions,
        "the pose must change with time"
    );

    let quiet = Wind {
        strength: 0.0,
        ..Wind::default()
    };
    assert_eq!(
        generate_at(&params, &quiet, 3.5),
        still,
        "strength 0 must equal the still tree"
    );
}

#[test]
fn wind_tips_move_more_than_the_trunk() {
    let params = preset("oak").params;
    let still = generate(&params);
    let wind = Wind {
        strength: 0.8,
        speed: 1.0,
        gust_amount: 0.0,
        ..Wind::default()
    };
    let posed = generate_at(&params, &wind, 0.7);
    assert_mesh_finite(&posed.bark, "wind bark");
    assert_mesh_finite(&posed.leaves, "wind leaves");

    let mut leaf_move: f32 = 0.0;
    for (i, before) in still.leaves.positions.iter().enumerate() {
        let after = posed.leaves.positions[i];
        let dx = after[0] - before[0];
        let dy = after[1] - before[1];
        let dz = after[2] - before[2];
        leaf_move = leaf_move.max((dx * dx + dy * dy + dz * dz).sqrt());
    }

    let mut trunk_move: f32 = 0.0;
    for (i, before) in still.bark.positions.iter().enumerate() {
        if still.bark.sway[i] >= 0.16 {
            continue;
        }
        let after = posed.bark.positions[i];
        let dx = after[0] - before[0];
        let dy = after[1] - before[1];
        let dz = after[2] - before[2];
        trunk_move = trunk_move.max((dx * dx + dy * dy + dz * dz).sqrt());
    }

    println!("leaf travel {leaf_move:.3} m, trunk travel {trunk_move:.3} m");
    assert!(trunk_move > 0.0, "the trunk must bend a little");
    assert!(trunk_move < 0.12, "the trunk must stay stiff: {trunk_move}");
    assert!(
        leaf_move > trunk_move * 4.0,
        "tips must move much more than the trunk: {leaf_move} vs {trunk_move}"
    );
}

#[test]
fn wind_frame_range_is_consistent() {
    let times = wind::frame_times(8, 4.0);
    assert_eq!(times.len(), 8);
    assert!(times[0].abs() < 1e-6, "the first frame is at zero");
    for pair in times.windows(2) {
        assert!(
            (pair[1] - pair[0] - 0.25).abs() < 1e-4,
            "frames must be 0.25 s apart: {pair:?}"
        );
    }
    assert!((times[7] - 1.75).abs() < 1e-4);

    let params = preset("palm").params;
    let wind = Wind::default();
    let mut previous: Option<Vec<[f32; 3]>> = None;
    for time in times {
        let tree = generate_at(&params, &wind, time);
        assert_mesh_finite(&tree.bark, "wind bark");
        assert_mesh_finite(&tree.leaves, "wind leaves");
        if let Some(before) = previous {
            assert_ne!(before, tree.bark.positions, "each frame must differ");
        }
        previous = Some(tree.bark.positions);
    }
}

#[test]
fn software_preview_draws_wind_frames() {
    let params = params();
    let still = generate(&params);
    let wind = Wind::default();
    let first = preview::render_tree(
        &still,
        [0.4, 0.32, 0.24],
        [0.3, 0.5, 0.2],
        96,
        96,
        still.bounds,
    );
    let posed = generate_at(&params, &wind, 1.0);
    let second = preview::render_tree(
        &posed,
        [0.4, 0.32, 0.24],
        [0.3, 0.5, 0.2],
        96,
        96,
        still.bounds,
    );
    assert_eq!(first.dimensions(), (96, 96));
    assert_ne!(
        first.as_raw(),
        second.as_raw(),
        "a wind frame must differ from the still frame"
    );
}

#[test]
fn lods_reduce_triangles_and_keep_the_silhouette() {
    for entry in builtin_presets() {
        let lods = generate_lods(&entry.params, 4);
        assert_eq!(lods.len(), 4, "{} must have four LODs", entry.name);
        for pair in lods.windows(2) {
            assert!(
                pair[1].triangle_count() <= pair[0].triangle_count(),
                "{} triangle count must not grow: {} then {}",
                entry.name,
                pair[0].triangle_count(),
                pair[1].triangle_count()
            );
        }
        for (level, lod) in lods.iter().enumerate() {
            assert!(
                !lod.bark.is_empty(),
                "{} LOD{level} lost its trunk",
                entry.name
            );
            assert_mesh_finite(&lod.bark, "lod bark");
            assert_mesh_finite(&lod.leaves, "lod leaves");
        }
    }

    let oak = preset("oak").params;
    let lods = generate_lods(&oak, 4);
    assert_eq!(lods[0], generate(&oak), "LOD0 must be the normal full tree");
    assert_eq!(generate_lods(&oak, 1).len(), 1, "one LOD is allowed");
    assert_eq!(
        generate_lods(&oak, 9).len(),
        4,
        "the count is capped at four"
    );
    assert!(
        lods[3].triangle_count() < lods[0].triangle_count() / 2,
        "LOD3 must be a real reduction: {} vs {}",
        lods[3].triangle_count(),
        lods[0].triangle_count()
    );

    for id in ["oak", "pine"] {
        let params = preset(id).params;
        let lods = generate_lods(&params, 4);
        let counts: Vec<String> = lods
            .iter()
            .map(|lod| lod.triangle_count().to_string())
            .collect();
        println!("{id} triangles per LOD: {}", counts.join(", "));
        let base = lods[0].bounds.size();
        let base_width = base.x.max(base.z);
        for (level, lod) in lods.iter().enumerate() {
            let size = lod.bounds.size();
            let width = size.x.max(size.z);
            assert!(
                (size.y - base.y).abs() / base.y <= 0.1,
                "{id} LOD{level} height differs: {:.2} vs {:.2}",
                size.y,
                base.y
            );
            assert!(
                (width - base_width).abs() / base_width <= 0.1,
                "{id} LOD{level} crown width differs: {:.2} vs {:.2}",
                width,
                base_width
            );
        }
    }
}

#[test]
fn lod_set_exports_and_manifest_matches() {
    let dir = tempfile::tempdir().expect("temp dir");
    let params = preset("oak").params;
    let lods = generate_lods(&params, 4);
    let manifest = export_lod_set(dir.path(), "tree", &lods, &Materials::default(), None)
        .expect("export the LOD set");

    assert_eq!(manifest.lods.len(), 4);
    assert_eq!(manifest.lods[0].screen_size, 1.0);
    assert_eq!(manifest.lods[1].screen_size, 0.6);
    assert_eq!(manifest.lods[3].screen_size, 0.15);

    for (level, entry) in manifest.lods.iter().enumerate() {
        assert_eq!(entry.file, format!("tree_LOD{level}.glb"));
        let path = dir.path().join(&entry.file);
        assert!(path.exists(), "{} is missing", entry.file);
        let (document, buffers, _images) = gltf::import(&path).expect("load LOD glb");

        let root = document
            .default_scene()
            .and_then(|scene| scene.nodes().next())
            .expect("a root node");
        assert_eq!(root.name(), Some(format!("LOD{level}").as_str()));
        let mut children: Vec<&str> = root
            .children()
            .map(|node| node.name().unwrap_or(""))
            .collect();
        children.sort_unstable();
        assert_eq!(children, vec!["bark", "leaves"]);
        let meshes: Vec<&str> = document.meshes().filter_map(|m| m.name()).collect();
        assert_eq!(meshes.len(), 2);
        let materials: Vec<&str> = document.materials().filter_map(|m| m.name()).collect();
        assert!(materials.contains(&"bark"));
        assert!(materials.contains(&"leaves"));

        let mut triangles = 0usize;
        for mesh in document.meshes() {
            for primitive in mesh.primitives() {
                let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
                let indices = reader.read_indices().expect("indices");
                triangles += indices.into_u32().count() / 3;
            }
        }
        assert_eq!(triangles, entry.triangles, "{} triangle count", entry.file);
        assert_eq!(entry.triangles, lods[level].triangle_count());
    }

    let text = std::fs::read_to_string(dir.path().join("lod.json")).expect("read lod.json");
    let parsed: LodManifest = serde_json::from_str(&text).expect("parse lod.json");
    assert_eq!(parsed, manifest);
}

#[test]
fn missing_texture_reports_an_error() {
    let dir = tempfile::tempdir().expect("temp dir");
    let materials = Materials {
        bark_texture: "/missing/grove_bark.png".to_owned(),
        ..Default::default()
    };
    let tree = generate(&params());
    assert!(
        export_gltf(&dir.path().join("tree.glb"), &tree, &materials).is_err(),
        "a missing texture must fail the export"
    );
}

#[test]
fn billboard_is_two_crossed_quads_with_lod0_bounds() {
    for id in ["oak", "pine"] {
        let entry = preset(id);
        let tree = generate(&entry.params);
        let materials = Materials {
            bark_color: entry.bark_color,
            leaf_color: entry.leaf_color,
            ..Default::default()
        };
        let billboard = bake(&tree, &materials).expect("bake the billboard");

        assert_eq!(
            billboard.triangle_count(),
            4,
            "{id}: two quads are four triangles"
        );
        assert_eq!(
            billboard.mesh.bark.triangle_count(),
            0,
            "{id}: no bark mesh"
        );
        assert_eq!(billboard.mesh.leaves.positions.len(), 8, "{id}: two quads");

        let base = tree.bounds.size();
        let size = billboard.bounds().size();
        for (axis, value, reference) in [
            ("height", size.y, base.y),
            ("width x", size.x, base.x),
            ("width z", size.z, base.z),
        ] {
            assert!(
                (value - reference).abs() / reference.max(0.001) <= 0.1,
                "{id}: billboard {axis} is {value:.2} m, LOD0 is {reference:.2} m"
            );
        }

        let (width, height) = billboard.texture.dimensions();
        assert_eq!(height, grove::billboard::TEXTURE_HEIGHT);
        assert!(
            width > 32 && width <= 1024,
            "{id}: texture is {width} px wide"
        );

        let mut opaque = 0usize;
        let mut clear = 0usize;
        for pixel in billboard.texture.pixels() {
            match pixel[3] {
                255 => opaque += 1,
                0 => clear += 1,
                _ => {}
            }
        }
        assert!(opaque > 0, "{id}: the bake is empty");
        assert!(clear > 0, "{id}: the bake has no transparency");

        // Colour bleeds into the transparent border, so a filtered or
        // mipmapped texture has no dark fringe around the leaves.
        for y in 0..height as i32 {
            for x in 0..width as i32 {
                let pixel = billboard.texture.get_pixel(x as u32, y as u32).0;
                if pixel[3] != 0 {
                    continue;
                }
                let mut touches_leaf = false;
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                        continue;
                    }
                    if billboard.texture.get_pixel(nx as u32, ny as u32).0[3] != 0 {
                        touches_leaf = true;
                    }
                }
                if touches_leaf {
                    let sum = pixel[0] as u32 + pixel[1] as u32 + pixel[2] as u32;
                    assert!(
                        sum > 24,
                        "{id}: transparent pixel at {x},{y} is black and would fringe: {pixel:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn growth_one_is_exactly_the_full_tree() {
    for id in ["oak", "pine", "palm"] {
        let entry = preset(id);
        let full = generate(&entry.params);
        let grown = generate_grown(&entry.params, 1.0);
        assert_eq!(full.bark.positions, grown.bark.positions, "{id}: bark");
        assert_eq!(full.bark.indices, grown.bark.indices, "{id}: bark");
        assert_eq!(
            full.leaves.positions, grown.leaves.positions,
            "{id}: leaves"
        );
        assert_eq!(full.leaves.indices, grown.leaves.indices, "{id}: leaves");
        assert_eq!(full.bounds, grown.bounds, "{id}: bounds");
    }
}

#[test]
fn growth_is_repeatable() {
    let entry = preset("oak");
    let first = generate_grown(&entry.params, 0.42);
    let second = generate_grown(&entry.params, 0.42);
    assert_eq!(first.bark.positions, second.bark.positions);
    assert_eq!(first.leaves.positions, second.leaves.positions);
    assert!(first.triangle_count() > 0);
}

#[test]
fn growth_zero_is_a_small_sapling() {
    for id in ["oak", "pine"] {
        let entry = preset(id);
        let small = generate_grown(&entry.params, 0.0);
        let full = generate(&entry.params);
        let small_size = small.bounds.size();
        let full_size = full.bounds.size();
        assert!(
            small_size.y < full_size.y * 0.6,
            "{id}: sapling is {:.2} m, the full tree {:.2} m",
            small_size.y,
            full_size.y
        );
        assert!(
            small_size.x.max(small_size.z) < full_size.x.max(full_size.z) * 0.8,
            "{id}: the sapling crown is not clearly smaller"
        );
        assert!(
            small.triangle_count() < full.triangle_count() / 2,
            "{id}: the sapling has too many triangles"
        );
    }
}

#[test]
fn branch_and_leaf_counts_rise_with_growth() {
    for id in ["oak", "pine"] {
        let entry = preset(id);
        let mut branches = 0;
        let mut leaves = 0;
        for step in 0..=10 {
            let growth = step as f32 / 10.0;
            let stats = growth_stats(&entry.params, growth);
            assert!(
                stats.branches >= branches,
                "{id}: branches fell from {branches} to {} at growth {growth}",
                stats.branches
            );
            assert!(
                stats.leaves >= leaves,
                "{id}: leaves fell from {leaves} to {} at growth {growth}",
                stats.leaves
            );
            branches = stats.branches;
            leaves = stats.leaves;
        }
        assert!(branches > 0, "{id}: no branches at full growth");
    }
}

#[test]
fn wind_poses_the_grown_tree() {
    let entry = preset("oak");
    let wind = Wind {
        strength: 0.8,
        ..Default::default()
    };
    let still = generate_grown(&entry.params, 0.4);
    let posed = generate_at_grown(&entry.params, &wind, 1.0, 0.4);
    assert_eq!(posed.bark.positions.len(), still.bark.positions.len());
    assert_ne!(posed.bark.positions, still.bark.positions);
    let again = generate_at_grown(&entry.params, &wind, 1.0, 0.4);
    assert_eq!(posed.bark.positions, again.bark.positions);
}

#[test]
fn grown_lod_set_exports_with_the_billboard() {
    let dir = tempfile::tempdir().expect("temp dir");
    let entry = preset("oak");
    let lods = generate_lods_grown(&entry.params, 4, 0.4);
    let materials = Materials {
        bark_color: entry.bark_color,
        leaf_color: entry.leaf_color,
        ..Default::default()
    };
    let billboard = bake(&lods[0], &materials).expect("bake the grown billboard");
    let manifest = export_lod_set(dir.path(), "tree", &lods, &materials, Some(&billboard))
        .expect("export the grown LOD set");

    assert_eq!(manifest.lods.len(), 5);
    let last = manifest.lods.last().expect("a last entry");
    assert!(last.is_billboard());
    assert_eq!(last.file, "tree_billboard.glb");
    for level in 0..4 {
        let path = dir.path().join(format!("tree_LOD{level}.glb"));
        assert!(path.exists(), "tree_LOD{level}.glb is missing");
        let (document, _buffers, _images) = gltf::import(&path).expect("load the grown LOD");
        assert!(document.meshes().count() > 0);
    }

    let full = generate(&entry.params);
    assert!(
        lods[0].bounds.size().y < full.bounds.size().y * 0.8,
        "the grown LOD0 must be smaller than the full tree"
    );
    let base = lods[0].bounds.size();
    let baked = billboard.bounds().size();
    assert!(
        (baked.y - base.y).abs() / base.y <= 0.1,
        "the grown billboard height must match the grown LOD0"
    );
}

#[test]
fn scene_round_trip_keeps_growth() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("grown.json");
    let params = preset("oak").params;
    let scene = SceneFile::new(params, Materials::default(), Wind::default(), 3, 0.35);
    save_scene(&path, &scene).expect("save the grown scene");
    let loaded = load_scene(&path).expect("load the grown scene");
    assert_eq!(loaded.growth, 0.35);
    assert_eq!(loaded, scene);

    // A scene from before growth has no field and must load as a full tree.
    let text = std::fs::read_to_string(&path).expect("read the scene");
    let mut value: serde_json::Value = serde_json::from_str(&text).expect("parse the scene");
    value
        .as_object_mut()
        .expect("scene object")
        .remove("growth");
    let older = SceneFile::from_json(&value.to_string()).expect("load the older scene");
    assert_eq!(older.growth, 1.0);
}

#[test]
fn gpu_offscreen_render_has_the_asked_size_and_content() {
    let entry = preset("oak");
    let tree = generate(&entry.params);
    let materials = Materials {
        bark_color: entry.bark_color,
        leaf_color: entry.leaf_color,
        ..Default::default()
    };
    let (width, height) = (320usize, 200usize);
    let view_proj = preview::view_projection(tree.bounds, width, height, preview::DEFAULT_AZIMUTH);
    let frame = match grove::gpu::render(
        &tree,
        &materials,
        view_proj,
        [width as u32, height as u32],
        grove::gpu::Backdrop::Scene,
    ) {
        Ok(frame) => frame,
        Err(error) if grove::gpu::is_no_adapter(&error) => {
            eprintln!("skipping the GPU render test: {error}");
            return;
        }
        Err(error) => panic!("the GPU render failed: {error}"),
    };

    assert_eq!(frame.image.dimensions(), (width as u32, height as u32));
    assert!(!frame.adapter_line().is_empty());
    let background = frame.image.get_pixel(2, 2).0;
    let different = frame
        .image
        .pixels()
        .filter(|pixel| {
            let diff = (pixel[0] as i32 - background[0] as i32).abs()
                + (pixel[1] as i32 - background[1] as i32).abs()
                + (pixel[2] as i32 - background[2] as i32).abs();
            diff > 30
        })
        .count();
    assert!(
        different > (width * height) / 50,
        "the GPU image is blank: {different} pixels differ from the background"
    );
}

#[test]
fn gpu_render_keeps_the_leaf_alpha() {
    let dir = tempfile::tempdir().expect("temp dir");
    let entry = preset("oak");
    let tree = generate(&entry.params);
    let materials = Materials {
        bark_color: entry.bark_color,
        leaf_color: entry.leaf_color,
        ..Default::default()
    };
    let mut leaf = RgbaImage::from_pixel(64, 64, Rgba([90, 160, 60, 0]));
    for y in 0..64 {
        for x in 32..64 {
            leaf.put_pixel(x, y, Rgba([90, 160, 60, 255]));
        }
    }
    let leaf_path = dir.path().join("leaf.png");
    leaf.save(&leaf_path).expect("save the leaf image");
    let cut = Materials {
        leaf_texture: leaf_path.to_string_lossy().into_owned(),
        ..materials.clone()
    };
    let size = [240u32, 160u32];
    let view_proj = preview::view_projection(tree.bounds, 240, 160, preview::DEFAULT_AZIMUTH);
    let render = |materials: &Materials| match grove::gpu::render(
        &tree,
        materials,
        view_proj,
        size,
        grove::gpu::Backdrop::Transparent,
    ) {
        Ok(frame) => Ok(frame.image),
        Err(error) if grove::gpu::is_no_adapter(&error) => {
            eprintln!("skipping the GPU alpha test: {error}");
            Err(())
        }
        Err(error) => panic!("the GPU render failed: {error}"),
    };
    let solid = match render(&materials) {
        Ok(image) => image,
        Err(()) => return,
    };
    let cut_image = match render(&cut) {
        Ok(image) => image,
        Err(()) => return,
    };

    let transparent = |image: &RgbaImage| image.pixels().filter(|pixel| pixel[3] == 0).count();
    let solid_clear = transparent(&solid);
    let cut_clear = transparent(&cut_image);
    assert!(
        cut_clear > solid_clear + 100,
        "the leaf alpha must leave transparent pixels: solid {solid_clear}, cut {cut_clear}"
    );
    // The clear background is transparent too, so check inside the tree as well:
    // a pixel with a neighbour that is opaque is a hole in the crown, not the sky.
    let mut holes = 0usize;
    for y in 1..159 {
        for x in 1..239 {
            if cut_image.get_pixel(x, y)[3] != 0 {
                continue;
            }
            let touches = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| {
                let nx = (x as i32 + dx) as u32;
                let ny = (y as i32 + dy) as u32;
                cut_image.get_pixel(nx, ny)[3] == 255
            });
            if touches {
                holes += 1;
            }
        }
    }
    assert!(
        holes > 50,
        "the leaf alpha leaves only {holes} holes in the tree"
    );
}

#[test]
fn gpu_render_reports_a_missing_adapter_clearly() {
    let entry = preset("oak");
    let tree = generate(&entry.params);
    let materials = Materials {
        bark_color: entry.bark_color,
        leaf_color: entry.leaf_color,
        ..Default::default()
    };
    let view_proj = preview::view_projection(tree.bounds, 64, 64, preview::DEFAULT_AZIMUTH);
    let error = grove::gpu::render_with_backends(
        &tree,
        &materials,
        view_proj,
        [64, 64],
        grove::gpu::Backdrop::Scene,
        grove::gpu::wgpu::Backends::empty(),
    )
    .expect_err("empty backends cannot give an adapter");
    assert!(grove::gpu::is_no_adapter(&error), "{error}");
    assert!(
        error.contains("No GPU adapter") && error.contains("lavapipe"),
        "the message must say what is missing: {error}"
    );
}

#[test]
fn billboard_uses_the_leaf_alpha() {
    let dir = tempfile::tempdir().expect("temp dir");
    let entry = preset("oak");
    let tree = generate(&entry.params);
    let materials = Materials {
        bark_color: entry.bark_color,
        leaf_color: entry.leaf_color,
        ..Default::default()
    };
    let solid = bake(&tree, &materials).expect("bake the solid billboard");

    // A leaf image with a transparent left half. Every leaf card must lose that
    // half, so the bake has fewer opaque pixels than a bake with solid cards.
    let mut leaf = RgbaImage::from_pixel(64, 64, Rgba([90, 160, 60, 0]));
    for y in 0..64 {
        for x in 32..64 {
            leaf.put_pixel(x, y, Rgba([90, 160, 60, 255]));
        }
    }
    let leaf_path = dir.path().join("leaf.png");
    leaf.save(&leaf_path).expect("save the leaf image");
    let cut = Materials {
        leaf_texture: leaf_path.to_string_lossy().into_owned(),
        ..materials
    };
    let baked = bake(&tree, &cut).expect("bake the billboard with leaf alpha");

    let opaque = |image: &RgbaImage| image.pixels().filter(|pixel| pixel[3] == 255).count();
    assert!(
        opaque(&baked.texture) < opaque(&solid.texture),
        "the leaf alpha must cut the billboard silhouette"
    );
}

#[test]
fn billboard_glb_is_last_in_the_manifest_and_holds_its_texture() {
    let dir = tempfile::tempdir().expect("temp dir");
    let entry = preset("oak");
    let lods = generate_lods(&entry.params, 4);
    let materials = Materials {
        bark_color: entry.bark_color,
        leaf_color: entry.leaf_color,
        ..Default::default()
    };
    let billboard = bake(&lods[0], &materials).expect("bake the billboard");
    let manifest = export_lod_set(dir.path(), "tree", &lods, &materials, Some(&billboard))
        .expect("export the LOD set with a billboard");

    assert_eq!(manifest.lods.len(), 5, "four LODs and the billboard");
    let last = manifest.lods.last().expect("a last entry");
    assert!(last.is_billboard(), "the last entry is the billboard");
    assert_eq!(last.file, "tree_billboard.glb");
    assert_eq!(last.triangles, 4);
    // The billboard has its own switch size, one halving step below LOD3.
    assert_eq!(last.screen_size, 0.075);
    assert_eq!(manifest.lods[3].screen_size, 0.15);
    for (level, lod) in manifest.lods[..4].iter().enumerate() {
        assert!(!lod.is_billboard());
        assert_eq!(lod.file, format!("tree_LOD{level}.glb"));
        assert!(
            lod.screen_size > 0.0,
            "LOD{level} must start above zero: {}",
            lod.screen_size
        );
        assert!(
            lod.screen_size > last.screen_size,
            "LOD{level} must switch in before the billboard"
        );
    }
    assert_eq!(manifest.lods[..4].len(), 4);
    assert!(manifest.lods[3].screen_size < manifest.lods[2].screen_size);

    let path = dir.path().join(&last.file);
    assert!(path.exists(), "tree_billboard.glb is missing");
    let bytes = std::fs::read(&path).expect("read the billboard glb");
    assert_eq!(&bytes[0..4], b"glTF");
    assert!(
        bytes
            .windows(8)
            .any(|w| w == [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]),
        "the PNG must be inside the GLB"
    );

    let (document, buffers, images) = gltf::import(&path).expect("load the billboard glb");
    assert_eq!(images.len(), 1, "one embedded image");
    assert_eq!(images[0].format, gltf::image::Format::R8G8B8A8);
    assert!(!images[0].pixels.is_empty());

    let root = document
        .default_scene()
        .and_then(|scene| scene.nodes().next())
        .expect("a root node");
    assert_eq!(root.name(), Some("billboard"));
    assert_eq!(
        root.children()
            .map(|n| n.name().unwrap_or(""))
            .collect::<Vec<_>>(),
        vec!["billboard"]
    );

    let material = document.materials().next().expect("a material");
    assert_eq!(material.name(), Some("billboard"));
    assert_eq!(material.alpha_mode(), gltf::material::AlphaMode::Mask);
    assert_eq!(material.alpha_cutoff(), Some(0.5));
    assert!(material.double_sided());
    assert!(
        material
            .pbr_metallic_roughness()
            .base_color_texture()
            .is_some(),
        "the billboard material must use the baked texture"
    );

    let mut triangles = 0usize;
    for mesh in document.meshes() {
        assert_eq!(mesh.name(), Some("billboard"));
        for primitive in mesh.primitives() {
            let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
            let positions: Vec<[f32; 3]> = reader.read_positions().expect("positions").collect();
            assert_eq!(positions.len(), 8, "two quads have eight corners");
            let uvs: Vec<[f32; 2]> = reader.read_tex_coords(0).expect("uvs").into_f32().collect();
            assert_eq!(uvs.len(), 8);
            assert!(
                uvs.iter()
                    .all(|uv| (0.0..=1.0).contains(&uv[0]) && (0.0..=1.0).contains(&uv[1]))
            );
            let indices = reader.read_indices().expect("indices");
            triangles += indices.into_u32().count() / 3;
        }
    }
    assert_eq!(triangles, 4);

    let text = std::fs::read_to_string(dir.path().join("lod.json")).expect("read lod.json");
    assert!(text.contains("\"kind\": \"billboard\""));
    assert!(
        text.rfind("tree_billboard.glb")
            .expect("the billboard is listed")
            > text.rfind("tree_LOD3.glb").expect("LOD3 is listed"),
        "the billboard must be the last entry"
    );
    let parsed: LodManifest = serde_json::from_str(&text).expect("parse lod.json");
    assert_eq!(parsed, manifest);
}

#[test]
fn the_example_scenes_open_and_match_their_presets() {
    for (file, id) in [
        ("examples/oak_scene.json", "oak"),
        ("examples/pine_scene.json", "pine"),
    ] {
        let scene = load_scene(Path::new(file)).expect("the example scene loads");
        let preset = grove::presets::find_builtin(id).expect("a built-in preset");
        // The example carries zones and their curves; the numbers under them
        // are still the preset's. Flatten the curves and they must match the
        // zones of a freshly seeded preset.
        let mut expected = preset.params.clone();
        expected.seed_zones();
        let mut flat = scene.params.clone();
        for zone in &mut flat.zones {
            zone.curves = Default::default();
        }
        assert_eq!(flat, expected, "{file} does not match {id}");
        assert_eq!(scene.version, grove::model::SCENE_VERSION);
        assert_eq!(scene.growth, 1.0);
        assert_eq!(scene.lod_count, 3);
    }
}

/// The highest branch tip and the widest reach of the bark that is clear of
/// the trunk, so the trunk cannot hide a change to the branches.
fn branch_profile(params: &TreeParams) -> (f32, f32) {
    let tree = generate(params);
    let clear = params.base_radius.max(0.1) * 1.6;
    let mut high = 0.0f32;
    let mut reach = 0.0f32;
    let mut found = false;
    for point in &tree.bark.positions {
        let radius = (point[0] * point[0] + point[2] * point[2]).sqrt();
        if radius <= clear {
            continue;
        }
        found = true;
        high = high.max(point[1]);
        reach = reach.max(radius);
    }
    assert!(found, "the tree has no branch bark");
    (high, reach)
}

/// True when two branch profiles differ by more than a small margin.
fn profiles_apart(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() > 0.05 || (a.1 - b.1).abs() > 0.05
}

#[test]
fn level_overrides_change_the_branch_tips_and_clear_to_the_global() {
    use grove::model::LevelParams;
    let mut params = grove::presets::find_builtin("oak")
        .expect("the oak preset")
        .params
        .clamped();
    params.levels = 2;
    params.level_overrides = vec![None, None];
    let shared = branch_profile(&params);

    // Level 1 long and near-horizontal: the crown comes out low and wide.
    params.level_overrides = vec![
        Some(LevelParams {
            count: 2,
            angle: 78.0,
            length: 0.9,
            taper: 0.2,
        }),
        None,
    ];
    let long_low = branch_profile(&params);

    // Level 2 short and upright: the tips stay close to the trunk.
    params.level_overrides = vec![
        None,
        Some(LevelParams {
            count: 1,
            angle: 15.0,
            length: 0.3,
            taper: 0.2,
        }),
    ];
    let short_upright = branch_profile(&params);

    assert!(
        profiles_apart(long_low, shared),
        "the level 1 override did not move the tips: {shared:?} then {long_low:?}"
    );
    assert!(
        profiles_apart(short_upright, shared),
        "the level 2 override did not move the tips: {shared:?} then {short_upright:?}"
    );
    assert!(
        profiles_apart(long_low, short_upright),
        "the two levels shaped the same tree: {long_low:?} then {short_upright:?}"
    );

    // Clearing an override gives the shared number back.
    params.level_overrides = vec![None, None];
    assert_eq!(params.level_angle(1), params.split_angle);
    assert_eq!(params.level_length(1), params.length_ratio);
    assert_eq!(params.level_count(2), params.children_per_split);
    assert_eq!(params.level_taper(2), params.crown_taper);
    assert!(
        branch_profile(&params) == shared,
        "clearing the overrides did not bring the shared tree back"
    );
}

#[test]
fn a_curve_takes_more_points_and_keeps_two() {
    use grove::model::{insert_point, remove_point};
    let mut curve = vec![[0.0, 0.0], [1.0, 1.0]];
    let index = insert_point(&mut curve, 0.5).expect("a new point");
    assert_eq!(index, 1);
    assert_eq!(curve.len(), 3);
    // The new point sits on the curve at that height.
    assert!((curve[1][0] - 0.5).abs() < 1e-5);
    assert!((curve[1][1] - 0.5).abs() < 1e-5);
    assert_eq!(curve[0][0], 0.0, "the first point stays at height 0");
    assert_eq!(curve[2][0], 1.0, "the last point stays at height 1");

    let index = insert_point(&mut curve, 0.25).expect("a second new point");
    assert_eq!(index, 1);
    assert_eq!(curve.len(), 4);

    // A right-click on a middle point removes it.
    assert!(remove_point(&mut curve, 1));
    assert_eq!(curve.len(), 3);

    // The two ends stay, and a curve keeps at least two points.
    assert!(!remove_point(&mut curve, 0));
    assert!(remove_point(&mut curve, 1));
    assert_eq!(curve.len(), 2);
    assert!(!remove_point(&mut curve, 0));
    assert!(!remove_point(&mut curve, 1));
    assert_eq!(curve.len(), 2);

    // A point cannot land on top of an end.
    assert_eq!(insert_point(&mut curve, 0.0), None);
    assert_eq!(insert_point(&mut curve, 1.0), None);
}

#[test]
fn the_arrow_keys_nudge_any_point_of_a_long_curve() {
    use grove::model::{insert_point, nudge_point};
    let mut curve = vec![[0.0, 0.0], [1.0, 1.0]];
    insert_point(&mut curve, 0.3).expect("a point");
    insert_point(&mut curve, 0.6).expect("a point");
    insert_point(&mut curve, 0.8).expect("a point");
    assert_eq!(curve.len(), 5);
    let before = curve[3][1];
    assert!(nudge_point(&mut curve, 3, 0.02));
    assert!((curve[3][1] - (before + 0.02)).abs() < 1e-5);
    assert!(nudge_point(&mut curve, 3, 0.1));
    assert!((curve[3][1] - (before + 0.12)).abs() < 1e-5);
    // The ends stop at the edges of the graph.
    assert!(!nudge_point(&mut curve, 0, -0.5));
    assert_eq!(curve[0][1], 0.0);
}

#[test]
fn an_old_three_point_scene_still_loads() {
    let json = r#"{
        "version": 1,
        "params": {
            "seed": 7,
            "bend_curve": [[0.0, 0.0], [0.4, 0.9], [1.0, 0.3]],
            "taper_curve": [[0.0, 1.0], [0.5, 0.6], [1.0, 0.2]],
            "level_curves": [null, [[0.0, 1.0], [0.5, 0.7], [1.0, 0.4]]],
            "level_overrides": [{"count": 2, "angle": 55.0, "length": 0.7, "taper": 0.3}]
        },
        "materials": {}
    }"#;
    let scene = SceneFile::from_json(json).expect("the old scene loads");
    let params = &scene.params;
    let bend = params.bend_curve.as_ref().expect("a bend curve");
    assert_eq!(bend.len(), 3);
    assert_eq!(bend[1], [0.4, 0.9]);
    let taper = params.taper_curve.as_ref().expect("a taper curve");
    assert_eq!(taper[2], [1.0, 0.2]);
    assert_eq!(params.level_curves[1].as_ref().map(|c| c.len()), Some(3));
    // An old override still wins over the shared numbers.
    assert_eq!(params.level_angle(1), 55.0);
    assert_eq!(params.level_length(1), 0.7);
    // A level with no entry falls back to the shared numbers.
    assert_eq!(params.level_angle(2), params.split_angle);
    // An old scene has no level bend curves, so every branch stays straight.
    assert!(params.level_bend_curves.is_empty());
}

/// Every bark vertex of the tree, in order.
fn bark_positions(params: &TreeParams) -> Vec<[f32; 3]> {
    generate(params).bark.positions.clone()
}

/// The largest distance between two runs of bark vertices.
fn bark_gap(a: &[[f32; 3]], b: &[[f32; 3]]) -> f32 {
    assert_eq!(a.len(), b.len(), "the two trees differ in size");
    a.iter()
        .zip(b)
        .map(|(one, two)| {
            let d = [one[0] - two[0], one[1] - two[1], one[2] - two[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .fold(0.0f32, f32::max)
}

#[test]
fn a_level_bend_curve_bends_the_branch_and_clears_to_straight() {
    let mut params = grove::presets::find_builtin("oak")
        .expect("the oak preset")
        .params
        .clamped();
    params.levels = 1;
    params.branch_count = 5;
    // A clear droop so the bend curves shape the branch, whatever the preset.
    params.branch_droop = 0.35;
    params.level_bend_curves = vec![None];
    let straight = bark_positions(&params);

    // Bent at the base, straight at the tip.
    params.level_bend_curves = vec![Some(vec![[0.0, 1.0], [0.5, 0.2], [1.0, 0.0]])];
    let base_bend = bark_positions(&params);

    // Straight at the base, bent at the tip.
    params.level_bend_curves = vec![Some(vec![[0.0, 0.0], [0.5, 0.2], [1.0, 1.0]])];
    let tip_bend = bark_positions(&params);

    assert!(
        bark_gap(&straight, &base_bend) > 0.05,
        "the base bend did nothing"
    );
    assert!(
        bark_gap(&straight, &tip_bend) > 0.05,
        "the tip bend did nothing"
    );
    assert!(
        bark_gap(&base_bend, &tip_bend) > 0.05,
        "both curves shaped the same branch"
    );

    // Clearing the curve gives the straight branch back, exactly.
    params.level_bend_curves = vec![None];
    assert_eq!(bark_positions(&params), straight);
    params.level_bend_curves = Vec::new();
    assert_eq!(bark_positions(&params), straight);
}

/// The two example scenes must carry their zones, a curve and wind values, and
/// the curve must reach the mesh.
#[test]
fn example_scenes_carry_zones_curves_and_wind() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in ["examples/oak_scene.json", "examples/pine_scene.json"] {
        let scene = load_scene(&root.join(file)).expect(file);
        assert!(
            scene.params.zones.len() >= 3,
            "{file} has no zones: {}",
            scene.params.zones.len()
        );
        assert!(
            scene
                .params
                .zones
                .iter()
                .any(|zone| zone.curves.radius != grove::tree::zones::flat_curve(0.5)),
            "{file} has no radius curve"
        );
        assert!(
            scene.wind.strength > 0.0 && scene.wind.trunk > 0.0 && scene.wind.flutter > 0.0,
            "{file} has no wind values"
        );

        // Flat curves give the plain tree. The example's curves must give a
        // different mesh, or the scene carries a curve that does nothing.
        let mut flat = scene.params.clone();
        for zone in &mut flat.zones {
            zone.curves = Default::default();
        }
        let shaped = generate(&scene.params);
        let plain = generate(&flat);
        assert!(shaped.triangle_count() > 0, "{file} builds no mesh");
        assert_ne!(
            shaped.bark.positions, plain.bark.positions,
            "{file}: the zone curves do not shape the tree"
        );
    }
}
