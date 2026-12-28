//! Offscreen app shots for the GPU single-tree wind and the bakeable growth
//! animation, in `docs/shots/growth-bake/`: the real Grove window in single
//! tree mode with the wind blowing through the instanced GPU path, the
//! Generation panel trimmed so the viewport has room, and the Output panel
//! scrolled to the glTF Wind bake and Growth bake rows with both clips on.
//!
//! Run with: `cargo run --release --bin render_growth_bake`

use grove::export::growth_bake::{self, GrowthBake};
use grove::model::TreeParams;
use grove::presets;
use grove::theme::ThemeMode;
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/growth-bake";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const WIND_TIME: f32 = 2.45;
const WIND_SECONDS: f32 = 4.0;
const WIND_FPS: u32 = 30;
const GROWTH_SECONDS: f32 = 3.0;
const OUTPUT_SCROLL: f32 = 150.0;

fn oak() -> TreeParams {
    let mut params = presets::find_builtin("oak").expect("oak preset").params;
    params.seed = 7;
    params
}

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    let params = oak();
    let mut files = Vec::new();

    for (width, height) in SIZES {
        let options = RenderOptions {
            theme: ThemeMode::Dark,
            width,
            height,
            preset: "oak".to_owned(),
            lod: 3,
            gust: true,
            wind_time: WIND_TIME,
            export_wind_bake: true,
            export_wind_seconds: Some(WIND_SECONDS),
            export_wind_fps: Some(WIND_FPS),
            export_growth_bake: true,
            export_growth_seconds: Some(GROWTH_SECONDS),
            output_scroll: Some(OUTPUT_SCROLL),
            generation_height: Some(430.0),
            ..RenderOptions::default()
        };
        let rendered = ui_render::render(&options)?;
        let file = output.join(format!("growth-bake-{width}x{height}.png"));
        rendered
            .image
            .save(&file)
            .map_err(|e| format!("Cannot write {}: {e}", file.display()))?;
        println!(
            "Wrote {} ({}x{}, {})",
            file.display(),
            rendered.image.width(),
            rendered.image.height(),
            rendered.adapter
        );
        files.push(format!("growth-bake-{width}x{height}.png"));
    }

    // Record what the growth clip does on the exact tree in the shot, so the
    // scene file states the timing the screenshot's bake settings produce.
    let tree = grove::generator::generate(&params);
    let bake = GrowthBake {
        enabled: true,
        seconds: GROWTH_SECONDS,
        years_per_second: None,
    }
    .clamped();
    let clip = growth_bake::bake_clip(&tree, params.seed, &bake)?;
    let bones = &tree.skeleton.bones;
    let depths: Vec<usize> = (0..bones.len())
        .map(|index| {
            let mut depth = 0;
            let mut parent = bones[index].parent;
            while let Some(up) = parent {
                depth += 1;
                parent = bones[up].parent;
            }
            depth
        })
        .collect();
    let max_depth = depths.iter().copied().max().unwrap_or(0);
    let trunk = bones
        .iter()
        .position(|bone| bone.parent.is_none())
        .unwrap_or(0);
    let deepest = depths
        .iter()
        .position(|depth| *depth == max_depth)
        .unwrap_or(0);
    let half = |bone: usize| {
        clip.scales[bone]
            .iter()
            .position(|scale| scale[0] >= 0.5)
            .map(|index| clip.times[index])
            .unwrap_or(0.0)
    };
    let metadata = json!({
        "files": files,
        "tree": {
            "preset": "oak",
            "seed": params.seed,
            "bones": bones.len(),
            "triangles": tree.triangle_count(),
        },
        "window": {
            "mode": "single tree",
            "gust": true,
            "wind_time_s": WIND_TIME,
            "generation_height_px": 430.0,
            "output_scroll_px": OUTPUT_SCROLL,
        },
        "wind": {
            "gpu_instanced_single_tree": true,
            "wind_bake": true,
            "seconds": WIND_SECONDS,
            "fps": WIND_FPS,
            "animation": "wind",
            "channels": "rotation on every joint",
        },
        "growth": {
            "growth_bake": true,
            "seconds": bake.seconds,
            "animation": growth_bake::ANIMATION_NAME,
            "fps": growth_bake::FPS,
            "keys": clip.times.len(),
            "channels": "scale on every joint",
            "seed": params.seed,
            "trunk_half_time_s": half(trunk),
            "deepest_branch_depth": max_depth,
            "deepest_branch_half_time_s": half(deepest),
            "notes": "Bones grow from a seedling to full size along the branch order (trunk first, deepest branches last), leaf-bearing bones open after their branch, and the seed shifts the timing. Both clips share one skin and sit side by side in one GLB.",
        },
        "notes": "The single tree bends through the same instanced GPU wind shader and wind uniform as the forest (no CPU re-pose or vertex re-upload per frame). The Output panel is scrolled to the Wind bake (4.0 s, 30 fps) and Growth bake (3.0 s) rows, both on. The two sizes are 1440x900 and 1280x800.",
    });
    let scene_path = output.join("scene.json");
    fs::write(
        &scene_path,
        serde_json::to_string_pretty(&metadata).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Cannot write {}: {e}", scene_path.display()))?;
    println!("Wrote {}", scene_path.display());
    Ok(())
}
