//! The wind channels in the exported meshes, and the sample set that keeps the
//! app and the engine shaders on the same maths.

use glam::Vec3;
use grove::billboard;
use grove::export::export_lod_set;
use grove::generator::generate_lods;
use grove::model::Materials;
use grove::presets;
use grove::wind;
use grove::wind_samples::{self, WindSample};
use grove::wind_shader::{self, ShaderVertex, ShaderWind};
use std::path::{Path, PathBuf};

fn sample_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("engine/wind_samples.json")
}

fn shader_vertex(sample: &WindSample) -> ShaderVertex {
    ShaderVertex {
        position: sample.position,
        sway: sample.sway,
        phase: sample.phase,
        pivot: sample.pivot,
        trunk: sample.trunk,
        sway_response: sample.sway_response,
        flutter_response: sample.flutter_response,
        leaf: sample.leaf,
    }
}

fn shader_wind(sample: &WindSample) -> ShaderWind {
    ShaderWind {
        strength: sample.strength,
        speed: sample.speed,
        direction_degrees: sample.direction_degrees,
        gust_amount: sample.gust_amount,
        gust_scale: sample.gust_scale,
        trunk_strength: sample.trunk_strength,
        flutter_strength: sample.flutter_strength,
        gust_strength: sample.gust_strength,
        gust_length: sample.gust_length,
        gust_speed: sample.gust_speed,
        origin: sample.origin,
        seed: sample.seed,
    }
}

/// Every mesh in the LOD set, and the billboard, must carry four extra UV
/// sets of the documented size.
#[test]
fn exported_meshes_carry_the_wind_channels() {
    let dir = tempfile::tempdir().expect("temp dir");
    let params = presets::find_builtin("oak").expect("the oak preset").params;
    let lods = generate_lods(&params, 3);
    let billboard = billboard::bake(&lods[0], &Materials::default()).expect("bake the billboard");
    let manifest = export_lod_set(
        dir.path(),
        "tree",
        &lods,
        &Materials::default(),
        Some(&billboard),
    )
    .expect("export the LOD set");

    assert_eq!(manifest.lods.len(), 4, "three LODs and the billboard");
    for entry in &manifest.lods {
        let path = dir.path().join(&entry.file);
        let (document, buffers, _images) = gltf::import(&path).expect("load the glb");

        let mut primitives = 0;
        for mesh in document.meshes() {
            for primitive in mesh.primitives() {
                let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
                let vertices = reader.read_positions().expect("positions").count();
                for set in 1..=4u32 {
                    let attribute = primitive
                        .attributes()
                        .find(|(semantic, _)| *semantic == gltf::Semantic::TexCoords(set))
                        .map(|(_, accessor)| accessor)
                        .unwrap_or_else(|| panic!("{} has no TEXCOORD_{set}", entry.file));
                    assert_eq!(
                        attribute.data_type(),
                        gltf::accessor::DataType::F32,
                        "{} TEXCOORD_{set} must be float32",
                        entry.file
                    );
                    assert_eq!(
                        attribute.dimensions(),
                        gltf::accessor::Dimensions::Vec2,
                        "{} TEXCOORD_{set} must be a vec2",
                        entry.file
                    );
                    assert_eq!(
                        attribute.count(),
                        vertices,
                        "{} TEXCOORD_{set} must have one value per vertex",
                        entry.file
                    );
                }

                // The values must sit in the documented ranges.
                let sway_phase: Vec<[f32; 2]> =
                    reader.read_tex_coords(1).expect("UV1").into_f32().collect();
                for [sway, phase] in &sway_phase {
                    assert!(
                        (0.0..=1.0).contains(sway),
                        "{} sway {sway} is out of range",
                        entry.file
                    );
                    assert!(
                        phase.is_finite() && (0.0..6.3).contains(phase),
                        "{} phase {phase} is out of range",
                        entry.file
                    );
                }
                let responses: Vec<[f32; 2]> =
                    reader.read_tex_coords(4).expect("UV4").into_f32().collect();
                for [sway_response, flutter_response] in &responses {
                    assert!(
                        (0.0..=1.0).contains(sway_response),
                        "{} sway response {sway_response} is out of range",
                        entry.file
                    );
                    assert!(
                        (0.0..=1.0).contains(flutter_response),
                        "{} flutter response {flutter_response} is out of range",
                        entry.file
                    );
                }
                assert!(
                    responses
                        .iter()
                        .any(|[sway, flutter]| *sway == 1.0 && *flutter == 1.0),
                    "{} has no vertex with the full zone response",
                    entry.file
                );
                let height_trunk: Vec<[f32; 2]> =
                    reader.read_tex_coords(3).expect("UV3").into_f32().collect();
                for [height, trunk] in &height_trunk {
                    assert!(height.is_finite(), "{} pivot height", entry.file);
                    assert!(
                        (0.0..=1.0).contains(trunk),
                        "{} trunk {trunk} is out of range",
                        entry.file
                    );
                }
                assert!(
                    height_trunk.iter().any(|[_, trunk]| *trunk > 0.9),
                    "{} has no vertex high in the tree",
                    entry.file
                );
                assert!(
                    height_trunk.iter().any(|[_, trunk]| *trunk < 0.1),
                    "{} has no vertex near the ground",
                    entry.file
                );
                primitives += 1;
            }
        }
        assert!(primitives > 0, "{} has no mesh", entry.file);
    }
}

