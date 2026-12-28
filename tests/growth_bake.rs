//! The glTF growth bake: bones scale from seedling to full size along the
//! branch order, leaf-bearing bones open after their branch, the seed shifts
//! the timing, and the growth clip can sit beside the wind clip on one skin.
//! Covers the library API, the CLI and MCP.

use grove::export::gltf::{
    export_gltf, export_gltf_with_animations, export_gltf_with_animations_and_age,
};
use grove::export::growth_bake::{
    ANIMATION_NAME, GrowthAge, GrowthBake, MAX_SECONDS, MIN_SECONDS, bake_clip, bake_clip_with_age,
};
use grove::export::wind_bake::WindBake;
use grove::generator::generate;
use grove::model::{Materials, TreeParams, Wind};
use grove::tree::growth::age_progress;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

fn read_f32(accessor: &gltf::Accessor, buffers: &[gltf::buffer::Data]) -> Vec<f32> {
    let view = accessor.view().expect("an accessor with a buffer view");
    let buffer = &buffers[view.buffer().index()].0;
    let components = match accessor.dimensions() {
        gltf::accessor::Dimensions::Scalar => 1,
        gltf::accessor::Dimensions::Vec2 => 2,
        gltf::accessor::Dimensions::Vec3 => 3,
        gltf::accessor::Dimensions::Vec4 => 4,
        _ => panic!("unexpected accessor dimensions"),
    };
    assert_eq!(accessor.data_type(), gltf::accessor::DataType::F32);
    let start = view.offset() + accessor.offset();
    let count = accessor.count() * components;
    let bytes = &buffer[start..start + count * 4];
    bytes
        .chunks_exact(4)
        .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect()
}

/// First key index where a bone reaches half its size.
fn half_time(keys: &[[f32; 3]], times: &[f32]) -> f32 {
    keys.iter()
        .position(|scale| scale[0] >= 0.5)
        .map(|index| times[index])
        .expect("every bone must reach half size")
}

#[test]
fn growth_default_is_off_and_static_export_is_unchanged() {
    let bake = GrowthBake::default();
    assert!(!bake.enabled, "the growth bake is off by default");
    let dir = tempfile::tempdir().expect("temp dir");
    let tree = generate(&TreeParams::default());
    let static_path = dir.path().join("static.glb");
    let off_path = dir.path().join("off.glb");
    export_gltf(&static_path, &tree, &Materials::default()).expect("static glb");
    export_gltf_with_animations(
        &off_path,
        &tree,
        &Materials::default(),
        &Wind::default(),
        &WindBake::default(),
        7,
        &bake,
    )
    .expect("off glb");
    assert_eq!(
        std::fs::read(&static_path).expect("read static"),
        std::fs::read(&off_path).expect("read off"),
        "with both bakes off the export must be the static glb byte for byte"
    );
    let (document, _buffers, _images) = gltf::import(&off_path).expect("load off glb");
    assert_eq!(document.animations().count(), 0);
    assert_eq!(document.skins().count(), 0);
}

