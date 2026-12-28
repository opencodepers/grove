//! The tree look: a lush, realistic English oak at the default settings.
//!
//! Proves that the default scene is the English oak, that the crown has five
//! branch generations and many twigs, that it carries dense small oak leaves
//! right out to the crown edge, that canopy shade is baked into the leaves and
//! bark, and that the viewport shader turns leaf translucency and canopy
//! shade into different pixels.

use grove::app::UiOptions;
use grove::generator::{self, GraphKind, generate};
use grove::gpu::{self, Backdrop};
use grove::model::{LeafShapeKind, MAX_BRANCH_LEVELS, Materials, TreeParams};
use grove::presets::find_builtin;
use grove::preview;

fn oak_params() -> TreeParams {
    find_builtin("oak").expect("oak preset").params
}

fn oak_materials(params: &TreeParams) -> Materials {
    let entry = find_builtin("oak").expect("oak preset");
    let mut applied = TreeParams::default();
    let mut materials = Materials::default();
    entry.apply(&mut applied, &mut materials);
    assert_eq!(&applied, params, "the oak apply must keep the preset shape");
    materials
}

fn range(values: &[f32]) -> (f32, f32, f32) {
    let low = values.iter().cloned().fold(f32::MAX, f32::min);
    let high = values.iter().cloned().fold(f32::MIN, f32::max);
    let mean = values.iter().sum::<f32>() / values.len().max(1) as f32;
    (low, high, mean)
}

#[test]
fn the_default_scene_is_the_english_oak_with_its_natural_surface() {
    let options = UiOptions::app();
    assert_eq!(
        options.preset.as_deref(),
        Some("oak"),
        "the desktop app and the browser must open on the English oak"
    );
    let entry = find_builtin("oak").expect("oak preset");
    assert_eq!(entry.name, "English Oak");
    let params = entry.params.clone().clamped();
    let materials = oak_materials(&params);
    // The preset brings leaf translucency, subsurface scatter, bark relief and
    // a small per-plant colour shift.
    assert!(materials.leaf_translucency >= 0.3);
    assert!(materials.subsurface >= 0.3);
    assert!(materials.bark_bump >= 0.2);
    assert!(materials.material_variation >= 0.1);
    assert_eq!(materials.material_seed, params.seed.max(1));
    // A plain material set stays neutral, so old scenes and tests do not
    // change when the oak look is applied.
    let neutral = Materials::default();
    assert_eq!(neutral.leaf_translucency, 0.0);
    assert_eq!(neutral.bark_bump, 0.0);
    assert_eq!(neutral.material_variation, 0.0);
    assert!(materials.subsurface > neutral.subsurface);
    assert!(materials.leaf_translucency > neutral.leaf_translucency);
}

#[test]
fn the_oak_has_five_branch_generations_and_many_twigs() {
    assert_eq!(MAX_BRANCH_LEVELS, 5);
    let params = oak_params();
    assert_eq!(params.levels, MAX_BRANCH_LEVELS);
    let graph = generator::node_graph(&params, 1.0);
    let levels: Vec<&str> = graph
        .nodes
        .iter()
        .filter(|node| node.kind == GraphKind::Branch)
        .map(|node| node.title.as_str())
        .collect();
    assert_eq!(
        levels,
        ["Branch 1", "Branch 2", "Branch 3", "Branch 4", "Branch 5"],
        "the oak must grow through all five branch generations"
    );
    // The fifth generation is really there: parse the tube count of the last
    // level and check the last two levels hold most of the twigs.
    let tube_count = |title: &str| -> usize {
        graph
            .nodes
            .iter()
            .find(|node| node.title == title)
            .and_then(|node| node.detail.split_whitespace().next())
            .and_then(|count| count.parse().ok())
            .unwrap_or(0)
    };
    assert!(tube_count("Branch 4") >= 300, "level 4 twigs missing");
    assert!(tube_count("Branch 5") >= 600, "level 5 twigs missing");
    let stats = generator::growth_stats(&params, 1.0);
    assert!(stats.branches >= 1000, "only {} branches", stats.branches);
    assert!(stats.leaves >= 12_000, "only {} leaves", stats.leaves);
    // A mature open-grown oak: about 14 metres tall with a wide round crown.
    assert!(
        (12.0..=16.0).contains(&stats.height),
        "oak height {} m",
        stats.height
    );
    assert!(stats.crown >= 12.0, "oak crown {} m wide", stats.crown);
}

