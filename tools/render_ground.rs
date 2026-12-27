//! Development tool: draw the ground ecosystem proof pictures into
//! `docs/shots/ground/`.
//!
//! It writes the app at 1440x900 and 1280x800 in Forest mode with the Ground
//! row of the Generation panel in view, the ground layer on, and the grass,
//! flower, moss, fern and bush beds around the trees, plus a `scene.json`
//! that records how the pictures were made.
//!
//! Run with: `cargo run --release --bin render_ground`

use grove::model::Materials;
use grove::theme::ThemeMode;
use grove::tree::ground::GroundParams;
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/ground";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const LEAF_TEXTURE: &str = "assets/textures/leaf.png";
const PRESET: &str = "oak";

fn materials() -> Materials {
    Materials {
        bark_color: [0.38, 0.29, 0.21],
        leaf_color: [0.33, 0.58, 0.20],
        leaf_texture: LEAF_TEXTURE.to_owned(),
        ..Materials::default()
    }
}

fn ground() -> GroundParams {
    GroundParams {
        on: true,
        seed: 2718,
        density: 0.85,
        height: 1.2,
        color_variation: 0.45,
        patches: 0.6,
        clearings: 0.25,
        ..GroundParams::default()
    }
}

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    if !Path::new(LEAF_TEXTURE).is_file() {
        return Err(format!("{LEAF_TEXTURE} is missing."));
    }
    let base = materials();
    let ground = ground();
    let mut files = Vec::new();
    for (width, height) in SIZES {
        let options = RenderOptions {
            width,
            height,
            preset: PRESET.to_owned(),
            theme: ThemeMode::Dark,
            texture: Some(LEAF_TEXTURE.to_owned()),
            materials: Some(base.clone()),
            forest: true,
            forest_width: Some(24.0),
            forest_depth: Some(24.0),
            forest_density: Some(3.2),
            forest_spacing: Some(2.4),
            ground: Some(ground.clone()),
            library_open: Some(false),
            ..RenderOptions::default()
        };
        let rendered = ui_render::render(&options)?;
        let file = output.join(format!("ground-{width}x{height}.png"));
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
        files.push(format!("ground-{width}x{height}.png"));
    }

    let metadata = json!({
        "preset": PRESET,
        "forest": {
            "width": 24.0,
            "depth": 24.0,
            "density": 3.2,
            "spacing": 2.4,
        },
        "ground": {
            "on": ground.on,
            "seed": ground.seed,
            "density": ground.density,
            "height": ground.height,
            "color_variation": ground.color_variation,
            "patches": ground.patches,
            "clearings": ground.clearings,
            "kinds": ["grass", "flowers", "moss", "ferns", "bushes"],
        },
        "leaf_texture": LEAF_TEXTURE,
        "files": files,
        "notes": "Forest mode with the Ground row of the Generation panel visible and the preset library closed. The ground layer is on with its default five kinds; the same seed and settings always give the same ground. The viewport draws each kind in its own colour with per-vertex colour variation.",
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
