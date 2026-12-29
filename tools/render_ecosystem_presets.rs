//! Offscreen app shots for the ecosystem presets and live growth surfaces.
//!
//! Writes, for light and dark themes at 1440x900 and 1280x800:
//! - `docs/shots/ecosystems/presets-<theme>-<size>.png`: the Forest panel with
//!   the ecosystem preset picker, Load/Save and status, and an Oak woodland
//!   preset loaded in the viewport.
//! - `docs/shots/live-growth/live-growth-<theme>-<size>.png`: the Live growth
//!   window over a forest, with the growth scrub row and a live age preview.
//!
//! Run with: `cargo run --release --bin render_ecosystem_presets`

use grove::theme::ThemeMode;
use grove::ui_render::{self, RenderOptions};
use std::fs;
use std::path::Path;

const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];

fn theme_name(theme: ThemeMode) -> &'static str {
    match theme {
        ThemeMode::Light => "light",
        ThemeMode::Dark => "dark",
    }
}

fn save(output: &Path, options: &RenderOptions, file: &str) -> Result<(), String> {
    let path = output.join(file);
    let rendered = ui_render::render(options)?;
    rendered
        .image
        .save(&path)
        .map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
    println!(
        "Wrote {} ({}x{}, {})",
        path.display(),
        rendered.image.width(),
        rendered.image.height(),
        rendered.adapter
    );
    Ok(())
}

fn main() -> Result<(), String> {
    let presets_dir = Path::new("docs/shots/ecosystems");
    let growth_dir = Path::new("docs/shots/live-growth");
    fs::create_dir_all(presets_dir).map_err(|error| error.to_string())?;
    fs::create_dir_all(growth_dir).map_err(|error| error.to_string())?;

    for theme in [ThemeMode::Light, ThemeMode::Dark] {
        let name = theme_name(theme);
        for (width, height) in SIZES {
            let presets = RenderOptions {
                width,
                height,
                preset: "oak".to_owned(),
                theme,
                forest: true,
                ecosystem_preset: Some("Oak woodland".to_owned()),
                camera_target: Some([0.0, 3.0, 0.0]),
                camera_yaw: Some(0.55),
                camera_pitch: Some(0.28),
                camera_distance: Some(58.0),
                forest_controls_scroll: Some(1260.0),
                library_open: Some(false),
                ..RenderOptions::default()
            };
            save(
                presets_dir,
                &presets,
                &format!("presets-{name}-{width}x{height}.png"),
            )?;

            let live = RenderOptions {
                width,
                height,
                preset: "oak".to_owned(),
                theme,
                forest: true,
                ecosystem_preset: Some("Oak woodland".to_owned()),
                live_growth_window: true,
                live_edit_age: Some(80.0),
                camera_target: Some([0.0, 3.0, 0.0]),
                camera_yaw: Some(0.55),
                camera_pitch: Some(0.26),
                camera_distance: Some(46.0),
                library_open: Some(false),
                ..RenderOptions::default()
            };
            save(
                growth_dir,
                &live,
                &format!("live-growth-{name}-{width}x{height}.png"),
            )?;
        }
    }
    Ok(())
}
