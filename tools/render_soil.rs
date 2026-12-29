//! Development tool: draw the Forest soil and water fields (off, on, the
//! small preview, and a shallow/dry field) at 1440x900 and 1280x800 in light
//! and dark. Writes into `docs/shots/soil-water/`.
//!
//! Run with: `cargo run --release --bin render_soil`

use grove::theme::ThemeMode;
use grove::tree::soil::{SoilPreview, SoilWater};
use grove::ui_render::{self, RenderOptions};
use std::fs;
use std::path::Path;

const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const OUTPUT_DIR: &str = "docs/shots/soil-water";

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;
    let filter: Option<String> = std::env::args().nth(1);
    for (width, height) in SIZES {
        for (mode, label) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            let base = RenderOptions {
                theme: mode,
                width,
                height,
                preset: "oak".to_owned(),
                forest: true,
                forest_count: Some(48),
                forest_width: Some(34.0),
                forest_depth: Some(34.0),
                forest_spacing: Some(0.75),
                forest_seed: Some(41),
                forest_age: Some(45.0),
                camera_target: Some([0.0, 3.5, 0.0]),
                camera_yaw: Some(0.55),
                camera_pitch: Some(0.26),
                camera_distance: Some(46.0),
                library_open: Some(false),
                ..RenderOptions::default()
            };
            let soil_on = SoilWater {
                on: true,
                seed: 41,
                scale: 18.0,
                depth_min: 0.08,
                depth_max: 1.8,
                quality_min: 0.2,
                quality_max: 1.0,
                water_min: 0.3,
                water_max: 2.2,
                preview: SoilPreview::Depth,
                ..SoilWater::default()
            };
            let soil_thin = SoilWater {
                on: true,
                seed: 41,
                scale: 20.0,
                depth_min: 0.05,
                depth_max: 0.8,
                quality_min: 0.1,
                quality_max: 0.5,
                water_min: 0.4,
                water_max: 2.8,
                preview: SoilPreview::Depth,
                ..SoilWater::default()
            };
            let states = [
                // Soil off: the SOIL & WATER group sits under Competition and
                // stays compact, with EXPORT below it.
                (
                    "soil-off",
                    RenderOptions {
                        soil: Some(SoilWater::default()),
                        forest_controls_scroll: Some(1180.0),
                        ..base.clone()
                    },
                ),
                // Soil on: the group opens with seed, scale, depth, quality and
                // water sliders and the field preview.
                (
                    "soil-on",
                    RenderOptions {
                        soil: Some(soil_on.clone()),
                        forest_controls_scroll: Some(1180.0),
                        ..base.clone()
                    },
                ),
                // Soil on with the preview scrolled into view: the field map,
                // the image map paths and the Export row.
                (
                    "soil-preview",
                    RenderOptions {
                        forest_count: Some(36),
                        forest_age: Some(40.0),
                        soil: Some(SoilWater {
                            preview: SoilPreview::Quality,
                            ..soil_on.clone()
                        }),
                        forest_controls_scroll: Some(1480.0),
                        ..base.clone()
                    },
                ),
                // A shallow, poor, dry field: trees stop or stay small, leaves
                // thin out and the stand opens up.
                (
                    "soil-thin",
                    RenderOptions {
                        forest_count: Some(48),
                        forest_age: Some(50.0),
                        soil: Some(soil_thin),
                        forest_controls_scroll: Some(1480.0),
                        ..base.clone()
                    },
                ),
            ];
            for (name, options) in states {
                if let Some(filter) = &filter
                    && !name.contains(filter.as_str())
                {
                    continue;
                }
                let rendered = ui_render::render(&options)?;
                let path =
                    Path::new(OUTPUT_DIR).join(format!("{name}-{label}-{width}x{height}.png"));
                rendered
                    .image
                    .save(&path)
                    .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
                println!(
                    "{width}x{height} {label} {name} via {} saved to {}",
                    rendered.adapter,
                    path.display()
                );
            }
        }
    }
    Ok(())
}
