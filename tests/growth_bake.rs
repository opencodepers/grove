//! The glTF growth bake: bones scale from seedling to full size along the
//! branch order, leaf-bearing bones open after their branch, the seed shifts
//! the timing, and the growth clip can sit beside the wind clip on one skin.
//! Covers the library API, the CLI and MCP.

use grove::export::gltf::{export_gltf, export_gltf_with_animations};
use grove::export::growth_bake::{ANIMATION_NAME, GrowthBake, MAX_SECONDS, MIN_SECONDS, bake_clip};
use grove::export::wind_bake::WindBake;
use grove::generator::generate;
use grove::model::{Materials, TreeParams, Wind};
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
    }
    .clamped();
    assert_eq!(shortest.seconds, MIN_SECONDS);
    let longest = GrowthBake {
        enabled: true,
        seconds: 99.0,
    }
    .clamped();
    assert_eq!(longest.seconds, MAX_SECONDS);
    let nan = GrowthBake {
        enabled: true,
        seconds: f32::NAN,
    }
    .clamped();
    assert!(nan.seconds > MIN_SECONDS && nan.seconds < MAX_SECONDS);
    let short_clip = bake_clip(
        &tree,
        1,
        &GrowthBake {
            enabled: true,
            seconds: 0.5,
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
fn cli_bakes_growth_and_rejects_non_gltf_or_forest_exports() {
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

    // The bake needs the single tree export, not the forest.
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
        !output.status.success(),
        "growth bake must reject the forest export"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("single tree"),
        "the error must name the single tree export, got: {stderr}"
    );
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
