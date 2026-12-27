//! Development tool: draw the advanced bark and leaf material proof pictures
//! into `docs/shots/materials/`.
//!
//! It writes the app at 1440x900 and 1280x800 in Single Tree mode with the
//! Materials panel open on the Settings sub-tab, so the Surface group shows the
//! leaf translucency, subsurface, bark bump, bark wetness, plant variation and
//! variation seed controls, plus a `scene.json` that records the values.
//!
//! Run with: `cargo run --release --bin render_materials`

use grove::model::Materials;
use grove::theme::ThemeMode;
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/materials";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const LEAF_TEXTURE: &str = "assets/textures/leaf.png";
const PRESET: &str = "oak";

fn materials() -> Materials {
    Materials {
        bark_color: [0.38, 0.29, 0.21],
        leaf_color: [0.33, 0.58, 0.20],
        leaf_texture: LEAF_TEXTURE.to_owned(),
        leaf_translucency: 0.55,
        subsurface: 0.45,
        bark_bump: 0.50,
        bark_wetness: 0.35,
        material_variation: 0.40,
        material_seed: 2718,
        ..Materials::default()
    }
}

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    if !Path::new(LEAF_TEXTURE).is_file() {
        return Err(format!("{LEAF_TEXTURE} is missing."));
    }
    let base = materials();
    let mut files = Vec::new();
    for (width, height) in SIZES {
        let options = RenderOptions {
            width,
            height,
            preset: PRESET.to_owned(),
            theme: ThemeMode::Dark,
            texture: Some(LEAF_TEXTURE.to_owned()),
            materials: Some(base.clone()),
            material_tab: Some("Settings".to_owned()),
            // The shorter window needs a small scroll so all six Surface rows
            // sit above the Output panel.
            scroll: if height < 900 { 125.0 } else { 0.0 },
            library_open: Some(false),
            ..RenderOptions::default()
        };
        let rendered = ui_render::render(&options)?;
        let file = output.join(format!("materials-{width}x{height}.png"));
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
        files.push(format!("materials-{width}x{height}.png"));
    }

    let metadata = json!({
        "preset": PRESET,
        "materials": {
            "leaf_translucency": base.leaf_translucency,
            "subsurface": base.subsurface,
            "bark_bump": base.bark_bump,
            "bark_wetness": base.bark_wetness,
            "material_variation": base.material_variation,
            "material_seed": base.material_seed,
        },
        "leaf_texture": LEAF_TEXTURE,
        "files": files,
        "notes": "Single Tree mode with the Materials panel open on the Settings sub-tab. The Surface group shows the six controls and the viewport draws the same values: translucent leaves, bark relief and wet sheen, and a small seeded per-plant colour shift. The preview, the billboards, the glTF/OBJ exports and the forest GLB carry the same numbers.",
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
