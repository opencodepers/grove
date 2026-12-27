//! Node shader system: graph round trip, evaluation, the real renderer,
//! glTF/OBJ exports with and without exportable nodes, software previews,
//! billboards, and the CLI and MCP shader options.

use grove::agent;
use grove::export;
use grove::model::{Materials, Wind};
use grove::preview;
use grove::scene::SceneFile;
use grove::tree::billboard;
use grove::tree::shader::{
    GradientKind, MixMode, NoiseKind, ShadeContext, ShaderGraph, ShaderNodeKind, ShaderSet,
    ShaderTarget, ShaderTarget as Target,
};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn grove(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(args)
        .output()
        .expect("run grove")
}

fn glb_json(bytes: &[u8]) -> Value {
    assert_eq!(&bytes[0..4], b"glTF", "not a GLB");
    let json_len = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
    serde_json::from_slice(&bytes[20..20 + json_len]).expect("GLB JSON chunk")
}

fn material<'a>(doc: &'a Value, name: &str) -> &'a Value {
    doc["materials"]
        .as_array()
        .expect("materials")
        .iter()
        .find(|m| m["name"] == name)
        .unwrap_or_else(|| panic!("missing material {name}"))
}

fn scene_with(materials: Materials) -> SceneFile {
    let mut scene = SceneFile::new(Default::default(), materials, Wind::default(), 2, 1.0);
    scene.mode = grove::tree::forest::SceneMode::SingleTree;
    scene
}

fn graph_materials(target: ShaderTarget, graph: ShaderGraph) -> Materials {
    let mut materials = Materials::default();
    materials.shaders.set(target, graph);
    materials
}

#[test]
fn shader_graphs_round_trip_json_and_scene_files() {
    // Every preset is valid, round trips through JSON and keeps its target.
    for target in ShaderTarget::ALL {
        let graph = ShaderGraph::preset(target);
        graph.validate().expect("preset validates");
        let text = graph.to_json().expect("to json");
        let back = ShaderGraph::from_json(&text).expect("from json");
        assert_eq!(graph, back, "preset {target:?} did not round trip");
    }

    // A saved scene carries all three graphs; an old scene keeps an empty set.
    let dir = tempfile::tempdir().expect("temp dir");
    let mut materials = Materials::default();
    let mut bark = ShaderGraph::preset(Target::Bark);
    bark.set_values(Some([0.5, 0.33, 0.2]), Some(0.61), Some(0.4));
    materials.shaders.set(Target::Bark, bark.clone());
    materials
        .shaders
        .set(Target::Leaf, ShaderGraph::preset(Target::Leaf));
    materials
        .shaders
        .set(Target::Snow, ShaderGraph::preset(Target::Snow));
    let scene = scene_with(materials.clone());
    let path = dir.path().join("shader_scene.json");
    grove::scene::save_scene(&path, &scene).expect("save scene");
    let loaded = grove::scene::load_scene(&path).expect("load scene");
    assert_eq!(loaded.materials.shaders, materials.shaders);
    assert_eq!(loaded.materials.shaders.bark.as_ref(), Some(&bark));
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("read scene")).unwrap();
    assert!(saved["materials"]["shaders"]["bark"]["nodes"].is_array());
    assert_eq!(
        saved["materials"]["shaders"]["bark"]["target"].as_str(),
        Some("bark")
    );

    // Plain materials write no shaders key, so older files stay the same.
    let plain_scene = scene_with(Materials::default());
    let plain = serde_json::to_value(&plain_scene).expect("plain json");
    assert!(
        plain["materials"].get("shaders").is_none(),
        "empty shader set must be skipped"
    );
    // A scene without the field loads with an empty set.
    let mut old = plain.clone();
    old["materials"].as_object_mut().unwrap().remove("shaders");
    let old_scene: SceneFile = serde_json::from_value(old).expect("old scene");
    assert_eq!(old_scene.materials.shaders, ShaderSet::default());
    assert!(!old_scene.materials.has_shaders());

    // Graph files load and save on their own.
    let graph_path = dir.path().join("bark.graph.json");
    bark.save(&graph_path).expect("save graph file");
    assert_eq!(ShaderGraph::load(&graph_path).expect("load graph"), bark);
}