#[test]
fn the_crown_is_made_of_small_dense_oak_leaves() {
    let params = oak_params();
    assert_eq!(params.leaf_shape_kind, LeafShapeKind::Oak);
    assert!(
        params.leaf_size <= 0.2,
        "the oak leaves should stay small: {} m",
        params.leaf_size
    );
    assert!(
        params.leaf_count_per_meter >= 18.0,
        "the oak crown is too sparse"
    );
    // The lobed oak blade is cheaper than the smooth oval, so a dense crown
    // stays light: 10 triangles per flat leaf instead of 21 plus a stem.
    let oak_triangles = params.leaf_spec().triangles();
    let mut oval = params.clone();
    oval.leaf_shape_kind = LeafShapeKind::Oval;
    assert_eq!(oak_triangles, 10);
    assert!(oak_triangles < oval.leaf_spec().triangles());
    // Every leaf shape still builds a valid mesh and count.
    for kind in LeafShapeKind::ALL {
        let mut changed = params.clone();
        changed.leaf_shape_kind = kind;
        assert!(changed.leaf_spec().triangles() >= 8);
    }
    let stats = generator::mesh_stats(&params, 1.0, 0);
    let leaf_count = stats.leaf_tris / oak_triangles;
    assert!(
        leaf_count >= 12_000,
        "only {leaf_count} leaves in the crown"
    );
    // Many small leaves, not a few big cards: the crown has more than ten
    // leaves for every branch and bone in the tree.
    assert!(leaf_count > stats.bones * 10);
}

#[test]
fn leaves_and_branches_reach_the_crown_edge() {
    let params = oak_params();
    let tree = generate(&params);
    let bounds = tree.bounds;
    let centre = bounds.center();
    let size = bounds.size();
    let rx = (size.x * 0.5).max(0.01);
    let rz = (size.z * 0.5).max(0.01);
    let height = size.y.max(0.01);
    // Every side of the crown must be made of leaves, not bare twig tips:
    // the leaf mesh itself defines the bounding box on all four sides and
    // on top.
    let (mut min_x, mut max_x) = (f32::MAX, f32::MIN);
    let (mut min_z, mut max_z) = (f32::MAX, f32::MIN);
    let (mut min_y, mut max_y) = (f32::MAX, f32::MIN);
    let mut vertices = 0usize;
    let mut outer = 0usize;
    let mut near_top = 0usize;
    let mut near_bottom = 0usize;
    for point in &tree.leaves.positions {
        let x = point[0] - centre[0];
        let y = point[1] - bounds.min.y;
        let z = point[2] - centre[2];
        vertices += 1;
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_z = min_z.min(z);
        max_z = max_z.max(z);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
        // The outer crown shell, measured against the crown's own ellipse so
        // a wide side does not hide the others.
        let rho = ((x / rx).powi(2) + (z / rz).powi(2)).sqrt();
        if rho >= 0.84 {
            outer += 1;
        }
        if y >= height * 0.86 {
            near_top += 1;
        }
        if y <= height * 0.30 {
            near_bottom += 1;
        }
    }
    assert!(vertices > 100_000, "the crown has only {vertices} vertices");
    for (name, leaf_edge, crown_edge) in [
        ("left", min_x, -rx),
        ("right", max_x, rx),
        ("front", min_z, -rz),
        ("back", max_z, rz),
        ("top", max_y, height),
    ] {
        assert!(
            (leaf_edge - crown_edge).abs() <= 0.02,
            "the {name} edge of the crown is bare bark: leaves stop {:.2} m short",
            (leaf_edge - crown_edge).abs()
        );
    }
    assert!(min_y >= 0.2, "leaves hang down to {min_y:.2} m");
    let outer_share = outer as f32 / vertices as f32;
    let top_share = near_top as f32 / vertices as f32;
    let low_share = near_bottom as f32 / vertices as f32;
    assert!(
        outer_share >= 0.06,
        "only {:.1}% of leaf vertices sit in the outer 16% of the crown",
        outer_share * 100.0
    );
    assert!(
        top_share >= 0.015,
        "only {:.1}% of leaf vertices reach the top of the crown",
        top_share * 100.0
    );
    assert!(
        low_share >= 0.05,
        "the lower crown is bare: only {:.1}% of leaf vertices below 30% height",
        low_share * 100.0
    );
}

