//! Development tool: streaming large forest pictures into
//! `docs/shots/streaming/`. It writes a 20,000-tree, 1.2 km a side stand with
//! streaming on at 1440x900 and 1280x800 in light and dark, with the STREAMING
//! section of the Forest panel in view and its live resident tile readout.
//!
//! Run with: `cargo run --release --bin render_streaming`

use grove::theme::ThemeMode;
use grove::tree::streaming::{Streaming, TILE_SIZE};
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/streaming";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const LEAF_TEXTURE: &str = "assets/textures/leaf.png";
const COUNT: u32 = 20_000;
const AREA: f32 = 1_200.0;
const VIEW_DISTANCE: f32 = 150.0;

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    if !Path::new(LEAF_TEXTURE).is_file() {
        return Err(format!("{LEAF_TEXTURE} is missing."));
    }
    let mut files = Vec::new();
    for (width, height) in SIZES {
        for (mode, label) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            let options = RenderOptions {
                width,
                height,
                preset: "oak".to_owned(),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                forest: true,
                forest_count: Some(COUNT),
                forest_width: Some(AREA),
                forest_depth: Some(AREA),
                forest_spacing: Some(0.0),
                forest_cluster: Some(0.0),
                forest_seed: Some(41),
                forest_age: Some(40.0),
                streaming: Some(Streaming {
                    on: true,
                    tile_size: TILE_SIZE,
                    view_distance: VIEW_DISTANCE,
                }),
                camera_target: Some([0.0, 5.0, 0.0]),
                camera_yaw: Some(0.55),
                camera_pitch: Some(0.26),
                camera_distance: Some(80.0),
                library_open: Some(false),
                forest_controls_scroll: Some(190.0),
                ..RenderOptions::default()
            };
            let rendered = ui_render::render(&options)?;
            let name = format!("streaming-{label}-{width}x{height}.png");
            let path = output.join(&name);
            rendered
                .image
                .save(&path)
                .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
            println!(
                "{width}x{height} {label} via {} saved to {}",
                rendered.adapter,
                path.display()
            );
            files.push(name);
        }
    }
    let metadata = json!({
        "trees": COUNT,
        "area_m": [AREA, AREA],
        "area_km2": (AREA * AREA) / 1_000_000.0,
        "tile_size_m": TILE_SIZE,
        "view_distance_m": VIEW_DISTANCE,
        "seed": 41,
        "files": files,
        "notes": "Forest mode with streaming on: 20,000 trees over 1.44 km2 in 32 m stream tiles. The Forest panel shows the STREAMING section with On selected, Tile size and View dist sliders and the live line of visible tiles and built trees; only the tiles in the camera view hold meshes.",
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
