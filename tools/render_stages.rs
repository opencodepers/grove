//! Development tool: draw the Growth stages proof pictures into
//! `docs/shots/growth/`.
//!
//! It writes the app at 1440x900 and 1280x800 with the Growth window open on
//! a Young oak blended 40% toward Mature, a forest view showing the Stage
//! spread slider and mixed-age trees, a five-stage comparison strip drawn by
//! the real GPU renderer, and a `scene.json` that records how the pictures
//! were made.
//!
//! Run with: `cargo run --release --bin render_stages`

use grove::model::Materials;
use grove::theme::ThemeMode;
use grove::tree::growth::{GrowthLook, GrowthStage};
use grove::ui_render::{self, RenderOptions};
use image::{Rgb, RgbImage, RgbaImage};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/growth";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const LEAF_TEXTURE: &str = "assets/textures/leaf.png";
const PRESET: &str = "oak";
const STAGE: GrowthStage = GrowthStage::Young;
const STAGE_BLEND: f32 = 0.40;
const STAGE_SPREAD: f32 = 0.85;
const TILE: [u32; 2] = [260, 320];
const TILE_GAP: u32 = 16;
const MARGIN: u32 = 24;
const HEADER: u32 = 78;
const LABEL: u32 = 100;
const BACKGROUND: [u8; 3] = [16, 18, 22];

fn materials() -> Materials {
    Materials {
        bark_color: [0.38, 0.29, 0.21],
        leaf_color: [0.33, 0.58, 0.20],
        leaf_texture: LEAF_TEXTURE.to_owned(),
        ..Materials::default()
    }
}

fn paste(sheet: &mut RgbImage, image: &RgbaImage, x: u32, y: u32) {
    for (px, py, pixel) in image.enumerate_pixels() {
        if px + x < sheet.width() && py + y < sheet.height() {
            sheet.put_pixel(px + x, py + y, Rgb([pixel[0], pixel[1], pixel[2]]));
        }
    }
}

fn centered_x(text: &str, scale: u32, width: u32) -> usize {
    let text_width = text.chars().count() as u32 * 6 * scale;
    ((width.saturating_sub(text_width)) / 2) as usize
}

