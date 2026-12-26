//! Development tool: draw the real Grove interface at 1440x900 and 1280x800
//! with the species list open, one saved species loaded in the viewport, and
//! write the PNGs into `docs/shots/species/`.
//!
//! Run with: `cargo run --release --bin render_species`

use grove::ui_render::{self, RenderOptions};
use std::fs;
use std::path::Path;

const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const OUTPUT_DIR: &str = "docs/shots/species";
const SPECIES: &str = "examples/species/meadow_oak.species.json";

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;
    if !Path::new(SPECIES).is_file() {
        return Err(format!(
            "{SPECIES} is missing. Save the example species before this tool runs."
        ));
    }
    for (width, height) in SIZES {
        let options = RenderOptions {
            width,
            height,
            preset: "oak".to_owned(),
            species: Some(SPECIES.to_owned()),
            species_window: true,
            ..RenderOptions::default()
        };
        let rendered = ui_render::render(&options)?;
        let path = Path::new(OUTPUT_DIR).join(format!("species-list-{width}x{height}.png"));
        rendered
            .image
            .save(&path)
            .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
        println!(
            "{width}x{height} {} via {} saved to {}",
            SPECIES,
            rendered.adapter,
            path.display()
        );
    }
    Ok(())
}