/// The app and the CPU copy of the shader maths must agree on every sample
/// within 1 mm.
#[test]
fn shader_copy_matches_the_app_on_every_sample() {
    let set = wind_samples::load(&sample_path()).expect("load the sample set");
    assert!(!set.samples.is_empty(), "the sample set is empty");
    assert!(
        set.samples.iter().any(|s| s.leaf),
        "the sample set needs a leaf"
    );
    assert!(
        set.samples.iter().any(|s| !s.leaf),
        "the sample set needs bark"
    );

    let mut worst_app = 0.0f32;
    let mut worst_shader = 0.0f32;
    for sample in &set.samples {
        let app = wind::offset_place(
            &sample.vertex(),
            &sample.wind(),
            sample.time,
            sample.place(),
        );
        let stored = Vec3::from_array(sample.offset);
        // The two strength dials must be in the documented range.
        assert!(
            (0.0..=2.0).contains(&sample.trunk_strength),
            "{} has a trunk strength out of range",
            sample.name
        );
        assert!(
            (0.0..=2.0).contains(&sample.flutter_strength),
            "{} has a flutter strength out of range",
            sample.name
        );
        let stale = (app - stored).length();
        assert!(
            stale <= 1e-5,
            "{}: the file is stale by {:.6} m",
            sample.name,
            stale
        );
        worst_app = worst_app.max(stale);
        assert!(
            (0.0..=1.0).contains(&sample.sway_response),
            "{} has a sway response out of range",
            sample.name
        );
        assert!(
            (0.0..=1.0).contains(&sample.flutter_response),
            "{} has a flutter response out of range",
            sample.name
        );

        let shader = wind_shader::offset(&shader_vertex(sample), &shader_wind(sample), sample.time);
        let diff = (app - Vec3::from_array(shader)).length();
        assert!(
            diff <= 0.001,
            "{}: the shader maths is {:.6} m from the app",
            sample.name,
            diff
        );
        worst_shader = worst_shader.max(diff);
    }
    println!(
        "{} samples, worst app gap {:.9} m, worst shader gap {:.9} m",
        set.samples.len(),
        worst_app,
        worst_shader
    );
}

/// The sample file must survive a write and a read, and must match a fresh
/// build from the app.
#[test]
fn sample_file_round_trips() {
    let set = wind_samples::load(&sample_path()).expect("load the sample set");
    let text = wind_samples::to_json(&set).expect("write the JSON");
    let again = wind_samples::from_json(&text).expect("read the JSON");
    assert_eq!(set, again, "the sample set must survive a round trip");

    let rebuilt = wind_samples::build();
    assert_eq!(
        rebuilt.samples.len(),
        set.samples.len(),
        "the file has a different number of samples than a fresh build"
    );
    for (file, fresh) in set.samples.iter().zip(&rebuilt.samples) {
        assert_eq!(file.name, fresh.name);
        assert!(
            (Vec3::from_array(file.offset) - Vec3::from_array(fresh.offset)).length() <= 1e-5,
            "{} does not match the app",
            file.name
        );
    }
}

