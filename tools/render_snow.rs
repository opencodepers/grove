//! Development tool: draw the single oak in winter with snow load off, on,
//! and heavy, in the Generation panel with the Snow row, at 1440x900 and
//! 1280x800 in light and dark. Writes into `docs/shots/snow-load/`.
//!
//! Run with: `cargo run --release --bin render_snow`

use grove::theme::ThemeMode;
use grove::tree::season::Season;
use grove::tree::snow::SnowLoad;
use grove::ui_render::{self, RenderOptions};
use std::fs;
use std::path::Path;

const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const OUTPUT_DIR: &str = "docs/shots/snow-load";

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
                season: Some(Season::Winter),
                season_amount: Some(1.0),
                camera_target: Some([0.0, 4.0, 0.0]),
                camera_yaw: Some(0.45),
                camera_pitch: Some(0.14),
                camera_distance: Some(13.0),
                library_open: Some(false),
                ..RenderOptions::default()
            };
            let states = [
                (
                    "snow-off",
                    SnowLoad {
                        on: false,
                        load: 0.6,
                    },
                ),
                (
                    "snow-on",
                    SnowLoad {
                        on: true,
                        load: 0.6,
                    },
                ),
                (
                    "snow-heavy",
                    SnowLoad {
                        on: true,
                        load: 1.0,
                    },
                ),
            ];
            for (name, snow) in states {
                if let Some(filter) = &filter
                    && !name.contains(filter.as_str())
                {
                    continue;
                }
                let options = RenderOptions {
                    snow: Some(snow),
                    ..base.clone()
                };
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
