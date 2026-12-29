//! Development tool: draw the real Grove Branch editor at 1440x900 and
//! 1280x800 in light and dark, with a moved and scaled branch, a hidden
//! branch, and a leaf cluster with a swapped leaf mesh. Writes into
//! `docs/shots/branch-overrides/`.
//!
//! Run with: `cargo run --release --bin render_branch_overrides`

use grove::theme::ThemeMode;
use grove::tree::overrides::OverrideTarget;
use grove::ui_render::{self, RenderOptions};
use std::fs;
use std::path::Path;

const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const OUTPUT_DIR: &str = "docs/shots/branch-overrides";

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;
    for (width, height) in SIZES {
        for (mode, label) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            // The Properties panel is shorter than the Branch editor; these
            // offsets show the controls each image is about.
            let sliders = if height >= 900 { 140.0 } else { 225.0 };
            let leaf_scroll = if height >= 900 { 165.0 } else { 225.0 };
            let base = RenderOptions {
                theme: mode,
                width,
                height,
                preset: "oak".to_owned(),
                branch_tool: true,
                ..RenderOptions::default()
            };
            let states = [
                (
                    "branch-editor",
                    RenderOptions {
                        branch_pick: Some((OverrideTarget::Branch, 2)),
                        branch_offset: Some([0.7, 0.35, 0.15]),
                        branch_scale: Some(1.3),
                        properties_scroll: sliders,
                        ..base.clone()
                    },
                ),
                (
                    "branch-hidden",
                    RenderOptions {
                        branch_pick: Some((OverrideTarget::Branch, 2)),
                        branch_hide: true,
                        properties_scroll: sliders,
                        ..base.clone()
                    },
                ),
                (
                    "leaf-mesh",
                    RenderOptions {
                        branch_pick: Some((OverrideTarget::LeafCluster, 12)),
                        branch_leaf_shape: Some("maple".to_owned()),
                        properties_scroll: leaf_scroll,
                        ..base.clone()
                    },
                ),
            ];
            for (name, options) in states {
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
