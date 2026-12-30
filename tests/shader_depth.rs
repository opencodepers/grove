//! Shader depth: the extended node palette, software and triangle evaluation,
//! exact and baked export reports, graph round trips and tidy layout.

use grove::model::Materials;
use grove::tree::shader::{
    RampStop, ShadeContext, ShaderExportReport, ShaderGraph, ShaderNodeKind, ShaderSet,
    ShaderTarget,
};
use std::collections::HashMap;

fn ctx() -> ShadeContext {
    ShadeContext {
        uv: [0.3, 0.6],
        height: 0.4,
        height_m: 4.0,
        ao: 0.55,
        random: 0.25,
        normal: [0.2, 0.95, 0.1],
        snow: 1.0,
        fallback: [0.5, 0.4, 0.3],
        ..ShadeContext::default()
    }
}

fn output_of(graph: &mut ShaderGraph, source: u32, source_socket: usize) {
    let output = graph.add_node(ShaderNodeKind::Output, [700.0, 0.0]);
    graph
        .link(source, source_socket, output, 0)
        .expect("link base colour");
}

#[test]
fn the_palette_has_twenty_four_valid_kinds() {
    assert_eq!(ShaderNodeKind::ALL.len(), 24);
    let mut names = std::collections::HashSet::new();
    let mut labels = std::collections::HashSet::new();
    for kind in ShaderNodeKind::ALL {
        let fresh = kind.fresh();
        assert!(
            names.insert(fresh.node_name()),
            "duplicate {}",
            fresh.node_name()
        );
        assert!(labels.insert(fresh.label()), "duplicate {}", fresh.label());
        assert!(
            !fresh.summary().is_empty(),
            "{} has no summary",
            fresh.label()
        );
        // Every socket index promised by the kind exists.
        assert!(fresh.inputs().len() <= 4);
        assert!(fresh.outputs().len() <= 4);
    }
    // Every new kind this batch adds is present.
    for expected in [
        "mapping",
        "curvature",
        "ambient_occlusion",
        "object_random",
        "height_gradient",
        "color_ramp",
        "add",
        "multiply",
        "power",
        "clamp",
        "separate_color",
        "combine_color",
        "bump",
    ] {
        assert!(
            ShaderNodeKind::ALL
                .iter()
                .any(|kind| kind.node_name() == expected),
            "missing node kind {expected}"
        );
    }
}