#[test]
fn growth_clip_grows_trunk_first_and_every_bone_reaches_full_size() {
    let tree = generate(&TreeParams::default());
    let bones = &tree.skeleton.bones;
    assert!(bones.len() > 8, "the oak must have a bone chain");
    let bake = GrowthBake {
        enabled: true,
        seconds: 3.0,
        years_per_second: None,
    };
    let clip = bake_clip(&tree, 11, &bake).expect("bake growth");
    assert_eq!(clip.times.len(), 91, "3 s at 30 fps plus the final key");
    assert_eq!(clip.times.first().copied(), Some(0.0));
    assert!((clip.times.last().copied().unwrap() - 3.0).abs() < 1e-5);
    assert_eq!(clip.scales.len(), bones.len());
    for (bone, keys) in clip.scales.iter().enumerate() {
        assert_eq!(keys.len(), clip.times.len());
        for scale in keys {
            assert!(scale.iter().all(|value| value.is_finite() && *value > 0.0));
            assert!(
                (scale[0] - scale[1]).abs() < 1e-6 && (scale[0] - scale[2]).abs() < 1e-6,
                "bone {bone} must scale evenly on every axis"
            );
        }
        let first = keys.first().copied().unwrap();
        assert!(
            first[0] <= 0.05,
            "bone {bone} starts as a seedling, got {}",
            first[0]
        );
        let last = keys.last().copied().unwrap();
        assert_eq!(last, [1.0, 1.0, 1.0], "bone {bone} ends at full size");
        for pair in keys.windows(2) {
            assert!(
                pair[1][0] >= pair[0][0] - 1e-5,
                "bone {bone} must not shrink: {} then {}",
                pair[0][0],
                pair[1][0]
            );
        }
    }

    // Branch order: the trunk bone (no parent) reaches half size before the
    // deepest branches.
    let depths: Vec<usize> = (0..bones.len())
        .map(|index| {
            let mut depth = 0;
            let mut parent = bones[index].parent;
            while let Some(up) = parent {
                depth += 1;
                parent = bones[up].parent;
            }
            depth
        })
        .collect();
    let max_depth = depths.iter().copied().max().unwrap();
    assert!(max_depth >= 1, "the oak must have branches");
    let trunk = bones
        .iter()
        .position(|bone| bone.parent.is_none())
        .expect("a trunk bone");
    let trunk_half = half_time(&clip.scales[trunk], &clip.times);
    let deepest: Vec<usize> = (0..bones.len())
        .filter(|index| depths[*index] == max_depth)
        .collect();
    assert!(!deepest.is_empty());
    for index in &deepest {
        let branch_half = half_time(&clip.scales[*index], &clip.times);
        assert!(
            branch_half > trunk_half + 0.2,
            "deepest bone {index} reached half size at {branch_half:.2} s, trunk at {trunk_half:.2} s"
        );
    }

    // Leaf-bearing bones open a little after bare bones of the same depth.
    let mut leaves_per_bone = vec![0usize; bones.len()];
    for &joint in &tree.skeleton.leaves_joints {
        leaves_per_bone[joint as usize] += 1;
    }
    assert!(leaves_per_bone.iter().any(|count| *count > 0));
    let mut leafy_later = 0usize;
    for index in 0..bones.len() {
        if leaves_per_bone[index] == 0 {
            continue;
        }
        let leafy = half_time(&clip.scales[index], &clip.times);
        let bare: Vec<f32> = (0..bones.len())
            .filter(|other| depths[*other] == depths[index] && leaves_per_bone[*other] == 0)
            .map(|other| half_time(&clip.scales[other], &clip.times))
            .collect();
        if !bare.is_empty() {
            let average = bare.iter().sum::<f32>() / bare.len() as f32;
            if leafy >= average {
                leafy_later += 1;
            } else {
                panic!(
                    "leafy bone {index} opened at {leafy:.2} s before the bare average {average:.2} s"
                );
            }
        }
    }
    assert!(
        leafy_later > 0,
        "leaf-bearing bones must open after bare ones"
    );
}

#[test]
fn growth_timing_follows_the_seed_and_clamps_the_clip() {
    let tree = generate(&TreeParams::default());
    let bake = GrowthBake {
        enabled: true,
        seconds: 2.0,
        years_per_second: None,
    };
    let first = bake_clip(&tree, 1, &bake).expect("seed 1");
    let again = bake_clip(&tree, 1, &bake).expect("seed 1 again");
    let second = bake_clip(&tree, 2, &bake).expect("seed 2");
    assert_eq!(first, again, "the same seed must give the same clip");
    assert_ne!(
        first.scales, second.scales,
        "a different seed must shift the growth timing"
    );
    let moved = first
        .scales
        .iter()
        .zip(&second.scales)
        .filter(|(a, b)| {
            a.iter()
                .zip(b.iter())
                .any(|(x, y)| (x[0] - y[0]).abs() > 1e-3)
        })
        .count();
    assert!(
        moved > 2,
        "the seed must shift several bones, moved {moved}"
    );

    let shortest = GrowthBake {
        enabled: true,
        seconds: 0.01,
        years_per_second: None,
    }
    .clamped();
    assert_eq!(shortest.seconds, MIN_SECONDS);
    let longest = GrowthBake {
        enabled: true,
        seconds: 99.0,
        years_per_second: None,
    }
    .clamped();
    assert_eq!(longest.seconds, MAX_SECONDS);
    let nan = GrowthBake {
        enabled: true,
        seconds: f32::NAN,
        years_per_second: None,
    }
    .clamped();
    assert!(nan.seconds > MIN_SECONDS && nan.seconds < MAX_SECONDS);
    let short_clip = bake_clip(
        &tree,
        1,
        &GrowthBake {
            enabled: true,
            seconds: 0.5,
            years_per_second: None,
        },
    )
    .expect("short clip");
    assert_eq!(
        short_clip.times.len(),
        16,
        "0.5 s at 30 fps plus the final key"
    );
    assert!((short_clip.times.last().copied().unwrap() - 0.5).abs() < 1e-5);
}

