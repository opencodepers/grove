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

    if wanted("lod-fade") {
        let lod_options = |mode: ThemeMode, fade: f32, scroll: f32| RenderOptions {
            preset: PRESET.to_owned(),
            theme: mode,
            texture: Some(LEAF_TEXTURE.to_owned()),
            forest: true,
            forest_count: Some(14),
            forest_width: Some(36.0),
            forest_depth: Some(30.0),
            forest_spacing: Some(0.8),
            forest_seed: Some(41),
            forest_age: Some(45.0),
            forest_lod_fade: Some(fade),
            camera_target: Some([0.0, 5.0, 0.0]),
            camera_yaw: Some(0.55),
            camera_pitch: Some(0.24),
            camera_distance: Some(21.8),
            camera_zooms_from: Some(38.0),
            forest_controls_scroll: Some(scroll),
            library_open: Some(false),
            ..RenderOptions::default()
        };
        let scroll = std::env::var("GROVE_LOD_SCROLL")
            .ok()
            .and_then(|value| value.parse::<f32>().ok())
            .unwrap_or(930.0);
        render_set(
            "docs/shots/lod-fade",
            "lod-fade",
            |mode| lod_options(mode, 0.12, scroll),
            "Forest mode after a zoom from 38 m to 21.8 m: the 14-oak stand has trees caught inside the LOD crossfade band, drawn as a pixel dissolve between the outgoing and incoming LOD in the same instanced groups (status bar draw calls unchanged), with the Forest panel scrolled to the LOD section showing LOD fade 0.12. The hard-switch pair (lod-fade-off-*.png) is the same forest and camera with LOD fade 0.00.",
            json!({
                "forest": {
                    "count": 14,
                    "width_m": 36.0,
                    "depth_m": 30.0,
                    "age_years": 45.0,
                    "seed": 41,
                    "lod_fade": 0.12,
                },
                "camera": {"distance_m": 21.8, "zoomed_from_m": 38.0, "yaw": 0.55, "pitch": 0.24},
                "hard_switch": {
                    "lod_fade": 0.0,
                    "files": [
                        "lod-fade-off-light-1440x900.png",
                        "lod-fade-off-dark-1280x800.png",
                    ],
                },
            }),
        )?;
        for (mode, label, width, height) in [
            (ThemeMode::Light, "light", 1440u32, 900u32),
            (ThemeMode::Dark, "dark", 1280u32, 800u32),
        ] {
            let mut options = lod_options(mode, 0.0, scroll);
            options.width = width;
            options.height = height;
            let rendered = ui_render::render(&options)?;
            let name = format!("lod-fade-off-{label}-{width}x{height}.png");
            let path = Path::new("docs/shots/lod-fade").join(&name);
            rendered
                .image
                .save(&path)
                .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
            println!("Wrote {} via {}", path.display(), rendered.adapter);
        }
    }

    if wanted("season-blend") {
        let scroll = std::env::var("GROVE_SEASON_SCROLL")
            .ok()
            .and_then(|value| value.parse::<f32>().ok())
            .unwrap_or(430.0);
        render_set(
            "docs/shots/season-blend",
            "season-blend",
            |mode| RenderOptions {
                preset: PRESET.to_owned(),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                season: Some(grove::tree::season::Season::Winter),
                season_amount: Some(1.0),
                season_blend: Some(0.5),
                season_blend_seconds: Some(2.0),
                generation_scroll: Some(scroll),
                library_open: Some(false),
                ..RenderOptions::default()
            },
            "Tree mode at the halfway point of an Autumn to Winter change: Season is Winter, the Season blend slider reads 0.50, and the viewport shows the GPU mix in one frame with no mesh rebuild - half-way leaf tint, roughly half the summer leaves dropped by the shader, and snow at half the winter amount. The Chrome build shows the same scene through the Season blend query parameters (`docs/shots/season-blend/season-blend-web-*.png`).",
            json!({
                "season": "winter",
                "season_amount": 1.0,
                "season_blend": 0.5,
                "season_blend_seconds": 2.0,
                "generation_scroll_px": scroll,
                "browser": {
                    "files": [
                        "season-blend-web-light-1440x900.png",
                        "season-blend-web-dark-1280x800.png",
                    ],
                    "query": "season=winter&season-blend=0.5&season-blend-seconds=2&theme=light",
                    "notes": "Built wasm app in Chromium with the same saved scene; the GPU blend smoke test is tests/browser_season_blend_smoke.mjs.",
                },
            }),
        )?;
    }

    Ok(())
}
