//! Development tool: growth sheets with no window.
//!
//! Run with: `cargo run --release --bin render_growth`
//!
//! It writes `docs/images/growth/oak.png` and `pine.png` (software) plus `_gpu`
//! versions from the real wgpu pipeline, all with one fixed adult camera. It
//! also writes `oak_lod2.png`: LOD2 of the oak at growth 0.4, software and wgpu.
//! Set `VK_ICD_FILENAMES` to Mesa lavapipe when the machine has no GPU.

use grove::generator::{generate_grown, generate_lods_grown, growth_stats};
use grove::gpu::{self, Backdrop};
use grove::mesh::Bounds;
use grove::model::Materials;
use grove::presets::{Preset, find_builtin};
use grove::preview;
use grove::text::draw_text;
use image::{Rgb, RgbImage};
use std::fs;
use std::path::Path;

const STEPS: [f32; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];
const COLUMNS: usize = 3;
const PANEL_WIDTH: usize = 213;
const PANEL_HEIGHT: usize = 300;
const WIDE_PANEL_WIDTH: usize = 320;
const WIDE_PANEL_HEIGHT: usize = 400;
const DOCS_DIR: &str = "docs/images/growth";
const BACKGROUND: Rgb<u8> = Rgb([20, 22, 25]);
const TEXT: [u8; 3] = [235, 238, 240];

fn main() -> Result<(), String> {
    fs::create_dir_all(DOCS_DIR).map_err(|error| format!("Cannot create {DOCS_DIR}: {error}"))?;

    let mut adapter = None;
    for name in ["oak", "pine"] {
        let entry = find_builtin(name).ok_or_else(|| format!("No {name} preset"))?;
        let framing = generate_grown(&entry.params, 1.0).bounds;
        let sheet = software_sheet(&entry, framing)?;
        let path = Path::new(DOCS_DIR).join(format!("{name}.png"));
        sheet
            .save(&path)
            .map_err(|error| format!("Cannot save {}: {error}", path.display()))?;
        println!("{name}: software growth sheet saved to {}", path.display());

        match gpu_sheet(&entry, framing) {
            Ok((sheet, drawn_by)) => {
                let path = Path::new(DOCS_DIR).join(format!("{name}_gpu.png"));
                sheet
                    .save(&path)
                    .map_err(|error| format!("Cannot save {}: {error}", path.display()))?;
                println!("{name}: wgpu growth sheet saved to {}", path.display());
                adapter = Some(drawn_by);
            }
            Err(error) if gpu::is_no_adapter(&error) => {
                println!("{name}: no GPU adapter, skipped the wgpu sheet: {error}");
            }
            Err(error) => return Err(error),
        }

        for growth in STEPS {
            let stats = growth_stats(&entry.params, growth);
            println!(
                "  growth {:.2}: {} branches, {} leaves, {:.2} m high, {:.2} m crown",
                growth, stats.branches, stats.leaves, stats.height, stats.crown
            );
        }
    }

    lod2_sheet(&find_builtin("oak").ok_or("No oak preset")?)?;

    match adapter {
        Some(adapter) => println!("wgpu sheets drawn by {adapter}"),
        None => println!("Software sheets only: no usable wgpu adapter."),
    }
    Ok(())
}

/// Five growth values on one fixed adult camera, drawn by the software preview.
fn software_sheet(entry: &Preset, framing: Bounds) -> Result<RgbImage, String> {
    let width = PANEL_WIDTH * COLUMNS;
    let height = PANEL_HEIGHT * 2;
    let mut sheet = RgbImage::from_pixel(width as u32, height as u32, BACKGROUND);
    for (step, growth) in STEPS.iter().enumerate() {
        let tree = generate_grown(&entry.params, *growth);
        let panel = preview::render_tree_view(
            &tree,
            entry.bark_color,
            entry.leaf_color,
            PANEL_WIDTH,
            PANEL_HEIGHT,
            framing,
            preview::DEFAULT_AZIMUTH,
        );
        place(&mut sheet, &panel, step);
        draw_label(&mut sheet, step, &percent(*growth));
    }
    Ok(sheet)
}

