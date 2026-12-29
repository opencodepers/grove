//! The glTF wind bake: skin on every bone, a looping `wind` clip with keys on
//! every bone, rotation-only channels, and an unchanged static export by default.

use grove::export::gltf::{export_gltf, export_gltf_with};
use grove::export::wind_bake::{ANIMATION_NAME, WindBake};
use grove::generator::generate;
use grove::model::{Materials, Wind};
use grove::presets;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

fn read_f32(accessor: &gltf::Accessor, buffers: &[gltf::buffer::Data]) -> Vec<f32> {
    let view = accessor.view().expect("an accessor with a buffer view");
    let buffer = &buffers[view.buffer().index()].0;
    let components = match accessor.dimensions() {
        gltf::accessor::Dimensions::Scalar => 1,
        gltf::accessor::Dimensions::Vec2 => 2,
        gltf::accessor::Dimensions::Vec3 => 3,
        gltf::accessor::Dimensions::Vec4 => 4,
        gltf::accessor::Dimensions::Mat2 => 4,
        gltf::accessor::Dimensions::Mat3 => 9,
        gltf::accessor::Dimensions::Mat4 => 16,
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

fn check_baked(path: &Path, tree: &grove::mesh::TreeMesh, expected_keys: usize) {
    let (document, buffers, _images) = gltf::import(path).expect("load the baked glb");
    let bones = tree.skeleton.bones.len();
    assert!(bones > 8, "the oak must have a bone chain, got {bones}");

    let skins: Vec<_> = document.skins().collect();
    assert_eq!(skins.len(), 1, "one skin on the baked tree");
    let skin = &skins[0];
    let joints: Vec<usize> = skin.joints().map(|node| node.index()).collect();
    assert_eq!(joints.len(), bones, "one joint per bone");
    assert_eq!(
        skin.inverse_bind_matrices()
            .expect("inverse bind matrices")
            .count(),
        bones,
        "one inverse bind matrix per joint"
    );
    for mesh_node in document.nodes().filter(|node| node.mesh().is_some()) {
        assert_eq!(
            mesh_node.skin().map(|skin| skin.index()),
            Some(skin.index()),
            "the bark and leaves nodes must use the skin"
        );
    }
    for mesh in document.meshes() {
        for primitive in mesh.primitives() {
            let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
            let count = reader.read_positions().expect("positions").count();
            let joints_attr = primitive
                .get(&gltf::Semantic::Joints(0))
                .expect("JOINTS_0 attribute");
            let weights_attr = primitive
                .get(&gltf::Semantic::Weights(0))
                .expect("WEIGHTS_0 attribute");
            assert_eq!(joints_attr.count(), count, "one joint index per vertex");
            assert_eq!(weights_attr.count(), count, "one weight per vertex");
            assert!(
                joints_attr.dimensions() == gltf::accessor::Dimensions::Vec4
                    && weights_attr.dimensions() == gltf::accessor::Dimensions::Vec4
            );
            // Vertex data is shared with the mesh, not duplicated per bone:
            // position, normal, four wind UV sets, joints and weights. A
            // tinted leaf or petal primitive adds COLOR_0.
            let attributes = primitive.attributes().count();
            assert!(
                attributes == 9
                    || (attributes == 10 && primitive.get(&gltf::Semantic::Colors(0)).is_some()),
                "expected 9 attributes or 10 with COLOR_0, got {attributes}"
            );
        }
    }

    let animations: Vec<_> = document.animations().collect();
    assert_eq!(animations.len(), 1, "one animation clip");
    let animation = &animations[0];
    assert_eq!(animation.name(), Some(ANIMATION_NAME));
    assert_eq!(ANIMATION_NAME, "wind");

    let mut animated_nodes = BTreeSet::new();
    let mut moved_from_start = false;
    for channel in animation.channels() {
        let target = channel.target();
        assert_eq!(
            target.property(),
            gltf::animation::Property::Rotation,
            "only rotation channels are written"
        );
        let node = target.node().index();
        assert!(
            joints.contains(&node),
            "channel target {node} must be a skin joint"
        );
        animated_nodes.insert(node);
        let sampler = channel.sampler();
        assert_eq!(
            sampler.interpolation(),
            gltf::animation::Interpolation::Linear
        );
        let times = read_f32(&sampler.input(), &buffers);
        assert_eq!(
            times.len(),
            expected_keys,
            "one key per sample plus the loop key"
        );
        assert_eq!(times.first().copied(), Some(0.0));
        assert_eq!(times.last().copied(), Some(4.0));
        for pair in times.windows(2) {
            assert!(pair[1] > pair[0], "key times must increase");
        }
        let values = read_f32(&sampler.output(), &buffers);
        assert_eq!(values.len(), expected_keys * 4);
        let first = &values[..4];
        let last = &values[(expected_keys - 1) * 4..];
        assert_eq!(
            first, last,
            "first and last keys must match for a clean loop"
        );
        let norm =
            (first[0] * first[0] + first[1] * first[1] + first[2] * first[2] + first[3] * first[3])
                .sqrt();
        assert!((norm - 1.0).abs() < 1e-4, "quaternion must be normalized");
        if expected_keys > 4 {
            let quarter = &values[4 * (expected_keys / 4)..4 * (expected_keys / 4) + 4];
            if quarter != first {
                moved_from_start = true;
            }
        }
    }
    assert_eq!(
        animated_nodes.len(),
        bones,
        "every bone must have a rotation channel with keys"
    );
    assert!(
        moved_from_start,
        "the oak wind must move at least one bone away from the start pose"
    );
}

#[test]
fn baked_glb_has_a_looping_wind_clip_on_every_bone() {
    let dir = tempfile::tempdir().expect("temp dir");
    let preset = presets::find_builtin("oak").expect("the oak preset");
    let tree = generate(&preset.params);
    let bake = WindBake {
        enabled: true,
        seconds: 4.0,
        fps: 30,
    };
    let baked_path = dir.path().join("oak_wind.glb");
    export_gltf_with(
        &baked_path,
        &tree,
        &Materials::default(),
        &Wind::default(),
        &bake,
    )
    .expect("export the baked glb");
    check_baked(&baked_path, &tree, bake.key_count());
    assert_eq!(bake.key_count(), 121, "4 s at 30 fps plus the loop key");

    // Bake off: the old static export is byte for byte the same.
    let static_path = dir.path().join("oak_static.glb");
    export_gltf(&static_path, &tree, &Materials::default()).expect("export static glb");
    let off_path = dir.path().join("oak_off.glb");
    export_gltf_with(
        &off_path,
        &tree,
        &Materials::default(),
        &Wind::default(),
        &WindBake::default(),
    )
    .expect("export with bake off");
    assert_eq!(
        fs::read(&static_path).expect("static file"),
        fs::read(&off_path).expect("off file"),
        "the default export must stay static and unchanged"
    );
    let (document, _buffers, _images) = gltf::import(&static_path).expect("load static glb");
    assert_eq!(document.skins().count(), 0);
    assert_eq!(document.animations().count(), 0);

    let static_size = fs::metadata(&static_path).expect("static meta").len();
    let baked_size = fs::metadata(&baked_path).expect("baked meta").len();
    println!(
        "static glb {static_size} bytes, baked glb {baked_size} bytes, {} bones, {} keys",
        tree.skeleton.bones.len(),
        bake.key_count()
    );
    assert!(baked_size > static_size);
}

#[test]
fn cli_bakes_wind_with_on_seconds_and_fps() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene = dir.path().join("oak.json");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(["new", "--preset", "oak", "--seed", "7", "--out"])
        .arg(&scene)
        .output()
        .expect("run grove new");
    assert!(output.status.success(), "grove new failed");

    let glb = dir.path().join("oak_wind.glb");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("export")
        .arg(&scene)
        .args([
            "--format",
            "glb",
            "--out",
            "oak_wind.glb",
            "--wind-bake",
            "on",
            "--wind-seconds",
            "2",
            "--wind-fps",
            "10",
        ])
        .current_dir(dir.path())
        .output()
        .expect("run grove export");
    assert!(
        output.status.success(),
        "grove export --wind-bake failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (document, buffers, _images) = gltf::import(&glb).expect("load CLI baked glb");
    let animation = document.animations().next().expect("a wind animation");
    assert_eq!(animation.name(), Some(ANIMATION_NAME));
    let sampler = animation.channels().next().expect("a channel").sampler();
    let times = read_f32(&sampler.input(), &buffers);
    assert_eq!(times.len(), 21, "2 s at 10 fps plus the loop key");
    assert_eq!(times.last().copied(), Some(2.0));
}