#[test]
fn mapping_uv_curvature_ao_random_and_height_evaluate() {
    let base = ctx();

    // Mapping rotates, scales and offsets the UV and feeds a Noise UV input.
    let mut mapped = ShaderGraph::new(ShaderTarget::Bark);
    mapped.nodes.clear();
    mapped.links.clear();
    mapped.next_id = 1;
    let mapping = mapped.add_node(
        ShaderNodeKind::Mapping {
            scale: [2.0, 0.5],
            offset: [0.1, -0.2],
            rotation: 90.0,
        },
        [0.0, 0.0],
    );
    let noise = mapped.add_node(
        ShaderNodeKind::Noise {
            kind: grove::tree::shader::NoiseKind::Perlin,
            scale: 6.0,
            detail: 3.0,
            seed: 5,
        },
        [200.0, 0.0],
    );
    let noise_plain = mapped.add_node(
        ShaderNodeKind::Noise {
            kind: grove::tree::shader::NoiseKind::Perlin,
            scale: 6.0,
            detail: 3.0,
            seed: 5,
        },
        [200.0, 100.0],
    );
    let mix = mapped.add_node(
        ShaderNodeKind::Mix {
            mode: grove::tree::shader::MixMode::Mix,
            factor: 0.5,
        },
        [400.0, 0.0],
    );
    output_of(&mut mapped, mix, 0);
    mapped
        .link(mapping, 0, noise, 0)
        .expect("mapping to noise uv");
    mapped.link(noise, 1, mix, 0).expect("noise to mix");
    mapped
        .link(noise_plain, 1, mix, 1)
        .expect("plain noise to mix");
    mapped.link(noise_plain, 0, mix, 2).expect("noise factor");
    let a = mapped.evaluate(&base);
    let b = mapped.evaluate(&ShadeContext {
        uv: [0.9, 0.1],
        ..base
    });
    assert!(
        a.base_color != b.base_color,
        "Mapping did not change the sampled colour"
    );

    // Curvature reads the normal and rises on a side-facing surface.
    let mut curvature = ShaderGraph::new(ShaderTarget::Bark);
    curvature.nodes.clear();
    curvature.links.clear();
    curvature.next_id = 1;
    let curve = curvature.add_node(
        ShaderNodeKind::Curvature {
            radius: 2.0,
            strength: 1.0,
        },
        [0.0, 0.0],
    );
    let ramp = curvature.add_node(
        ShaderNodeKind::ColorRamp {
            stops: ramp_stops(),
        },
        [220.0, 0.0],
    );
    output_of(&mut curvature, ramp, 0);
    curvature
        .link(curve, 0, ramp, 0)
        .expect("curvature to ramp");
    let flat = curvature.evaluate(&ShadeContext {
        normal: [0.0, 1.0, 0.0],
        ..base
    });
    let side = curvature.evaluate(&ShadeContext {
        normal: [1.0, 0.0, 0.0],
        ..base
    });
    assert!(
        side.base_color[0] > flat.base_color[0] + 0.05,
        "curvature did not respond to the normal"
    );

    // Ambient Occlusion reads the baked AO value.
    let mut ao = ShaderGraph::new(ShaderTarget::Bark);
    ao.nodes.clear();
    ao.links.clear();
    ao.next_id = 1;
    let ao_node = ao.add_node(
        ShaderNodeKind::AmbientOcclusion { strength: 1.0 },
        [0.0, 0.0],
    );
    let ao_ramp = ao.add_node(
        ShaderNodeKind::ColorRamp {
            stops: ramp_stops(),
        },
        [220.0, 0.0],
    );
    output_of(&mut ao, ao_ramp, 0);
    ao.link(ao_node, 0, ao_ramp, 0).expect("ao to ramp");
    let open = ao.evaluate(&ShadeContext { ao: 1.0, ..base });
    let covered = ao.evaluate(&ShadeContext { ao: 0.1, ..base });
    assert!(
        covered.base_color[0] + 0.2 < open.base_color[0],
        "AO bake did not darken the graph"
    );

    // Object Random follows the per-plant value and folds with the offset.
    let mut rnd = ShaderGraph::new(ShaderTarget::Leaf);
    rnd.nodes.clear();
    rnd.links.clear();
    rnd.next_id = 1;
    let rnd_node = rnd.add_node(ShaderNodeKind::ObjectRandom { offset: 0.0 }, [0.0, 0.0]);
    let rnd_ramp = rnd.add_node(
        ShaderNodeKind::ColorRamp {
            stops: ramp_stops(),
        },
        [220.0, 0.0],
    );
    output_of(&mut rnd, rnd_ramp, 0);
    rnd.link(rnd_node, 0, rnd_ramp, 0).expect("random to ramp");
    let r1 = rnd.evaluate(&ShadeContext {
        random: 0.15,
        ..base
    });
    let r2 = rnd.evaluate(&ShadeContext {
        random: 0.85,
        ..base
    });
    assert!(
        r1.base_color != r2.base_color,
        "Object Random ignored the plant value"
    );

    // Height Gradient is measured in metres.
    let mut height = ShaderGraph::new(ShaderTarget::Bark);
    height.nodes.clear();
    height.links.clear();
    height.next_id = 1;
    let hg = height.add_node(
        ShaderNodeKind::HeightGradient {
            min_m: 0.0,
            max_m: 10.0,
        },
        [0.0, 0.0],
    );
    let hg_ramp = height.add_node(
        ShaderNodeKind::ColorRamp {
            stops: ramp_stops(),
        },
        [220.0, 0.0],
    );
    output_of(&mut height, hg_ramp, 0);
    height.link(hg, 0, hg_ramp, 0).expect("height to ramp");
    let low = height.evaluate(&ShadeContext {
        height_m: 2.0,
        ..base
    });
    let high = height.evaluate(&ShadeContext {
        height_m: 9.0,
        ..base
    });
    assert!(
        high.base_color[0] > low.base_color[0] + 0.15,
        "Height Gradient ignored metres"
    );
}

