//! Development tool: software-render the grass, fern, bush and palm forms at
//! 1440x900 and 1280x800 into `docs/shots/forms/`. Needs no GPU and no window.
//!
//! Run with: `cargo run --release --bin render_forms`

use grove::generator::generate;
use grove::presets::find_builtin;
use grove::preview::render_tree;
use std::fs;
use std::path::Path;

const SIZES: [(usize, usize); 2] = [(1440, 900), (1280, 800)];
const FORMS: [&str; 4] = ["grass", "fern", "bush", "palm"];
const OUTPUT_DIR: &str = "docs/shots/forms";

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;
    for id in FORMS {
        let preset = find_builtin(id).ok_or_else(|| format!("No {id} preset"))?;
        let tree = generate(&preset.params);
        let size = tree.bounds.size();
        println!(
            "{:<6} {:>6} tris  {:>5} bones  bounds {:.2} x {:.2} x {:.2}",
            id,
            tree.triangle_count(),
            tree.skeleton.bones.len(),
            size.x,
            size.y,
            size.z
        );
        for (width, height) in SIZES {
            let image = render_tree(
                &tree,
                preset.bark_color,
                preset.leaf_color,
                width,
                height,
                tree.bounds,
            );
            let path = Path::new(OUTPUT_DIR).join(format!("{id}-{width}x{height}.png"));
            image
                .save(&path)
                .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
            println!("  {}", path.display());
        }
    }
    Ok(())
}
