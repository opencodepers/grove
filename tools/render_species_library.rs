//! Development tool: draw the real Grove Species browser at 1440x900 and
//! 1280x800 in light and dark, both the full library and the Palm family
//! filter, and compose a contact sheet of every built-in species drawn by the
//! real software renderer. Writes into `docs/shots/species-library/`.
//!
//! Run with: `cargo run --release --bin render_species_library`

use grove::generator;
use grove::theme::ThemeMode;
use grove::tree::library;
use grove::ui_render::{self, RenderOptions};
use image::{GenericImage, Rgb, RgbImage};
use std::fs;
use std::path::Path;

const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const OUTPUT_DIR: &str = "docs/shots/species-library";

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;
    for (width, height) in SIZES {
        for (mode, label) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            // The full browser: every filter visible, with a palm applied so
            // the preview and the species panel show a real new species.
            let options = RenderOptions {
                theme: mode,
                width,
                height,
                preset: "oak".to_owned(),
                species_library: Some("windmill_palm".to_owned()),
                species_browser: true,
                ..RenderOptions::default()
            };
            let rendered = ui_render::render(&options)?;
            let path =
                Path::new(OUTPUT_DIR).join(format!("species-browser-{label}-{width}x{height}.png"));
            rendered
                .image
                .save(&path)
                .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
            println!(
                "{width}x{height} {label} browser via {} saved to {}",
                rendered.adapter,
                path.display()
            );

            // The Palm family filter: both palms listed with their thumbnails.
            let filtered = RenderOptions {
                theme: mode,
                width,
                height,
                preset: "oak".to_owned(),
                species_library: Some("coconut_palm".to_owned()),
                species_browser: true,
                species_group: Some("palm".to_owned()),
                ..RenderOptions::default()
            };
            let rendered = ui_render::render(&filtered)?;
            let path = Path::new(OUTPUT_DIR).join(format!(
                "species-browser-palms-{label}-{width}x{height}.png"
            ));
            rendered
                .image
                .save(&path)
                .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
            println!(
                "{width}x{height} {label} palm filter saved to {}",
                path.display()
            );
        }
    }

    for (_mode, label, background) in [
        (ThemeMode::Light, "light", [238u8, 240, 243]),
        (ThemeMode::Dark, "dark", [18u8, 20, 24]),
    ] {
        let entries = library::all();
        let columns = 6usize;
        let rows = entries.len().div_ceil(columns);
        let cell_w = 320u32;
        let cell_h = 230u32;
        let gap = 6u32;
        let mut sheet = RgbImage::from_pixel(
            columns as u32 * cell_w + (columns as u32 + 1) * gap,
            rows as u32 * cell_h + (rows as u32 + 1) * gap,
            Rgb(background),
        );
        for (index, entry) in entries.iter().enumerate() {
            let species = entry.species();
            let params = species.individual_params(0);
            let mesh = generator::generate_level(&params, 0, 1.0);
            let thumb = grove::preview::render_tree_materials(
                &mesh,
                &species.materials,
                cell_w as usize,
                cell_h as usize,
                mesh.bounds,
            );
            let x = gap + (index % columns) as u32 * (cell_w + gap);
            let y = gap + (index / columns) as u32 * (cell_h + gap);
            sheet.copy_from(&thumb, x, y).map_err(|e| format!("{e}"))?;
        }
        let path = Path::new(OUTPUT_DIR).join(format!("species-contact-sheet-{label}.png"));
        sheet
            .save(&path)
            .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
        println!(
            "{label} contact sheet ({} species) saved to {}",
            entries.len(),
            path.display()
        );
    }
    Ok(())
}
