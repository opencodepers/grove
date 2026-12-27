//! Development tool: draw the vegetation painting proof pictures into
//! `docs/shots/paint/`.
//!
//! It writes the app at 1440x900 and 1280x800 in Forest mode with the Paint
//! tool on, the Paint section of the Forest panel open, a real Add stroke
//! already made (so Undo is live) and the brush ring on the ground, plus a
//! `scene.json` that records how the pictures were made.
//!
//! Run with: `cargo run --release --bin render_paint`

use grove::model::Materials;
use grove::theme::ThemeMode;
use grove::tree::forest::ForestSpecies;
use grove::tree::paint::{PaintBrush, PaintMode};
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/paint";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const LEAF_TEXTURE: &str = "assets/textures/leaf.png";
const PRESET: &str = "oak";
const OAK: &str = "examples/species/meadow_oak.species.json";
const PALM: &str = "examples/species/island_palm.species.json";
const STROKE: [[f32; 2]; 3] = [[-4.0, 4.0], [1.0, 5.0], [6.0, 3.5]];
const CURSOR: [f32; 2] = [1.5, 5.0];

fn materials() -> Materials {
    Materials {
        bark_color: [0.38, 0.29, 0.21],
        leaf_color: [0.33, 0.58, 0.20],
        leaf_texture: LEAF_TEXTURE.to_owned(),
        ..Materials::default()
    }
}

fn brush() -> PaintBrush {
    PaintBrush {
        mode: PaintMode::Add,
        radius: 7.5,
        density: 0.85,
        scale: 1.15,
        rotation: 30.0,
        species: 1,
    }
}

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    if !Path::new(LEAF_TEXTURE).is_file() {
        return Err(format!("{LEAF_TEXTURE} is missing."));
    }
    if !Path::new(OAK).is_file() || !Path::new(PALM).is_file() {
        return Err(format!("{OAK} or {PALM} is missing."));
    }
    let base = materials();
    let brush = brush();
    let species = vec![
        ForestSpecies::from_file(OAK, 1.0),
        ForestSpecies::from_file(PALM, 1.0),
    ];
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
            forest_species: species.clone(),
            forest_spacing: Some(2.4),
            forest_cluster: Some(0.2),
            paint_active: true,
            paint_brush: Some(brush.clone()),
            paint_stroke: STROKE.to_vec(),
            paint_cursor: Some(CURSOR),
            library_open: Some(false),
            ..RenderOptions::default()
        };
        let rendered = ui_render::render(&options)?;
        let file = output.join(format!("paint-{width}x{height}.png"));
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
        files.push(format!("paint-{width}x{height}.png"));
    }

    let metadata = json!({
        "preset": PRESET,
        "species": [OAK, PALM],
        "brush": {
            "mode": "add",
            "radius": brush.radius,
            "density": brush.density,
            "scale": brush.scale,
            "rotation": brush.rotation,
            "species": brush.species,
        },
        "stroke_points": STROKE,
        "brush_cursor": CURSOR,
        "leaf_texture": LEAF_TEXTURE,
        "files": files,
        "notes": "Forest mode with the Paint tool on and the Preset library closed so the PAINT section of the Forest panel is in view. Before each picture one real Add stroke is made through the app with the shown brush (species: Island palm); Undo is therefore live. The brush ring is drawn on the ground at the shown point. The forest shows the painted trees and the untouched scatter in one viewport.",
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