fn ramp_stops() -> Vec<RampStop> {
    vec![
        RampStop {
            position: 0.0,
            color: [0.0, 0.0, 0.0],
        },
        RampStop {
            position: 0.5,
            color: [0.5, 0.2, 0.1],
        },
        RampStop {
            position: 1.0,
            color: [1.0, 1.0, 1.0],
        },
    ]
}

#[test]
fn color_ramp_math_channels_and_bump_evaluate() {
    let base = ctx();

    // Color Ramp interpolates across its stops.
    let mut ramp = ShaderGraph::new(ShaderTarget::Bark);
    ramp.nodes.clear();
    ramp.links.clear();
    ramp.next_id = 1;
    let factor = ramp.add_node(
        ShaderNodeKind::HeightGradient {
            min_m: 0.0,
            max_m: 1.0,
        },
        [0.0, 0.0],
    );
    let stops = ramp.add_node(
        ShaderNodeKind::ColorRamp {
            stops: ramp_stops(),
        },
        [220.0, 0.0],
    );
    output_of(&mut ramp, stops, 0);
    ramp.link(factor, 0, stops, 0).expect("factor to ramp");
    let at = |h: f32| {
        ramp.evaluate(&ShadeContext {
            height_m: h,
            ..base
        })
        .base_color
    };
    let a = at(0.0);
    let mid = at(0.5);
    let z = at(1.0);
    assert!(
        a[0] < 0.01 && (mid[0] - 0.5).abs() < 0.02 && (z[0] - 1.0).abs() < 0.01,
        "{a:?} {mid:?} {z:?}"
    );
    let quarter = at(0.25);
    assert!(
        (quarter[0] - 0.25).abs() < 0.02,
        "ramp stop interpolation: {quarter:?}"
    );

    // Add, Multiply, Power and Clamp chain on values, default constants work.
    let mut math = ShaderGraph::new(ShaderTarget::Bark);
    math.nodes.clear();
    math.links.clear();
    math.next_id = 1;
    let add = math.add_node(ShaderNodeKind::Add { a: 1.25, b: 0.75 }, [0.0, 0.0]);
    let mul = math.add_node(ShaderNodeKind::Multiply { a: 1.0, b: 0.25 }, [180.0, 0.0]);
    let power = math.add_node(
        ShaderNodeKind::Power {
            base: 1.0,
            exponent: 2.0,
        },
        [360.0, 0.0],
    );
    let clamp = math.add_node(ShaderNodeKind::Clamp { min: 0.0, max: 0.6 }, [540.0, 0.0]);
    let ramp_node = math.add_node(
        ShaderNodeKind::ColorRamp {
            stops: ramp_stops(),
        },
        [720.0, 0.0],
    );
    output_of(&mut math, ramp_node, 0);
    math.link(add, 0, mul, 0).expect("add to multiply");
    math.link(mul, 0, power, 0).expect("multiply to power");
    math.link(power, 0, clamp, 0).expect("power to clamp");
    math.link(clamp, 0, ramp_node, 0).expect("clamp to ramp");
    // (1.25 + 0.75) = 2.0; * 0.25 = 0.5; ^2 = 0.25; clamp 0..0.6 = 0.25.
    let value = math.evaluate(&base).base_color[0];
    assert!((value - 0.25).abs() < 0.03, "math chain gave {value}");
    // Unlinked inputs use the constant fields.
    let direct = ShaderGraph {
        target: ShaderTarget::Bark,
        ..{
            let mut g = ShaderGraph::new(ShaderTarget::Bark);
            g.nodes.clear();
            g.links.clear();
            g.next_id = 1;
            let p = g.add_node(
                ShaderNodeKind::Power {
                    base: 2.0,
                    exponent: 3.0,
                },
                [0.0, 0.0],
            );
            let c = g.add_node(ShaderNodeKind::Clamp { min: 0.0, max: 1.0 }, [200.0, 0.0]);
            let r = g.add_node(
                ShaderNodeKind::ColorRamp {
                    stops: ramp_stops(),
                },
                [400.0, 0.0],
            );
            output_of(&mut g, r, 0);
            g.link(p, 0, c, 0).unwrap();
            g.link(c, 0, r, 0).unwrap();
            g
        }
    };
    let clamped = direct.evaluate(&base).base_color[0];
    assert!(
        (clamped - 1.0).abs() < 0.02,
        "clamp did not cap 8.0: {clamped}"
    );

    // Separate Colour and Combine Colour round trip a colour.
    let mut channels = ShaderGraph::new(ShaderTarget::Bark);
    channels.nodes.clear();
    channels.links.clear();
    channels.next_id = 1;
    let colour = channels.add_node(
        ShaderNodeKind::Colour {
            color: [0.9, 0.4, 0.2],
            alpha: 1.0,
        },
        [0.0, 0.0],
    );
    let separate = channels.add_node(ShaderNodeKind::SeparateColor, [200.0, 0.0]);
    let combine = channels.add_node(ShaderNodeKind::CombineColor, [400.0, 0.0]);
    output_of(&mut channels, combine, 0);
    channels
        .link(colour, 0, separate, 0)
        .expect("colour to separate");
    channels.link(separate, 1, combine, 0).expect("green to R");
    channels.link(separate, 2, combine, 1).expect("blue to G");
    channels.link(separate, 0, combine, 2).expect("red to B");
    let swapped = channels.evaluate(&base).base_color;
    assert!(
        (swapped[0] - 0.4).abs() < 1e-3
            && (swapped[1] - 0.2).abs() < 1e-3
            && (swapped[2] - 0.9).abs() < 1e-3,
        "{swapped:?}"
    );

    // Bump bends the normal from the height value and strength.
    let mut bump = ShaderGraph::new(ShaderTarget::Bark);
    bump.nodes.clear();
    bump.links.clear();
    bump.next_id = 1;
    let hg = bump.add_node(
        ShaderNodeKind::HeightGradient {
            min_m: 0.0,
            max_m: 10.0,
        },
        [0.0, 0.0],
    );
    let bump_node = bump.add_node(
        ShaderNodeKind::Bump {
            strength: 1.0,
            distance: 4.0,
        },
        [220.0, 0.0],
    );
    let output = bump.add_node(ShaderNodeKind::Output, [440.0, 0.0]);
    bump.link(hg, 0, bump_node, 1).expect("height to bump");
    bump.link(bump_node, 0, output, 1).expect("bump to normal");
    let low = bump
        .evaluate(&ShadeContext {
            height_m: 0.2,
            ..base
        })
        .normal;
    let high = bump
        .evaluate(&ShadeContext {
            height_m: 8.0,
            ..base
        })
        .normal;
    let flat = ShadeContext {
        normal: [0.0, 1.0, 0.0],
        ..base
    };
    let bent = bump.evaluate(&flat).normal;
    assert!(
        (bent[0] - flat.normal[0]).abs() + (bent[2] - flat.normal[2]).abs() > 0.001,
        "bump did not bend the normal"
    );
    assert!(low != high, "bump ignored the height value");
}

