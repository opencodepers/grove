//! Development tool: draw the real Grove Habit controls (gravity droop,
//! wind-swept lean, pollard, hedge and topiary shapes) at 1440x900 and
//! 1280x800 in light and dark. Writes into `docs/shots/procedural-forces/`.
//!
//! Run with: `cargo run --release --bin render_procedural_forces`

use grove::theme::ThemeMode;
use grove::ui_render::{self, RenderOptions};
use std::fs;
use std::path::Path;

const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const OUTPUT_DIR: &str = "docs/shots/procedural-forces";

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
                // The Habit section sits below Forces and Pruning in the
                // Properties panel; this offset shows all its rows.
                properties_scroll: 1600.0,
                ..RenderOptions::default()
            };
            let states = [
                // Gravity droop on the full oak: outer branches hang down.
                (
                    "habit-droop",
                    RenderOptions {
                        habit_droop: 0.85,
                        ..base.clone()
                    },
                ),
                // Wind-swept lean: the trunk leans and the crown flags downwind.
                (
                    "habit-wind",
                    RenderOptions {
                        habit_wind: 0.8,
                        habit_wind_direction: 30.0,
                        ..base.clone()
                    },
                ),
                // Pollard: the trunk is cut at 2.4 m and regrows a dense head.
                (
                    "habit-pollard",
                    RenderOptions {
                        habit_clip: Some("pollard".to_owned()),
                        habit_height: Some(2.4),
                        camera_target: Some([0.0, 1.9, 0.0]),
                        camera_distance: Some(8.0),
                        camera_yaw: Some(0.55),
                        camera_pitch: Some(0.14),
                        ..base.clone()
                    },
                ),
                // Hedge: a dense clipped block 2.6 m tall and 1.8 m half-width.
                (
                    "habit-hedge",
                    RenderOptions {
                        habit_clip: Some("hedge".to_owned()),
                        habit_height: Some(2.6),
                        habit_radius: Some(1.8),
                        camera_target: Some([0.0, 1.4, 0.0]),
                        camera_distance: Some(8.5),
                        camera_yaw: Some(0.55),
                        camera_pitch: Some(0.14),
                        ..base.clone()
                    },
                ),
                // Topiary ball on a 1.2 m stem, radius 1.4 m.
                (
                    "habit-ball",
                    RenderOptions {
                        habit_clip: Some("ball".to_owned()),
                        habit_height: Some(1.2),
                        habit_radius: Some(1.4),
                        camera_target: Some([0.0, 2.3, 0.0]),
                        camera_distance: Some(9.5),
                        camera_yaw: Some(0.55),
                        camera_pitch: Some(0.14),
                        ..base.clone()
                    },
                ),
                // Topiary cone on a 1.2 m stem, base radius 1.4 m.
                (
                    "habit-cone",
                    RenderOptions {
                        habit_clip: Some("cone".to_owned()),
                        habit_height: Some(1.2),
                        habit_radius: Some(1.4),
                        camera_target: Some([0.0, 2.3, 0.0]),
                        camera_distance: Some(9.5),
                        camera_yaw: Some(0.55),
                        camera_pitch: Some(0.14),
                        ..base.clone()
                    },
                ),
                // Topiary cube on a 1.2 m stem, half size 1.2 m.
                (
                    "habit-cube",
                    RenderOptions {
                        habit_clip: Some("cube".to_owned()),
                        habit_height: Some(1.2),
                        habit_radius: Some(1.2),
                        camera_target: Some([0.0, 2.1, 0.0]),
                        camera_distance: Some(9.0),
                        camera_yaw: Some(0.55),
                        camera_pitch: Some(0.16),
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
