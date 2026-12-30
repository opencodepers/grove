//! Development tool: the Batch 12 proof pictures into the `docs/shots/`
//! folders. Every set has 1440x900 and 1280x800 images in the Light and Dark
//! themes.
//!
//! Run with: `cargo run --release --bin render_batch12 [browser-bake|lod-fade|season-blend]`

use grove::theme::ThemeMode;
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const LEAF_TEXTURE: &str = "assets/textures/leaf.png";
const PRESET: &str = "oak";

fn render_set(
    dir: &str,
    stem: &str,
    build: impl Fn(ThemeMode) -> RenderOptions,
    notes: &str,
    extra: serde_json::Value,
) -> Result<(), String> {
    let output = Path::new(dir);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    let mut files = Vec::new();
    for (width, height) in SIZES {
        for (mode, label) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            let mut options = build(mode);
            options.width = width;
            options.height = height;
            let rendered = ui_render::render(&options)?;
            let name = format!("{stem}-{label}-{width}x{height}.png");
            let path = output.join(&name);
            rendered
                .image
                .save(&path)
                .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
            println!("Wrote {} via {}", path.display(), rendered.adapter);
            files.push(name);
        }
    }
    let mut metadata = json!({
        "preset": PRESET,
        "sizes": ["1440x900", "1280x800"],
        "themes": ["light", "dark"],
        "files": files,
        "notes": notes,
    });
    if let (Some(map), Some(extra)) = (metadata.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            map.insert(key.clone(), value.clone());
        }
    }
    let scene_path = output.join("scene.json");
    fs::write(
        &scene_path,
        serde_json::to_string_pretty(&metadata).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Cannot write {}: {e}", scene_path.display()))?;
    println!("Wrote {}", scene_path.display());
    Ok(())
}

fn main() -> Result<(), String> {
    if !Path::new(LEAF_TEXTURE).is_file() {
        return Err(format!("{LEAF_TEXTURE} is missing."));
    }
    let filter = std::env::args().nth(1);
    let wanted = |name: &str| filter.as_deref().is_none_or(|value| value == name);

    if wanted("browser-bake") {
        render_set(
            "docs/shots/browser-wind-bake",
            "browser-wind-bake",
            |mode| RenderOptions {
                preset: PRESET.to_owned(),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                export_wind_bake: true,
                export_wind_seconds: Some(2.0),
                export_wind_fps: Some(30),
                export_growth_bake: true,
                export_growth_seconds: Some(3.0),
                export_growth_years_per_second: Some(0.0),
                output_scroll: Some(196.0),
                generation_height: Some(430.0),
                ..RenderOptions::default()
            },
            "Output panel scrolled to the glTF bakes: Wind bake (glTF) on at 2.0 s and 30 fps, Growth bake (glTF) on at 3.0 s with the Year 0 readout. The browser Output panel shows the same labels and units and downloads the same baked GLB (`docs/shots/browser-wind-bake/browser-wind-bake-web-*.png`).",
            json!({
                "wind_bake": {"enabled": true, "seconds": 2.0, "fps": 30},
                "growth_bake": {"enabled": true, "seconds": 3.0, "years_per_second": 0.0},
                "output_scroll_px": 196.0,
                "browser": {
                    "files": [
                        "browser-wind-bake-web-light-1440x900.png",
                        "browser-wind-bake-web-dark-1280x800.png",
                    ],
                    "query": "wind-bake=1&wind-seconds=2&wind-fps=30&growth-bake=1&growth-seconds=3&output-scroll=196",
                    "notes": "Built wasm app in Chromium with the same Output rows on; the downloaded and read-back clips are in tests/browser_wind_bake_smoke.mjs.",
                },
            }),
        )?;
    }

    Ok(())
}