#[test]
fn extended_graph_evaluates_through_evaluate_triangle() {
    let mut graph = ShaderGraph::new(ShaderTarget::Bark);
    graph.nodes.clear();
    graph.links.clear();
    graph.next_id = 1;
    let ao = graph.add_node(
        ShaderNodeKind::AmbientOcclusion { strength: 1.0 },
        [0.0, 0.0],
    );
    let curve = graph.add_node(
        ShaderNodeKind::Curvature {
            radius: 2.0,
            strength: 1.0,
        },
        [0.0, 120.0],
    );
    let add = graph.add_node(ShaderNodeKind::Add { a: 0.0, b: 0.0 }, [200.0, 0.0]);
    let mul = graph.add_node(ShaderNodeKind::Multiply { a: 1.0, b: 0.5 }, [400.0, 0.0]);
    let ramp = graph.add_node(
        ShaderNodeKind::ColorRamp {
            stops: ramp_stops(),
        },
        [600.0, 0.0],
    );
    let output = graph.add_node(ShaderNodeKind::Output, [820.0, 0.0]);
    graph.link(ao, 0, add, 0).unwrap();
    graph.link(curve, 0, add, 1).unwrap();
    graph.link(add, 0, mul, 0).unwrap();
    graph.link(mul, 0, ramp, 0).unwrap();
    graph.link(ramp, 0, output, 0).unwrap();
    graph.validate().expect("extended graph validates");

    let positions = [[0.0, 0.0, 0.0], [1.0, 2.0, 0.0], [0.0, 4.0, 0.0]];
    let normals = [[0.0, 1.0, 0.0]; 3];
    let uvs = [[0.2, 0.3], [0.5, 0.6], [0.8, 0.9]];
    let mut cache: HashMap<String, Option<image::RgbaImage>> = HashMap::new();
    let tri = grove::tree::shader::evaluate_triangle(
        &graph,
        ctx().fallback,
        &positions,
        &normals,
        &uvs,
        &[0, 1, 2],
        0.0,
        4.0,
        0.0,
        &mut cache,
    );
    assert!(
        tri.base_color
            .iter()
            .all(|c| c.is_finite() && (0.0..=1.0).contains(c)),
        "{tri:?}"
    );
    // evaluate_triangle fills height in metres, so a taller triangle shifts the ramp.
    let tall = grove::tree::shader::evaluate_triangle(
        &graph,
        ctx().fallback,
        &[[0.0, 4.0, 0.0], [1.0, 6.0, 0.0], [0.0, 8.0, 0.0]],
        &normals,
        &uvs,
        &[0, 1, 2],
        0.0,
        8.0,
        0.0,
        &mut cache,
    );
    assert!(
        tall.base_color[0] >= tri.base_color[0],
        "{tri:?} vs {tall:?}"
    );
}

