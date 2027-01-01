//! Real height fog: density decays with height, the ray optical depth is
//! integrated over the fog distance, the fog colour warms toward the sun, and
//! the same numbers reach the viewport look, the software preview, the
//! billboard bake and the browser build.

use glam::Vec3;
use grove::model::{Materials, TreeParams};
use grove::preview;
use grove::tree::billboard::{BillboardSettings, bake_with_settings_look};
use grove::tree::look::{Look, LookBackdrop};
use grove::tree::mesh::{Bounds, MeshData, Sway, TreeMesh};
use serde_json::Value;

fn fog_look(density: f32) -> Look {
    let mut look = Look::default();
    look.backdrop = LookBackdrop::StudioNeutral;
    look.fog_density = density;
    look.fog_height = 0.0;
    look.fog_falloff = 6.0;
    look.fog_distance = 120.0;
    look.fog_colour = [0.72, 0.80, 0.88];
    look.sun_elevation = 35.0;
    look.sun_azimuth = 40.0;
    look
}

fn tall_cylinder_tree() -> TreeMesh {
    let mut bark = MeshData::default();
    let spine = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 8.0, 0.0)];
    let radii = [0.6f32, 0.6];
    let sway = Sway {
        start: 0.0,
        end: 0.0,
        phase_start: 0.0,
        phase_end: 0.0,
    };
    bark.push_tube(&spine, &radii, 16, true, true, 1.0, sway);
    let bounds = Bounds {
        min: Vec3::new(-0.7, 0.0, -0.7),
        max: Vec3::new(0.7, 8.0, 0.7),
    };
    TreeMesh {
        bark,
        bounds,
        ..TreeMesh::default()
    }
}

fn mean_band_difference(
    a: &image::RgbImage,
    b: &image::RgbImage,
    top_rows: std::ops::Range<usize>,
) -> f32 {
    let width = a.width() as usize;
    let mut total = 0.0f64;
    let mut count = 0usize;
    for y in top_rows {
        for x in 0..width {
            let pa = a.get_pixel(x as u32, y as u32);
            let pb = b.get_pixel(x as u32, y as u32);
            let d = (pa[0] as f64 - pb[0] as f64).abs()
                + (pa[1] as f64 - pb[1] as f64).abs()
                + (pa[2] as f64 - pb[2] as f64).abs();
            total += d;
            count += 1;
        }
    }
    (total / count.max(1) as f64) as f32
}

#[test]
fn height_fog_veils_low_parts_more_than_the_crown_and_warms_toward_the_sun() {
    let look = fog_look(0.03);
    let eye = [0.0f32, 1.7, 0.0];
    // One tall plant far away: the base and the crown are at the same depth.
    let base = [0.0f32, 0.6, -40.0];
    let crown = [0.0f32, 7.4, -39.3];
    let (base_veil, _) = look.fog_at(eye, base);
    let (crown_veil, _) = look.fog_at(eye, crown);
    assert!(
        base_veil > crown_veil + 0.05,
        "the far plant's base must be more veiled than its crown: {base_veil} vs {crown_veil}"
    );
    // The analytic numbers from the height fog integral.
    assert!((base_veil - 0.629337).abs() < 2e-3, "base veil {base_veil}");
    assert!(
        (crown_veil - 0.439710).abs() < 2e-3,
        "crown veil {crown_veil}"
    );

    // Horizontal ray at height h: density(h) = density0 * exp(-(h - h0)/falloff).
    let at_height = |h: f32| look.fog_optical_depth([0.0, h, 0.0], [0.0, h, -40.0]);
    let low = at_height(0.0);
    let high = at_height(6.0);
    assert!((high / low - (-1.0f32).exp()).abs() < 1e-4, "falloff ratio");
    // Raising the base height puts more fog at ground level: density grows
    // as exp((h0 - h) / falloff).
    let mut raised = look.clone();
    raised.fog_height = 3.0;
    assert!(
        raised.fog_optical_depth([0.0, 2.0, 0.0], [0.0, 2.0, -40.0])
            > look.fog_optical_depth([0.0, 2.0, 0.0], [0.0, 2.0, -40.0])
    );
    // A steep falloff thins the layer faster.
    let mut steep = look.clone();
    steep.fog_falloff = 2.0;
    assert!(
        steep.fog_optical_depth([0.0, 2.0, 0.0], [0.0, 2.0, -40.0])
            < look.fog_optical_depth([0.0, 2.0, 0.0], [0.0, 2.0, -40.0])
    );

    // Distance cap: the veil stops at fog_distance.
    let capped = look.fog_optical_depth([0.0, 2.0, 0.0], [0.0, 2.0, -120.0]);
    let beyond = look.fog_optical_depth([0.0, 2.0, 0.0], [0.0, 2.0, -900.0]);
    assert!((capped - beyond).abs() < 1e-6);
    assert!((capped - 2.579513).abs() < 2e-3);
    let mut short = look.clone();
    short.fog_distance = 20.0;
    assert!(short.fog_optical_depth([0.0, 2.0, 0.0], [0.0, 2.0, -80.0]) < capped * 0.4);
    // No density gives no veil.
    let mut off = look.clone();
    off.fog_density = 0.0;
    assert_eq!(off.fog_optical_depth(eye, base), 0.0);

    // Fog colour warms toward the sun and stays cool away from it.
    let sun = look.sun_dir();
    let toward = look.fog_colour_at(sun);
    let away = look.fog_colour_at([-sun[0], -sun[1], -sun[2]]);
    let warm_lift: f32 = (0..3).map(|i| toward[i] - away[i]).sum();
    assert!(
        warm_lift > 0.02,
        "fog colour does not warm toward the sun: {warm_lift}"
    );

    // Software preview uses the same formula.
    let preview_light = look.preview();
    for (eye, point) in [
        (eye, base),
        (eye, crown),
        ([0.0, 2.0, 0.0], [0.0, 1.5, -37.0]),
        ([4.0, 9.0, 3.0], [0.0, 0.2, -60.0]),
    ] {
        let (a, _) = look.fog_at(eye, point);
        let (b, _) = preview_light.fog_at(eye, point);
        assert!(
            (a - b).abs() < 1e-6,
            "preview fog {b} differs from look {a}"
        );
        let da = look.fog_optical_depth(eye, point);
        let db = preview_light.fog_optical_depth(eye, point);
        assert!(
            (da - db).abs() < 1e-6,
            "preview depth {db} differs from look {da}"
        );
    }
}

