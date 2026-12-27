//! Development tool: draw the procedural root proof pictures into
//! `docs/shots/roots/`.
//!
//! It writes the real Grove window at 1440x900 and 1280x800 in Single Tree
//! mode on the oak preset with the Roots section on, the tap root, lateral
//! roots and fine roots active, and the viewport drawing the root system in
//! bark together with the tree.
//!
//! Run with: `cargo run --release --bin render_roots`

use grove::model::{RootGen, Roots};
use grove::theme::ThemeMode;
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/roots";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const PRESET: &str = "oak";

fn roots() -> Roots {
    Roots {
        on: true,
        tap: RootGen {
            count: 1,
            angle: 84.0,
            taper: 0.34,
            spread: 0.22,
            depth: 2.8,
        },
        lateral: RootGen {
            count: 9,
            angle: 70.0,
            taper: 0.28,
            spread: 3.2,
            depth: 1.15,
        },
        fine: RootGen {
            count: 3,
            angle: 36.0,
            taper: 0.55,
            spread: 1.0,
            depth: 0.4,
        },
    }
}

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    let roots = roots();
    let mut files = Vec::new();
    for (width, height) in SIZES {
        let options = RenderOptions {
            width,
            height,
            preset: PRESET.to_owned(),
            theme: ThemeMode::Dark,
            roots: Some(roots),
            library_open: Some(false),
            ..RenderOptions::default()
        };
        let rendered = ui_render::render(&options)?;
        let file = output.join(format!("roots-{width}x{height}.png"));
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
        files.push(format!("roots-{width}x{height}.png"));
    }
    let metadata = json!({
        "preset": PRESET,
        "roots": {
            "on": true,
            "tap": { "count": roots.tap.count, "angle": roots.tap.angle, "taper": roots.tap.taper, "spread": roots.tap.spread, "depth": roots.tap.depth },
            "lateral": { "count": roots.lateral.count, "angle": roots.lateral.angle, "taper": roots.lateral.taper, "spread": roots.lateral.spread, "depth": roots.lateral.depth },
            "fine": { "count": roots.fine.count, "angle": roots.fine.angle, "taper": roots.fine.taper, "spread": roots.fine.spread, "depth": roots.fine.depth },
        },
        "files": files,
        "notes": "Single Tree mode on the oak preset. The Generation panel shows the Roots section with On active, the Tap root, Lateral roots and Fine roots tabs and the Count, Angle, Taper, Spread and Depth sliders. The viewport draws the same root meshes as the generator and exporter: the tap root goes deep under the trunk centre, lateral roots spread around the base and follow the ground shallow toward the rim, and fine roots branch off them, all with bark material.",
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