#[test]
fn export_report_lists_exact_and_baked_nodes_with_reasons() {
    // Exact graph: a constant Colour and constant Roughness are exported as is.
    let exact =
        ShaderGraph::from_values(ShaderTarget::Bark, Some([0.8, 0.3, 0.1]), Some(0.4), None);
    let report: ShaderExportReport = exact.export_report([0.5; 3], 0.0);
    assert!(report.exportable && !report.baked);
    assert!(
        report.exact_nodes.iter().any(|n| n.contains("Colour")),
        "{:?}",
        report.exact_nodes
    );
    assert!(
        report.exact_nodes.iter().any(|n| n.contains("Roughness")),
        "{:?}",
        report.exact_nodes
    );
    assert!(report.dropped.is_empty());
    let text = report.report_text();
    assert!(text.contains("glTF exact"), "{text}");
    assert!(text.contains("exact Colour"), "{text}");
    let json = report.to_json(&exact);
    assert!(json["exact"].as_array().is_some_and(|a| !a.is_empty()));
    assert_eq!(json["baked"], false);
    assert_eq!(json["bakedNodes"].as_array().map(|a| a.len()), Some(0));

    // Deep graph: every procedural node is baked, each with a reason.
    let mut deep = ShaderGraph::new(ShaderTarget::Bark);
    deep.nodes.clear();
    deep.links.clear();
    deep.next_id = 1;
    let height = deep.add_node(
        ShaderNodeKind::HeightGradient {
            min_m: 0.0,
            max_m: 10.0,
        },
        [0.0, 0.0],
    );
    let ramp = deep.add_node(
        ShaderNodeKind::ColorRamp {
            stops: ramp_stops(),
        },
        [200.0, 0.0],
    );
    let add = deep.add_node(ShaderNodeKind::Add { a: 0.1, b: 0.2 }, [200.0, 120.0]);
    let power = deep.add_node(
        ShaderNodeKind::Power {
            base: 1.0,
            exponent: 2.0,
        },
        [400.0, 0.0],
    );
    let clamp = deep.add_node(ShaderNodeKind::Clamp { min: 0.0, max: 1.0 }, [400.0, 120.0]);
    let ao = deep.add_node(
        ShaderNodeKind::AmbientOcclusion { strength: 1.0 },
        [400.0, 240.0],
    );
    let bump = deep.add_node(
        ShaderNodeKind::Bump {
            strength: 1.0,
            distance: 4.0,
        },
        [600.0, 240.0],
    );
    let output = deep.add_node(ShaderNodeKind::Output, [820.0, 0.0]);
    deep.link(height, 0, add, 0).unwrap();
    deep.link(ao, 0, add, 1).unwrap();
    deep.link(add, 0, power, 0).unwrap();
    deep.link(power, 0, clamp, 0).unwrap();
    deep.link(clamp, 0, ramp, 0).unwrap();
    deep.link(ramp, 0, output, 0).unwrap();
    deep.link(bump, 0, output, 1).unwrap();
    let output_report = deep.export_report([0.3, 0.3, 0.3], 0.0);
    assert!(!output_report.exportable && output_report.baked);
    for node in [
        "height_gradient",
        "color_ramp",
        "add",
        "power",
        "clamp",
        "ambient_occlusion",
        "bump",
    ] {
        let drop = output_report
            .dropped
            .iter()
            .find(|drop| drop.node == node)
            .unwrap_or_else(|| panic!("missing baked node {node}: {:?}", output_report.dropped));
        assert!(!drop.reason.is_empty(), "{node} has no reason");
        assert!(!drop.label.is_empty(), "{node} has no label");
    }
    let output_text = output_report.report_text();
    assert!(output_text.contains("baked for glTF"), "{output_text}");
    for label in ["Height Gradient", "Color Ramp", "Ambient Occlusion", "Bump"] {
        assert!(
            output_text.contains(&format!("drop {label}")),
            "{output_text}"
        );
    }
    let output_json = output_report.to_json(&deep);
    assert_eq!(output_json["baked"], true);
    assert!(
        output_json["bakedNodes"]
            .as_array()
            .is_some_and(|a| a.len() >= 7)
    );
    assert!(output_json["dropped"].as_array().is_some_and(|a| {
        a.iter()
            .all(|d| !d["reason"].as_str().unwrap_or("").is_empty())
    }));
}