/// The two engine files must carry the same maths. Nothing here compiles HLSL,
/// so this is what keeps the Unity and the Unreal copies together.
#[test]
fn engine_sources_agree() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |path: &str| std::fs::read_to_string(root.join(path)).expect(path);
    let unity = read("engine/unity/GroveWind.hlsl");
    let unreal = read("engine/unreal/GroveWind.ush");

    let block = |text: &str, name: &str| {
        let start = text
            .find("// BEGIN SHARED MATHS")
            .unwrap_or_else(|| panic!("{name} has no start marker"));
        let end = text
            .find("// END SHARED MATHS")
            .unwrap_or_else(|| panic!("{name} has no end marker"));
        assert!(start < end, "{name} has the markers in the wrong order");
        text[start..end].to_owned()
    };
    let unity_block = block(&unity, "unity");
    let unreal_block = block(&unreal, "unreal");
    assert_eq!(
        unity_block, unreal_block,
        "the Unity and the Unreal maths blocks differ"
    );

    for line in [
        "float trunkStrength",
        "float flutterStrength",
        "float trunkStrength = saturate(trunkStrength * 0.5) * 2.0;",
        "float flutterStrength = saturate(flutterStrength * 0.5) * 2.0;",
        "float GroveTravelGust(",
        "float2 uv4,",
        "saturate(uv1.x) * saturate(uv4.x) * strength",
        "float flutterResponse = saturate(uv4.y);",
        "float amount = flutter * GROVE_FLUTTER * gust * sway * flutterResponse * flutterStrength;",
    ] {
        assert!(
            unity_block.contains(line),
            "the shader maths is missing `{line}`"
        );
    }
    for line in [
        "#define GROVE_TIP_TRAVEL 0.55",
        "#define GROVE_FLUTTER 0.07",
        "#define GROVE_TRUNK_TRAVEL 0.03",
        "#define GROVE_ARC_DIP 0.12",
        "#define GROVE_SIDE_SHARE 0.35",
        "#define GROVE_GUST_TRAVEL 1.5",
    ] {
        assert!(
            unity_block.contains(line),
            "the shader maths is missing `{line}`"
        );
    }

    // The Unity shader and the Unreal wrapper must pass every input through.
    let unity_shader = read("engine/unity/GroveTree.shader");
    for line in [
        "uv4",
        "_GroveWindGustStrength",
        "_GroveWindGustLength",
        "_GroveWindGustSpeed",
        "_GroveWindOrigin",
        "_GroveWindSeed",
        "_GroveWindOrigin.xy",
    ] {
        assert!(
            unity_shader.contains(line),
            "GroveTree.shader is missing `{line}`"
        );
    }
    assert!(
        unity.contains("TEXCOORD4"),
        "GroveWind.hlsl is missing the UV4 channel"
    );
    let unreal = read("engine/unreal/GroveWind.ush");
    for line in [
        "UV4",
        "GroveGustStrength",
        "GroveGustLength",
        "GroveGustSpeed",
        "GroveOrigin",
        "GroveSeed",
    ] {
        assert!(unreal.contains(line), "GroveWind.ush is missing `{line}`");
    }

    // The CPU copy of the shader maths must use the same numbers.
    let copy = read("src/wind_shader.rs");
    for value in ["0.55", "0.07", "0.03", "0.12", "0.35", "1.5"] {
        assert!(
            copy.contains(value),
            "the CPU copy of the shader maths is missing {value}"
        );
    }
}

/// The fast pose path, with its baked terms, must give the same tree as the
/// reference `offset` maths on a real tree.
#[test]
fn baked_pose_matches_the_reference_maths() {
    let params = presets::find_builtin("oak").expect("the oak preset").params;
    let tree = generate_lods(&params, 1).remove(0);
    let wind = grove::model::Wind {
        strength: 0.8,
        speed: 1.1,
        direction_degrees: 30.0,
        gust_amount: 0.5,
        gust_scale: 1.2,
        trunk: 1.3,
        flutter: 0.7,
        gust_strength: 0.6,
        gust_length: 10.0,
        gust_speed: 5.0,
    };
    let mut fast = tree.clone();
    let mut cache = grove::wind::PoseCache::default();
    tree.wind_into(&mut fast, &mut cache, &wind, 0.9);
    let reference = tree.wind_at(&wind, 0.9);

    let mut worst = 0.0f32;
    for (a, b) in fast
        .bark
        .positions
        .iter()
        .chain(&fast.leaves.positions)
        .zip(
            reference
                .bark
                .positions
                .iter()
                .chain(&reference.leaves.positions),
        )
    {
        worst = worst.max((Vec3::from_array(*a) - Vec3::from_array(*b)).length());
    }
    assert!(
        worst < 1e-4,
        "the baked pose is {worst:.6} m from the reference"
    );
}

