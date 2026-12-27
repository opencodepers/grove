//! Development tool: draw the design-system wiring proof pictures into
//! `docs/shots/ds-wiring/`.
//!
//! It writes the real editor at 1440x900 and 1280x800 with Grove wired onto
//! the shared `opencodepers-ui` kit at tag `v0.2.0`: GROVE accent, Dense
//! density, kit widgets and the kit fonts.
//!
//! Run with: `cargo run --release --bin render_ds_wiring`

use grove::theme::{ACCENT, DENSITY, Theme, ThemeMode};
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/ds-wiring";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    let theme = Theme::dark();
    let mut files = Vec::new();
    for (width, height) in SIZES {
        let options = RenderOptions {
            width,
            height,
            preset: "oak".to_owned(),
            theme: ThemeMode::Dark,
            texture: Some("assets/textures/leaf.png".to_owned()),
            library_open: Some(false),
            ..RenderOptions::default()
        };
        let rendered = ui_render::render(&options)?;
        let file = output.join(format!("ds-wiring-{width}x{height}.png"));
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
        files.push(format!("ds-wiring-{width}x{height}.png"));
    }

    let metadata = json!({
        "preset": "oak",
        "theme": "dark",
        "design_system": {
            "crate": "opencodepers-ui",
            "tag": "v0.2.0",
            "commit": "f01f0e1",
            "accent": ACCENT.name,
            "accent_fill": format!("#{:06X}", ACCENT.fill),
            "density": DENSITY.label(),
            "control_height": theme.kit.metrics.control,
            "gap": theme.kit.metrics.gap,
            "body_font": theme.kit.metrics.font,
            "label_font": theme.kit.metrics.font_small,
            "fonts": "Source Sans 3 / Source Code Pro",
        },
        "files": files,
        "notes": "The real Grove editor rendered offscreen at 1440x900 and 1280x800 with the SpeedTree Modeler layout, two toolbar rows, panel positions, kit theme and kit widgets (buttons, sliders, text fields). GROVE accent fill #12805C, Dense density (22 px controls).",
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
