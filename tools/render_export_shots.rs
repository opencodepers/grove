//! Development tool: render the three game-export LODs and the billboard at
//! 1600x1000 into `docs/shots/export/`. Needs no GPU and no window.
//!
//! Run with: `cargo run --release --bin render_export_shots`

use grove::game_export::{DEFAULT_DROP, billboard_plane};
use grove::generator::generate_game_lods;
use grove::impostor;
use grove::model::Materials;
use grove::presets::find_builtin;
use grove::preview::{render_textured_ortho, render_tree_ortho};
use grove::text::draw_text;
use std::fs;
use std::path::Path;

const WIDTH: usize = 1600;
const HEIGHT: usize = 1000;
const OUTPUT_DIR: &str = "docs/shots/export";

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR)
        .map_err(|error| format!("Cannot create {OUTPUT_DIR}: {error}"))?;
    let preset = find_builtin("oak").ok_or_else(|| "No oak preset".to_owned())?;
    let params = preset.params.clone();
    let mut materials = Materials {
        bark_color: preset.bark_color,
        leaf_color: preset.leaf_color,
        ..Default::default()
    };
    if Path::new("assets/textures/leaf.png").exists() {
        materials.leaf_texture = "assets/textures/leaf.png".to_owned();
    }
    let lods = generate_game_lods(&params, 1.0, DEFAULT_DROP);
    let framing = lods[0].bounds;

    for (level, mesh) in lods.iter().enumerate() {
        let mut image = render_tree_ortho(
            mesh,
            materials.bark_color,
            materials.leaf_color,
            WIDTH,
            HEIGHT,
            framing,
        );
        draw_text(
            &mut image,
            28,
            28,
            &format!("LOD{level}"),
            4,
            [235, 238, 240],
        );
        let path = Path::new(OUTPUT_DIR).join(format!("lod{level}.png"));
        image
            .save(&path)
            .map_err(|error| format!("Cannot save {}: {error}", path.display()))?;
        println!(
            "LOD{level}: {} triangles, saved to {}",
            mesh.triangle_count(),
            path.display()
        );
    }

    let atlas = impostor::bake(&lods[0], &materials)?;
    let plane = billboard_plane(&lods[0].bounds, &atlas);
    let mut image = render_textured_ortho(&plane, &atlas.image, WIDTH, HEIGHT, framing);
    draw_text(&mut image, 28, 28, "BILLBOARD", 4, [235, 238, 240]);
    let path = Path::new(OUTPUT_DIR).join("billboard.png");
    image
        .save(&path)
        .map_err(|error| format!("Cannot save {}: {error}", path.display()))?;
    println!(
        "Billboard: {} triangles, atlas {}x{}, saved to {}",
        plane.triangle_count(),
        atlas.image.width(),
        atlas.image.height(),
        path.display()
    );
    Ok(())
}