#[test]
fn shader_graphs_evaluate_every_node_kind() {
    let ctx = ShadeContext {
        uv: [0.3, 0.6],
        height: 0.4,
        normal: [0.2, 0.95, 0.1],
        snow: 1.0,
        fallback: [0.5, 0.4, 0.3],
        ..ShadeContext::default()
    };

    // Colour -> Output gives the plain colour back.
    let graph = ShaderGraph::from_values(Target::Bark, Some([0.8, 0.2, 0.1]), Some(0.3), None);
    let result = graph.evaluate(&ctx);
    assert!((result.base_color[0] - 0.8).abs() < 1e-4);
    assert!((result.base_color[1] - 0.2).abs() < 1e-4);
    assert!((result.roughness - 0.3).abs() < 1e-4);
    assert!(graph.export_report(ctx.fallback, ctx.snow).exportable);

    // Presets: colour changes with the sample and the noise and gradient reach it.
    let bark = ShaderGraph::preset(Target::Bark);
    let low = bark.evaluate(&ShadeContext {
        uv: [0.1, 0.1],
        height: 0.05,
        ..ctx
    });
    let high = bark.evaluate(&ShadeContext {
        uv: [0.85, 0.9],
        height: 0.95,
        ..ctx
    });
    assert_ne!(low.base_color, high.base_color, "preset bark is flat");
    let look = bark.look(&ctx);
    assert!(look.has_noise && look.has_gradient);
    assert!(look.noise_strength > 0.0 && look.gradient_strength > 0.0);
    let report = bark.export_report(ctx.fallback, ctx.snow);
    assert!(!report.exportable && report.baked);
    assert!(report.dropped.iter().any(|drop| drop.node == "noise"));
    assert!(report.dropped.iter().any(|drop| drop.node == "gradient"));
    assert!(report.dropped.iter().any(|drop| drop.node == "mix"));
    assert!(report.dropped.iter().any(|drop| drop.node == "normal"));
    assert!(report.report_text().contains("drop Noise"));

    // Leaf preset: translucency drives the value and `look`.
    let leaf = ShaderGraph::preset(Target::Leaf);
    let leaf_result = leaf.evaluate(&ctx);
    assert!(leaf_result.translucency > 0.1);
    assert!(leaf.look(&ctx).translucency > 0.1);
    let leaf_report = leaf.export_report([0.3, 0.5, 0.2], 0.0);
    assert!(leaf_report.translucency > 0.1);
    assert!(
        leaf_report
            .dropped
            .iter()
            .any(|drop| drop.node == "translucency")
    );

    // Snow preset: cover, colour and amount follow the Snow node.
    let snow = ShaderGraph::preset(Target::Snow);
    let snow_result = snow.evaluate(&ctx);
    assert!(
        snow_result.snow > 0.1,
        "snow cover was {}",
        snow_result.snow
    );
    let look = snow.look(&ctx);
    assert!(look.snow_amount > 0.1);
    let mut snow_materials = graph_materials(Target::Snow, snow);
    snow_materials.snow = 0.0;
    assert!(snow_materials.effective_snow() > 0.1);
    assert!(snow_materials.snow_colour()[0] > 0.8);

    // Mix modes and noise kinds differ.
    let mut dirty = false;
    for kind in NoiseKind::ALL {
        let mut g =
            ShaderGraph::from_values(Target::Bark, Some([0.5, 0.5, 0.5]), Some(0.5), Some(0.6));
        for node in &mut g.nodes {
            if let ShaderNodeKind::Noise { kind: k, .. } = &mut node.kind {
                *k = kind;
            }
        }
        assert_eq!(g.evaluate(&ctx).base_color, graph_color(&g, ctx));
        let a = g.evaluate(&ShadeContext {
            uv: [0.2, 0.3],
            ..ctx
        });
        let b = ShaderGraph::preset(Target::Bark).evaluate(&ShadeContext {
            uv: [0.2, 0.3],
            ..ctx
        });
        dirty |= (a.base_color[0] - b.base_color[0]).abs() > 1e-4;
    }
    assert!(dirty, "noise kinds had no effect");
    let mut blend_values = Vec::new();
    for (mode, factor) in [
        (MixMode::Mix, 0.2),
        (MixMode::Mix, 0.8),
        (MixMode::Multiply, 0.5),
        (MixMode::Screen, 0.5),
        (MixMode::Add, 0.5),
        (MixMode::Overlay, 0.5),
    ] {
        let mut g = ShaderGraph::default();
        let colour = g.add_node(
            ShaderNodeKind::Colour {
                color: [0.6, 0.3, 0.2],
                alpha: 1.0,
            },
            [0.0, 0.0],
        );
        let other = g.add_node(
            ShaderNodeKind::Colour {
                color: [0.1, 0.7, 0.4],
                alpha: 1.0,
            },
            [0.0, 80.0],
        );
        let mix = g.add_node(ShaderNodeKind::Mix { mode, factor }, [200.0, 0.0]);
        let output = g.add_node(ShaderNodeKind::Output, [420.0, 0.0]);
        g.link(colour, 0, mix, 0).unwrap();
        g.link(other, 0, mix, 1).unwrap();
        g.link(mix, 0, output, 0).unwrap();
        blend_values.push(g.evaluate(&ctx).base_color);
    }
    assert!(
        (blend_values[0][1] - blend_values[1][1]).abs() > 0.1,
        "Mix factor ignored"
    );
    for pair in blend_values.windows(2).skip(1) {
        assert_ne!(pair[0], pair[1], "Mix modes gave the same colour");
    }

    // Gradient kinds give different colours at different points.
    let mut gradient_colours = Vec::new();
    for kind in GradientKind::ALL {
        let mut g = ShaderGraph::default();
        let gradient = g.add_node(
            ShaderNodeKind::Gradient {
                kind,
                start: [0.0, 0.0, 0.0],
                end: [1.0, 1.0, 1.0],
                position: 0.5,
                amount: 1.0,
            },
            [0.0, 0.0],
        );
        let output = g.add_node(ShaderNodeKind::Output, [220.0, 0.0]);
        g.link(gradient, 0, output, 0).unwrap();
        gradient_colours.push(g.evaluate(&ctx).base_color[0]);
    }
    assert!(gradient_colours.iter().any(|value| *value > 0.05));
    assert!(gradient_colours.iter().any(|value| *value < 0.95));

    // Fresnel changes with the view direction and drives a Mix factor.
    let mut fresnel = ShaderGraph::default();
    let node = fresnel.add_node(
        ShaderNodeKind::Fresnel {
            power: 2.0,
            bias: 0.0,
            strength: 1.0,
        },
        [0.0, 0.0],
    );
    let dark = fresnel.add_node(
        ShaderNodeKind::Colour {
            color: [0.0, 0.0, 0.0],
            alpha: 1.0,
        },
        [0.0, 80.0],
    );
    let white = fresnel.add_node(
        ShaderNodeKind::Colour {
            color: [1.0, 1.0, 1.0],
            alpha: 1.0,
        },
        [0.0, 160.0],
    );
    let mix = fresnel.add_node(
        ShaderNodeKind::Mix {
            mode: MixMode::Mix,
            factor: 0.0,
        },
        [200.0, 40.0],
    );
    let output = fresnel.add_node(ShaderNodeKind::Output, [420.0, 40.0]);
    fresnel.link(dark, 0, mix, 0).unwrap();
    fresnel.link(white, 0, mix, 1).unwrap();
    fresnel.link(node, 0, mix, 2).unwrap();
    fresnel.link(mix, 0, output, 0).unwrap();
    let face = fresnel.evaluate(&ShadeContext {
        view: [0.0, 0.0, 1.0],
        normal: [0.0, 0.0, 1.0],
        ..ctx
    });
    let grazing = fresnel.evaluate(&ShadeContext {
        view: [0.0, -1.0, 0.0],
        normal: [0.0, 0.0, 1.0],
        ..ctx
    });
    assert!(
        grazing.base_color[0] > face.base_color[0] + 0.2,
        "fresnel is flat"
    );

    let mut normal_graph = ShaderGraph::default();
    let normal_node = normal_graph.add_node(
        ShaderNodeKind::Normal {
            map: String::new(),
            strength: 0.8,
            bump: 0.7,
            scale: 6.0,
        },
        [0.0, 0.0],
    );
    let output = normal_graph.add_node(ShaderNodeKind::Output, [220.0, 0.0]);
    normal_graph.link(normal_node, 0, output, 1).unwrap();
    let bent = normal_graph.evaluate(&ctx);
    assert!(
        (bent.normal[0] - ctx.normal[0]).abs() > 1e-4,
        "normal link ignored"
    );

    // Texture node with no image uses its tint, and an image is sampled.
    let mut texture_graph = ShaderGraph::default();
    let tex = texture_graph.add_node(
        ShaderNodeKind::Texture {
            path: String::new(),
            tiling: 1.0,
            tint: [0.4, 0.6, 0.2],
        },
        [0.0, 0.0],
    );
    let output = texture_graph.add_node(ShaderNodeKind::Output, [220.0, 0.0]);
    texture_graph.link(tex, 0, output, 0).unwrap();
    let tinted = texture_graph.evaluate(&ctx);
    // With no image the Texture node samples the built-in checker and tints it.
    assert!(tinted.base_color[1] > 0.3 && tinted.base_color[1] <= 0.6);
    assert!(
        texture_graph
            .export_report([0.0; 3], 0.0)
            .dropped
            .iter()
            .any(|drop| drop.node == "texture")
    );

    // Type mismatches and cycles are refused with a clear message.
    let mut bad = ShaderGraph::default();
    let colour = bad.add_node(
        ShaderNodeKind::Colour {
            color: [1.0; 3],
            alpha: 1.0,
        },
        [0.0, 0.0],
    );
    let output = bad.add_node(ShaderNodeKind::Output, [220.0, 0.0]);
    assert!(
        bad.link(colour, 0, output, 2).is_err(),
        "colour into roughness must fail"
    );
    assert!(bad.link(colour, 0, output, 0).is_ok());
    let mix = bad.add_node(
        ShaderNodeKind::Mix {
            mode: MixMode::Mix,
            factor: 0.5,
        },
        [100.0, 0.0],
    );
    assert!(bad.link(mix, 0, mix, 0).is_err(), "a self link must fail");
}