/// The same five panels through the real wgpu pipeline and the same camera.
fn gpu_sheet(entry: &Preset, framing: Bounds) -> Result<(RgbImage, String), String> {
    let materials = Materials {
        bark_color: entry.bark_color,
        leaf_color: entry.leaf_color,
        ..Default::default()
    };
    let width = PANEL_WIDTH * COLUMNS;
    let height = PANEL_HEIGHT * 2;
    let mut sheet = RgbImage::from_pixel(width as u32, height as u32, BACKGROUND);
    let mut adapter = String::new();
    for (step, growth) in STEPS.iter().enumerate() {
        let tree = generate_grown(&entry.params, *growth);
        let view_proj =
            preview::view_projection(framing, PANEL_WIDTH, PANEL_HEIGHT, preview::DEFAULT_AZIMUTH);
        let frame = gpu::render(
            &tree,
            &materials,
            view_proj,
            [PANEL_WIDTH as u32, PANEL_HEIGHT as u32],
            Backdrop::Scene,
        )?;
        adapter = frame.adapter;
        let panel = RgbImage::from_fn(frame.image.width(), frame.image.height(), |x, y| {
            let pixel = frame.image.get_pixel(x, y);
            Rgb([pixel[0], pixel[1], pixel[2]])
        });
        place(&mut sheet, &panel, step);
        draw_label(&mut sheet, step, &percent(*growth));
    }
    Ok((sheet, adapter))
}

/// LOD2 of the oak at growth 0.4: software on the left, wgpu on the right.
fn lod2_sheet(entry: &Preset) -> Result<(), String> {
    let growth = 0.4;
    let lods = generate_lods_grown(&entry.params, 4, growth);
    let framing = generate_grown(&entry.params, growth).bounds;
    let lod2 = lods.get(2).ok_or("The oak has no LOD2")?;
    let materials = Materials {
        bark_color: entry.bark_color,
        leaf_color: entry.leaf_color,
        ..Default::default()
    };

    let software = preview::render_tree_view(
        lod2,
        materials.bark_color,
        materials.leaf_color,
        WIDE_PANEL_WIDTH,
        WIDE_PANEL_HEIGHT,
        framing,
        preview::DEFAULT_AZIMUTH,
    );
    let mut sheet = RgbImage::from_pixel(
        (WIDE_PANEL_WIDTH * 2) as u32,
        WIDE_PANEL_HEIGHT as u32,
        BACKGROUND,
    );
    image::imageops::replace(&mut sheet, &software, 0, 0);
    draw_text(&mut sheet, 14, 14, "SOFTWARE", 2, TEXT);
    draw_text(&mut sheet, 14, 34, "LOD2 AT 40", 1, TEXT);
    draw_text(&mut sheet, WIDE_PANEL_WIDTH + 14, 14, "GPU", 2, TEXT);
    draw_text(&mut sheet, WIDE_PANEL_WIDTH + 14, 34, "LOD2 AT 40", 1, TEXT);

    let view_proj = preview::view_projection(
        framing,
        WIDE_PANEL_WIDTH,
        WIDE_PANEL_HEIGHT,
        preview::DEFAULT_AZIMUTH,
    );
    match gpu::render(
        lod2,
        &materials,
        view_proj,
        [WIDE_PANEL_WIDTH as u32, WIDE_PANEL_HEIGHT as u32],
        Backdrop::Scene,
    ) {
        Ok(frame) => {
            let panel = RgbImage::from_fn(frame.image.width(), frame.image.height(), |x, y| {
                let pixel = frame.image.get_pixel(x, y);
                Rgb([pixel[0], pixel[1], pixel[2]])
            });
            image::imageops::replace(&mut sheet, &panel, WIDE_PANEL_WIDTH as i64, 0);
        }
        Err(error) if gpu::is_no_adapter(&error) => {
            println!("oak LOD2: no GPU adapter, the right half stays empty: {error}");
        }
        Err(error) => return Err(error),
    }

    let path = Path::new(DOCS_DIR).join("oak_lod2.png");
    sheet
        .save(&path)
        .map_err(|error| format!("Cannot save {}: {error}", path.display()))?;
    println!(
        "oak LOD2 at growth {growth}: {} triangles, {} m high, saved to {}",
        lod2.triangle_count(),
        lod2.bounds.size().y,
        path.display()
    );
    Ok(())
}

/// Put one panel at its place in the 3 + 2 grid.
fn place(sheet: &mut RgbImage, panel: &RgbImage, step: usize) {
    let column = step % COLUMNS;
    let row = step / COLUMNS;
    image::imageops::replace(
        sheet,
        panel,
        (column * PANEL_WIDTH) as i64,
        (row * PANEL_HEIGHT) as i64,
    );
}

fn draw_label(sheet: &mut RgbImage, step: usize, label: &str) {
    let column = step % COLUMNS;
    let row = step / COLUMNS;
    draw_text(
        sheet,
        column * PANEL_WIDTH + 10,
        row * PANEL_HEIGHT + 10,
        label,
        2,
        TEXT,
    );
}

/// Growth as a whole percentage, e.g. "25".
fn percent(growth: f32) -> String {
    format!("{}", (growth * 100.0).round() as u32)
}