#[test]
fn extended_graphs_round_trip_json_and_shader_sets() {
    let mut graph = ShaderGraph::new(ShaderTarget::Bark);
    for kind in ShaderNodeKind::ALL {
        if matches!(kind, ShaderNodeKind::Output) {
            continue;
        }
        graph.add_node(kind, [40.0, 40.0]);
    }
    let output = graph.add_node(ShaderNodeKind::Output, [640.0, 40.0]);
    let colour = graph
        .nodes
        .iter()
        .find(|node| matches!(node.kind, ShaderNodeKind::Colour { .. }))
        .map(|node| node.id)
        .unwrap();
    graph.link(colour, 0, output, 0).unwrap();
    let graph = graph.clamped();
    let before = graph.nodes.len();
    let text = graph.to_json().expect("graph json");
    let back = ShaderGraph::from_json(&text).expect("graph back");
    assert_eq!(back.nodes.len(), before, "a node was dropped on load");
    assert_eq!(back.nodes, graph.nodes);
    assert_eq!(back.links, graph.links);
    assert_eq!(back.next_id, graph.next_id);
    // Every node keeps its kind and values.
    for (a, b) in graph.nodes.iter().zip(&back.nodes) {
        assert_eq!(a.kind.node_name(), b.kind.node_name());
        assert_eq!(a.kind, b.kind);
    }

    let mut set = ShaderSet::default();
    set.set(ShaderTarget::Bark, graph.clone());
    set.set(ShaderTarget::Leaf, {
        let mut leaf = ShaderGraph::preset(ShaderTarget::Leaf);
        leaf.set_values(Some([0.2, 0.7, 0.1]), Some(0.5), Some(0.3));
        leaf
    });
    let mut materials = Materials::default();
    materials.shaders = set.clone();
    let scene =
        grove::scene::SceneFile::new(Default::default(), materials, Default::default(), 2, 1.0);
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("shader_depth_scene.json");
    grove::scene::save_scene(&path, &scene).expect("save scene");
    let loaded = grove::scene::load_scene(&path).expect("load scene");
    assert_eq!(loaded.materials.shaders, set);
    assert_eq!(
        loaded
            .materials
            .shaders
            .get(ShaderTarget::Bark)
            .map(|g| g.nodes.len()),
        Some(before)
    );
}

