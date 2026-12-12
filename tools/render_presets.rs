//! Development tool: grow every preset, export it to OBJ and software-render a
//! PNG into `docs/images/presets/`. This needs no GPU and no window.
//!
//! Run with: `cargo run --release --bin render_presets`

use grove::export::export_obj;
use grove::generator::generate;
use grove::model::Materials;
use grove::presets::builtin_presets;
use grove::preview::render_tree;
use std::fs;
use std::path::Path;

const WIDTH: usize = 640;
const HEIGHT: usize = 720;

fn main() -> Result<(), String> {
    let output_dir = Path::new("docs/images/presets");
    fs::create_dir_all(output_dir)
        .map_err(|e| format!("Cannot create {}: {e}", output_dir.display()))?;
    let temp = std::env::temp_dir();

    for preset in builtin_presets() {
        let tree = generate(&preset.params);
        let materials = Materials {
            bark_color: preset.bark_color,
            leaf_color: preset.leaf_color,
            ..Default::default()
        };
        let obj_path = temp.join(format!("grove_preset_{}.obj", preset.id));
        export_obj(&obj_path, &tree, &materials)?;

        let image = render_tree(
            &tree,
            preset.bark_color,
            preset.leaf_color,
            WIDTH,
            HEIGHT,
            tree.bounds,
        );
        let png_path = output_dir.join(format!("{}.png", preset.id));
        image
            .save(&png_path)
            .map_err(|e| format!("Cannot save {}: {e}", png_path.display()))?;

        println!(
            "{:<10} {:>6} triangles   {}",
            preset.name,
            tree.triangle_count(),
            png_path.display()
        );
    }
    Ok(())
}
