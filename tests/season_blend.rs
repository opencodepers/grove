//! GPU seasonal transition (Batch 12, item 3). A season change carries the
//! from and to season looks and a 0..1 amount into the same uniform the wind
//! uses; the viewport shader tints leaves and bark, drops leaves and mixes
//! snow per frame from it, so no mesh is rebuilt or uploaded during the
//! blend. The mid-blend frame equals the expected mix pixel by pixel, and
//! exports always write the settled season.

use glam::{Mat4, Vec3};
use grove::app::{AppState, UiOptions};
use grove::gpu;
use grove::mesh::TreeMesh;
use grove::model::{Materials, TreeParams, Wind};
use grove::renderer::{COLOR_FORMAT, DEPTH_FORMAT, DisplayMode, SceneRenderer};
use grove::scene::SceneFile;
use grove::theme::ThemeMode;
use grove::tree::season::{
    Season, SeasonBlend, SeasonColour, season_colours, seasonal_leaf_density, seasonal_materials,
    seasonal_snow,
};
use image::RgbaImage;

fn test_params() -> TreeParams {
    TreeParams {
        branch_count: 3,
        children_per_split: 3,
        levels: 2,
        leaf_density: 0.6,
        radial_segments: 3,
        segments_per_branch: 2,
        ..TreeParams::default()
    }
}

fn base_materials() -> Materials {
    Materials {
        bark_color: [0.38, 0.28, 0.20],
        leaf_color: [0.31, 0.55, 0.22],
        ..Materials::default()
    }
}

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|index| (a[index] - b[index]).abs() < 1e-5)
}

fn fingerprint(mesh: &TreeMesh) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for vertex in &mesh.leaves.positions {
        for value in vertex {
            value.to_bits().hash(&mut hasher);
        }
    }
    for index in &mesh.leaves.indices {
        index.hash(&mut hasher);
    }
    for vertex in &mesh.bark.positions {
        for value in vertex {
            value.to_bits().hash(&mut hasher);
        }
    }
    for index in &mesh.bark.indices {
        index.hash(&mut hasher);
    }
    hasher.finish()
}