fn comparison_sheet(frames: &[(GrowthStage, RgbaImage)]) -> Result<RgbImage, String> {
    if frames.len() != 5 {
        return Err(format!(
            "Expected five growth stage frames, got {}.",
            frames.len()
        ));
    }
    let sheet_width = MARGIN * 2 + TILE[0] * 5 + TILE_GAP * 4;
    let sheet_height = HEADER + TILE[1] + LABEL + MARGIN;
    let mut sheet = RgbImage::from_pixel(
        sheet_width,
        sheet_height,
        Rgb([BACKGROUND[0], BACKGROUND[1], BACKGROUND[2]]),
    );

    grove::text::draw_text(
        &mut sheet,
        MARGIN as usize,
        18,
        "GROVE GROWTH STAGES",
        3,
        [236, 238, 242],
    );
    grove::text::draw_text(
        &mut sheet,
        MARGIN as usize,
        50,
        "SAME SPECIES  FIVE STAGES  REAL RENDERER",
        1,
        [150, 166, 180],
    );

    for (index, (stage, image)) in frames.iter().enumerate() {
        let x = MARGIN + index as u32 * (TILE[0] + TILE_GAP);
        let y = HEADER;
        for px in x.saturating_sub(1)..(x + TILE[0] + 1).min(sheet_width) {
            sheet.put_pixel(px, y.saturating_sub(1), Rgb([52, 58, 68]));
            if y + TILE[1] < sheet_height {
                sheet.put_pixel(px, y + TILE[1], Rgb([52, 58, 68]));
            }
        }
        for py in y.saturating_sub(1)..(y + TILE[1] + 1).min(sheet_height) {
            sheet.put_pixel(x.saturating_sub(1), py, Rgb([52, 58, 68]));
            if x + TILE[0] < sheet_width {
                sheet.put_pixel(x + TILE[0], py, Rgb([52, 58, 68]));
            }
        }
        paste(&mut sheet, image, x, y);
        let label = stage.label().to_uppercase();
        let look = stage.look();
        let stats = [
            format!(
                "HEIGHT {:.0}%  GIRTH {:.0}%",
                look.trunk_height_scale * 100.0,
                look.trunk_girth_scale * 100.0
            ),
            format!(
                "BRANCHES {:.0}%  LENGTH {:.0}%",
                look.branch_count_scale * 100.0,
                look.branch_length_scale * 100.0
            ),
            format!(
                "LEAVES {:.0}%  FLARE {:.0}%",
                look.leaf_density_factor * 100.0,
                look.root_flare_scale * 100.0
            ),
        ];
        grove::text::draw_text(
            &mut sheet,
            x as usize + centered_x(&label, 2, TILE[0]),
            (y + TILE[1] + 10) as usize,
            &label,
            2,
            [236, 238, 242],
        );
        for (line, text) in stats.iter().enumerate() {
            grove::text::draw_text(
                &mut sheet,
                x as usize + centered_x(text, 1, TILE[0]),
                (y + TILE[1] + 36 + line as u32 * 18) as usize,
                text,
                1,
                [156, 170, 184],
            );
        }
    }
    Ok(sheet)
}

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    if !Path::new(LEAF_TEXTURE).is_file() {
        return Err(format!("{LEAF_TEXTURE} is missing."));
    }
    let base = materials();
    let mut previews: Vec<(GrowthStage, RgbaImage)> = Vec::new();

    for (width, height) in SIZES {
        let options = RenderOptions {
            width,
            height,
            preset: PRESET.to_owned(),
            theme: ThemeMode::Dark,
            texture: Some(LEAF_TEXTURE.to_owned()),
            materials: Some(base.clone()),
            stage: Some(STAGE),
            stage_blend: Some(STAGE_BLEND),
            growth_window: true,
            ..RenderOptions::default()
        };
        let rendered = ui_render::render(&options)?;
        let file = output.join(format!("growth-{width}x{height}.png"));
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
        if rendered.growth_previews.len() == 5 {
            previews = rendered.growth_previews;
        }
    }

    // A forest view with the Growth row's Stage spread slider and mixed ages.
    let forest_options = RenderOptions {
        width: 1440,
        height: 900,
        preset: PRESET.to_owned(),
        theme: ThemeMode::Dark,
        texture: Some(LEAF_TEXTURE.to_owned()),
        materials: Some(base.clone()),
        forest: true,
        forest_cluster: Some(0.35),
        stage: Some(GrowthStage::Mature),
        stage_blend: Some(0.0),
        stage_spread: Some(STAGE_SPREAD),
        ..RenderOptions::default()
    };
    let rendered = ui_render::render(&forest_options)?;
    let forest_file = output.join("growth-forest-1440x900.png");
    rendered
        .image
        .save(&forest_file)
        .map_err(|e| format!("Cannot write {}: {e}", forest_file.display()))?;
    println!(
        "Wrote {} ({}x{}, {})",
        forest_file.display(),
        rendered.image.width(),
        rendered.image.height(),
        rendered.adapter
    );

    // Draw the comparison strip fresh at a larger size with the same real
    // renderer that the Growth window uses.
    let preset = grove::presets::find_builtin(PRESET)
        .ok_or_else(|| format!("No built-in preset named {PRESET}."))?;
    let frames = grove::gpu::render_stages(&preset.params, &base, 1.0, TILE)?;
    let sheet = comparison_sheet(&frames)?;
    let sheet_path = output.join("growth-comparison.png");
    sheet
        .save(&sheet_path)
        .map_err(|e| format!("Cannot write {}: {e}", sheet_path.display()))?;
    println!(
        "Wrote {} ({}x{}) from {} previews held in the app",
        sheet_path.display(),
        sheet.width(),
        sheet.height(),
        previews.len()
    );

    let looks: serde_json::Map<String, Value> = GrowthStage::ALL
        .iter()
        .map(|stage| {
            let look: GrowthLook = stage.look();
            (
                stage.id().to_owned(),
                json!({
                    "label": stage.label(),
                    "trunk_height_scale": look.trunk_height_scale,
                    "trunk_girth_scale": look.trunk_girth_scale,
                    "branch_count_scale": look.branch_count_scale,
                    "branch_length_scale": look.branch_length_scale,
                    "leaf_size_scale": look.leaf_size_scale,
                    "crown_spread_scale": look.crown_spread_scale,
                    "leaf_density_factor": look.leaf_density_factor,
                    "level_offset": look.level_offset,
                    "angle_scale": look.angle_scale,
                    "taper_scale": look.taper_scale,
                    "crown_taper_scale": look.crown_taper_scale,
                    "root_flare_scale": look.root_flare_scale,
                }),
            )
        })
        .collect();
    let metadata = json!({
        "preset": PRESET,
        "stage": STAGE.id(),
        "stage_blend": STAGE_BLEND,
        "stage_spread": STAGE_SPREAD,
        "leaf_texture": LEAF_TEXTURE,
        "looks": looks,
        "files": [
            "growth-1440x900.png",
            "growth-1280x800.png",
            "growth-forest-1440x900.png",
            "growth-comparison.png",
        ],
        "notes": "The Growth window screenshots show a Young oak blended 40% toward Mature with the five real-renderer stage previews open. The forest screenshot shows the Stage spread slider at 0.85 with mixed-age trees. The comparison strip shows the same oak at all five full stages from the real GPU renderer, sharing one frame so the height, girth, branch, leaf and flare changes show.",
    });
    let scene_path = output.join("scene.json");
    fs::write(
        &scene_path,
        serde_json::to_string_pretty(&metadata)
            .map_err(|e| format!("Cannot encode scene.json: {e}"))?,
    )
    .map_err(|e| format!("Cannot write {}: {e}", scene_path.display()))?;
    println!("Wrote {}", scene_path.display());
    Ok(())
}
