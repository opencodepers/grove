//! Development tool: the Batch 11 proof pictures into
//! `docs/shots/bakes/`, `docs/shots/shader-depth/` and
//! `docs/shots/lod-materials/`. Every set has 1440x900 and 1280x800 images in
//! the Light and Dark themes.
//!
//! Run with: `cargo run --release --bin render_batch11 [bakes|shader|lod]`

use grove::model::Materials;
use grove::theme::ThemeMode;
use grove::tree::bake::BakeSettings;
use grove::tree::lod_materials::LodBakeSource;
use grove::tree::shader::{RampStop, ShadeContext, ShaderGraph, ShaderNodeKind, ShaderTarget};
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const LEAF_TEXTURE: &str = "assets/textures/leaf.png";
const PRESET: &str = "oak";

fn baked_materials() -> Materials {
    let mut materials = Materials {
        bark_color: [0.38, 0.28, 0.20],
        leaf_color: [0.33, 0.56, 0.20],
        leaf_texture: LEAF_TEXTURE.to_owned(),
        leaf_translucency: 0.5,
        bark_bump: 0.85,
        leaf_normal: 0.8,
        ..Materials::default()
    };
    materials.bakes = BakeSettings {
        ao: true,
        normal_map: true,
        resolution: 256,
        strength: 0.8,
    };
    materials
}

fn shader_materials() -> Materials {
    let mut materials = Materials {
        bark_color: [0.40, 0.30, 0.22],
        leaf_color: [0.34, 0.58, 0.21],
        leaf_texture: LEAF_TEXTURE.to_owned(),
        leaf_translucency: 0.55,
        subsurface: 0.35,
        bark_bump: 0.55,
        ..Materials::default()
    };
    let mut bark = ShaderGraph::preset(ShaderTarget::Bark);
    bark.nodes.clear();
    bark.links.clear();
    bark.next_id = 1;
    let mapping = bark.add_node(
        ShaderNodeKind::Mapping {
            scale: [2.0, 0.6],
            offset: [0.1, -0.2],
            rotation: 18.0,
        },
        [0.0, 0.0],
    );
    let ao = bark.add_node(
        ShaderNodeKind::AmbientOcclusion { strength: 1.0 },
        [0.0, 140.0],
    );
    let random = bark.add_node(ShaderNodeKind::ObjectRandom { offset: 0.0 }, [0.0, 280.0]);
    let height = bark.add_node(
        ShaderNodeKind::HeightGradient {
            min_m: 0.0,
            max_m: 8.0,
        },
        [0.0, 420.0],
    );
    let noise = bark.add_node(
        ShaderNodeKind::Noise {
            kind: grove::tree::shader::NoiseKind::Perlin,
            scale: 6.0,
            detail: 4.0,
            seed: 5,
        },
        [230.0, 0.0],
    );
    let ramp = bark.add_node(
        ShaderNodeKind::ColorRamp {
            stops: vec![
                RampStop {
                    position: 0.0,
                    color: [0.07, 0.05, 0.035],
                },
                RampStop {
                    position: 0.45,
                    color: [0.30, 0.20, 0.13],
                },
                RampStop {
                    position: 1.0,
                    color: [0.55, 0.44, 0.31],
                },
            ],
        },
        [460.0, 200.0],
    );
    let bump = bark.add_node(
        ShaderNodeKind::Bump {
            strength: 0.8,
            distance: 4.0,
        },
        [460.0, 30.0],
    );
    let output = bark.add_node(ShaderNodeKind::Output, [780.0, 0.0]);
    let _ = bark.link(mapping, 0, noise, 0);
    let _ = bark.link(noise, 1, ramp, 0);
    let _ = bark.link(height, 0, bump, 1);
    let _ = bark.link(ramp, 0, output, 0);
    let _ = bark.link(bump, 0, output, 1);
    let _ = random;
    let _ = ao;
    bark.tidy_layout();
    materials.shaders.set(ShaderTarget::Bark, bark);
    materials
        .shaders
        .set(ShaderTarget::Leaf, ShaderGraph::preset(ShaderTarget::Leaf));
    materials
}

fn lod_materials() -> Materials {
    let mut materials = Materials {
        bark_color: [0.38, 0.28, 0.20],
        leaf_color: [0.33, 0.56, 0.20],
        leaf_texture: LEAF_TEXTURE.to_owned(),
        bark_bump: 0.75,
        leaf_normal: 0.7,
        ..Materials::default()
    };
    materials.bakes = BakeSettings {
        ao: true,
        normal_map: true,
        resolution: 128,
        strength: 0.75,
    };
    let level1 = materials.lod_material_mut(1);
    level1.bark_color = Some([0.22, 0.15, 0.09]);
    level1.leaf_color = Some([0.15, 0.34, 0.12]);
    level1.roughness = Some(0.82);
    level1.leaf_cards = Some(1);
    level1.bake_source = LodBakeSource::Lod0;
    materials.lod_material_mut(0).billboard_tint = Some([0.62, 0.66, 0.58]);
    materials
}