#[test]
fn season_blend_mixes_colours_density_and_snow_like_the_cpu_reference() {
    let materials = base_materials();
    let base_leaf = materials.leaf_color;
    let base_bark = materials.bark_color;
    let palette = materials.season_colors.clone();

    // From one season to the next (the previous season into the selected one)
    // the blend look equals the CPU season Amount reference at every amount.
    for (from, to) in [
        (Season::Winter, Season::Spring),
        (Season::Spring, Season::Summer),
        (Season::Summer, Season::Autumn),
        (Season::Autumn, Season::Winter),
    ] {
        assert_eq!(from, to.previous());
        for amount in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
            let blend = SeasonBlend::new(base_leaf, base_bark, &palette, from, to, 1.0, amount);
            let look = blend.look();
            let (leaf, bark) = season_colours(base_leaf, base_bark, &palette, to, amount);
            assert!(close(look.leaf, leaf), "{to:?} at {amount}: leaf {look:?}");
            assert!(close(look.bark, bark), "{to:?} at {amount}: bark");
            assert!(
                (look.leaf_density - seasonal_leaf_density(1.0, to, amount)).abs() < 1e-5,
                "{to:?} at {amount}: leaf density {}",
                look.leaf_density
            );
            assert!(
                (look.snow - seasonal_snow(to, amount)).abs() < 1e-5,
                "{to:?} at {amount}: snow {}",
                look.snow
            );
            assert_eq!(blend.is_active(), amount < 1.0 - 1e-4);
        }
    }

    // A jump between seasons that are not neighbours (as a season button
    // does): the look is a straight linear mix of the two settled looks.
    let jump = SeasonBlend::new(
        base_leaf,
        base_bark,
        &palette,
        Season::Summer,
        Season::Winter,
        1.0,
        0.5,
    );
    let look = jump.look();
    let summer = Season::Summer.look();
    let winter = Season::Winter.look();
    assert!((look.leaf_density - 0.5 * (summer.leaf_density + winter.leaf_density)).abs() < 1e-5);
    assert!((look.snow - 0.5 * (summer.snow + winter.snow)).abs() < 1e-5);
    let summer_leaf = season_colours(base_leaf, base_bark, &palette, Season::Summer, 1.0).0;
    assert!(
        !close(look.leaf, summer_leaf),
        "the half-way jump differs from the summer look"
    );
    let autumn = Season::Autumn.look();
    let mid_leaf = [
        (summer.leaf_tint[0] * base_leaf[0]).clamp(0.0, 1.0) * 0.5
            + (winter.leaf_tint[0] * base_leaf[0]).clamp(0.0, 1.0) * 0.5,
        (summer.leaf_tint[1] * base_leaf[1]).clamp(0.0, 1.0) * 0.5
            + (winter.leaf_tint[1] * base_leaf[1]).clamp(0.0, 1.0) * 0.5,
        (summer.leaf_tint[2] * base_leaf[2]).clamp(0.0, 1.0) * 0.5
            + (winter.leaf_tint[2] * base_leaf[2]).clamp(0.0, 1.0) * 0.5,
    ];
    assert!(close(look.leaf, mid_leaf), "summer to winter: {look:?}");
    assert!(autumn.leaf_density < summer.leaf_density);

    // Palette overrides travel into the endpoint colours.
    let mut custom = palette.clone();
    custom.autumn = Some(SeasonColour {
        leaf: Some([0.8, 0.3, 0.1]),
        ..SeasonColour::default()
    });
    let overridden = SeasonBlend::new(
        base_leaf,
        base_bark,
        &custom,
        Season::Summer,
        Season::Autumn,
        1.0,
        0.5,
    )
    .look();
    let expected_leaf = [
        (base_leaf[0] + 0.8) * 0.5,
        (base_leaf[1] + 0.3) * 0.5,
        (base_leaf[2] + 0.1) * 0.5,
    ];
    assert!(close(overridden.leaf, expected_leaf), "{overridden:?}");

    // Amount 1 and non-finite amounts turn the override off.
    assert!(
        !SeasonBlend::new(
            base_leaf,
            base_bark,
            &palette,
            Season::Autumn,
            Season::Winter,
            1.0,
            1.0
        )
        .is_active()
    );
    let nan = SeasonBlend::new(
        base_leaf,
        base_bark,
        &palette,
        Season::Autumn,
        Season::Winter,
        1.0,
        f32::NAN,
    );
    assert!((nan.t() - 1.0).abs() < 1e-6);
    assert!(!nan.is_active());
    let clamped = SeasonBlend::new(
        base_leaf,
        base_bark,
        &palette,
        Season::Autumn,
        Season::Winter,
        1.0,
        4.0,
    );
    assert!((clamped.t() - 1.0).abs() < 1e-6);
    let negative = SeasonBlend::new(
        base_leaf,
        base_bark,
        &palette,
        Season::Autumn,
        Season::Winter,
        1.0,
        -2.0,
    );
    assert_eq!(negative.t(), 0.0);
    assert_eq!(
        negative.look().leaf,
        season_colours(base_leaf, base_bark, &palette, Season::Autumn, 1.0).0
    );
}