#[test]
fn glb_carries_the_growth_clip_with_scale_channels() {
    let dir = tempfile::tempdir().expect("temp dir");
    let tree = generate(&TreeParams::default());
    let path = dir.path().join("growth.glb");
    export_gltf_with_animations(
        &path,
        &tree,
        &Materials::default(),
        &Wind::default(),
        &WindBake::default(),
        5,
        &GrowthBake {
            enabled: true,
            seconds: 2.0,
            years_per_second: None,
        },
    )
    .expect("export growth glb");
    let (document, buffers, _images) = gltf::import(&path).expect("load growth glb");
    let bones = tree.skeleton.bones.len();
    let skins: Vec<_> = document.skins().collect();
    assert_eq!(skins.len(), 1, "one skin on the growth export");
    let joints: Vec<usize> = skins[0].joints().map(|node| node.index()).collect();
    assert_eq!(joints.len(), bones);
    for node in document.nodes().filter(|node| node.mesh().is_some()) {
        assert_eq!(node.skin().map(|skin| skin.index()), Some(0));
    }
    let animations: Vec<_> = document.animations().collect();
    assert_eq!(animations.len(), 1, "one growth animation");
    let animation = &animations[0];
    assert_eq!(animation.name(), Some(ANIMATION_NAME));
    assert_eq!(ANIMATION_NAME, "growth");
    let mut targets = BTreeSet::new();
    for channel in animation.channels() {
        let target = channel.target();
        assert_eq!(
            target.property(),
            gltf::animation::Property::Scale,
            "only scale channels are written"
        );
        let node = target.node().index();
        assert!(joints.contains(&node), "target {node} must be a joint");
        targets.insert(node);
        let sampler = channel.sampler();
        assert_eq!(
            sampler.interpolation(),
            gltf::animation::Interpolation::Linear
        );
        let times = read_f32(&sampler.input(), &buffers);
        assert_eq!(times.len(), 61, "2 s at 30 fps plus the final key");
        assert_eq!(times.first().copied(), Some(0.0));
        assert_eq!(times.last().copied(), Some(2.0));
        let values = read_f32(&sampler.output(), &buffers);
        assert_eq!(values.len(), 61 * 3);
        let first = &values[..3];
        let last = &values[60 * 3..];
        assert!(
            first.iter().all(|value| *value <= 0.05),
            "first key must be a seedling, got {first:?}"
        );
        assert_eq!(last, &[1.0, 1.0, 1.0], "last key must be full size");
    }
    assert_eq!(targets.len(), bones, "every bone has a scale channel");
}

#[test]
fn wind_and_growth_clips_share_one_glb_skin() {
    let dir = tempfile::tempdir().expect("temp dir");
    let tree = generate(&TreeParams::default());
    let path = dir.path().join("both.glb");
    export_gltf_with_animations(
        &path,
        &tree,
        &Materials::default(),
        &Wind::default(),
        &WindBake {
            enabled: true,
            seconds: 2.0,
            fps: 12,
        },
        5,
        &GrowthBake {
            enabled: true,
            seconds: 1.5,
            years_per_second: None,
        },
    )
    .expect("export both clips");
    let (document, buffers, _images) = gltf::import(&path).expect("load both glb");
    assert_eq!(document.skins().count(), 1, "both clips share one skin");
    let animations: Vec<_> = document.animations().collect();
    assert_eq!(animations.len(), 2, "wind and growth in the same glb");
    let wind = animations
        .iter()
        .find(|clip| clip.name() == Some("wind"))
        .expect("a wind clip");
    let growth = animations
        .iter()
        .find(|clip| clip.name() == Some(ANIMATION_NAME))
        .expect("a growth clip");
    let wind_targets: BTreeSet<usize> = wind
        .channels()
        .map(|channel| channel.target().node().index())
        .collect();
    let growth_targets: BTreeSet<usize> = growth
        .channels()
        .map(|channel| channel.target().node().index())
        .collect();
    assert_eq!(
        wind_targets, growth_targets,
        "both clips target the same joints"
    );
    for channel in wind.channels() {
        assert_eq!(
            channel.target().property(),
            gltf::animation::Property::Rotation
        );
        let times = read_f32(&channel.sampler().input(), &buffers);
        assert_eq!(times.len(), 25, "2 s at 12 fps plus the loop key");
    }
    for channel in growth.channels() {
        assert_eq!(
            channel.target().property(),
            gltf::animation::Property::Scale
        );
        let times = read_f32(&channel.sampler().input(), &buffers);
        assert_eq!(times.len(), 46, "1.5 s at 30 fps plus the final key");
        assert_eq!(times.last().copied(), Some(1.5));
    }
}

fn animation_names(path: &Path) -> Vec<String> {
    let (document, _buffers, _images) = gltf::import(path).expect("load glb");
    document
        .animations()
        .map(|clip| clip.name().unwrap_or("").to_owned())
        .collect()
}

