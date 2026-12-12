//! Development tool: render LOD0 to LOD3 of the oak and the pine side by side,
//! with one fixed camera, into `docs/images/lod/`. Needs no GPU and no window.
//!
//! Run with: `cargo run --release --bin render_lods`

use grove::generator::generate_lods;
use grove::presets::find_builtin;
use grove::preview::render_tree;
use grove::text::draw_text;
use image::{Rgb, RgbImage};
use std::fs;
use std::path::Path;

const PANEL_WIDTH: usize = 400;
const PANEL_HEIGHT: usize = 500;
const OUTPUT_DIR: &str = "docs/images/lod";

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;

    for id in ["oak", "pine"] {
        let preset = find_builtin(id).ok_or_else(|| format!("No preset named {id}"))?;
        let lods = generate_lods(&preset.params, 4);
        let framing = lods[0].bounds;
        let mut sheet = RgbImage::from_pixel(
            (PANEL_WIDTH * lods.len()) as u32,
            PANEL_HEIGHT as u32,
            Rgb([20, 22, 25]),
        );

        for (level, lod) in lods.iter().enumerate() {
            let panel = render_tree(
                lod,
                preset.bark_color,
                preset.leaf_color,
                PANEL_WIDTH,
                PANEL_HEIGHT,
                framing,
            );
            let x = (level * PANEL_WIDTH) as i64;
            image::imageops::replace(&mut sheet, &panel, x, 0);
            // A thin divider between panels.
            for y in 0..PANEL_HEIGHT {
                sheet.put_pixel(x as u32, y as u32, Rgb([52, 56, 60]));
            }
            draw_text(
                &mut sheet,
                x as usize + 14,
                14,
                &format!("LOD{level}"),
                3,
                [235, 238, 240],
            );
            println!(
                "{} LOD{level}: {} triangles",
                preset.name,
                lod.triangle_count()
            );
        }

        let path = Path::new(OUTPUT_DIR).join(format!("{id}.png"));
        sheet
            .save(&path)
            .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
        println!("{} saved to {}", preset.name, path.display());
    }
    Ok(())
}