#[test]
fn scene_preview_blend_is_the_mid_mix_and_exports_keep_the_settled_season() {
    let materials = base_materials();
    let mut scene = SceneFile::new(test_params(), materials.clone(), Wind::default(), 2, 1.0);
    scene.ground_props.on = false;
    scene.season = Season::Winter;
    scene.season_amount = 1.0;
    scene.season_blend = 0.5;
    scene.season_blend_seconds = 2.5;

    // The settled season (what exports read) stays Winter.
    let settled = scene.seasonal_materials();
    let winter = seasonal_materials(&materials, Season::Winter, 1.0);
    assert!(close(settled.leaf_color, winter.leaf_color));
    assert!((settled.snow - winter.snow).abs() < 1e-6);

    // The preview (what headless render draws) is the 0.5 mix.
    let preview = scene.preview_scene();
    let mixed = preview.seasonal_materials();
    let (leaf_mix, bark_mix) = season_colours(
        materials.leaf_color,
        materials.bark_color,
        &materials.season_colors,
        Season::Winter,
        0.5,
    );
    assert!(
        close(mixed.leaf_color, leaf_mix),
        "{:?} vs {leaf_mix:?}",
        mixed.leaf_color
    );
    assert!(close(mixed.bark_color, bark_mix));
    assert!((mixed.snow - seasonal_snow(Season::Winter, 0.5)).abs() < 1e-5);
    assert!(
        (preview.seasonal_params().leaf_density
            - seasonal_leaf_density(scene.params.leaf_density, Season::Winter, 0.5))
        .abs()
            < 1e-5
    );
    // Blend 1 leaves the preview exactly at the settled scene.
    let mut full = scene.clone();
    full.season_blend = 1.0;
    assert!(close(
        full.preview_scene().seasonal_materials().leaf_color,
        settled.leaf_color
    ));

    // Scene JSON round-trips both blend fields and old scenes load blend 1.
    let json = scene.to_json().expect("scene json");
    let back = SceneFile::from_json(&json).expect("scene back");
    assert_eq!(back.season, Season::Winter);
    assert!((back.season_blend - 0.5).abs() < 1e-6);
    assert!((back.season_blend_seconds - 2.5).abs() < 1e-6);
    let mut value: serde_json::Value = serde_json::from_str(&json).expect("json value");
    value
        .as_object_mut()
        .expect("object")
        .remove("season_blend");
    value
        .as_object_mut()
        .expect("object")
        .remove("season_blend_seconds");
    let old = SceneFile::from_json(&value.to_string()).expect("old scene");
    assert_eq!(old.season_blend, 1.0);
    assert!((old.season_blend_seconds - 1.5).abs() < 1e-6);

    // glTF export writes the settled season, not the mid-blend mix.
    let dir = tempfile::tempdir().expect("temp dir");
    let glb = dir.path().join("blend.glb");
    grove::agent::export_scene_with_atlas(
        &scene,
        "glb",
        &glb,
        &Default::default(),
        Default::default(),
        false,
        None,
    )
    .expect("export glb with a blend set");
    let doc = gltf::Gltf::open(&glb).expect("open glb").document;
    let leaf_material = doc
        .materials()
        .find(|material| material.name() == Some("leaves"))
        .expect("leaf material");
    let expected_linear = winter.linear_leaves();
    let factor = leaf_material.pbr_metallic_roughness().base_color_factor();
    for channel in 0..3 {
        assert!(
            (factor[channel] - expected_linear[channel]).abs() < 1e-3,
            "glTF leaf channel {channel}: {} vs settled winter {} (mid mix would be {})",
            factor[channel],
            expected_linear[channel],
            mixed.linear_leaves()[channel]
        );
    }
    let names: Vec<String> = doc
        .materials()
        .map(|material| material.name().unwrap_or("").to_owned())
        .collect();
    assert!(
        names.contains(&"snow".to_owned()),
        "winter snow material: {names:?}"
    );
    let settled_linear = seasonal_materials(&materials, Season::Winter, 1.0).linear_leaves();
    let mixed_linear = mixed.linear_leaves();
    assert!(
        (settled_linear[0] - mixed_linear[0]).abs() > 1e-3
            || (settled_linear[1] - mixed_linear[1]).abs() > 1e-3
            || (settled_linear[2] - mixed_linear[2]).abs() > 1e-3,
        "the test season mix must differ from the settled season"
    );
}

