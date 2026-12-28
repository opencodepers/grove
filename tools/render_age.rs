//! Development tool: draw the age proof pictures into `docs/shots/age/`.
//!
//! It writes the app at 1440x900 and 1280x800 in light and dark with:
//! - a single oak at 150 years and the Growth window open on the age preview
//!   strip (`age-growth-<theme>-<size>.png`),
//! - the same tree without the window, showing the viewport growth scrub bar
//!   and the Growth row (`age-tree-<theme>-<size>.png`),
//! - a forest with Age spread from 20 to 350 years
//!   (`age-forest-<theme>-<size>.png`),
//! - the Output panel with the growth bake row and its year readout
//!   (`age-bake-<theme>-1440x900.png`).
//!
//! Run with: `cargo run --release --bin render_age`

use grove::model::Materials;
use grove::theme::ThemeMode;
use grove::ui_render::{self, RenderOptions, RenderedUi};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/age";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const LEAF_TEXTURE: &str = "assets/textures/leaf.png";
const PRESET: &str = "oak";
const AGE: f32 = 150.0;
const MAX_AGE: f32 = 400.0;
const GROWTH_RATE: f32 = 1.0;
const SPREAD: [f32; 2] = [20.0, 350.0];
const GROWTH_SECONDS: f32 = 5.0;
const YEARS_PER_SECOND: f32 = 80.0;

fn materials() -> Materials {
    Materials {
        bark_color: [0.38, 0.29, 0.21],
        leaf_color: [0.33, 0.58, 0.20],
        leaf_texture: LEAF_TEXTURE.to_owned(),
        ..Materials::default()
    }
}

fn theme_name(theme: ThemeMode) -> &'static str {
    match theme {
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
    }
}

fn save(rendered: &RenderedUi, file: &Path) -> Result<(), String> {
    rendered
        .image
        .save(file)
        .map_err(|e| format!("Cannot write {}: {e}", file.display()))?;
    println!(
        "Wrote {} ({}x{}, {})",
        file.display(),
        rendered.image.width(),
        rendered.image.height(),
        rendered.adapter
    );
    Ok(())
}

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    if !Path::new(LEAF_TEXTURE).is_file() {
        return Err(format!("{LEAF_TEXTURE} is missing."));
    }
    let base = materials();
    let mut files: Vec<String> = Vec::new();
    for theme in [ThemeMode::Dark, ThemeMode::Light] {
        let name = theme_name(theme);
        for (width, height) in SIZES {
            // Single tree at 150 years with the Growth window and age strip.
            let options = RenderOptions {
                width,
                height,
                preset: PRESET.to_owned(),
                theme,
                texture: Some(LEAF_TEXTURE.to_owned()),
                materials: Some(base.clone()),
                max_age: Some(MAX_AGE),
                growth_rate: Some(GROWTH_RATE),
                age: Some(AGE),
                growth_window: true,
                camera_distance: Some(17.0),
                ..RenderOptions::default()
            };
            let file_name = format!("age-growth-{name}-{width}x{height}.png");
            let rendered = ui_render::render(&options)?;
            save(&rendered, &output.join(&file_name))?;
            files.push(file_name);

            // The same tree without the window: scrub bar and Growth row.
            let options = RenderOptions {
                growth_window: false,
                ..options
            };
            let file_name = format!("age-tree-{name}-{width}x{height}.png");
            let rendered = ui_render::render(&options)?;
            save(&rendered, &output.join(&file_name))?;
            files.push(file_name);

            // Forest with Age spread from 20 to 350 years.
            let options = RenderOptions {
                width,
                height,
                preset: PRESET.to_owned(),
                theme,
                texture: Some(LEAF_TEXTURE.to_owned()),
                materials: Some(base.clone()),
                max_age: Some(MAX_AGE),
                growth_rate: Some(GROWTH_RATE),
                forest: true,
                forest_cluster: Some(0.35),
                age_spread: Some(SPREAD),
                ..RenderOptions::default()
            };
            let file_name = format!("age-forest-{name}-{width}x{height}.png");
            let rendered = ui_render::render(&options)?;
            save(&rendered, &output.join(&file_name))?;
            files.push(file_name);
        }

        // Output panel growth bake with the years-per-second and year readout.
        let options = RenderOptions {
            width: 1440,
            height: 900,
            preset: PRESET.to_owned(),
            theme,
            texture: Some(LEAF_TEXTURE.to_owned()),
            materials: Some(base.clone()),
            max_age: Some(MAX_AGE),
            growth_rate: Some(GROWTH_RATE),
            age: Some(AGE),
            export_growth_bake: true,
            export_growth_seconds: Some(GROWTH_SECONDS),
            export_growth_years_per_second: Some(YEARS_PER_SECOND),
            output_scroll: Some(260.0),
            ..RenderOptions::default()
        };
        let file_name = format!("age-bake-{name}-1440x900.png");
        let rendered = ui_render::render(&options)?;
        save(&rendered, &output.join(&file_name))?;
        files.push(file_name);
    }
    let metadata = json!({
        "preset": PRESET,
        "age": AGE,
        "max_age": MAX_AGE,
        "growth_rate": GROWTH_RATE,
        "age_spread": SPREAD,
        "growth_seconds": GROWTH_SECONDS,
        "growth_years_per_second": YEARS_PER_SECOND,
        "leaf_texture": LEAF_TEXTURE,
        "files": files,
        "notes": "Desktop shots at 1440x900 and 1280x800 in dark and light theme. age-growth has the Growth window open with the age preview strip; age-tree shows the viewport growth scrub bar and the Growth row with Age, Max age, Growth rate and the stage age range; age-forest shows Forest mode with Age spread from 20 to 350 years; age-bake shows the Output panel growth bake with years per second and the year readout. The browser shots are age-browser-<theme>-<size>.png from the built web app.",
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
