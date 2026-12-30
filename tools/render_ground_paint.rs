//! Development tool: ground-cover painting pictures into
//! `docs/shots/ground-paint/`. It writes the app at 1440x900 and 1280x800 in
//! light and dark, in Forest mode with the Paint tool on, the brush target on
//! Ground and Flowers chosen, a real ground stroke painted across the stand,
//! the brush ring on the ground and the PAINT section of the Forest panel in
//! view.
//!
//! Run with: `cargo run --release --bin render_ground_paint`

use grove::theme::ThemeMode;
use grove::tree::ground::{GroundParams, GroundPlant};
use grove::tree::paint::{PaintBrush, PaintMode, PaintTarget};
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/ground-paint";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const LEAF_TEXTURE: &str = "assets/textures/leaf.png";
const STROKE: [[f32; 2]; 5] = [
    [-9.0, -2.0],
    [-4.5, 1.0],
    [0.0, 1.5],
    [4.5, -0.5],
    [9.0, 2.5],
];
const CURSOR: [f32; 2] = [0.0, 1.5];

fn brush() -> PaintBrush {
    PaintBrush {
        mode: PaintMode::Add,
        radius: 5.5,
        density: 0.95,
        scale: 1.0,
        rotation: 0.0,
        species: 0,
    }
}

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    if !Path::new(LEAF_TEXTURE).is_file() {
        return Err(format!("{LEAF_TEXTURE} is missing."));
    }
    let brush = brush();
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
                forest_count: Some(14),
                forest_width: Some(32.0),
                forest_depth: Some(32.0),
                forest_spacing: Some(4.8),
                forest_cluster: Some(0.15),
                forest_seed: Some(41),
                forest_age: Some(38.0),
                camera_target: Some([0.0, 0.8, 0.0]),
                camera_yaw: Some(1.35),
                camera_pitch: Some(0.58),
                camera_distance: Some(18.0),
                paint_active: true,
                paint_target: Some(PaintTarget::Ground),
                ground_paint_species: Some(GroundPlant::Flowers),
                paint_brush: Some(brush.clone()),
                paint_stroke: STROKE.to_vec(),
                paint_cursor: Some(CURSOR),
                // Bare ground under the trees so the painted flowers and
                // their falloff are the only ground cover in view.
                ground: Some(GroundParams {
                    on: false,
                    density: 0.0,
                    ..GroundParams::default()
                }),
                library_open: Some(false),
                forest_controls_scroll: Some(0.0),
                ..RenderOptions::default()
            };
            let rendered = ui_render::render(&options)?;
            let name = format!("ground-paint-{label}-{width}x{height}.png");
            let file = output.join(&name);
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
            files.push(name);
        }
    }
    let metadata = json!({
        "preset": "oak",
        "target": "ground",
        "ground_species": "flowers",
        "brush": {
            "mode": "add",
            "radius": brush.radius,
            "density": brush.density,
            "scale": brush.scale,
            "rotation": brush.rotation,
        },
        "stroke_points": STROKE,
        "brush_cursor": CURSOR,
        "leaf_texture": LEAF_TEXTURE,
        "files": files,
        "notes": "Forest mode with the Paint tool on. The PAINT section shows Trees | Ground with Ground selected and the Ground species row with Flowers selected. Before each picture one real ground stroke is painted through the app with the shown brush; the brush ring sits on the ground at the shown point. The base ground layer is off so the painted flowers and the pressure falloff from the stroke centre to its rim are the only ground cover.",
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