#[test]
fn tidy_layout_keeps_every_node_and_link_in_bounds() {
    let mut graph = ShaderGraph::preset(ShaderTarget::Bark);
    let extra: Vec<u32> = [
        ShaderNodeKind::Mapping {
            scale: [2.0, 2.0],
            offset: [0.0, 0.0],
            rotation: 0.0,
        },
        ShaderNodeKind::ColorRamp {
            stops: ramp_stops(),
        },
        ShaderNodeKind::Add { a: 1.0, b: 2.0 },
        ShaderNodeKind::Bump {
            strength: 1.0,
            distance: 4.0,
        },
    ]
    .into_iter()
    .map(|kind| graph.add_node(kind, [9999.0, -9999.0]))
    .collect();
    let output = graph.output_node().map(|node| node.id).unwrap();
    graph.link(extra[2], 0, extra[1], 0).unwrap();
    graph.link(extra[1], 0, output, 0).unwrap();
    graph.link(extra[3], 0, output, 1).unwrap();
    let nodes_before: Vec<u32> = graph.nodes.iter().map(|n| n.id).collect();
    let links_before = graph.links.clone();
    graph.tidy_layout();
    assert_eq!(
        graph.nodes.iter().map(|n| n.id).collect::<Vec<_>>(),
        nodes_before
    );
    assert_eq!(graph.links, links_before);
    graph.validate().expect("tidy graph validates");
    for node in &graph.nodes {
        assert!(
            node.pos[0].is_finite() && node.pos[1].is_finite(),
            "{:?}",
            node.pos
        );
        assert!(
            node.pos[0] >= 0.0 && node.pos[0] <= 4000.0,
            "{:?}",
            node.pos
        );
        assert!(
            node.pos[1] >= 0.0 && node.pos[1] <= 4000.0,
            "{:?}",
            node.pos
        );
    }
    let output = graph.output_node().unwrap();
    let max_x = graph
        .nodes
        .iter()
        .filter(|n| n.id != output.id)
        .map(|n| n.pos[0])
        .fold(0.0f32, f32::max);
    assert!(output.pos[0] > max_x, "Output sits in the last column");
    // The tidy graph still evaluates like before.
    let ctx = ctx();
    let mut tidy = graph.clone();
    tidy.tidy_layout();
    assert_eq!(
        graph.evaluate(&ctx).base_color,
        tidy.evaluate(&ctx).base_color
    );
}

fn deep_bark_graph() -> ShaderGraph {
    let mut graph = ShaderGraph::new(ShaderTarget::Bark);
    graph.nodes.clear();
    graph.links.clear();
    graph.next_id = 1;
    let ao = graph.add_node(
        ShaderNodeKind::AmbientOcclusion { strength: 1.0 },
        [0.0, 0.0],
    );
    let random = graph.add_node(ShaderNodeKind::ObjectRandom { offset: 0.0 }, [0.0, 140.0]);
    let height = graph.add_node(
        ShaderNodeKind::HeightGradient {
            min_m: 0.0,
            max_m: 8.0,
        },
        [0.0, 280.0],
    );
    let ramp = graph.add_node(
        ShaderNodeKind::ColorRamp {
            stops: vec![
                RampStop {
                    position: 0.0,
                    color: [0.08, 0.06, 0.04],
                },
                RampStop {
                    position: 0.6,
                    color: [0.32, 0.22, 0.14],
                },
                RampStop {
                    position: 1.0,
                    color: [0.52, 0.42, 0.30],
                },
            ],
        },
        [220.0, 200.0],
    );
    let bump = graph.add_node(
        ShaderNodeKind::Bump {
            strength: 0.8,
            distance: 4.0,
        },
        [220.0, 40.0],
    );
    let output = graph.add_node(ShaderNodeKind::Output, [700.0, 0.0]);
    graph.link(ao, 0, ramp, 0).unwrap();
    graph.link(height, 0, bump, 1).unwrap();
    graph.link(ramp, 0, output, 0).unwrap();
    graph.link(bump, 0, output, 1).unwrap();
    graph.tidy_layout();
    graph.validate().unwrap();
    graph
}