#[test]
fn canopy_shade_is_baked_into_leaves_and_bark() {
    let params = oak_params();
    let materials = oak_materials(&params);
    let tree = generate(&params);
    assert_eq!(tree.leaves.shade.len(), tree.leaves.positions.len());
    assert_eq!(tree.bark.shade.len(), tree.bark.positions.len());
    let (low, high, mean) = range(&tree.leaves.shade);
    assert!(
        low <= 0.4 && high >= 0.9,
        "leaf shade spans only {low:.2}..{high:.2}"
    );
    assert!(
        (0.5..=0.8).contains(&mean),
        "mean leaf shade {mean:.2} is too flat"
    );
    // The shade really shadows the crown: the sun side is brighter than the
    // far side.
    let centre = tree.bounds.center();
    let mut sun_sum = 0.0;
    let mut sun_count = 0usize;
    let mut far_sum = 0.0;
    let mut far_count = 0usize;
    for (point, shade) in tree.leaves.positions.iter().zip(&tree.leaves.shade) {
        let toward_sun = (point[0] - centre[0]) * 0.45 + (point[2] - centre[2]) * 0.36;
        if toward_sun > 2.0 {
            sun_sum += *shade;
            sun_count += 1;
        } else if toward_sun < -2.0 {
            far_sum += *shade;
            far_count += 1;
        }
    }
    assert!(sun_count > 1000 && far_count > 1000);
    let sun_mean = sun_sum / sun_count as f32;
    let far_mean = far_sum / far_count as f32;
    assert!(
        sun_mean > far_mean + 0.04,
        "sun side shade {sun_mean:.2} vs far side {far_mean:.2}"
    );
    // Bark carries its own shade: limbs under the crown are darker than the
    // trunk foot, which also lets the bark shader draw moss there.
    let (bark_low, bark_high, bark_mean) = range(&tree.bark.shade);
    assert!(
        bark_high - bark_low >= 0.15,
        "bark shade spans only {bark_low:.2}..{bark_high:.2}"
    );
    assert!(
        bark_mean > 0.4 && bark_mean < 0.85,
        "bark shade {bark_mean:.2}"
    );
    // The software preview draws the same channel: flattening the shade
    // changes the preview image.
    let framed = preview::render_tree_materials(&tree, &materials, 96, 96, tree.bounds);
    let mut flat = tree.clone();
    flat.leaves.shade.fill(1.0);
    let unshaded = preview::render_tree_materials(&flat, &materials, 96, 96, tree.bounds);
    assert_ne!(
        framed.as_raw(),
        unshaded.as_raw(),
        "the preview ignored the baked canopy shade"
    );
}

#[test]
fn the_viewport_shader_turns_translucency_and_shade_into_pixels() {
    let params = oak_params();
    let materials = oak_materials(&params);
    let tree = generate(&params);
    let size = [320u32, 240u32];
    let view_proj = preview::view_projection(tree.bounds, 320, 240, preview::DEFAULT_AZIMUTH);
    let render = |tree: &grove::mesh::TreeMesh, materials: &Materials| match gpu::render(
        tree,
        materials,
        view_proj,
        size,
        Backdrop::Transparent,
    ) {
        Ok(frame) => Some(frame.image),
        Err(error) if gpu::is_no_adapter(&error) => None,
        Err(error) => panic!("the GPU render failed: {error}"),
    };
    let Some(lit) = render(&tree, &materials) else {
        return;
    };
    // Flattening the canopy shade brightens the shaded leaf pixels and must
    // change the image.
    let mut flat = tree.clone();
    flat.leaves.shade.fill(1.0);
    let unshaded = render(&flat, &materials).expect("flat shade render");
    // Turning off translucency and subsurface scatter changes the leaf pixels
    // and makes the crown darker overall.
    let mut opaque_materials = materials.clone();
    opaque_materials.leaf_translucency = 0.0;
    opaque_materials.subsurface = 0.0;
    let opaque = render(&tree, &opaque_materials).expect("opaque render");
    let mut leaf_pixels = 0usize;
    let mut shade_changed = 0usize;
    let mut opaque_changed = 0usize;
    let mut lit_sum = 0i64;
    let mut unshaded_sum = 0i64;
    let mut opaque_sum = 0i64;
    let mut colours = std::collections::BTreeSet::new();
    for ((a, b), c) in lit.pixels().zip(unshaded.pixels()).zip(opaque.pixels()) {
        if a[3] < 200 {
            continue;
        }
        leaf_pixels += 1;
        let brightness = a[0] as i64 + a[1] as i64 + a[2] as i64;
        lit_sum += brightness;
        unshaded_sum += b[0] as i64 + b[1] as i64 + b[2] as i64;
        opaque_sum += c[0] as i64 + c[1] as i64 + c[2] as i64;
        let shade_diff = (a[0] as i32 - b[0] as i32).abs()
            + (a[1] as i32 - b[1] as i32).abs()
            + (a[2] as i32 - b[2] as i32).abs();
        if shade_diff > 6 {
            shade_changed += 1;
        }
        let opaque_diff = (a[0] as i32 - c[0] as i32).abs()
            + (a[1] as i32 - c[1] as i32).abs()
            + (a[2] as i32 - c[2] as i32).abs();
        if opaque_diff > 6 {
            opaque_changed += 1;
        }
        colours.insert((a[0] / 8, a[1] / 8, a[2] / 8));
    }
    assert!(
        leaf_pixels > 3000,
        "the oak fills only {leaf_pixels} pixels"
    );
    assert!(
        shade_changed > leaf_pixels / 10,
        "canopy shade changed only {shade_changed} of {leaf_pixels} pixels"
    );
    assert!(
        lit_sum < unshaded_sum,
        "the shaded crown should be darker than a flat-lit crown"
    );
    assert!(
        opaque_changed > leaf_pixels / 10,
        "translucency changed only {opaque_changed} of {leaf_pixels} pixels"
    );
    assert!(
        lit_sum > opaque_sum,
        "translucent leaves should be brighter than opaque leaves"
    );
    assert!(
        colours.len() > 40,
        "the crown has only {} shades of green",
        colours.len()
    );
}
