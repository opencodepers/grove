//! Offscreen app shots for the large-forest performance report, in
//! `docs/shots/forest-perf/`: the real Grove window in Forest mode with a
//! 495-tree single-species oak forest drawn through the instanced path, wind
//! on, and the status bar showing the tree count, draw calls and trees rebuilt.
//!
//! Run with: `cargo run --release --bin render_forest_perf`

use grove::model::TreeParams;
use grove::tree::forest::{ForestParams, ScatterMode};
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/forest-perf";
const DENSITY: f32 = 5.0;
const WIDTH: f32 = 110.0;
const DEPTH: f32 = 90.0;

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;

    // The same forest the image shows, so the metadata carries the real count.
    let forest = ForestParams {
        placement: ScatterMode::Density,
        density: DENSITY,
        width: WIDTH,
        depth: DEPTH,
        spacing: 0.0,
        cluster_strength: 0.0,
        ..ForestParams::default()
    }
    .clamped();
    let count = forest.resolved_count();

    let mut files = Vec::new();
    for (width, height) in [(1440u32, 900u32), (1280u32, 800u32)] {
        let options = RenderOptions {
            width,
            height,
            preset: "oak".to_owned(),
            forest: true,
            forest_demo: false,
            forest_density: Some(DENSITY),
            forest_width: Some(WIDTH),
            forest_depth: Some(DEPTH),
            forest_spacing: Some(0.0),
            forest_cluster: Some(0.0),
            gust: true,
            wind_time: 1.2,
            ..RenderOptions::default()
        };
        let rendered = ui_render::render(&options)?;
        let file = format!("forest-perf-{width}x{height}.png");
        let path = output.join(&file);
        rendered
            .image
            .save(&path)
            .map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
        println!(
            "Wrote {} ({}x{}, {})",
            path.display(),
            rendered.image.width(),
            rendered.image.height(),
            rendered.adapter
        );
        files.push(file);
    }

    let metadata = json!({
        "files": files,
        "preset": "oak",
        "forest": {
            "placement": "density",
            "density_per_100_m2": DENSITY,
            "width_m": WIDTH,
            "depth_m": DEPTH,
            "tree_count": count,
            "species": 1,
            "spacing_m": 0.0,
            "cluster_strength": 0.0,
        },
        "window": { "mode": "Forest", "wind_on": true, "gust": true, "wind_time_seconds": 1.2 },
        "expected_default_tree": TreeParams::default().seed,
        "notes": "The real Grove window drawn offscreen in Forest mode: 495 oak trees of one species, one wind, the viewport drawn by the instanced pipeline (one instance buffer per species and LOD, GPU wind per tree) and the status bar showing the tree count, triangle count, draw calls and trees rebuilt. The two sizes are 1440x900 and 1280x800.",
    });
    let scene_path = output.join("scene.json");
    fs::write(
        &scene_path,
        serde_json::to_string_pretty(&metadata).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Cannot write {}: {e}", scene_path.display()))?;
    println!("Wrote {}", scene_path.display());
    Ok(())
}
