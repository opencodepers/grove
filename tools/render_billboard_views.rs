//! Development tool: bake the oak billboard with 4 and 8 views, save the raw
//! atlases, and draw the four main views side by side into
//! `docs/shots/billboards/`. Needs no GPU and no window.
//!
//! Run with: `cargo run --release --bin render_billboard_views`

use grove::billboard::{BillboardSettings, bake_with_settings};
use grove::generator::generate_lods;
use grove::model::Materials;
use grove::presets::find_builtin;
use grove::preview::render_textured_ortho;
use grove::text::draw_text;
use image::{Rgb, RgbImage};
use std::fs;
use std::path::Path;

const PANEL_WIDTH: usize = 380;
const PANEL_HEIGHT: usize = 560;
const OUTPUT_DIR: &str = "docs/shots/billboards";

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;
    let preset = find_builtin("oak").ok_or_else(|| "No oak preset".to_owned())?;
    let lods = generate_lods(&preset.params, 3);
    let materials = Materials {
        bark_color: preset.bark_color,
        leaf_color: preset.leaf_color,
        ..Default::default()
    };

    let baseline = bake_with_settings(&lods[0], &materials, 2, BillboardSettings::default())
        .expect("bake the default single view");
    println!(
        "default single view: {}x{} px",
        baseline.texture.width(),
        baseline.texture.height()
    );

    for views in [4u32, 8u32] {
        let settings = BillboardSettings {
            views,
            atlas_size: 1024,
        };
        let billboard =
            bake_with_settings(&lods[0], &materials, 2, settings).expect("bake the atlas");
        let path = Path::new(OUTPUT_DIR).join(format!("atlas-{views}.png"));
        billboard
            .texture
            .save(&path)
            .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
        println!(
            "atlas-{views}.png: {}x{} px, {} columns x {} rows, cell {}x{}, angles {:?}",
            billboard.texture.width(),
            billboard.texture.height(),
            billboard.columns,
            billboard.rows,
            billboard.cell_pixels.0,
            billboard.cell_pixels.1,
            billboard.angles_degrees
        );
    }

    // Four angles of the same tree, each drawn from the atlas cell that the
    // engine lookup picks for that camera angle.
    let settings = BillboardSettings {
        views: 4,
        atlas_size: 1024,
    };
    let billboard = bake_with_settings(&lods[0], &materials, 2, settings).expect("bake 4 views");
    let framing = billboard.bounds();
    let mut sheet = RgbImage::from_pixel(
        (PANEL_WIDTH * 4) as u32,
        PANEL_HEIGHT as u32,
        Rgb([20, 22, 25]),
    );
    for (column, angle) in [0.0f32, 90.0, 180.0, 270.0].iter().enumerate() {
        let cell = billboard.view_index_for_azimuth(*angle);
        let posed = billboard.view_mesh(cell);
        let panel = render_textured_ortho(
            &posed,
            &billboard.texture,
            PANEL_WIDTH,
            PANEL_HEIGHT,
            framing,
        );
        let x = (column * PANEL_WIDTH) as i64;
        image::imageops::replace(&mut sheet, &panel, x, 0);
        for y in 0..PANEL_HEIGHT as u32 {
            sheet.put_pixel(x as u32, y, Rgb([52, 56, 60]));
        }
        draw_text(
            &mut sheet,
            x as usize + 16,
            16,
            &format!("SIDE {:.0}", angle),
            3,
            [235, 238, 240],
        );
    }
    let path = Path::new(OUTPUT_DIR).join("four-angles.png");
    sheet
        .save(&path)
        .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
    println!("four-angles.png saved to {}", path.display());
    Ok(())
}
