//! Development tool: bake the billboard of the oak and the pine, then render
//! LOD0 and the billboard from the same camera side by side into `docs/images/billboard/`.
//! Needs no GPU and no window.
//!
//! Run with: `cargo run --release --bin render_billboard`

use grove::billboard::bake;
use grove::generator::generate_lods;
use grove::model::Materials;
use grove::presets::find_builtin;
use grove::preview::{render_textured_ortho, render_tree_ortho};
use grove::text::draw_text;
use image::{Rgb, RgbImage};
use std::fs;
use std::path::Path;

const PANEL_WIDTH: usize = 320;
const PANEL_HEIGHT: usize = 500;
const OUTPUT_DIR: &str = "docs/images/billboard";

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;

    for id in ["oak", "pine"] {
        let preset = find_builtin(id).ok_or_else(|| format!("No preset named {id}"))?;
        let lods = generate_lods(&preset.params, 4);
        let materials = Materials {
            bark_color: preset.bark_color,
            leaf_color: preset.leaf_color,
            ..Default::default()
        };
        let billboard = bake(&lods[0], &materials)?;
        let framing = lods[0].bounds;

        let mut sheet = RgbImage::from_pixel(
            (PANEL_WIDTH * 2) as u32,
            PANEL_HEIGHT as u32,
            Rgb([20, 22, 25]),
        );
        // The bake is an orthographic front view. Both panels use that camera,
        // so the silhouette and the scale must match one to one. A turned view
        // would show a crossed billboard at an angle, where it looks narrower
        // than the tree.
        let lod_panel = render_tree_ortho(
            &lods[0],
            preset.bark_color,
            preset.leaf_color,
            PANEL_WIDTH,
            PANEL_HEIGHT,
            framing,
        );
        let billboard_panel = render_textured_ortho(
            &billboard.mesh,
            &billboard.texture,
            PANEL_WIDTH,
            PANEL_HEIGHT,
            framing,
        );
        image::imageops::replace(&mut sheet, &lod_panel, 0, 0);
        image::imageops::replace(&mut sheet, &billboard_panel, PANEL_WIDTH as i64, 0);
        for y in 0..PANEL_HEIGHT {
            sheet.put_pixel(PANEL_WIDTH as u32, y as u32, Rgb([52, 56, 60]));
        }
        draw_text(&mut sheet, 14, 14, "LOD0", 3, [235, 238, 240]);
        draw_text(
            &mut sheet,
            PANEL_WIDTH + 14,
            14,
            "BILLBOARD",
            3,
            [235, 238, 240],
        );

        let path = Path::new(OUTPUT_DIR).join(format!("{id}.png"));
        sheet
            .save(&path)
            .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;

        let lod_size = lods[0].bounds.size();
        let billboard_size = billboard.bounds().size();
        println!(
            "{:<5} LOD0 {:.2}m high, {:.2}m wide; billboard {:.2}m high, {:.2}m wide; \
             {} triangles; texture {}x{}; saved to {}",
            preset.name,
            lod_size.y,
            lod_size.x,
            billboard_size.y,
            billboard_size.x,
            billboard.triangle_count(),
            billboard.texture_size().0,
            billboard.texture_size().1,
            path.display()
        );
    }
    Ok(())
}
