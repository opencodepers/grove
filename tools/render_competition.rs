//! Development tool: draw Forest competition over time (off, on, and a sharp
//! thinning pass) at 1440x900 and 1280x800 in light and dark. Writes into
//! `docs/shots/competition-over-time/`.
//!
//! Run with: `cargo run --release --bin render_competition`

use grove::theme::ThemeMode;
use grove::tree::competition::Competition;
use grove::ui_render::{self, RenderOptions};
use std::fs;
use std::path::Path;

const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const OUTPUT_DIR: &str = "docs/shots/competition-over-time";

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
                // The COMPETITION group sits below the ecosystem controls.
                forest_controls_scroll: Some(1092.0),
                library_open: Some(false),
                ..RenderOptions::default()
            };
            let states = [
                // Competition off: the full crowded scatter, as old forests look.
                (
                    "competition-off",
                    RenderOptions {
                        competition: Some(Competition {
                            on: false,
                            ..Competition::default()
                        }),
                        ..base.clone()
                    },
                ),
                // Competition on with the default strength and die-out.
                (
                    "competition-on",
                    RenderOptions {
                        competition: Some(Competition {
                            on: true,
                            ..Competition::default()
                        }),
                        ..base.clone()
                    },
                ),
                // A sharper die-out and a denser stand: big gaps open for the
                // survivors while the smaller shaded trees drop out.
                (
                    "competition-thin",
                    RenderOptions {
                        forest_count: Some(72),
                        forest_age: Some(55.0),
                        competition: Some(Competition {
                            on: true,
                            strength: 0.9,
                            shading: 0.9,
                            die_out: 0.16,
                            tolerance: 0.5,
                        }),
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
