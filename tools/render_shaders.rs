//! Development tool: draw the node shader proof pictures into
//! `docs/shots/shaders/`.
//!
//! It writes the app at 1440x900 and 1280x800 in Single Tree mode with the
//! Shader window open on the bark graph, the Materials panel on the Shader
//! sub-tab, and live bark, leaf and snow graphs driving the viewport preview.
//!
//! Run with: `cargo run --release --bin render_shaders`

use grove::model::Materials;
use grove::theme::ThemeMode;
use grove::tree::shader::{ShaderGraph, ShaderNodeKind, ShaderTarget};
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/shaders";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const LEAF_TEXTURE: &str = "assets/textures/leaf.png";
const PRESET: &str = "oak";

fn materials() -> Materials {
    let mut materials = Materials {
        bark_color: [0.40, 0.30, 0.22],
        leaf_color: [0.34, 0.58, 0.21],
        leaf_texture: LEAF_TEXTURE.to_owned(),
        leaf_translucency: 0.55,
        subsurface: 0.35,
        bark_bump: 0.45,
        bark_wetness: 0.25,
        ..Materials::default()
    };
    let mut bark = ShaderGraph::preset(ShaderTarget::Bark);
    bark.set_values(Some([0.42, 0.31, 0.22]), Some(0.62), Some(0.55));
    let mut leaf = ShaderGraph::preset(ShaderTarget::Leaf);
    leaf.set_values(Some([0.36, 0.60, 0.22]), Some(0.52), Some(0.45));
    materials.shaders.set(ShaderTarget::Bark, bark);
    materials.shaders.set(ShaderTarget::Leaf, leaf);
    materials
}

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    if !Path::new(LEAF_TEXTURE).is_file() {
        return Err(format!("{LEAF_TEXTURE} is missing."));
    }
    let base = materials();
    let selected = base.shaders.get(ShaderTarget::Bark).and_then(|graph| {
        graph
            .nodes
            .iter()
            .find(|node| matches!(node.kind, ShaderNodeKind::Mix { .. }))
            .map(|node| node.id)
    });
    let mut files = Vec::new();
    for (width, height) in SIZES {
        let options = RenderOptions {
            width,
            height,
            preset: PRESET.to_owned(),
            theme: ThemeMode::Dark,
            texture: Some(LEAF_TEXTURE.to_owned()),
            materials: Some(base.clone()),
            page: Some("Materials".to_owned()),
            material_tab: Some("Shader".to_owned()),
            shader_window: Some("bark".to_owned()),
            shader_selected: selected,
            shader_zoom: Some(0.60),
            shader_pan: Some([8.0, 2.0]),
            library_open: Some(false),
            ..RenderOptions::default()
        };
        let rendered = ui_render::render(&options)?;
        let file = output.join(format!("shaders-{width}x{height}.png"));
        rendered
            .image
            .save(&file)
            .map_err(|e| format!("Cannot write {}: {e}", file.display()))?;
        println!(
            "Wrote {} ({}x{}, {})",
            file.display(),
            rendered.image.width(),
            rendered.image.height(),
            rendered.adapter
        );
        files.push(format!("shaders-{width}x{height}.png"));
    }

    let report = |target: ShaderTarget| {
        base.shader_report(target)
            .map(|report| report.report_text())
            .unwrap_or_default()
    };
    let encode = |target: ShaderTarget| {
        base.shaders
            .get(target)
            .and_then(|graph| serde_json::to_value(graph).ok())
            .unwrap_or(serde_json::Value::Null)
    };
    let metadata = json!({
        "preset": PRESET,
        "leaf_texture": LEAF_TEXTURE,
        "shader_target": "bark",
        "shaders": {
            "bark": encode(ShaderTarget::Bark),
            "leaf": encode(ShaderTarget::Leaf),
            "snow": encode(ShaderTarget::Snow),
        },
        "reports": {
            "bark": report(ShaderTarget::Bark),
            "leaf": report(ShaderTarget::Leaf),
            "snow": report(ShaderTarget::Snow),
        },
        "files": files,
        "notes": "Single Tree mode with the Shader window open on the bark graph and the Materials panel on the Shader sub-tab. Bark and leaf graphs drive the tree: the nodes, sockets and wires are the app's real canvas, and the viewport draws the same graphs live from the shared Rust look. The Shader sub-tab and the window list the glTF export report, so every dropped node is visible.",
    });
    let scene_path = output.join("scene.json");
    fs::write(
        &scene_path,
        serde_json::to_string_pretty(&metadata)
            .map_err(|e| format!("Cannot encode scene.json: {e}"))?,
    )
    .map_err(|e| format!("Cannot write {}: {e}", scene_path.display()))?;
    println!("Wrote {}", scene_path.display());
    Ok(())
}