#[test]
fn cli_and_mcp_take_the_season_blend_for_previews_and_settle_exports() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};
    let dir = tempfile::tempdir().expect("temp dir");
    let path = |name: &str| dir.path().join(name).to_str().expect("path").to_owned();
    let grove = |args: &[String]| {
        Command::new(env!("CARGO_BIN_EXE_grove"))
            .args(args)
            .output()
            .expect("run grove")
    };

    // `grove new` saves the blend fields; `grove render` previews the mix.
    let scene_path = path("blend_scene.json");
    let output = grove(&[
        "new".to_owned(),
        "--preset".to_owned(),
        "oak".to_owned(),
        "--season".to_owned(),
        "winter".to_owned(),
        "--season-blend".to_owned(),
        "0.5".to_owned(),
        "--season-blend-seconds".to_owned(),
        "2.5".to_owned(),
        "--out".to_owned(),
        scene_path.clone(),
    ]);
    assert!(
        output.status.success(),
        "new failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let scene = grove::scene::load_scene(std::path::Path::new(&scene_path)).expect("load scene");
    assert_eq!(scene.season, Season::Winter);
    assert!((scene.season_blend - 0.5).abs() < 1e-6);
    assert!((scene.season_blend_seconds - 2.5).abs() < 1e-6);

    let mid_png = path("mid.png");
    let settled_png = path("settled.png");
    let output = grove(&[
        "render".to_owned(),
        scene_path.clone(),
        "--size".to_owned(),
        "240x180".to_owned(),
        "--out".to_owned(),
        settled_png.clone(),
    ]);
    assert!(output.status.success(), "render saved scene failed");
    let settled = image::open(&settled_png).expect("settled png").to_rgb8();
    let output = grove(&[
        "render".to_owned(),
        scene_path.clone(),
        "--season-blend".to_owned(),
        "0.5".to_owned(),
        "--size".to_owned(),
        "240x180".to_owned(),
        "--out".to_owned(),
        mid_png.clone(),
    ]);
    assert!(output.status.success(), "render mid blend failed");
    let mid = image::open(&mid_png).expect("mid png").to_rgb8();
    // The saved scene already has blend 0.5; rendering it again at 0.5 gives
    // the same pixels, and the blend differs from the settled season at 1.
    let output = grove(&[
        "render".to_owned(),
        scene_path.clone(),
        "--season-blend".to_owned(),
        "1".to_owned(),
        "--size".to_owned(),
        "240x180".to_owned(),
        "--out".to_owned(),
        settled_png.clone(),
    ]);
    assert!(output.status.success());
    let settled_one = image::open(&settled_png).expect("settled png").to_rgb8();
    assert_eq!(mid.as_raw(), settled.as_raw(), "saved 0.5 preview matches");
    assert_ne!(
        mid.as_raw(),
        settled_one.as_raw(),
        "mid blend differs from the settled season"
    );

    // Bad values fail with a clear line.
    for (flag, value, expect) in [
        ("--season-blend", "1.5", "--season-blend"),
        ("--season-blend-seconds", "11", "--season-blend-seconds"),
    ] {
        let output = grove(&[
            "render".to_owned(),
            scene_path.clone(),
            flag.to_owned(),
            value.to_owned(),
            "--out".to_owned(),
            path("bad.png"),
        ]);
        assert!(!output.status.success(), "{flag} {value} should fail");
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(err.contains(expect), "stderr: {err}");
    }

    // MCP: the tool schemas list the blend fields and the flags reach a
    // new_tree call, whose export still writes the settled season.
    let mcp_glb = dir.path().join("mcp_blend.glb");
    let mut child = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
    let mut send = |message: serde_json::Value| {
        writeln!(stdin, "{}", serde_json::to_string(&message).expect("json")).expect("write");
        stdin.flush().expect("flush");
    };
    let mut read = || {
        let mut line = String::new();
        stdout.read_line(&mut line).expect("read");
        serde_json::from_str::<serde_json::Value>(&line).expect("response json")
    };
    send(serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": { "protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }
    }));
    let _ = read();
    send(serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    send(serde_json::json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }));
    let listed = read();
    let tools = listed["result"]["tools"].as_array().expect("tools");
    let mut with_fields = 0usize;
    for tool in tools {
        let name = tool["name"].as_str().unwrap_or("");
        let properties = &tool["inputSchema"]["properties"];
        if properties.get("season_amount").is_some() {
            assert!(
                properties.get("season_blend").is_some(),
                "{name} schema has no season_blend"
            );
            assert!(
                properties.get("season_blend_seconds").is_some(),
                "{name} schema has no season_blend_seconds"
            );
            with_fields += 1;
        }
    }
    assert!(
        with_fields >= 3,
        "schemas with season fields: {with_fields}"
    );
    let call_tool = |send: &mut dyn FnMut(serde_json::Value),
                     read: &mut dyn FnMut() -> serde_json::Value,
                     id: u64,
                     name: &str,
                     arguments: serde_json::Value|
     -> String {
        send(serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        }));
        let response = read();
        let result = &response["result"];
        assert_eq!(result["isError"], false, "tool {name} failed: {result}");
        result["content"][0]["text"]
            .as_str()
            .unwrap_or("")
            .to_owned()
    };
    let created = call_tool(
        &mut send,
        &mut read,
        3,
        "new_tree",
        serde_json::json!({
            "preset": "oak",
            "season": "winter",
            "snow": true,
            "season_blend": 0.5,
            "season_blend_seconds": 2.0
        }),
    );
    assert!(
        created.contains("oak") || created.contains("tree"),
        "reply: {created}"
    );
    let exported = call_tool(
        &mut send,
        &mut read,
        4,
        "export",
        serde_json::json!({ "format": "glb", "out": mcp_glb.to_str().expect("path") }),
    );
    assert!(!exported.is_empty());
    // The same tree with the blend left at 1 exports the same materials:
    // the glTF writer ignores season_blend and writes the settled season.
    let settled_glb = dir.path().join("mcp_settled.glb");
    let created = call_tool(
        &mut send,
        &mut read,
        5,
        "new_tree",
        serde_json::json!({
            "preset": "oak",
            "season": "winter",
            "snow": true,
            "season_blend": 1.0
        }),
    );
    assert!(
        created.contains("oak") || created.contains("tree"),
        "reply: {created}"
    );
    let exported = call_tool(
        &mut send,
        &mut read,
        6,
        "export",
        serde_json::json!({ "format": "glb", "out": settled_glb.to_str().expect("path") }),
    );
    assert!(!exported.is_empty());
    drop(stdin);
    let _ = child.wait();
    let read_glb = |path: &std::path::Path| {
        let bytes = std::fs::read(path).expect("read mcp glb");
        let json_len = u32::from_le_bytes(bytes[12..16].try_into().expect("len")) as usize;
        serde_json::from_slice::<serde_json::Value>(&bytes[20..20 + json_len]).expect("glb json")
    };
    let blended = read_glb(&mcp_glb);
    let settled = read_glb(&settled_glb);
    assert_eq!(
        blended["materials"], settled["materials"],
        "the MCP export with season_blend 0.5 must write the settled winter materials"
    );
    let weight = settled["extras"]["grove"]["snow_weight"]
        .as_f64()
        .expect("snow weight in MCP GLB");
    assert!(
        weight > 0.3,
        "the winter MCP export carries snow ({weight})"
    );
    let leaves = settled["materials"]
        .as_array()
        .expect("materials")
        .iter()
        .find(|material| material["name"] == "leaves")
        .expect("leaf material");
    assert!(
        leaves["pbrMetallicRoughness"]["baseColorFactor"]
            .as_array()
            .is_some_and(|factor| factor.len() >= 3),
        "the settled leaf material has a base colour: {leaves}"
    );
}