fn graph_color(g: &ShaderGraph, ctx: ShadeContext) -> [f32; 3] {
    g.evaluate(&ctx).base_color
}

#[test]
fn changing_a_node_changes_the_real_renderer_pixel() {
    let mut dark = Materials::default();
    dark.shaders.set(
        Target::Bark,
        ShaderGraph::from_values(Target::Bark, Some([0.05, 0.05, 0.05]), Some(0.9), None),
    );
    let mut bright = Materials::default();
    bright.shaders.set(
        Target::Bark,
        ShaderGraph::from_values(Target::Bark, Some([0.95, 0.25, 0.12]), Some(0.25), None),
    );
    let (width, height) = (320usize, 200usize);
    let tree = agent::tree_for(&scene_with(dark.clone()));
    let view_proj = preview::view_projection(tree.bounds, width, height, preview::DEFAULT_AZIMUTH);
    let render = |materials: &Materials| {
        grove::gpu::render(
            &tree,
            materials,
            view_proj,
            [width as u32, height as u32],
            grove::gpu::Backdrop::Scene,
        )
    };
    let a = match render(&dark) {
        Ok(frame) => frame.image,
        Err(error) if grove::gpu::is_no_adapter(&error) => {
            eprintln!("skipping the GPU shader test: {error}");
            return;
        }
        Err(error) => panic!("the GPU render failed: {error}"),
    };
    let b = render(&bright).expect("second GPU render").image;
    let again = render(&dark).expect("repeat GPU render").image;
    assert_eq!(a.as_raw(), again.as_raw(), "shader render is not stable");
    let mut changed = 0usize;
    for (pa, pb) in a.pixels().zip(b.pixels()) {
        let diff = (pa[0] as i32 - pb[0] as i32).abs()
            + (pa[1] as i32 - pb[1] as i32).abs()
            + (pa[2] as i32 - pb[2] as i32).abs();
        if diff > 24 {
            changed += 1;
        }
    }
    assert!(
        changed > 150,
        "changing the bark Colour node changed only {changed} pixels in the real renderer"
    );

    // A noise graph differs from its own flat colour, so the procedural layer
    // in the viewport shader also reaches the pixel.
    let mut noisy = Materials::default();
    noisy.shaders.set(
        Target::Bark,
        ShaderGraph::from_values(
            Target::Bark,
            Some([0.95, 0.25, 0.12]),
            Some(0.25),
            Some(0.8),
        ),
    );
    let flat = render(&bright).expect("flat render").image;
    let textured = render(&noisy).expect("noisy render").image;
    let mut noise_changed = 0usize;
    for (pa, pb) in flat.pixels().zip(textured.pixels()) {
        let diff = (pa[0] as i32 - pb[0] as i32).abs()
            + (pa[1] as i32 - pb[1] as i32).abs()
            + (pa[2] as i32 - pb[2] as i32).abs();
        if diff > 12 {
            noise_changed += 1;
        }
    }
    assert!(
        noise_changed > 60,
        "the Noise node changed only {noise_changed} pixels in the real renderer"
    );
}

