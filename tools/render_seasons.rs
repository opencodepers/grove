//! Development tool: draw the Seasons proof pictures into `docs/shots/seasons/`.
//!
//! It writes the app at 1440x900 and 1280x800 with the Season window open on
//! an autumn oak with a per-season colour override, a four-season comparison
//! strip drawn by the real GPU renderer, and a `scene.json` that records how
//! the pictures were made.
//!
//! Run with: `cargo run --release --bin render_seasons`

use grove::model::Materials;
use grove::theme::ThemeMode;
use grove::tree::season::{Season, SeasonColour, SeasonLook, SeasonPalette};
use grove::ui_render::{self, RenderOptions};
use image::{Rgb, RgbImage, RgbaImage};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/seasons";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const LEAF_TEXTURE: &str = "assets/textures/leaf.png";
const PRESET: &str = "oak";
const SEASON: Season = Season::Autumn;
const SEASON_AMOUNT: f32 = 0.65;
const TILE: [u32; 2] = [340, 400];
const TILE_GAP: u32 = 16;
const MARGIN: u32 = 24;
const HEADER: u32 = 78;
const LABEL: u32 = 62;
const BACKGROUND: [u8; 3] = [16, 18, 22];

fn materials() -> Materials {
    Materials {
        bark_color: [0.38, 0.29, 0.21],
        leaf_color: [0.33, 0.58, 0.20],
        leaf_texture: LEAF_TEXTURE.to_owned(),
        season_colors: SeasonPalette {
            // An oak keeps a rusty orange in autumn; the next species may
            // override the same season with another colour.
            autumn: Some(SeasonColour {
                leaf: Some([0.80, 0.30, 0.10]),
                bark: Some([0.42, 0.32, 0.23]),
            }),
            ..SeasonPalette::default()
        },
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

fn comparison_sheet(frames: &[(Season, RgbaImage)]) -> Result<RgbImage, String> {
    if frames.len() != 4 {
        return Err(format!(
            "Expected four season frames, got {}.",
            frames.len()
        ));
    }
    let sheet_width = MARGIN * 2 + TILE[0] * 4 + TILE_GAP * 3;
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
        "GROVE SEASONS",
        3,
        [236, 238, 242],
    );
    grove::text::draw_text(
        &mut sheet,
        MARGIN as usize,
        50,
        "SAME TREE  BASE COLOURS  REAL RENDERER",
        1,
        [150, 166, 180],
    );

    for (index, (season, image)) in frames.iter().enumerate() {
        let x = MARGIN + index as u32 * (TILE[0] + TILE_GAP);
        let y = HEADER;
        // A thin frame keeps each render separate on the dark sheet.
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
        let label = season.label().to_uppercase();
        let look = season.look();
        let stats = format!(
            "LEAVES {:.0}%  SNOW {:.0}%",
            look.leaf_density * 100.0,
            look.snow * 100.0
        );
        grove::text::draw_text(
            &mut sheet,
            x as usize + centered_x(&label, 2, TILE[0]),
            (y + TILE[1] + 12) as usize,
            &label,
            2,
            [236, 238, 242],
        );
        grove::text::draw_text(
            &mut sheet,
            x as usize + centered_x(&stats, 1, TILE[0]),
            (y + TILE[1] + 36) as usize,
            &stats,
            1,
            [156, 170, 184],
        );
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
    let mut previews: Vec<(Season, RgbaImage)> = Vec::new();

    for (width, height) in SIZES {
        let options = RenderOptions {
            width,
            height,
            preset: PRESET.to_owned(),
            theme: ThemeMode::Dark,
            texture: Some(LEAF_TEXTURE.to_owned()),
            materials: Some(base.clone()),
            season: Some(SEASON),
            season_amount: Some(SEASON_AMOUNT),
            season_window: true,
            ..RenderOptions::default()
        };
        let rendered = ui_render::render(&options)?;
        let file = output.join(format!("seasons-{width}x{height}.png"));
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
        if rendered.season_previews.len() == 4 {
            previews = rendered.season_previews;
        }
    }

    // Draw the comparison strip fresh at a larger size with the same real
    // renderer that the Season window uses.
    let preset = grove::presets::find_builtin(PRESET)
        .ok_or_else(|| format!("No built-in preset named {PRESET}."))?;
    let frames = grove::gpu::render_seasons(&preset.params, &base, 1.0, TILE)?;
    let sheet = comparison_sheet(&frames)?;
    let sheet_path = output.join("season-comparison.png");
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

    let looks: serde_json::Map<String, Value> = Season::ALL
        .iter()
        .map(|season| {
            let look: SeasonLook = season.look();
            (
                season.id().to_owned(),
                json!({
                    "leaf_tint": look.leaf_tint,
                    "leaf_density": look.leaf_density,
                    "bark_tint": look.bark_tint,
                    "snow": look.snow,
                }),
            )
        })
        .collect();
    let metadata = json!({
        "preset": PRESET,
        "season": SEASON.id(),
        "season_amount": SEASON_AMOUNT,
        "leaf_texture": LEAF_TEXTURE,
        "palette": base.season_colors,
        "looks": looks,
        "files": [
            "seasons-1440x900.png",
            "seasons-1280x800.png",
            "season-comparison.png",
        ],
        "notes": "Screenshots use the Season window on an autumn oak at 65% blend; the comparison strip shows the same tree and base colours in all four full seasons from the real GPU renderer.",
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
