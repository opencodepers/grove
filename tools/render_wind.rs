//! Development tool: render a range of wind frames for the oak and the palm
//! with the software renderer, then build a GIF for each tree.
//!
//! Run with: `cargo run --release --bin render_wind -- [frames] [fps]`
//! The defaults are 8 frames at 4 fps. Frames go to `docs/images/wind/`.

use grove::export::export_obj;
use grove::generator::{generate, generate_at};
use grove::model::{Materials, Wind};
use grove::presets::find_builtin;
use grove::preview::render_tree;
use grove::wind;
use image::codecs::gif::{GifEncoder, Repeat};
use image::{Delay, DynamicImage, Frame, RgbImage};
use std::fs::{self, File};
use std::path::Path;

const WIDTH: usize = 480;
const HEIGHT: usize = 600;
const OUTPUT_DIR: &str = "docs/images/wind";

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let frames: usize = args
        .first()
        .and_then(|value| value.parse().ok())
        .unwrap_or(8)
        .clamp(1, 240);
    let fps: f32 = args
        .get(1)
        .and_then(|value| value.parse().ok())
        .unwrap_or(4.0);
    let fps = if fps.is_finite() && fps > 0.01 {
        fps
    } else {
        4.0
    };
    let times = wind::frame_times(frames, fps);
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;

    // A steady breeze with visible gusts. The frames span about two seconds
    // with the default 8 frames at 4 fps.
    let settings = Wind {
        strength: 0.7,
        speed: 1.0,
        direction_degrees: 35.0,
        gust_amount: 0.45,
        gust_scale: 0.9,
        trunk: 1.0,
        flutter: 1.0,
        ..Wind::default()
    };
    let temp = std::env::temp_dir();

    for (id, label) in [("oak", "Oak"), ("palm", "Palm")] {
        let preset = find_builtin(id).ok_or_else(|| format!("No preset named {id}"))?;
        let still = generate(&preset.params);
        let materials = Materials {
            bark_color: preset.bark_color,
            leaf_color: preset.leaf_color,
            ..Default::default()
        };
        let mut images: Vec<RgbImage> = Vec::with_capacity(frames);

        for (index, time) in times.iter().enumerate() {
            let tree = generate_at(&preset.params, &settings, *time);
            let obj_path = temp.join(format!("grove_wind_{id}_{index:02}.obj"));
            export_obj(&obj_path, &tree, &materials)?;
            let image = render_tree(
                &tree,
                preset.bark_color,
                preset.leaf_color,
                WIDTH,
                HEIGHT,
                still.bounds,
            );
            let png_path = Path::new(OUTPUT_DIR).join(format!("{id}_{index:02}.png"));
            image
                .save(&png_path)
                .map_err(|e| format!("Cannot save {}: {e}", png_path.display()))?;
            images.push(image);
            println!(
                "{label:<5} frame {index} at {time:.2} s   {}",
                png_path.display()
            );
        }

        let gif_path = Path::new(OUTPUT_DIR).join(format!("{id}.gif"));
        write_gif(&images, fps, &gif_path)?;
        println!("{label:<5} animation   {}", gif_path.display());
    }
    Ok(())
}

fn write_gif(images: &[RgbImage], fps: f32, path: &Path) -> Result<(), String> {
    let file = File::create(path).map_err(|e| format!("Cannot create {}: {e}", path.display()))?;
    let mut encoder = GifEncoder::new(file);
    encoder
        .set_repeat(Repeat::Infinite)
        .map_err(|e| format!("Cannot start {}: {e}", path.display()))?;
    let delay = Delay::from_numer_denom_ms((1000.0 / fps).round().max(1.0) as u32, 1);
    for image in images {
        let rgba = DynamicImage::ImageRgb8(image.clone()).to_rgba8();
        encoder
            .encode_frame(Frame::from_parts(rgba, 0, 0, delay))
            .map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    }
    Ok(())
}