#[test]
fn cli_bakes_growth_and_rejects_non_gltf_exports() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene = dir.path().join("oak.json");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(["new", "--preset", "oak", "--seed", "7", "--out"])
        .arg(&scene)
        .output()
        .expect("run grove new");
    assert!(output.status.success(), "grove new failed");

    let glb = dir.path().join("oak_growth.glb");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("export")
        .arg(&scene)
        .args([
            "--format",
            "glb",
            "--out",
            "oak_growth.glb",
            "--growth-bake",
            "on",
            "--growth-seconds",
            "1.5",
        ])
        .current_dir(dir.path())
        .output()
        .expect("run grove export");
    assert!(
        output.status.success(),
        "grove export --growth-bake failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (document, buffers, _images) = gltf::import(&glb).expect("load growth glb");
    let animation = document.animations().next().expect("a growth animation");
    assert_eq!(animation.name(), Some(ANIMATION_NAME));
    let sampler = animation.channels().next().expect("a channel").sampler();
    let times = read_f32(&sampler.input(), &buffers);
    assert_eq!(times.len(), 46, "1.5 s at 30 fps plus the final key");
    assert_eq!(times.last().copied(), Some(1.5));

    // Both bakes at once, with the seconds clamped to 0.5.
    let both = dir.path().join("oak_both.glb");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("export")
        .arg(&scene)
        .args([
            "--format",
            "glb",
            "--out",
            "oak_both.glb",
            "--wind-bake",
            "on",
            "--wind-seconds",
            "1",
            "--growth-bake",
            "on",
            "--growth-seconds",
            "0.1",
        ])
        .current_dir(dir.path())
        .output()
        .expect("run grove export both");
    assert!(
        output.status.success(),
        "grove export with both bakes failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut names = animation_names(&both);
    names.sort();
    assert_eq!(names, vec!["growth".to_owned(), "wind".to_owned()]);
    let (document, buffers, _images) = gltf::import(&both).expect("load both glb");
    let growth = document
        .animations()
        .find(|clip| clip.name() == Some(ANIMATION_NAME))
        .expect("growth clip");
    let times = read_f32(
        &growth
            .channels()
            .next()
            .expect("a channel")
            .sampler()
            .input(),
        &buffers,
    );
    assert_eq!(
        times.len(),
        16,
        "0.1 s clamps to 0.5 s: 15 frames plus the key"
    );
    assert_eq!(times.last().copied(), Some(0.5));

    // The bake needs a glTF format.
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("export")
        .arg(&scene)
        .args(["--format", "obj", "--out", "oak.obj", "--growth-bake", "on"])
        .current_dir(dir.path())
        .output()
        .expect("run grove export obj");
    assert!(
        !output.status.success(),
        "growth bake must reject OBJ export"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("glTF"),
        "the error must name glTF, got: {stderr}"
    );

    // The forest glTF bakes the growth clip too: three trees, three skins and
    // one growth clip that scales every joint of every tree.
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("export")
        .arg(&scene)
        .args([
            "--format",
            "glb",
            "--out",
            "forest.glb",
            "--forest",
            "--forest-count",
            "3",
            "--growth-bake",
            "on",
        ])
        .current_dir(dir.path())
        .output()
        .expect("run grove export forest");
    assert!(
        output.status.success(),
        "forest growth bake must work: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let forest_path = dir.path().join("forest.glb");
    let (document, buffers, _images) = gltf::import(&forest_path).expect("load forest glb");
    let growth = document
        .animations()
        .find(|clip| clip.name() == Some(ANIMATION_NAME))
        .expect("forest growth clip");
    let skinned: Vec<_> = document
        .nodes()
        .filter(|node| node.skin().is_some())
        .collect();
    assert_eq!(skinned.len(), 3, "every forest tree node has its own skin");
    let joint_count: usize = document.skins().map(|skin| skin.joints().count()).sum();
    assert!(joint_count > 0, "the forest skins have joints");
    assert_eq!(
        growth.channels().count(),
        joint_count,
        "one scale channel for every joint of every tree"
    );
    for channel in growth.channels() {
        assert_eq!(
            channel.target().property(),
            gltf::animation::Property::Scale
        );
        let sampler = channel.sampler();
        let scales = read_f32(&sampler.output(), &buffers);
        assert!(
            scales[0] < 0.5,
            "each tree starts as a seedling: {}",
            scales[0]
        );
        assert_eq!(scales[scales.len() - 1], 1.0, "each tree ends at full size");
    }
    for node in &skinned {
        assert!(
            node.children().count() > 0,
            "each skinned tree node carries its joint set"
        );
    }
}

#[test]
fn forest_growth_bake_bakes_each_tree_along_its_own_age() {
    use grove::export::forest::{
        build_forest_gltf_shared_with_ground_and_growth, build_forest_gltf_with_ground_and_growth,
    };
    use grove::tree::forest::{ForestParams, ForestScene, ForestVariation};
    let params = TreeParams {
        branch_count: 4,
        children_per_split: 2,
        levels: 2,
        leaf_density: 0.4,
        radial_segments: 4,
        segments_per_branch: 2,
        ..TreeParams::default()
    };
    let materials = Materials::default();
    let forest = ForestParams {
        count: 4,
        width: 16.0,
        depth: 16.0,
        seed: 21,
        spacing: 0.0,
        lifespan: 200.0,
        growth_rate: 1.0,
        age: None,
        age_spread: Some([20.0, 180.0]),
        stage_spread: 0.0,
        ..ForestParams::default()
    };
    let built = ForestScene::build_export_at_with_variation_and_materials(
        &params,
        &materials,
        &forest,
        &ForestVariation::default(),
        1.0,
        0,
    );
    assert_eq!(built.trees.len(), 4);
    let ages: Vec<f32> = built
        .trees
        .iter()
        .map(|tree| tree.age.expect("an age per tree"))
        .collect();
    assert!(
        ages.iter().any(|age| *age < 80.0) && ages.iter().any(|age| *age > 120.0),
        "the stand mixes young and old trees: {ages:?}"
    );
    let total_bones: usize = built
        .trees
        .iter()
        .map(|tree| tree.mesh.skeleton.bones.len())
        .sum();
    let bake = GrowthBake {
        enabled: true,
        seconds: 2.0,
        years_per_second: None,
    };
    let age = GrowthAge {
        lifespan: 200.0,
        growth_rate: 1.0,
        end_age: None,
        years_per_second: None,
    };
    let growth = Some((&bake, &age, params.seed));
    for shared in [false, true] {
        let (document, bin) = if shared {
            build_forest_gltf_shared_with_ground_and_growth(&built.trees, &materials, None, growth)
                .expect("shared forest glb")
        } else {
            build_forest_gltf_with_ground_and_growth(&built.trees, &materials, None, growth)
                .expect("forest glb")
        };
        if shared {
            assert_eq!(
                document["meshes"].as_array().expect("meshes").len(),
                1,
                "the shared route still writes one mesh"
            );
        }
        let skins = document["skins"].as_array().expect("skins");
        assert_eq!(skins.len(), 4, "one skin per tree (shared: {shared})");
        let nodes = document["nodes"].as_array().expect("nodes");
        let animations = document["animations"].as_array().expect("animations");
        assert_eq!(animations.len(), 1, "one growth clip");
        let clip = &animations[0];
        assert_eq!(clip["name"], ANIMATION_NAME);
        let channels = clip["channels"].as_array().expect("channels");
        assert_eq!(
            channels.len(),
            total_bones,
            "one scale channel per bone of every tree (shared: {shared})"
        );
        for channel in channels {
            assert_eq!(channel["target"]["path"], "scale");
            let node = channel["target"]["node"].as_u64().expect("node index") as usize;
            assert!(node < nodes.len());
        }
        // Every tree node carries its own skin and a joint child.
        let tree_nodes: Vec<&Value> = nodes
            .iter()
            .filter(|node| node.get("skin").is_some())
            .collect();
        assert_eq!(tree_nodes.len(), 4);
        for node in tree_nodes {
            let children = node["children"].as_array().expect("joint children");
            assert_eq!(children.len(), 1, "the root joint hangs under the tree");
        }
        // The clip readout carries each tree's own end age.
        let readouts = clip["extras"]["grove"]["growth"]["trees"]
            .as_array()
            .expect("per-tree readouts");
        assert_eq!(readouts.len(), 4);
        for (readout, tree_age) in readouts.iter().zip(&ages) {
            let end = readout["end_year"].as_f64().expect("end year") as f32;
            assert!(
                (end - *tree_age).abs() < 1e-2,
                "each tree clip ends at its own age: {end} vs {tree_age}"
            );
            assert_eq!(readout["lifespan"].as_f64(), Some(200.0));
        }
        // The buffer is self-consistent: every view is inside it.
        let byte_length = document["buffers"][0]["byteLength"]
            .as_u64()
            .expect("length") as usize;
        assert_eq!(byte_length, bin.len());
    }
    // Static forest export is unchanged: no skins and no animations.
    let (document, _bin) =
        grove::export::forest::build_forest_gltf_with_ground(&built.trees, &materials, None)
            .expect("static forest glb");
    assert!(document.get("skins").is_none());
    assert!(document.get("animations").is_none());
}

struct McpClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl McpClient {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_grove"))
            .arg("--mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("start grove --mcp");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = BufReader::new(child.stdout.take().expect("stdout"));
        Self {
            child,
            stdin,
            stdout,
        }
    }

    fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
        let line = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        }))
        .expect("json");
        writeln!(self.stdin, "{line}").expect("write request");
        self.stdin.flush().expect("flush");
        let mut reply = String::new();
        self.stdout.read_line(&mut reply).expect("read response");
        serde_json::from_str(&reply).expect("response json")
    }

    fn call_tool(&mut self, id: u64, name: &str, arguments: Value) -> Value {
        self.request(
            id,
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )["result"]
            .clone()
    }
}