#[test]
fn software_preview_veils_the_base_of_a_far_plant_more_than_its_crown() {
    let tree = tall_cylinder_tree();
    let materials = Materials::default();
    let clear = fog_look(0.0);
    let mut foggy = fog_look(0.30);
    foggy.fog_falloff = 2.5;
    let a = preview::render_scene_materials_look(
        &tree,
        None,
        &materials,
        &clear,
        120,
        160,
        tree.bounds,
    );
    let b = preview::render_scene_materials_look(
        &tree,
        None,
        &materials,
        &foggy,
        120,
        160,
        tree.bounds,
    );
    let top = mean_band_difference(&a, &b, 0..36);
    let bottom = mean_band_difference(&a, &b, 124..160);
    assert!(
        bottom > top * 1.15 && bottom > 1.0,
        "software preview fog at base {bottom} must exceed crown {top}"
    );
}

#[test]
fn billboard_bake_applies_height_fog_to_the_far_view() {
    let mut params = TreeParams::default();
    params.seed = 7;
    params.leaf_density = 0.5;
    params.branch_count = 4;
    params.levels = 2;
    params.trunk_height = 6.0;
    params.leaf_count_per_meter = 24.0;
    let tree = grove::generator::generate_level(&params, 0, 1.0);
    let materials = Materials::default();
    let settings = BillboardSettings {
        views: 1,
        atlas_size: 512,
    };
    let clear = fog_look(0.0);
    let foggy = fog_look(0.10);
    let a = bake_with_settings_look(&tree, &materials, 2, settings, &clear).expect("clear bake");
    let b = bake_with_settings_look(&tree, &materials, 2, settings, &foggy).expect("fog bake");
    let (w, h) = a.texture.dimensions();
    let band_diff = |rows: std::ops::Range<u32>| -> f32 {
        let mut total = 0.0f64;
        let mut count = 0usize;
        for y in rows {
            for x in 0..w {
                let pa = a.texture.get_pixel(x, y);
                let pb = b.texture.get_pixel(x, y);
                if pa[3] == 0 && pb[3] == 0 {
                    continue;
                }
                total += (pa[0] as f64 - pb[0] as f64).abs()
                    + (pa[1] as f64 - pb[1] as f64).abs()
                    + (pa[2] as f64 - pb[2] as f64).abs();
                count += 1;
            }
        }
        (total / count.max(1) as f64) as f32
    };
    let crown = band_diff(0..h / 5);
    let base = band_diff(h - h / 5..h);
    assert!(
        base > crown * 1.1,
        "billboard fog base {base} must exceed crown {crown}"
    );
    assert_ne!(
        a.texture.as_raw(),
        b.texture.as_raw(),
        "the billboard bake ignored the fog look"
    );
}

#[test]
fn fog_smoke_report_has_the_desktop_numbers_for_the_browser() {
    let report: Value =
        serde_json::from_str(&grove::tree::look::fog_smoke_report()).expect("fog report json");
    assert_eq!(report["base_more_than_crown"], true);
    assert_eq!(report["preview_matches_look"], true);
    assert_eq!(report["same_depth_matches_preview"], true);
    assert_eq!(report["far_more_than_near"], true);
    assert_eq!(report["fog_distance_caps"], true);
    assert_eq!(report["short_layer_shorter"], true);
    assert_eq!(report["warm_toward_sun"], true);
    assert_eq!(report["no_fog_depth"], 0.0);
    assert!((report["base_veil"].as_f64().unwrap() - 0.629337).abs() < 2e-3);
    assert!((report["crown_veil"].as_f64().unwrap() - 0.439710).abs() < 2e-3);
    assert!((report["same_depth"].as_f64().unwrap() - 0.677942).abs() < 2e-3);
    assert!((report["near_depth"].as_f64().unwrap() - 0.214959).abs() < 2e-3);
    assert!((report["far_depth"].as_f64().unwrap() - 1.719675).abs() < 2e-3);
    assert!((report["capped_depth"].as_f64().unwrap() - 2.579513).abs() < 2e-3);
    assert!((report["short_layer_depth"].as_f64().unwrap() - 0.429203).abs() < 2e-3);
    assert!(report["warm_lift"].as_f64().unwrap() > 0.02);
    // GPU uniform carries the height fog shape: base height, falloff, distance.
    let shape = report["gpu_fog_shape"].as_array().expect("gpu fog shape");
    assert_eq!(shape.len(), 4);
    assert_eq!(shape[0].as_f64().unwrap(), 0.0);
    assert_eq!(shape[1].as_f64().unwrap(), 6.0);
    assert_eq!(shape[2].as_f64().unwrap(), 120.0);
    assert_eq!(shape[3].as_f64().unwrap(), 0.0);
    let gpu_fog = report["gpu_fog"].as_array().expect("gpu fog row");
    assert_eq!(gpu_fog.len(), 4);
    assert!((gpu_fog[3].as_f64().unwrap() - 0.03).abs() < 1e-6);
}
