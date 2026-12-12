//! Writes the two example scenes in `examples/`, ready to open with File > Open.
//!
//! ```sh
//! cargo run --release --bin make_examples
//! ```

use grove::model::{Materials, TreeParams, Wind};
use grove::presets::find_builtin;
use grove::scene::{SceneFile, save_scene};
use std::path::Path;

fn main() -> Result<(), String> {
    for (id, file) in [
        ("oak", "examples/oak_scene.json"),
        ("pine", "examples/pine_scene.json"),
    ] {
        let preset = find_builtin(id).ok_or_else(|| format!("no built-in preset {id}"))?;
        let mut params = TreeParams::default();
        let mut materials = Materials::default();
        preset.apply(&mut params, &mut materials);
        let scene = SceneFile::new(params, materials, Wind::default(), 3, 1.0);
        save_scene(Path::new(file), &scene)?;
        println!("wrote {file}");
    }
    Ok(())
}