impl Drop for McpClient {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn mcp_bakes_growth_and_wind_together_and_advertises_both() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene = dir.path().join("oak.json");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(["new", "--preset", "oak", "--seed", "3", "--out"])
        .arg(&scene)
        .output()
        .expect("run grove new");
    assert!(output.status.success(), "grove new failed");

    let mut client = McpClient::start();
    let list = client.request(1, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("tools list");
    let export = tools
        .iter()
        .find(|tool| tool["name"] == "export")
        .expect("export tool");
    let properties = &export["inputSchema"]["properties"];
    for field in [
        "wind_bake",
        "wind_seconds",
        "wind_fps",
        "growth_bake",
        "growth_seconds",
    ] {
        assert!(
            properties.get(field).is_some(),
            "the export tool schema must list {field}"
        );
    }

    let glb = dir.path().join("mcp_both.glb");
    let result = client.call_tool(
        2,
        "export",
        json!({
            "format": "glb",
            "out": glb.to_str().expect("path"),
            "path": scene.to_str().expect("path"),
            "wind_bake": true,
            "wind_seconds": 2,
            "wind_fps": 10,
            "growth_bake": "on",
            "growth_seconds": 1.0,
        }),
    );
    assert_eq!(result["isError"], false, "MCP export failed: {result}");
    let mut names = animation_names(&glb);
    names.sort();
    assert_eq!(names, vec!["growth".to_owned(), "wind".to_owned()]);
    let (document, buffers, _images) = gltf::import(&glb).expect("load mcp glb");
    let growth = document
        .animations()
        .find(|clip| clip.name() == Some(ANIMATION_NAME))
        .expect("growth clip");
    let times = read_f32(
        &growth
            .channels()
            .next()
            .expect("a channel")
            .sampler()
            .input(),
        &buffers,
    );
    assert_eq!(times.len(), 31, "1 s at 30 fps plus the final key");
    assert_eq!(times.last().copied(), Some(1.0));
    let wind = document
        .animations()
        .find(|clip| clip.name() == Some("wind"))
        .expect("wind clip");
    let times = read_f32(
        &wind.channels().next().expect("a channel").sampler().input(),
        &buffers,
    );
    assert_eq!(times.len(), 21, "2 s at 10 fps plus the loop key");

    // Growth bake alone through MCP, and off leaves the static export.
    let growth_only = dir.path().join("mcp_growth.glb");
    let result = client.call_tool(
        3,
        "export",
        json!({
            "format": "glb",
            "out": growth_only.to_str().expect("path"),
            "path": scene.to_str().expect("path"),
            "growth_bake": true,
        }),
    );
    assert_eq!(
        result["isError"], false,
        "MCP growth export failed: {result}"
    );
    assert_eq!(animation_names(&growth_only), vec!["growth".to_owned()]);
}

/// The JSON chunk of a `.glb` file.
fn glb_json(path: &Path) -> Value {
    let bytes = std::fs::read(path).expect("glb bytes");
    assert_eq!(&bytes[..4], b"glTF", "a glb starts with the glTF magic");
    let len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
    serde_json::from_slice(&bytes[20..20 + len]).expect("glb json")
}

#[test]
fn growth_bake_follows_the_age_curve_and_writes_the_year_readout() {
    let tree = generate(&TreeParams::default());
    // Default: the whole life 0 to 400 years over a 4 second clip.
    let bake = GrowthBake {
        enabled: true,
        seconds: 4.0,
        years_per_second: None,
    };
    let default_clip =
        bake_clip_with_age(&tree, 3, &bake, &GrowthAge::default()).expect("whole life clip");
    assert_eq!(default_clip.times.len(), 121);
    assert_eq!(default_clip.years.len(), 121);
    assert_eq!(default_clip.years.first().copied(), Some(0.0));
    assert!(
        (default_clip.years.last().copied().unwrap() - 400.0).abs() < 1e-3,
        "the clip ends at the lifespan"
    );
    assert!((default_clip.end_age - 400.0).abs() < 1e-3);
    assert!(
        (default_clip.years_per_second - 100.0).abs() < 1e-3,
        "400 years over 4 seconds is 100 years per second"
    );
    let plain = bake_clip(&tree, 3, &bake).expect("plain clip");
    assert_eq!(plain, default_clip, "bake_clip is the whole-life clip");
    assert_eq!(plain.times.len(), 121);

    // A fixed pace: 50 years per second, so a 2 second clip reaches 100 years.
    let pace = 50.0;
    let paced_bake = GrowthBake {
        enabled: true,
        seconds: 2.0,
        years_per_second: Some(pace),
    };
    let young_age = GrowthAge {
        lifespan: 400.0,
        growth_rate: 1.0,
        end_age: Some(150.0),
        years_per_second: Some(pace),
    };
    let young = bake_clip_with_age(&tree, 3, &paced_bake, &young_age).expect("paced clip");
    assert_eq!(young.times.len(), 61);
    assert!(
        (young.years[30] - 50.0).abs() < 1e-3,
        "one second is 50 years, got {}",
        young.years[30]
    );
    assert!(
        (young.years[60] - 100.0).abs() < 1e-3,
        "two seconds stop at 100 years, got {}",
        young.years[60]
    );
    assert!((young.end_age - 100.0).abs() < 1e-3);
    assert!((young.years_per_second - 50.0).abs() < 1e-3);
    // A clip that stops at age 100 does not show a full-grown tree yet.
    assert!(
        young
            .scales
            .iter()
            .any(|keys| keys.last().expect("last key")[0] < 0.99),
        "the clip ends at the age it reaches, not at full size"
    );
    // The same reach as a clip that ends at 100 years with no fixed pace.
    let same = bake_clip_with_age(
        &tree,
        3,
        &GrowthBake {
            enabled: true,
            seconds: 2.0,
            years_per_second: None,
        },
        &GrowthAge {
            lifespan: 400.0,
            growth_rate: 1.0,
            end_age: Some(100.0),
            years_per_second: None,
        },
    )
    .expect("same reach clip");
    assert_eq!(same.years, young.years, "the same years at every key");
    assert_eq!(same.scales, young.scales, "the same curve, the same scales");

    // The clip follows the age curve, not raw clip time. A 2 s clip that ends
    // at 50 years is at age 25 after 1 s: age 25 of 400 on the curve is 0.0625.
    let slow_age = GrowthAge {
        lifespan: 400.0,
        growth_rate: 1.0,
        end_age: Some(50.0),
        years_per_second: None,
    };
    let slow_bake = GrowthBake {
        enabled: true,
        seconds: 2.0,
        years_per_second: None,
    };
    let curve_clip = bake_clip_with_age(&tree, 3, &slow_bake, &slow_age).expect("curve clip");
    let mid = curve_clip
        .times
        .iter()
        .position(|time| (*time - 1.0).abs() < 1e-4)
        .expect("a key at 1 s");
    assert!((curve_clip.years[mid] - 25.0).abs() < 1e-3);
    let curve_mid = age_progress(curve_clip.years[mid], 400.0, 1.0);
    assert!(
        (curve_mid - 0.0625).abs() < 1e-4,
        "age 25 of 400 on the curve is 0.0625, got {curve_mid}"
    );
    // A slower curve (rate 0.2) puts age 25 at progress 0.0128, below every
    // bone's birth, so every bone is still at its smallest at half the clip,
    // even though half the clip time has passed.
    let slower_clip = bake_clip_with_age(
        &tree,
        3,
        &slow_bake,
        &GrowthAge {
            growth_rate: 0.2,
            ..slow_age
        },
    )
    .expect("slower curve clip");
    assert_eq!(slower_clip.years, curve_clip.years);
    for (bone, keys) in slower_clip.scales.iter().enumerate() {
        assert!(
            keys[mid][0] <= 0.01,
            "bone {bone} is still a seedling at age 50 on the slow curve, got {}",
            keys[mid][0]
        );
    }
    // A faster curve (rate 4) reaches progress 0.228 at age 25, so bones have
    // started grown at the same age where the slow curve left them seedlings.
    let fast_clip = bake_clip_with_age(
        &tree,
        3,
        &slow_bake,
        &GrowthAge {
            growth_rate: 4.0,
            ..slow_age
        },
    )
    .expect("fast curve clip");
    assert_eq!(fast_clip.years, curve_clip.years, "the same years");
    assert!(
        fast_clip.scales.iter().any(|keys| keys[mid][0] > 0.05),
        "rate 4 has started the earliest bones at age 25"
    );
    let grown = |clip: &grove::export::growth_bake::GrowthClip| {
        clip.scales.iter().filter(|keys| keys[mid][0] > 0.2).count()
    };
    assert!(
        grown(&fast_clip) > grown(&curve_clip),
        "rate 4 grows more bones by age 50 than rate 1: {} vs {}",
        grown(&fast_clip),
        grown(&curve_clip)
    );
    // The whole-life clip ends at full size on every bone, and every clip is
    // monotone: no bone ever shrinks as the years pass.
    for (bone, keys) in default_clip.scales.iter().enumerate() {
        assert_eq!(
            keys.last().copied().expect("last key"),
            [1.0, 1.0, 1.0],
            "default clip bone {bone} ends at full size"
        );
    }
    for (label, clip) in [("curve", &curve_clip), ("fast", &fast_clip)] {
        for (bone, keys) in clip.scales.iter().enumerate() {
            for pair in keys.windows(2) {
                assert!(
                    pair[1][0] >= pair[0][0] - 1e-5,
                    "{label} bone {bone} must not shrink"
                );
            }
        }
    }
    // A clip that ends at age 50 of 400 stops at progress 0.125, part grown.
    assert!(
        curve_clip
            .scales
            .iter()
            .any(|keys| keys.last().expect("last key")[0] < 0.5),
        "the 50 year clip ends with young bones"
    );
}

#[test]
fn glb_growth_clip_writes_the_year_readout_and_cli_mcp_set_the_pace() {
    let dir = tempfile::tempdir().expect("temp dir");
    let tree = generate(&TreeParams::default());
    // Library: a fixed pace of 50 years per second over a 2 second clip.
    let path = dir.path().join("aged.glb");
    let bake = GrowthBake {
        enabled: true,
        seconds: 2.0,
        years_per_second: Some(50.0),
    };
    let age = GrowthAge {
        lifespan: 400.0,
        growth_rate: 1.0,
        end_age: Some(150.0),
        years_per_second: Some(50.0),
    };
    export_gltf_with_animations_and_age(
        &path,
        &tree,
        &Materials::default(),
        &Wind::default(),
        &WindBake::default(),
        5,
        &bake,
        &age,
    )
    .expect("export aged glb");
    let doc = glb_json(&path);
    let growth = doc["animations"]
        .as_array()
        .expect("animations")
        .iter()
        .find(|clip| clip["name"] == "growth")
        .expect("growth clip");
    let meta = &growth["extras"]["grove"]["growth"];
    assert_eq!(meta["lifespan"], json!(400.0));
    assert_eq!(meta["growth_rate"], json!(1.0));
    assert_eq!(meta["start_year"], json!(0.0));
    assert_eq!(meta["end_year"], json!(100.0));
    assert_eq!(meta["years_per_second"], json!(50.0));
    assert_eq!(meta["years"], json!([0.0, 100.0]));
    assert_eq!(
        growth["channels"].as_array().expect("channels").len(),
        tree.skeleton.bones.len(),
        "every bone has a scale channel"
    );
    // Without an age the readout covers the whole life: 0 to 400 years.
    let life_path = dir.path().join("life.glb");
    export_gltf_with_animations_and_age(
        &life_path,
        &tree,
        &Materials::default(),
        &Wind::default(),
        &WindBake::default(),
        5,
        &GrowthBake {
            enabled: true,
            seconds: 4.0,
            years_per_second: None,
        },
        &GrowthAge::default(),
    )
    .expect("export life glb");
    let life = glb_json(&life_path);
    let meta = &life["animations"][0]["extras"]["grove"]["growth"];
    assert_eq!(meta["start_year"], json!(0.0));
    assert_eq!(meta["end_year"], json!(400.0));
    assert_eq!(meta["years_per_second"], json!(100.0));
    assert_eq!(meta["years"], json!([0.0, 400.0]));

    // CLI: --age 150 with --growth-years-per-second 50 over 2 seconds.
    let scene = dir.path().join("aged_scene.json");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(["new", "--preset", "oak", "--age", "150", "--out"])
        .arg(&scene)
        .output()
        .expect("run grove new");
    assert!(output.status.success(), "grove new --age failed");
    let cli_glb = dir.path().join("cli_aged.glb");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("export")
        .arg(&scene)
        .args([
            "--format",
            "glb",
            "--out",
            "cli_aged.glb",
            "--growth-bake",
            "on",
            "--growth-seconds",
            "2",
            "--growth-years-per-second",
            "50",
        ])
        .current_dir(dir.path())
        .output()
        .expect("run grove export aged");
    assert!(
        output.status.success(),
        "grove export --growth-years-per-second failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cli_doc = glb_json(&cli_glb);
    let meta = &cli_doc["animations"][0]["extras"]["grove"]["growth"];
    assert_eq!(meta["lifespan"], json!(400.0));
    assert_eq!(meta["start_year"], json!(0.0));
    assert_eq!(
        meta["end_year"],
        json!(100.0),
        "50 years per second over 2 seconds"
    );
    assert_eq!(meta["years_per_second"], json!(50.0));
    // The default pace spreads the scene age (150 years) over the clip.
    let cli_default = dir.path().join("cli_default.glb");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("export")
        .arg(&scene)
        .args([
            "--format",
            "glb",
            "--out",
            "cli_default.glb",
            "--growth-bake",
            "on",
            "--growth-seconds",
            "2",
        ])
        .current_dir(dir.path())
        .output()
        .expect("run grove export default pace");
    assert!(output.status.success());
    let default_doc = glb_json(&cli_default);
    let meta = &default_doc["animations"][0]["extras"]["grove"]["growth"];
    assert_eq!(
        meta["end_year"],
        json!(150.0),
        "the clip ends at the scene age"
    );
    assert_eq!(meta["years_per_second"], json!(75.0));
    // A zero pace is refused.
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("export")
        .arg(&scene)
        .args([
            "--format",
            "glb",
            "--out",
            "bad.glb",
            "--growth-bake",
            "on",
            "--growth-years-per-second",
            "0",
        ])
        .current_dir(dir.path())
        .output()
        .expect("run grove export bad pace");
    assert!(!output.status.success(), "a zero pace must fail");

    // MCP: schema lists growth_years_per_second and the pace shapes the clip.
    let mut client = McpClient::start();
    let list = client.request(1, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("tools list");
    let export = tools
        .iter()
        .find(|tool| tool["name"] == "export")
        .expect("export tool");
    assert!(
        export["inputSchema"]["properties"]
            .get("growth_years_per_second")
            .is_some(),
        "the export tool schema must list growth_years_per_second"
    );
    let mcp_glb = dir.path().join("mcp_aged.glb");
    let result = client.call_tool(
        2,
        "export",
        json!({
            "format": "glb",
            "out": mcp_glb.to_str().expect("path"),
            "path": scene.to_str().expect("path"),
            "growth_bake": true,
            "growth_seconds": 1.0,
            "growth_years_per_second": 200,
        }),
    );
    assert_eq!(result["isError"], false, "MCP export failed: {result}");
    let mcp_doc = glb_json(&mcp_glb);
    let meta = &mcp_doc["animations"][0]["extras"]["grove"]["growth"];
    assert_eq!(
        meta["end_year"],
        json!(150.0),
        "200 yr/s reaches the 150 year scene age within 1 s"
    );
    assert_eq!(meta["years_per_second"], json!(150.0));
}