/// The trunk dial must move the crown only through the trunk term, the flutter
/// dial must move the leaf cards only, and the wind off must give the still
/// tree back.
#[test]
fn each_wind_term_moves_only_its_own_part() {
    let params = presets::find_builtin("oak").expect("the oak preset").params;
    let tree = generate_lods(&params, 1).remove(0);
    let base = grove::model::Wind {
        strength: 0.8,
        speed: 1.0,
        direction_degrees: 45.0,
        gust_amount: 0.4,
        gust_scale: 1.0,
        trunk: 1.0,
        flutter: 1.0,
        gust_strength: 0.5,
        gust_length: 12.0,
        gust_speed: 6.0,
    };
    let mut cache = grove::wind::PoseCache::default();
    let mut on = tree.clone();
    tree.wind_into(&mut on, &mut cache, &base, 0.7);
    let mut no_trunk = tree.clone();
    tree.wind_into(
        &mut no_trunk,
        &mut cache,
        &grove::model::Wind { trunk: 0.0, ..base },
        0.7,
    );
    let mut no_flutter = tree.clone();
    tree.wind_into(
        &mut no_flutter,
        &mut cache,
        &grove::model::Wind {
            flutter: 0.0,
            ..base
        },
        0.7,
    );
    let mut still = tree.clone();
    tree.wind_into(
        &mut still,
        &mut cache,
        &grove::model::Wind {
            strength: 0.0,
            ..base
        },
        0.7,
    );

    // A vertex high in the tree moves with the trunk term. Every other term is
    // the same in both poses, so the difference is the trunk dial alone.
    let highest = (0..tree.bark.positions.len())
        .max_by(|a, b| tree.bark.trunk[*a].total_cmp(&tree.bark.trunk[*b]))
        .expect("a trunk vertex");
    assert!(
        tree.bark.trunk[highest] > 0.9,
        "the highest vertex must carry the crown weight"
    );
    let moved = |tree: &grove::mesh::TreeMesh, other: &grove::mesh::TreeMesh| {
        (Vec3::from_array(tree.bark.positions[highest])
            - Vec3::from_array(other.bark.positions[highest]))
        .length()
    };
    assert!(
        moved(&on, &no_trunk) > 1e-3,
        "the trunk dial did not change the crown"
    );
    assert_eq!(
        on.bark.positions, no_flutter.bark.positions,
        "the flutter dial moved the bark"
    );
    assert_ne!(
        on.leaves.positions, no_flutter.leaves.positions,
        "the flutter dial did not move the leaf cards"
    );
    assert_eq!(
        still.bark.positions, tree.bark.positions,
        "wind off must give the still tree"
    );
}

/// A version this build does not know must be refused.
#[test]
fn sample_file_rejects_an_unknown_version() {
    let text = r#"{"version": 99, "samples": []}"#;
    assert!(wind_samples::from_json(text).is_err());
}

/// The instanced GPU shader must place every vertex of the single tree where
/// the CPU reference pose in `wind.rs` puts it, within a tenth of a millimetre.
#[test]
fn single_tree_gpu_wind_matches_cpu_pose_within_a_tenth_of_a_millimetre() {
    let Ok(rs) = grove::gpu::headless_render_state() else {
        return;
    };
    let params = grove::model::TreeParams::default();
    let tree = grove::generator::generate(&params);
    let wind = grove::model::Wind {
        strength: 0.9,
        speed: 1.2,
        direction_degrees: 35.0,
        gust_amount: 0.6,
        gust_scale: 1.1,
        trunk: 1.0,
        flutter: 1.4,
        gust_strength: 0.8,
        gust_length: 9.0,
        gust_speed: 4.5,
    };
    let mut renderer = grove::renderer::SceneRenderer::new(&rs.device, &rs.queue);
    renderer.upload_single_tree(
        &rs.device,
        &rs.queue,
        &tree,
        &grove::mesh::TreeMesh::default(),
        &Materials::default(),
        params.seed,
    );
    assert_eq!(
        grove::tree::forest::INSTANCE_BYTES,
        std::mem::size_of::<grove::renderer::GpuInstance>(),
        "the instanced shader stride must match the welded GpuInstance"
    );

    for time in [0.37f32, 1.93, 4.61] {
        renderer.set_forest_wind(&rs.queue, &wind, time);
        let gpu = renderer
            .debug_world_positions(&rs.device, &rs.queue, 0)
            .expect("read the GPU world positions");
        assert_eq!(gpu.len(), 2, "bark with merged roots, then leaves");

        let mut cpu = tree.clone();
        wind::apply_place(
            &mut cpu,
            &wind,
            time,
            wind::WindPlace::from_seed(params.seed),
        );
        let mut expected_bark: Vec<Vec3> = cpu
            .bark
            .positions
            .iter()
            .chain(&cpu.roots.positions)
            .map(|p| Vec3::from_array(*p))
            .collect();
        assert_eq!(
            gpu[0].len(),
            expected_bark.len(),
            "the GPU bark mesh is bark with the roots merged in"
        );
        let mut worst = 0.0f32;
        for (index, got) in gpu[0].iter().enumerate() {
            let distance = (Vec3::from_array(*got) - expected_bark[index]).length();
            worst = worst.max(distance);
        }
        assert!(
            worst < 1e-4,
            "bark vertex moved {worst} m from the CPU pose at {time} s (limit 0.1 mm)"
        );
        expected_bark.clear();

        assert_eq!(
            gpu[1].len(),
            cpu.leaves.positions.len(),
            "one GPU leaf vertex per CPU leaf vertex"
        );
        let mut worst = 0.0f32;
        for (index, got) in gpu[1].iter().enumerate() {
            let distance =
                (Vec3::from_array(*got) - Vec3::from_array(cpu.leaves.positions[index])).length();
            worst = worst.max(distance);
        }
        assert!(
            worst < 1e-4,
            "leaf vertex moved {worst} m from the CPU pose at {time} s (limit 0.1 mm)"
        );
    }

    // The test must compare a moving pose, not a resting tree.
    let mut posed = tree.clone();
    wind::apply_place(
        &mut posed,
        &wind,
        1.93,
        wind::WindPlace::from_seed(params.seed),
    );
    let moved = posed
        .leaves
        .positions
        .iter()
        .zip(&tree.leaves.positions)
        .map(|(a, b)| Vec3::from_array(*a).distance(Vec3::from_array(*b)))
        .fold(0.0f32, f32::max);
    assert!(
        moved > 0.01,
        "wind must actually move the leaves, moved {moved} m"
    );
}