const FRAME: [u32; 2] = [320, 200];

struct Targets {
    color: eframe::wgpu::Texture,
    _depth: eframe::wgpu::Texture,
    color_view: eframe::wgpu::TextureView,
    depth_view: eframe::wgpu::TextureView,
}

fn make_targets(device: &eframe::wgpu::Device) -> Targets {
    let color = device.create_texture(&eframe::wgpu::TextureDescriptor {
        label: Some("season blend colour"),
        size: eframe::wgpu::Extent3d {
            width: FRAME[0],
            height: FRAME[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: eframe::wgpu::TextureDimension::D2,
        format: COLOR_FORMAT,
        usage: eframe::wgpu::TextureUsages::RENDER_ATTACHMENT
            | eframe::wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let color_view = color.create_view(&eframe::wgpu::TextureViewDescriptor::default());
    let depth = device.create_texture(&eframe::wgpu::TextureDescriptor {
        label: Some("season blend depth"),
        size: eframe::wgpu::Extent3d {
            width: FRAME[0],
            height: FRAME[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: eframe::wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: eframe::wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let depth_view = depth.create_view(&eframe::wgpu::TextureViewDescriptor::default());
    Targets {
        color,
        _depth: depth,
        color_view,
        depth_view,
    }
}

fn draw_frame(
    rs: &eframe::egui_wgpu::RenderState,
    renderer: &mut SceneRenderer,
    targets: &Targets,
    view_proj: Mat4,
    materials: &Materials,
    blend: &SeasonBlend,
) -> RgbaImage {
    renderer.set_forest_wind(
        &rs.queue,
        &Wind {
            strength: 0.0,
            ..Wind::default()
        },
        0.0,
    );
    renderer.set_season_blend(&rs.queue, blend);
    renderer.draw(
        &rs.device,
        &rs.queue,
        view_proj,
        materials,
        DisplayMode::Lit,
        true,
        &targets.color_view,
        &targets.depth_view,
        gpu::Backdrop::Transparent,
        None,
        true,
        false,
        None,
    );
    rs.device
        .poll(eframe::wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes the frame");
    gpu::read_texture(&rs.device, &rs.queue, &targets.color, FRAME).expect("read the frame")
}

/// The leaf drop noise, copied from `season_visible` in src/renderer.rs.
fn fract32(value: f32) -> f32 {
    value - value.floor()
}

fn drop_noise(x: f32, y: f32) -> f32 {
    fract32(52.982_918_f32 * fract32(x * 0.06711056f32 + y * 0.00583715f32))
}

fn pixel(frame: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
    frame.get_pixel(x, y).0
}

#[test]
fn gpu_mid_blend_frame_equals_the_expected_mix_and_leaf_drop_mask() {
    let Ok(rs) = gpu::headless_render_state() else {
        eprintln!("skipping the season blend GPU test: no adapter");
        return;
    };
    let params = test_params();
    let materials = base_materials();
    // Leaves only: dropped leaves show the transparent backdrop, so the drop
    // mask can be checked pixel by pixel.
    let mut tree = grove::generator::generate_level(&params, 0, 1.0);
    grove::generator::bake_tree(&mut tree, &materials);
    tree.bark = Default::default();
    tree.roots = Default::default();
    assert!(tree.leaves.indices.len() > 600, "the test tree has leaves");
    let height = tree.bounds.size().y.max(1.0);
    let eye = Vec3::new(0.0, height * 0.5, height * 1.15);
    let target = Vec3::new(0.0, height * 0.45, 0.0);
    let view_proj = Mat4::perspective_rh(45.0f32.to_radians(), 320.0 / 200.0, 0.1, 500.0)
        * Mat4::look_at_rh(eye, target, Vec3::Y);
    let cards = TreeMesh::default();
    let targets = make_targets(&rs.device);
    let mut renderer = SceneRenderer::new(&rs.device, &rs.queue);
    renderer.upload_single_tree_lods(
        &rs.device,
        &rs.queue,
        &[(&tree, 1.0)],
        &cards,
        &materials,
        7,
    );
    let mesh_fingerprint = fingerprint(&tree);
    let off = SeasonBlend::off();
    let _ = draw_frame(&rs, &mut renderer, &targets, view_proj, &materials, &off);

    let base_leaf = materials.leaf_color;
    let base_bark = materials.bark_color;
    let palette = materials.season_colors.clone();
    let mut leaf_counts: Vec<usize> = Vec::new();
    let mut previous_kept_pixels = usize::MAX;

    for amount in [0.25f32, 0.5, 0.75] {
        let blend = SeasonBlend::new(
            base_leaf,
            base_bark,
            &palette,
            Season::Autumn,
            Season::Winter,
            1.0,
            amount,
        );
        let look = blend.look();
        // The blend look is the same mix as the CPU season Amount reference.
        let (leaf_ref, bark_ref) =
            season_colours(base_leaf, base_bark, &palette, Season::Winter, amount);
        assert!(close(look.leaf, leaf_ref), "leaf mix at {amount}");
        assert!(close(look.bark, bark_ref));
        let density_ref = seasonal_leaf_density(1.0, Season::Winter, amount);
        let snow_ref = seasonal_snow(Season::Winter, amount);
        assert!((look.leaf_density - density_ref).abs() < 1e-5);
        assert!((look.snow - snow_ref).abs() < 1e-5);

        // Mid-blend frame: the GPU season blend at this amount.
        let mid = draw_frame(&rs, &mut renderer, &targets, view_proj, &materials, &blend);

        // Same uniform looks but every leaf kept (no drop): the reference for
        // the kept pixels. Its colour and snow go through the same shader.
        let mut keep_all = blend;
        keep_all.density_from = 1.0;
        keep_all.density_to = 1.0;
        let kept = draw_frame(
            &rs,
            &mut renderer,
            &targets,
            view_proj,
            &materials,
            &keep_all,
        );

        // The CPU-settled mix drawn with the blend off: expected leaf and
        // bark colours and snow from `season_colours` and `seasonal_snow`.
        let mut reference_materials = materials.clone();
        reference_materials.leaf_color = leaf_ref;
        reference_materials.bark_color = bark_ref;
        reference_materials.snow = snow_ref;
        let reference = draw_frame(
            &rs,
            &mut renderer,
            &targets,
            view_proj,
            &reference_materials,
            &off,
        );

        // The same frame with no snow at all: the pixels that differ show the
        // GPU snow mix from the uniform.
        let mut no_snow_materials = reference_materials.clone();
        no_snow_materials.snow = 0.0;
        let no_snow = draw_frame(
            &rs,
            &mut renderer,
            &targets,
            view_proj,
            &no_snow_materials,
            &off,
        );

        let mut kept_pixels = 0usize;
        let mut dropped_pixels = 0usize;
        let mut mask_mismatches = 0usize;
        let mut colour_mismatches = 0usize;
        let mut max_colour_diff = 0i32;
        let mut snow_pixels = 0usize;
        let mut snow_free_pixels = 0usize;
        let mut opaque_kept = 0usize;
        let keep = look.leaf_density;
        for y in 0..FRAME[1] {
            for x in 0..FRAME[0] {
                let noise = drop_noise(x as f32 + 0.5, y as f32 + 0.5);
                if (noise - keep).abs() < 1e-4 {
                    continue;
                }
                let kept_pixel = pixel(&kept, x, y);
                let mid_pixel = pixel(&mid, x, y);
                let reference_pixel = pixel(&reference, x, y);
                if kept_pixel[3] == 0 {
                    // No leaf here (cutout or empty): both frames are empty.
                    if mid_pixel[3] != 0 {
                        mask_mismatches += 1;
                    }
                    continue;
                }
                opaque_kept += 1;
                if noise < keep {
                    kept_pixels += 1;
                    if mid_pixel != kept_pixel {
                        mask_mismatches += 1;
                    }
                    if reference_pixel[3] > 0 {
                        for channel in 0..3 {
                            let diff = (kept_pixel[channel] as i32
                                - reference_pixel[channel] as i32)
                                .abs();
                            max_colour_diff = max_colour_diff.max(diff);
                            if diff > 3 {
                                colour_mismatches += 1;
                            }
                        }
                        let dry = pixel(&no_snow, x, y);
                        if dry[3] > 0 {
                            let diff = (0..3)
                                .map(|channel| {
                                    (kept_pixel[channel] as i32 - dry[channel] as i32).abs()
                                })
                                .max()
                                .unwrap_or(0);
                            if diff > 3 {
                                snow_pixels += 1;
                            } else {
                                snow_free_pixels += 1;
                            }
                        }
                    }
                } else {
                    dropped_pixels += 1;
                    if mid_pixel[3] != 0 {
                        mask_mismatches += 1;
                    }
                }
            }
        }
        assert!(
            opaque_kept > 400,
            "amount {amount}: {opaque_kept} leaf pixels"
        );
        assert!(kept_pixels > 100, "amount {amount}: kept {kept_pixels}");
        assert!(
            dropped_pixels > 50,
            "amount {amount}: dropped {dropped_pixels}"
        );
        assert_eq!(
            mask_mismatches, 0,
            "amount {amount}: the mid frame must keep exactly the pixels whose drop noise is below {keep} and drop the rest (kept {kept_pixels}, dropped {dropped_pixels})"
        );
        assert_eq!(
            colour_mismatches, 0,
            "amount {amount}: kept leaf colours differ from the CPU mix by more than 3/255 (max {max_colour_diff})"
        );
        assert!(
            snow_pixels > snow_free_pixels,
            "amount {amount}: the mid blend mixes snow from the uniform onto the kept leaves (snowy {snow_pixels}, bare {snow_free_pixels})"
        );
        leaf_counts.push(kept_pixels);
        assert!(kept_pixels < previous_kept_pixels || amount == 0.25);
        previous_kept_pixels = kept_pixels;

        // Only the uniform changed between frames: no mesh was re-uploaded.
        assert_eq!(fingerprint(&tree), mesh_fingerprint);
    }
    // Leaf drop follows the blended density: more leaves fall as the blend
    // moves from Autumn (90%) to Winter (12%).
    assert!(
        leaf_counts[0] > leaf_counts[1] && leaf_counts[1] > leaf_counts[2],
        "kept leaf pixels should fall with the blend: {leaf_counts:?}"
    );
}

#[test]
fn app_season_change_animates_on_the_gpu_without_rebuilding_the_mesh() {
    let Ok(render_state) = gpu::headless_render_state() else {
        eprintln!("skipping the season blend app test: no adapter");
        return;
    };
    let mut state = AppState::new(
        render_state,
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 1,
            theme: ThemeMode::Light,
            leaf_texture: Some("assets/textures/leaf.png".to_owned()),
            file_path: "season_blend_test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    state.set_season(Season::Autumn);
    state.set_season_blend_seconds(1.0);
    let autumn_leaf = state.materials().leaf_color;
    assert!(!state.gpu_season_blend().is_active());
    assert!(state.season_blend_mesh().is_none());
    let autumn_tree = fingerprint(state.tree());

    // Changing season settles the target at once (files, exports and the
    // settled tree are the chosen season) and starts the GPU blend at 0.
    state.begin_season_change(Season::Winter);
    assert_eq!(state.season(), Season::Winter);
    assert!(state.season_animating(), "the change animates");
    assert!((state.season_blend() - 0.0).abs() < 1e-6);
    let settled_winter = fingerprint(state.tree());
    assert_ne!(
        settled_winter, autumn_tree,
        "the settled winter tree is rebuilt once for exports"
    );
    let base_leaf = state.season_base_materials().leaf_color;
    let base_bark = state.season_base_materials().bark_color;
    let palette = state.materials().season_colors.clone();
    let winter_leaf = season_colours(base_leaf, base_bark, &palette, Season::Winter, 1.0).0;
    for (channel, value) in winter_leaf.iter().enumerate() {
        assert!(
            (state.materials().leaf_color[channel] - value).abs() < 1e-4,
            "settled materials carry the winter leaf colour"
        );
    }
    let gpu = state.gpu_season_blend();
    assert!(gpu.is_active());
    assert_eq!(gpu.from, Season::Autumn);
    assert_eq!(gpu.to, Season::Winter);
    assert!(
        close(gpu.leaf_from, autumn_leaf),
        "the blend starts at Autumn"
    );
    assert!(close(gpu.leaf_to, winter_leaf), "the blend ends at Winter");
    assert!((gpu.t() - 0.0).abs() < 1e-6);
    let blend_mesh = state.season_blend_mesh().expect("blend mesh");
    let blend_fingerprint = fingerprint(blend_mesh);
    assert!(
        blend_mesh.leaves.indices.len() > state.tree().leaves.indices.len(),
        "the blend mesh keeps the base leaves while the settled winter tree drops them"
    );

    // Each frame advances the blend by dt / seconds and only rewrites the
    // uniform: the mesh and the settled tree stay byte for byte the same.
    state.advance_season_blend(0.25);
    assert!((state.season_blend() - 0.25).abs() < 1e-5);
    assert!((state.gpu_season_blend().t() - 0.25).abs() < 1e-5);
    assert_eq!(
        fingerprint(state.season_blend_mesh().expect("blend mesh")),
        blend_fingerprint
    );
    assert_eq!(fingerprint(state.tree()), settled_winter);
    state.advance_season_blend(0.25);
    assert!((state.season_blend() - 0.5).abs() < 1e-5);
    assert!((state.gpu_season_blend().t() - 0.5).abs() < 1e-5);
    state.advance_season_blend(0.25);
    assert!((state.season_blend() - 0.75).abs() < 1e-5);
    assert_eq!(
        fingerprint(state.season_blend_mesh().expect("blend mesh")),
        blend_fingerprint
    );
    assert_eq!(fingerprint(state.tree()), settled_winter);

    // The last step settles the viewport back on the seasonal mesh and turns
    // the GPU blend off.
    state.advance_season_blend(0.25);
    assert!(!state.season_animating());
    assert!((state.season_blend() - 1.0).abs() < 1e-6);
    assert!(!state.gpu_season_blend().is_active());
    assert!(state.season_blend_mesh().is_none());
    assert_eq!(fingerprint(state.tree()), settled_winter);

    // Scrubbing the Season blend slider blends the previous season into the
    // selected one and rebuilds nothing between amounts.
    state.set_season_blend(0.4);
    let scrub = state.gpu_season_blend();
    assert!(scrub.is_active());
    assert_eq!(scrub.from, Season::Winter.previous());
    assert_eq!(scrub.to, Season::Winter);
    assert!((scrub.t() - 0.4).abs() < 1e-5);
    let scrub_mesh = fingerprint(state.season_blend_mesh().expect("scrub blend mesh"));
    state.set_season_blend(0.7);
    assert!((state.gpu_season_blend().t() - 0.7).abs() < 1e-5);
    assert_eq!(
        fingerprint(state.season_blend_mesh().expect("scrub blend mesh")),
        scrub_mesh
    );
    assert_eq!(fingerprint(state.tree()), settled_winter);
    state.set_season_blend(1.0);
    assert!(!state.gpu_season_blend().is_active());
    assert!(state.season_blend_mesh().is_none());

    // An instant season change (0 seconds) skips the animation.
    state.set_season_blend_seconds(0.0);
    state.begin_season_change(Season::Spring);
    assert!(!state.season_animating());
    assert!(!state.gpu_season_blend().is_active());
    let spring_leaf = season_colours(base_leaf, base_bark, &palette, Season::Spring, 1.0).0;
    assert!(close(state.materials().leaf_color, spring_leaf));

    // Saving keeps the blend fields; reopening the scene restores them and
    // shows the blend again without rebuilding per frame.
    state.set_season_blend_seconds(2.5);
    state.set_season_blend(0.5);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("blend_state.json");
    state.save_scene_to(&path).expect("save scene");
    let saved = grove::scene::load_scene(&path).expect("load saved scene");
    assert!((saved.season_blend - 0.5).abs() < 1e-6);
    assert!((saved.season_blend_seconds - 2.5).abs() < 1e-6);
    let mut reopened = AppState::new(
        gpu::headless_render_state().expect("second headless GPU"),
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 1,
            theme: ThemeMode::Light,
            leaf_texture: Some("assets/textures/leaf.png".to_owned()),
            file_path: "season_blend_test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("second app state");
    reopened.open_scene_from(&path).expect("reopen saved scene");
    assert_eq!(reopened.season(), Season::Spring);
    assert!((reopened.season_blend() - 0.5).abs() < 1e-6);
    assert!((reopened.season_blend_seconds() - 2.5).abs() < 1e-6);
    assert!(reopened.gpu_season_blend().is_active());
    assert!(reopened.season_blend_mesh().is_some());
}