#[test]
fn exports_carry_exportable_graphs_and_bake_the_rest_with_a_report() {
    let dir = tempfile::tempdir().expect("temp dir");

    // With exportable nodes only: exact base colour and roughness in glTF.
    let exact_graph =
        ShaderGraph::from_values(Target::Bark, Some([0.30, 0.50, 0.20]), Some(0.35), None);
    let exact_report = exact_graph.export_report([0.5; 3], 0.0);
    assert!(exact_report.exportable && !exact_report.baked);
    assert!(exact_report.dropped.is_empty());
    assert!(exact_report.summary.contains("glTF exact"));
    let exact_materials = graph_materials(Target::Bark, exact_graph.clone());
    let exact_tree = agent::tree_for(&scene_with(exact_materials.clone()));
    let exact_path = dir.path().join("exact.glb");
    export::export_gltf(&exact_path, &exact_tree, &exact_materials).expect("exact gltf");
    let exact_doc = glb_json(&std::fs::read(&exact_path).expect("glb"));
    let bark = material(&exact_doc, "bark");
    let pbr = &bark["pbrMetallicRoughness"];
    assert!((pbr["roughnessFactor"].as_f64().unwrap() - 0.35).abs() < 1e-4);
    let factor = pbr["baseColorFactor"].as_array().unwrap();
    let expected = [0.30f32, 0.50, 0.20].map(grove::tree::model::srgb_to_linear);
    for (got, want) in factor.iter().zip(expected) {
        assert!(
            (got.as_f64().unwrap() as f32 - want).abs() < 1e-3,
            "baseColorFactor {factor:?} != linear {expected:?}"
        );
    }
    let shader = &bark["extras"]["grove"]["shader"];
    assert_eq!(shader["exportable"], true);
    assert_eq!(shader["baked"], false);
    assert_eq!(shader["dropped"].as_array().unwrap().len(), 0);
    assert!(shader["graph"]["nodes"].is_array());
    // The leaves material has no graph, so it has no shader extras.
    assert!(material(&exact_doc, "leaves").get("extras").is_none());

    // Without exportable nodes: the preset bakes into glTF, with every drop
    // listed in the extras and in the human-readable report.
    let mut baked_materials = Materials::default();
    baked_materials
        .shaders
        .set(Target::Bark, ShaderGraph::preset(Target::Bark));
    baked_materials
        .shaders
        .set(Target::Leaf, ShaderGraph::preset(Target::Leaf));
    let baked_tree = agent::tree_for(&scene_with(baked_materials.clone()));
    let baked_path = dir.path().join("baked.glb");
    export::export_gltf(&baked_path, &baked_tree, &baked_materials).expect("baked gltf");
    let doc = glb_json(&std::fs::read(&baked_path).expect("glb"));
    let bark = material(&doc, "bark");
    let pbr = &bark["pbrMetallicRoughness"];
    let roughness = pbr["roughnessFactor"].as_f64().unwrap();
    assert!(
        (0.02..=1.0).contains(&roughness),
        "baked roughness {roughness}"
    );
    let factor = pbr["baseColorFactor"].as_array().unwrap();
    for channel in factor {
        let value = channel.as_f64().unwrap();
        assert!((0.0..=1.0).contains(&value), "baked colour {factor:?}");
    }
    let shader = &bark["extras"]["grove"]["shader"];
    assert_eq!(shader["exportable"], false);
    assert_eq!(shader["baked"], true);
    let dropped = shader["dropped"].as_array().unwrap();
    assert!(dropped.len() >= 4, "drops were silent: {shader}");
    for drop in dropped {
        assert!(!drop["reason"].as_str().unwrap().is_empty());
        assert!(!drop["label"].as_str().unwrap().is_empty());
    }
    assert!(shader["report"].as_str().unwrap().contains("drop Noise"));
    assert!(shader["graph"]["nodes"].as_array().unwrap().len() >= 6);

    let leaves = material(&doc, "leaves");
    let leaf_shader = &leaves["extras"]["grove"]["shader"];
    assert_eq!(leaf_shader["baked"], true);
    assert!(leaf_shader["translucency"].as_f64().unwrap() > 0.1);
    assert!(
        leaf_shader["dropped"]
            .as_array()
            .unwrap()
            .iter()
            .any(|drop| drop["node"] == "translucency")
    );

    // OBJ/MTL: the baked Kd colour and roughness, plus the drop comments.
    let obj_path = dir.path().join("baked.obj");
    export::export_obj(&obj_path, &baked_tree, &baked_materials).expect("baked obj");
    let mtl = std::fs::read_to_string(dir.path().join("baked.mtl")).expect("mtl");
    assert!(mtl.contains("newmtl Bark"), "{mtl}");
    assert!(
        mtl.contains("# grove_shader bark exportable false"),
        "{mtl}"
    );
    assert!(mtl.contains("# grove_shader bark dropped noise"), "{mtl}");
    assert!(
        mtl.contains("# grove_shader leaf exportable false"),
        "{mtl}"
    );
    assert!(
        mtl.contains("# grove_shader leaf dropped translucency"),
        "{mtl}"
    );
    let report_lines = baked_materials.shader_report_lines();
    assert!(
        report_lines
            .iter()
            .any(|line| line.contains("Shader graph (bark)"))
    );
    assert!(report_lines.iter().any(|line| line.contains("drop Mix")));

    // A snow graph sets the snow cover and its material colour and roughness.
    let mut snow_materials = Materials::default();
    let mut snow = ShaderGraph::preset(Target::Snow);
    snow.set_values(Some([0.80, 0.88, 0.98]), Some(0.30), Some(0.0));
    snow_materials.shaders.set(Target::Snow, snow);
    assert!(snow_materials.effective_snow() > 0.1);
    let snow_tree = agent::tree_for(&scene_with(snow_materials.clone()));
    let snow_path = dir.path().join("snow.glb");
    export::export_gltf(&snow_path, &snow_tree, &snow_materials).expect("snow gltf");
    let snow_doc = glb_json(&std::fs::read(&snow_path).expect("snow glb"));
    let snow_mat = snow_doc["materials"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["name"] == "snow")
        .expect("snow material from the snow graph");
    assert_eq!(snow_mat["extras"]["grove"]["shader"]["baked"], true);
    let snow_factor = snow_mat["pbrMetallicRoughness"]["baseColorFactor"][0]
        .as_f64()
        .unwrap();
    assert!(snow_factor > 0.5, "snow base colour {snow_factor}");
}