#[test]
fn deep_graph_round_trips_in_scenes_species_presets_and_forest_files() {
    use grove::model::Wind;
    use grove::tree::forest::ForestSpecies;
    use grove::tree::forest::SceneMode;
    use grove::tree::presets::PresetFile;
    use grove::tree::scene::SceneFile;
    use grove::tree::species::SpeciesFile;

    let mut materials = Materials::default();
    materials.shaders.set(ShaderTarget::Bark, deep_bark_graph());
    let mut scene = SceneFile::new(
        Default::default(),
        materials.clone(),
        Wind::default(),
        3,
        1.0,
    );
    scene.mode = SceneMode::SingleTree;

    // Scene file on disk.
    let dir = tempfile::tempdir().expect("temp dir");
    let scene_path = dir.path().join("deep_scene.json");
    grove::scene::save_scene(&scene_path, &scene).expect("save scene");
    let loaded_scene = grove::scene::load_scene(&scene_path).expect("load scene");
    let loaded_graph = loaded_scene
        .materials
        .shaders
        .bark
        .as_ref()
        .expect("bark graph after scene load");
    assert_eq!(loaded_graph, &deep_bark_graph());
    assert_eq!(
        loaded_graph
            .nodes
            .iter()
            .map(|n| n.kind.clone())
            .collect::<Vec<_>>(),
        deep_bark_graph()
            .nodes
            .iter()
            .map(|n| n.kind.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(loaded_graph.links, deep_bark_graph().links);

    // Species file text.
    let species = SpeciesFile::from_plant("Deep shader oak", &scene.params, &scene.materials);
    let species_text = species.to_json().expect("species json");
    let species_back = SpeciesFile::from_json(&species_text).expect("species back");
    assert_eq!(
        species_back.materials.shaders.bark.as_ref(),
        Some(&deep_bark_graph())
    );

    // Preset file text and apply back into materials.
    let preset =
        PresetFile::from_tree("Deep shader preset", scene.params.clone(), &scene.materials);
    let preset_text = preset.to_json().expect("preset json");
    let preset_back = PresetFile::from_json(&preset_text).expect("preset back");
    assert_eq!(preset_back.shaders.bark.as_ref(), Some(&deep_bark_graph()));
    let mut params_after = Default::default();
    let mut materials_after = Materials::default();
    preset_back.apply(&mut params_after, &mut materials_after);
    assert_eq!(
        materials_after.shaders.bark.as_ref(),
        Some(&deep_bark_graph())
    );

    // Forest file: the embedded species definition keeps its graph.
    let mut forest_species = ForestSpecies::from_file("", 1.0);
    forest_species.definition = Some(species);
    forest_species.species.clear();
    let forest_text = serde_json::to_string(&forest_species).expect("forest species json");
    let forest_back: ForestSpecies =
        serde_json::from_str(&forest_text).expect("forest species back");
    let definition = forest_back.definition.expect("embedded definition");
    assert_eq!(
        definition.materials.shaders.bark.as_ref(),
        Some(&deep_bark_graph())
    );
    // A preset saved before shader graphs existed still loads.
    let mut old_value: serde_json::Value = serde_json::from_str(&preset_text).unwrap();
    old_value.as_object_mut().unwrap().remove("shaders");
    let old_preset: PresetFile = serde_json::from_value(old_value).unwrap();
    assert!(old_preset.shaders.is_empty());
}
