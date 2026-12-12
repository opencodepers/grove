//! Development tool: draw a tree through the real wgpu viewport pipeline with
//! no window and no surface, and write a PNG.
//!
//! Run with: `cargo run --release --bin render_gpu -- oak 1280 800 out.png`
//! Options: `--wind <strength>`, `--lod <level>` and `--docs`, which rebuilds
//! the comparison sheets in `docs/images/gpu/`.

use grove::generator::{generate_at, generate_lods};
use grove::gpu::{self, Backdrop};
use grove::mesh::Bounds;
use grove::model::{Materials, Wind};
use grove::presets::find_builtin;
use grove::preview;
use grove::text::draw_text;
use image::{Rgb, RgbImage};
use std::fs;
use std::path::Path;

const PANEL_WIDTH: usize = 320;
const PANEL_HEIGHT: usize = 400;
const DOCS_DIR: &str = "docs/images/gpu";

struct Options {
    preset: String,
    width: u32,
    height: u32,
    output: String,
    wind: Option<f32>,
    time: f32,
    lod: u32,
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print_help();
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--docs") {
        return write_docs();
    }
    let options = parse(&args)?;
    let frame = draw(&options)?;
    frame
        .image
        .save(&options.output)
        .map_err(|error| format!("Cannot save {}: {error}", options.output))?;
    println!(
        "{}x{} from {} saved to {}",
        options.width, options.height, frame.adapter, options.output
    );
    Ok(())
}

fn print_help() {
    println!(
        "render_gpu [preset] [width] [height] [output.png] [--wind strength] [--lod level]\n\
         Draws through the real wgpu renderer with no window. Presets: oak, pine, birch, palm, \
         bush, dead. --docs rebuilds docs/images/gpu/."
    );
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        preset: "oak".to_owned(),
        width: 1280,
        height: 800,
        output: "grove_gpu.png".to_owned(),
        wind: None,
        time: 1.0,
        lod: 0,
    };
    let mut positional = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--wind" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or("--wind needs a strength from 0 to 1")?;
                options.wind = Some(
                    value
                        .parse::<f32>()
                        .map_err(|_| format!("{value} is not a wind strength"))?
                        .clamp(0.0, 1.0),
                );
            }
            "--time" => {
                index += 1;
                let value = args.get(index).ok_or("--time needs seconds")?;
                options.time = value
                    .parse::<f32>()
                    .map_err(|_| format!("{value} is not a time in seconds"))?;
            }
            "--lod" => {
                index += 1;
                let value = args.get(index).ok_or("--lod needs a level from 0 to 3")?;
                options.lod = value
                    .parse::<u32>()
                    .map_err(|_| format!("{value} is not a LOD level"))?
                    .min(3);
            }
            other if other.starts_with("--") => {
                return Err(format!("Unknown option {other}. Try --help."));
            }
            other => positional.push(other.to_owned()),
        }
        index += 1;
    }
    if let Some(name) = positional.first() {
        options.preset = name.clone();
    }
    if let Some(width) = positional.get(1) {
        options.width = width
            .parse::<u32>()
            .map_err(|_| format!("{width} is not a width"))?
            .clamp(1, 8192);
    }
    if let Some(height) = positional.get(2) {
        options.height = height
            .parse::<u32>()
            .map_err(|_| format!("{height} is not a height"))?
            .clamp(1, 8192);
    }
    if let Some(output) = positional.get(3) {
        options.output = output.clone();
    }
    Ok(options)
}

fn draw(options: &Options) -> Result<grove::gpu::GpuFrame, String> {
    let entry = find_builtin(&options.preset).ok_or_else(|| {
        format!(
            "No preset named {}. Use oak, pine, birch, palm, bush or dead.",
            options.preset
        )
    })?;
    let materials = Materials {
        bark_color: entry.bark_color,
        leaf_color: entry.leaf_color,
        ..Default::default()
    };
    let lods = generate_lods(&entry.params, 4);
    let framing = lods[0].bounds;
    let tree = if let Some(strength) = options.wind {
        let wind = Wind {
            strength,
            ..Default::default()
        };
        generate_at(&entry.params, &wind, options.time)
    } else {
        lods[options.lod as usize].clone()
    };
    let view_proj = preview::view_projection(
        framing,
        options.width as usize,
        options.height as usize,
        preview::DEFAULT_AZIMUTH,
    );
    gpu::render(
        &tree,
        &materials,
        view_proj,
        [options.width, options.height],
        Backdrop::Scene,
    )
}

