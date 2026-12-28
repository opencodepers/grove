//! Development tool: draw the visual-system proof pictures into
//! `docs/shots/visual-system/`.
//!
//! It writes the real editor and the workbench specimen view at 1440x900 and
//! 1280x800 in both themes: window and workbench, light and dark, eight
//! images in all.
//!
//! Run with: `cargo run --release --bin render_visual_system`

use grove::theme::ThemeMode;
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/visual-system";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    let mut files = Vec::new();
    for (width, height) in SIZES {
        for theme in [ThemeMode::Light, ThemeMode::Dark] {
            for workbench in [false, true] {
                let options = RenderOptions {
                    width,
                    height,
                    preset: "oak".to_owned(),
                    theme,
                    texture: Some("assets/textures/leaf.png".to_owned()),
                    library_open: Some(false),
                    workbench,
                    ..RenderOptions::default()
                };
                let rendered = ui_render::render(&options)?;
                let kind = if workbench { "workbench" } else { "window" };
                let name = format!(
                    "{kind}-{}-{width}x{height}.png",
                    theme.label().to_lowercase()
                );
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
    }
    let metadata = json!({
        "preset": "oak",
        "themes": ["light", "dark"],
        "sizes": ["1440x900", "1280x800"],
        "views": ["window", "workbench"],
        "tiers": {
            "core": "src/ui/tokens.rs (Core): neutral and accent/success/warning/danger/info ramps, radii, borders, spacing, z, motion, elevation",
            "semantic": "src/ui/tokens.rs (Semantic): surface, ink, border, focus, status, density",
            "components": "src/ui/tokens.rs (Components): one block per primitive",
        },
        "fonts": "Source Sans 3 / Inter (tabular digits) / Source Code Pro",
        "files": files,
        "notes": "The real Grove editor and the Window > Workbench specimen view rendered offscreen with wgpu. The workbench groups every specimen under collapsible section headers with one uniform gallery grid, one cell size, even gutters and palette tiles for the colour roles, in the active theme and dense density.",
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
