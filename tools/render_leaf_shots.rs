//! Offscreen shots for the leaf maps report.
//!
//! At 1600x1000 in `docs/shots/leaves/`: the five shapes close up, a varied
//! canopy and the Leaf panel. At 1440x900 and 1280x800: the 2x2 leaf atlas
//! grid, a close-up of a lit leaf with its normal map, and the Leaf panel with
//! every Leaf control visible.
//!
//! Run with: `cargo run --release --bin render_leaf_shots`

use glam::Vec3;
use grove::mesh::{Bounds, MeshData, TreeMesh};
use grove::model::{LeafForm, LeafPlacement, LeafShapeKind, Materials, TreeParams};
use grove::preview::{self, SoupCamera, SoupTriangle};
use grove::text::draw_text;
use grove::tree::leaf::{LeafSpec, append_leaf};
use grove::tree::leaf_atlas::LeafAtlas;
use grove::ui_render::{self, RenderOptions};
use image::{Rgb, RgbImage};
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/leaves";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;
    shapes()?;
    canopy()?;
    panel()?;
    for (width, height) in SIZES {
        atlas_grid(width, height)?;
        normal_closeup(width, height)?;
        leaf_panel(width, height)?;
    }
    Ok(())
}

fn shapes() -> Result<(), String> {
    let mut leaves = MeshData::default();
    let kinds = LeafShapeKind::ALL;
    for (index, kind) in kinds.iter().enumerate() {
        let spec = LeafSpec {
            kind: *kind,
            form: LeafForm::Folded,
            length: 0.62,
            width: 0.40,
            fold_degrees: 28.0,
            thickness: 0.006,
            stem: 0.28,
            custom: None,
        };
        let x = (index as f32 - (kinds.len() as f32 - 1.0) * 0.5) * 0.48;
        let tint = match kind {
            LeafShapeKind::Oval => [0.78, 1.05, 0.72],
            LeafShapeKind::Heart => [0.92, 1.02, 0.70],
            LeafShapeKind::Maple => [1.05, 0.92, 0.62],
            LeafShapeKind::Needle => [0.70, 1.00, 0.82],
            LeafShapeKind::Fan => [0.86, 1.08, 0.68],
            LeafShapeKind::Oak => [0.82, 1.02, 0.66],
            LeafShapeKind::Lance => [0.76, 1.04, 0.78],
            LeafShapeKind::Sawtooth => [0.96, 1.00, 0.64],
            LeafShapeKind::Broad => [0.78, 1.06, 0.70],
            LeafShapeKind::Split => [0.74, 1.04, 0.74],
            LeafShapeKind::Frond => [0.80, 1.08, 0.66],
            LeafShapeKind::Palm => [0.84, 1.06, 0.68],
            // Any shape added later gets a neutral green until it has its own.
            _ => [0.80, 1.04, 0.72],
        };
        append_leaf(
            &mut leaves,
            &spec,
            Vec3::new(x, 0.0, 0.0),
            Vec3::Y,
            Vec3::X,
            Vec3::Z,
            tint,
            0.0,
            0.0,
            Vec3::ZERO,
        );
    }
    let triangles = soup(&leaves, [1.0, 1.0, 1.0]);
    let camera = SoupCamera {
        eye: Vec3::new(0.0, 0.0, 4.2),
        target: Vec3::new(0.0, 0.0, 0.0),
        fov_degrees: 34.0,
    };
    let mut image = preview::render_soup(&triangles, None, 1600, 1000, &camera);
    draw_text(&mut image, 24, 18, "1600 1000", 2, [238, 242, 246]);
    let path = Path::new(OUTPUT_DIR).join("shapes.png");
    image
        .save(&path)
        .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
    println!("saved {}", path.display());
    Ok(())
}

fn canopy() -> Result<(), String> {
    let params = TreeParams {
        seed: 2026,
        leaf_density: 0.9,
        leaf_size: 0.34,
        leaf_placement: LeafPlacement::Mesh,
        leaf_shape_kind: LeafShapeKind::Maple,
        leaf_form: LeafForm::Folded,
        leaf_fold_degrees: 26.0,
        leaf_thickness: 0.003,
        leaf_stem: 0.2,
        leaf_count_per_meter: 58.0,
        leaf_roll_degrees: 45.0,
        leaf_pitch_degrees: 30.0,
        leaf_scale_variation: 0.3,
        leaf_tint_amount: 0.35,
        ..TreeParams::default()
    };
    let tree = grove::generator::generate(&params);
    let image = preview::render_tree(
        &tree,
        [0.33, 0.25, 0.19],
        [0.34, 0.58, 0.24],
        1600,
        1000,
        tree.bounds,
    );
    let mut image = image;
    draw_text(&mut image, 24, 18, "1600 1000", 2, [238, 242, 246]);
    let path = Path::new(OUTPUT_DIR).join("canopy.png");
    image
        .save(&path)
        .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
    println!("saved {}", path.display());
    Ok(())
}

fn panel() -> Result<(), String> {
    let options = RenderOptions {
        width: 1600,
        height: 1000,
        page: Some("Leaf".to_owned()),
        ..RenderOptions::default()
    };
    let rendered = ui_render::render(&options)?;
    let path = Path::new(OUTPUT_DIR).join("leaf-panel.png");
    rendered
        .image
        .save(&path)
        .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
    println!("saved {} from {}", path.display(), rendered.adapter);
    Ok(())
}