/// The instanced forest viewport keeps per-tree shape variation in its
/// instance data, so two trees of one group at rest look different while the
/// group still costs one draw call per material part.
#[test]
fn instanced_forest_bakes_per_tree_shape_variation_into_instances() {
    let Ok(rs) = grove::gpu::headless_render_state() else {
        return;
    };
    let params = grove::model::TreeParams {
        branch_count: 2,
        children_per_split: 2,
        levels: 1,
        leaf_density: 0.12,
        radial_segments: 3,
        segments_per_branch: 2,
        ..Default::default()
    };
    let tree = grove::generator::generate(&params);
    let instance = |index: u32, seed_offset: u64| grove::tree::forest::TreeInstance {
        index,
        position: [0.0, 0.0],
        ground_height: 0.0,
        rotation_degrees: 0.0,
        scale: 1.0,
        seed_offset,
        species: 0,
        tint: [1.0; 3],
        tilt_degrees: [0.0; 2],
        shade: 0.0,
        survival: 1.0,
        competition_speed: 1.0,
        soil_height: 1.0,
        soil_leaf: 1.0,
        age: None,
    };
    let group = grove::renderer::ForestGroup {
        name: "variation test".to_owned(),
        bark: tree.bark.clone(),
        leaves: tree.leaves.clone(),
        cards: Default::default(),
        materials: Materials::default(),
        card_texture: None,
        instances: vec![instance(0, 11), instance(1, 12)],
        fades: vec![1.0, 1.0],
    };
    let mut renderer = grove::renderer::SceneRenderer::new(&rs.device, &rs.queue);
    renderer.upload_forest(&rs.device, &rs.queue, &[group]);
    let still = grove::model::Wind {
        strength: 0.0,
        ..Default::default()
    };
    renderer.set_forest_wind(&rs.queue, &still, 0.0);

    let first = renderer
        .debug_world_positions(&rs.device, &rs.queue, 0)
        .expect("read instance 0");
    let second = renderer
        .debug_world_positions(&rs.device, &rs.queue, 1)
        .expect("read instance 1");
    assert_eq!(first.len(), 2, "bark and leaves");
    assert_eq!(first[0].len(), tree.bark.positions.len());
    let highest = |points: &[[f32; 3]]| points.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    let tall = highest(&first[0]);
    let other = highest(&second[0]);
    assert!(
        (tall - other).abs() > 0.02,
        "two trees of one group must differ in height, got {tall} and {other}"
    );
    let mut widest = 0.0f32;
    for (a, b) in first[0].iter().zip(&second[0]) {
        widest = widest.max(Vec3::from_array(*a).distance(Vec3::from_array(*b)));
    }
    assert!(
        widest > 0.05,
        "the shape variation must move vertices, widest {widest} m"
    );
    // The shared mesh itself was not deformed when it was uploaded: the
    // variation lives in the instance data, so the draw call count stays low.
    let mut rest_delta = 0.0f32;
    for (a, b) in first[0].iter().zip(&tree.bark.positions) {
        rest_delta = rest_delta.max(Vec3::from_array(*a).distance(Vec3::from_array(*b)));
    }
    assert!(
        rest_delta > 0.02,
        "instance 0 must also be shaped, not the raw shared mesh (delta {rest_delta})"
    );
}
