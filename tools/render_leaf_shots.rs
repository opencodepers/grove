//! Offscreen shots for the leaf mesh report, at 1600x1000 in
//! `docs/shots/leaves/`: the five shapes close up, a varied canopy and the Leaf
//! panel.
//!
//! Run with: `cargo run --release --bin render_leaf_shots`

use glam::Vec3;
use grove::mesh::MeshData;
use grove::model::{LeafForm, LeafPlacement, LeafShapeKind, TreeParams};
use grove::preview::{self, SoupCamera, SoupTriangle};
use grove::text::draw_text;
use grove::tree::leaf::{LeafSpec, append_leaf};
use grove::ui_render::{self, RenderOptions};
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/leaves";

fn main() -> Result<(), String> {
    fs::create_dir_all(OUTPUT_DIR).map_err(|e| format!("Cannot create {OUTPUT_DIR}: {e}"))?;
    shapes()?;
    canopy()?;
    panel()?;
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
        };
        let x = (index as f32 - 2.0) * 0.48;
        let tint = match kind {
            LeafShapeKind::Oval => [0.78, 1.05, 0.72],
            LeafShapeKind::Heart => [0.92, 1.02, 0.70],
            LeafShapeKind::Maple => [1.05, 0.92, 0.62],
            LeafShapeKind::Needle => [0.70, 1.00, 0.82],
            LeafShapeKind::Fan => [0.86, 1.08, 0.68],
        };
        append_leaf(
            &mut leaves,
            spec,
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