/// The 2x2 leaf atlas, scaled up, with the cell borders and cell numbers.
fn atlas_grid(width: u32, height: u32) -> Result<(), String> {
    let atlas = LeafAtlas::report_for(&Materials {
        leaf_texture: "assets/textures/leaf.png".to_owned(),
        ..Materials::default()
    });
    let mut image = RgbImage::from_pixel(width, height, Rgb([22, 26, 32]));
    let cell = ((width.min(height) as f32 * 0.36) as u32).max(64);
    let grid = cell * 2;
    let left = (width - grid) / 2;
    let top = (height - grid) / 2 + 12;
    let scaled = image::imageops::resize(
        &atlas.image,
        grid,
        grid,
        image::imageops::FilterType::Nearest,
    );
    let scaled = image::DynamicImage::ImageRgba8(scaled).to_rgb8();
    image::imageops::overlay(&mut image, &scaled, left as i64, top as i64);

    // The outer border and the two dividing lines, so the four cells read as a
    // grid.
    let border = Rgb([240, 200, 80]);
    for step in [0u32, cell, grid] {
        for t in 0..3u32 {
            let y = (top + step).saturating_sub(1) + t;
            if y < height {
                for x in left..(left + grid).min(width) {
                    image.put_pixel(x, y, border);
                }
            }
            let x = (left + step).saturating_sub(1) + t;
            if x < width {
                for y in top..(top + grid).min(height) {
                    image.put_pixel(x, y, border);
                }
            }
        }
    }
    for index in 0..4u32 {
        let column = index % 2;
        let row = index / 2;
        let x = (left + column * cell + 12) as usize;
        let y = (top + row * cell + 12) as usize;
        draw_text(&mut image, x, y, &index.to_string(), 3, [255, 255, 255]);
    }
    draw_text(
        &mut image,
        24,
        18,
        &format!("{width} {height}"),
        2,
        [238, 242, 246],
    );
    let path = Path::new(OUTPUT_DIR).join(format!("atlas-{width}x{height}.png"));
    image
        .save(&path)
        .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
    println!("saved {}", path.display());
    Ok(())
}

/// A close-up of one lit leaf card with the leaf normal map on. The real Lit
/// renderer draws it, so the normal map shapes the light on the leaf.
fn normal_closeup(width: u32, height: u32) -> Result<(), String> {
    let spec = LeafSpec {
        kind: LeafShapeKind::Maple,
        form: LeafForm::Folded,
        length: 2.4,
        width: 1.5,
        fold_degrees: 22.0,
        thickness: 0.02,
        stem: 0.12,
        custom: None,
    };
    let mut leaves = MeshData::default();
    append_leaf(
        &mut leaves,
        &spec,
        Vec3::ZERO,
        Vec3::Y,
        Vec3::X,
        Vec3::Z,
        [1.0, 1.0, 1.0],
        0.0,
        0.0,
        Vec3::ZERO,
    );
    // Put the single card in cell 0 of the 2x2 leaf atlas.
    for uv in &mut leaves.uvs {
        uv[0] *= 0.5;
        uv[1] *= 0.5;
    }
    let bounds = Bounds::from_meshes(&[&leaves]);
    let tree = TreeMesh {
        bark: MeshData::default(),
        roots: MeshData::default(),
        leaves,
        bounds,
        skeleton: Default::default(),
        bark_tube: Vec::new(),
        leaf_tube: Vec::new(),
    };
    let materials = Materials {
        leaf_texture: "assets/textures/leaf.png".to_owned(),
        leaf_color: [0.92, 1.0, 0.86],
        leaf_normal: 1.5,
        leaf_roughness: 1.0,
        ..Materials::default()
    };
    let view_proj = preview::view_projection(
        bounds,
        width as usize,
        height as usize,
        preview::DEFAULT_AZIMUTH,
    );
    let frame = grove::gpu::render(
        &tree,
        &materials,
        view_proj,
        [width, height],
        grove::gpu::Backdrop::Scene,
    )?;
    let mut image = image::DynamicImage::ImageRgba8(frame.image).to_rgb8();
    draw_text(
        &mut image,
        24,
        18,
        &format!("{width} {height}"),
        2,
        [238, 242, 246],
    );
    let path = Path::new(OUTPUT_DIR).join(format!("normal-closeup-{width}x{height}.png"));
    image
        .save(&path)
        .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
    println!("saved {}", path.display());
    Ok(())
}

/// The Leaf panel at this size, with every Leaf control in the frame.
fn leaf_panel(width: u32, height: u32) -> Result<(), String> {
    let options = RenderOptions {
        width,
        height,
        page: Some("Leaf".to_owned()),
        ..RenderOptions::default()
    };
    let rendered = ui_render::render(&options)?;
    let path = Path::new(OUTPUT_DIR).join(format!("leaf-panel-{width}x{height}.png"));
    rendered
        .image
        .save(&path)
        .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
    println!("saved {} from {}", path.display(), rendered.adapter);
    Ok(())
}

fn soup(mesh: &MeshData, base: [f32; 3]) -> Vec<SoupTriangle> {
    let mut out = Vec::with_capacity(mesh.triangle_count());
    for triangle in mesh.indices.chunks_exact(3) {
        let mut color = [0.0; 3];
        for index in triangle {
            let tint = mesh
                .colors
                .get(*index as usize)
                .copied()
                .unwrap_or([1.0; 3]);
            for channel in 0..3 {
                color[channel] += base[channel] * tint[channel] / 3.0;
            }
        }
        let point = |slot: u32| {
            mesh.positions
                .get(slot as usize)
                .map(|p| Vec3::from_array(*p))
                .unwrap_or(Vec3::ZERO)
        };
        out.push(SoupTriangle {
            points: [point(triangle[0]), point(triangle[1]), point(triangle[2])],
            uvs: None,
            color,
            lit: true,
        });
    }
    out
}