fn write_docs() -> Result<(), String> {
    fs::create_dir_all(DOCS_DIR).map_err(|error| format!("Cannot create {DOCS_DIR}: {error}"))?;
    let oak = find_builtin("oak").ok_or("No oak preset")?;
    let palm = find_builtin("palm").ok_or("No palm preset")?;

    let oak_lods = generate_lods(&oak.params, 4);
    let oak_materials = Materials {
        bark_color: oak.bark_color,
        leaf_color: oak.leaf_color,
        ..Default::default()
    };
    let adapter = write_sheet("oak", &oak_lods[0], &oak_materials, oak_lods[0].bounds)?;

    let palm_lods = generate_lods(&palm.params, 4);
    let palm_materials = Materials {
        bark_color: palm.bark_color,
        leaf_color: palm.leaf_color,
        ..Default::default()
    };
    write_sheet("palm", &palm_lods[0], &palm_materials, palm_lods[0].bounds)?;

    let wind = Wind {
        strength: 0.8,
        ..Default::default()
    };
    let posed = generate_at(&oak.params, &wind, 1.0);
    write_sheet("oak_wind", &posed, &oak_materials, oak_lods[0].bounds)?;

    write_sheet("oak_lod2", &oak_lods[2], &oak_materials, oak_lods[0].bounds)?;

    println!("Wrote oak, palm, oak_wind and oak_lod2 to {DOCS_DIR} from {adapter}");
    Ok(())
}

/// Write one sheet: the software preview of `tree` on the left and the wgpu
/// render of the same tree and camera on the right.
fn write_sheet(
    name: &str,
    tree: &grove::mesh::TreeMesh,
    materials: &Materials,
    framing: Bounds,
) -> Result<String, String> {
    let software = preview::render_tree_view(
        tree,
        materials.bark_color,
        materials.leaf_color,
        PANEL_WIDTH,
        PANEL_HEIGHT,
        framing,
        preview::DEFAULT_AZIMUTH,
    );
    let view_proj =
        preview::view_projection(framing, PANEL_WIDTH, PANEL_HEIGHT, preview::DEFAULT_AZIMUTH);
    let frame = gpu::render(
        tree,
        materials,
        view_proj,
        [PANEL_WIDTH as u32, PANEL_HEIGHT as u32],
        Backdrop::Scene,
    )?;

    let mut sheet = RgbImage::from_pixel(
        (PANEL_WIDTH * 2) as u32,
        PANEL_HEIGHT as u32,
        Rgb([20, 22, 25]),
    );
    image::imageops::replace(&mut sheet, &software, 0, 0);
    let gpu_rgb = RgbImage::from_fn(frame.image.width(), frame.image.height(), |x, y| {
        let pixel = frame.image.get_pixel(x, y);
        Rgb([pixel[0], pixel[1], pixel[2]])
    });
    image::imageops::replace(&mut sheet, &gpu_rgb, PANEL_WIDTH as i64, 0);
    for y in 0..PANEL_HEIGHT {
        sheet.put_pixel(PANEL_WIDTH as u32, y as u32, Rgb([52, 56, 60]));
    }
    draw_text(&mut sheet, 14, 14, "SOFTWARE", 2, [235, 238, 240]);
    draw_text(&mut sheet, PANEL_WIDTH + 14, 14, "GPU", 2, [235, 238, 240]);

    let path = Path::new(DOCS_DIR).join(format!("{name}.png"));
    sheet
        .save(&path)
        .map_err(|error| format!("Cannot save {}: {error}", path.display()))?;
    println!(
        "{name}: {:.2}m high, {} triangles, saved to {}",
        tree.bounds.size().y,
        tree.triangle_count(),
        path.display()
    );
    Ok(frame.adapter)
}