fn render_set(
    dir: &str,
    stem: &str,
    build: impl Fn(ThemeMode) -> RenderOptions,
    notes: &str,
    extra: serde_json::Value,
) -> Result<(), String> {
    let output = Path::new(dir);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    let mut files = Vec::new();
    for (width, height) in SIZES {
        for (mode, label) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            let mut options = build(mode);
            options.width = width;
            options.height = height;
            let rendered = ui_render::render(&options)?;
            let name = format!("{stem}-{label}-{width}x{height}.png");
            let path = output.join(&name);
            rendered
                .image
                .save(&path)
                .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
            println!("Wrote {} via {}", path.display(), rendered.adapter);
            files.push(name);
        }
    }
    let mut metadata = json!({
        "preset": PRESET,
        "sizes": ["1440x900", "1280x800"],
        "themes": ["light", "dark"],
        "files": files,
        "notes": notes,
    });
    if let (Some(map), Some(extra)) = (metadata.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            map.insert(key.clone(), value.clone());
        }
    }
    let scene_path = output.join("scene.json");
    fs::write(
        &scene_path,
        serde_json::to_string_pretty(&metadata).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Cannot write {}: {e}", scene_path.display()))?;
    println!("Wrote {}", scene_path.display());
    Ok(())
}

fn main() -> Result<(), String> {
    if !Path::new(LEAF_TEXTURE).is_file() {
        return Err(format!("{LEAF_TEXTURE} is missing."));
    }
    let filter = std::env::args().nth(1);
    let wanted = |name: &str| filter.as_deref().is_none_or(|value| value == name);

    if wanted("bakes") {
        let base = baked_materials();
        render_set(
            "docs/shots/bakes",
            "bakes",
            |mode| RenderOptions {
                width: 1440,
                height: 900,
                preset: PRESET.to_owned(),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                materials: Some(base.clone()),
                page: Some("Materials".to_owned()),
                material_tab: Some("Settings".to_owned()),
                bake_now: true,
                scroll: 280.0,
                library_open: Some(false),
                ..RenderOptions::default()
            },
            "Materials panel, Settings sub-tab, with the Bakes group: Ambient occlusion on, Normal map on, Resolution 256 px, Strength 0.8, the Bake button, the explanation line and the bake progress lines. The viewport and software preview show the baked AO and revised normal shading.",
            json!({
                "bakes": {"ao": true, "normal_map": true, "resolution": 256, "strength": 0.8, "bark_bump": 0.85, "leaf_normal": 0.8},
            }),
        )?;
    }

    if wanted("shader") {
        let base = shader_materials();
        let selected = base.shaders.bark.as_ref().and_then(|graph| {
            graph
                .nodes
                .iter()
                .find(|node| matches!(node.kind, ShaderNodeKind::ColorRamp { .. }))
                .map(|node| node.id)
        });
        let context = ShadeContext {
            uv: [0.3, 0.6],
            height: 4.0,
            height_m: 4.0,
            ao: 0.55,
            random: 0.3,
            normal: [0.2, 0.95, 0.1],
            snow: 1.0,
            fallback: [0.5, 0.4, 0.3],
            ..ShadeContext::default()
        };
        let report = base
            .shaders
            .bark
            .as_ref()
            .map(|graph| graph.export_report(graph.evaluate(&context).base_color, 0.0));
        render_set(
            "docs/shots/shader-depth",
            "shader-depth",
            |mode| RenderOptions {
                width: 1440,
                height: 900,
                preset: PRESET.to_owned(),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                materials: Some(base.clone()),
                page: Some("Materials".to_owned()),
                material_tab: Some("Shader".to_owned()),
                shader_window: Some("bark".to_owned()),
                shader_selected: selected,
                shader_zoom: Some(0.52),
                shader_pan: Some([28.0, 2.0]),
                library_open: Some(false),
                ..RenderOptions::default()
            },
            "Shader window on the bark graph with the extended palette: Mapping, Noise, Curvature/Ambient occlusion, Object random, Height gradient in metres, Color ramp with stops, Add, Multiply, Power, Clamp, Separate/Combine colour and Bump nodes. The ColorRamp node is selected in the inspector. The Materials panel is on the Shader sub-tab.",
            json!({
                "palette_kinds": ShaderNodeKind::ALL.len(),
                "selected_node": selected,
                "export_report": report.as_ref().map(|report| json!({
                    "summary": report.summary,
                    "exact_nodes": report.exact_nodes,
                    "dropped": report.dropped.iter().map(|drop| json!({"node": drop.node, "reason": drop.reason})).collect::<Vec<_>>(),
                })),
            }),
        )?;
    }

    if wanted("lod") {
        let base = lod_materials();
        render_set(
            "docs/shots/lod-materials",
            "lod-materials",
            |mode| RenderOptions {
                width: 1440,
                height: 900,
                preset: PRESET.to_owned(),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                materials: Some(base.clone()),
                page: Some("Materials".to_owned()),
                material_tab: Some("Settings".to_owned()),
                lod_material_level: Some(1),
                scroll: 466.0,
                library_open: Some(false),
                ..RenderOptions::default()
            },
            "Materials panel, Settings sub-tab, with the LOD materials group: LOD 1 chosen, Own material for this LOD on, Bark and Leaf colour, Roughness 0.82, Cards 1 and AO/normals From LOD 0. The viewport shows the per-LOD options and the LOD output carries them.",
            json!({
                "lod_materials": {
                    "1": {"bark_color": [0.22, 0.15, 0.09], "leaf_color": [0.15, 0.34, 0.12], "roughness": 0.82, "leaf_cards": 1, "bake_source": "lod0"},
                    "0": {"billboard_tint": [0.62, 0.66, 0.58]},
                },
            }),
        )?;
    }
    Ok(())
}