#[test]
fn previews_billboards_cli_and_mcp_use_the_shader_graphs() {
    // Software preview and billboard bake react to a bark graph.
    let plain = Materials::default();
    let mut shader = Materials::default();
    let mut bark = ShaderGraph::preset(Target::Bark);
    bark.set_values(Some([0.75, 0.35, 0.15]), Some(0.4), Some(0.6));
    shader.shaders.set(Target::Bark, bark);
    let tree = agent::tree_for(&scene_with(plain.clone()));
    let plain_preview = preview::render_tree_materials(&tree, &plain, 96, 96, tree.bounds);
    let shader_preview = preview::render_tree_materials(&tree, &shader, 96, 96, tree.bounds);
    assert_ne!(
        plain_preview.as_raw(),
        shader_preview.as_raw(),
        "software preview ignored the shader graph"
    );
    let again = preview::render_tree_materials(&tree, &shader, 96, 96, tree.bounds);
    assert_eq!(
        shader_preview.as_raw(),
        again.as_raw(),
        "preview not stable"
    );
    let plain_bake = billboard::bake_with(&tree, &plain, 2).expect("plain billboard");
    let shader_bake = billboard::bake_with(&tree, &shader, 2).expect("shader billboard");
    assert_ne!(
        plain_bake.texture.as_raw(),
        shader_bake.texture.as_raw(),
        "billboard bake ignored the shader graph"
    );

    // CLI: make a scene with a tweaked bark graph, export with a leaf graph
    // file and read the report lines from the export output.
    let dir = tempfile::tempdir().expect("temp dir");
    let scene_path = dir.path().join("cli_shader.json");
    let output = grove(&[
        "new",
        "--preset",
        "oak",
        "--shader-preset",
        "bark",
        "--shader-colour",
        "0.7,0.3,0.2",
        "--shader-roughness",
        "0.4",
        "--shader-noise",
        "0.5",
        "--out",
        scene_path.to_str().expect("scene"),
    ]);
    assert!(
        output.status.success(),
        "new failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let scene_value: Value =
        serde_json::from_str(&std::fs::read_to_string(&scene_path).expect("scene")).unwrap();
    let bark_json = &scene_value["materials"]["shaders"]["bark"];
    assert_eq!(bark_json["target"].as_str(), Some("bark"));
    assert!(bark_json["nodes"].as_array().unwrap().len() >= 6);

    let leaf_graph = ShaderGraph::preset(Target::Leaf);
    let leaf_path = dir.path().join("leaf.graph.json");
    leaf_graph.save(&leaf_path).expect("save leaf graph");
    let glb = dir.path().join("cli_shader.glb");
    let output = grove(&[
        "export",
        scene_path.to_str().expect("scene"),
        "--format",
        "glb",
        "--out",
        glb.to_str().expect("glb"),
        "--shader-target",
        "leaf",
        "--shader-graph",
        leaf_path.to_str().expect("graph"),
    ]);
    assert!(
        output.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Shader graph (bark)"),
        "missing bark report: {stdout}"
    );
    assert!(
        stdout.contains("Shader graph (leaf)"),
        "missing leaf report: {stdout}"
    );
    assert!(
        stdout.contains("drop Noise"),
        "drops were not reported: {stdout}"
    );
    let doc = glb_json(&std::fs::read(&glb).expect("glb"));
    assert_eq!(
        material(&doc, "bark")["extras"]["grove"]["shader"]["baked"],
        true
    );
    assert_eq!(
        material(&doc, "leaves")["extras"]["grove"]["shader"]["baked"],
        true
    );

    // CLI render also accepts a shader graph and writes a PNG.
    let png = dir.path().join("cli_shader.png");
    let output = grove(&[
        "render",
        scene_path.to_str().expect("scene"),
        "--out",
        png.to_str().expect("png"),
        "--size",
        "160x120",
        "--shader-preset",
        "bogus",
    ]);
    assert!(!output.status.success(), "a bad shader preset must fail");
    let output = grove(&[
        "render",
        scene_path.to_str().expect("scene"),
        "--out",
        png.to_str().expect("png"),
        "--size",
        "160x120",
        "--shader-target",
        "leaf",
        "--shader-preset",
        "leaf",
    ]);
    assert!(
        output.status.success(),
        "render failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(png.is_file() && std::fs::metadata(&png).unwrap().len() > 500);

    // MCP: new_tree takes shader options and tools/list documents them.
    let mcp_scene = dir.path().join("mcp_shader.json");
    let mcp_png = dir.path().join("mcp_shader.png");
    let mut child = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start grove --mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
    let mut send = |message: Value| {
        writeln!(stdin, "{}", serde_json::to_string(&message).expect("json")).expect("write");
        stdin.flush().expect("flush");
    };
    let mut read = || -> Value {
        let mut line = String::new();
        stdout.read_line(&mut line).expect("read");
        serde_json::from_str(&line).expect("mcp json")
    };
    send(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "grove-test", "version": "1" },
        },
    }));
    let _ = read();
    send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    send(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "new_tree",
            "arguments": {
                "preset": "oak",
                "shader_target": "bark",
                "shader_preset": "bark",
                "shader_colour": "#b05a33",
                "shader_roughness": 0.45,
                "shader_noise": 0.5,
                "out": mcp_scene.to_str().expect("scene"),
            },
        },
    }));
    let created = read();
    assert_eq!(created["result"]["isError"], false, "{created}");
    let saved: Value =
        serde_json::from_str(&std::fs::read_to_string(&mcp_scene).expect("mcp scene")).unwrap();
    let bark_json = &saved["materials"]["shaders"]["bark"];
    assert_eq!(bark_json["target"].as_str(), Some("bark"));
    assert!(bark_json["nodes"].as_array().unwrap().len() >= 6);

    send(json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": "render_preview",
            "arguments": {
                "out": mcp_png.to_str().expect("png"),
                "size": "160x120",
                "shader_target": "leaf",
                "shader_preset": "leaf",
                "shader_colour": [0.2, 0.7, 0.2],
            },
        },
    }));
    let rendered = read();
    assert_eq!(rendered["result"]["isError"], false, "{rendered}");
    assert!(mcp_png.is_file());

    send(json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "tools/list",
        "params": {},
    }));
    let listed = read();
    let tools = listed["result"]["tools"].as_array().expect("tools");
    for name in ["new_tree", "export", "render_preview", "preset_save"] {
        let tool = tools
            .iter()
            .find(|tool| tool["name"] == name)
            .unwrap_or_else(|| panic!("missing tool {name}"));
        let properties = &tool["inputSchema"]["properties"];
        for key in [
            "shader_graph",
            "shader_target",
            "shader_preset",
            "shader_colour",
            "shader_roughness",
            "shader_noise",
        ] {
            assert!(
                properties.get(key).is_some(),
                "{name} schema is missing {key}"
            );
        }
    }
    let _ = child.kill();
}
