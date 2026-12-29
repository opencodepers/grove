//! Development tool: draw the real Grove Leaf mesh editor and the applied
//! custom leaf at 1440x900 and 1280x800 in light and dark. Writes into
//! `docs/shots/leaf-mesh-editor/`.
//!
//! Run with: `cargo run --release --bin render_leaf_mesh_editor`

use grove::theme::ThemeMode;
use grove::tree::leaf_shape::review_drawn_shape;
use grove::tree::library;
use grove::ui_render::{self, RenderOptions};
use std::fs;
use std::path::Path;

const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const OUTPUT_DIR: &str = "docs/shots/leaf-mesh-editor";

/// A camera target inside the oak crown where the custom star leaves are thick,
/// so the close-up shows the real leaf mesh in the viewport.
fn closeup_target() -> [f32; 3] {
    let Some(entry) = library::find("oak") else {
        return [0.0, 6.0, 0.0];
    };
    let species = entry.species();
    let mut params = species.individual_params(0);
    params.forces = Default::default();
    let review = review_drawn_shape();
    params.custom_leaf = Some(review.clone());
    let mesh = grove::generator::generate_level(&params, 0, 1.0);
    let stride = review.outline_points().max(1);
    let centers: Vec<glam::Vec3> = mesh
        .leaves
        .positions
        .chunks_exact(stride)
        .map(|leaf| {
            let sum = leaf
                .iter()
                .fold(glam::Vec3::ZERO, |acc, p| acc + glam::Vec3::from_array(*p));
            sum / leaf.len() as f32
        })
        .collect();
    let Some(seed) = centers.iter().copied().max_by(|a, b| {
        let sa = a.y * 0.45 - (a.x.abs() - 2.2).abs() * 0.6 - (a.z.abs() - 1.0).abs() * 0.6;
        let sb = b.y * 0.45 - (b.x.abs() - 2.2).abs() * 0.6 - (b.z.abs() - 1.0).abs() * 0.6;
        sa.total_cmp(&sb)
    }) else {
        return [0.0, 6.0, 0.0];
    };
    let mut sum = glam::Vec3::ZERO;
    let mut count = 0.0f32;
    for center in &centers {
        if center.distance(seed) < 0.75 {
            sum += *center;
            count += 1.0;
        }
    }
    let target = if count > 0.0 { sum / count } else { seed };
    [target.x, target.y, target.z]
}

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;
    let filter: Option<String> = std::env::args().nth(1);
    for (width, height) in SIZES {
        for (mode, label) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            let base = RenderOptions {
                theme: mode,
                width,
                height,
                preset: "oak".to_owned(),
                page: Some("Leaf".to_owned()),
                ..RenderOptions::default()
            };
            let closeup = closeup_target();
            let states = [
                // The editor open on a drawn star leaf with the veined texture,
                // applied to the oak, and two shapes saved in the library.
                (
                    "leaf-editor-drawn",
                    RenderOptions {
                        leaf_editor: true,
                        leaf_drawn: true,
                        leaf_texture: Some("veined".to_owned()),
                        leaf_apply: true,
                        leaf_demo_library: true,
                        ..base.clone()
                    },
                ),
                // The editor open on the built-in maple outline, before Apply.
                (
                    "leaf-editor-preset",
                    RenderOptions {
                        leaf_editor: true,
                        leaf_preset: Some("maple".to_owned()),
                        ..base.clone()
                    },
                ),
                // The editor closed: the oak in the viewport and the Leaf page
                // with the applied custom leaf.
                (
                    "leaf-applied",
                    RenderOptions {
                        leaf_drawn: true,
                        leaf_texture: Some("veined".to_owned()),
                        leaf_apply: true,
                        ..base.clone()
                    },
                ),
                // A close-up of the oak crown: the real custom star leaves in
                // the viewport, with the Leaf page beside them.
                (
                    "leaf-closeup",
                    RenderOptions {
                        leaf_drawn: true,
                        leaf_texture: Some("gold".to_owned()),
                        leaf_apply: true,
                        camera_target: Some(closeup),
                        camera_distance: Some(2.4),
                        camera_yaw: Some(0.6),
                        camera_pitch: Some(0.12),
                        ..base.clone()
                    },
                ),
            ];
            for (name, options) in states {
                if let Some(filter) = &filter
                    && !name.contains(filter.as_str())
                {
                    continue;
                }
                let rendered = ui_render::render(&options)?;
                let path =
                    Path::new(OUTPUT_DIR).join(format!("{name}-{label}-{width}x{height}.png"));
                rendered
                    .image
                    .save(&path)
                    .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
                println!(
                    "{width}x{height} {label} {name} via {} saved to {}",
                    rendered.adapter,
                    path.display()
                );
            }
        }
    }
    Ok(())
}
