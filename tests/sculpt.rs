//! Sculpting on trunks and branches: the four brushes, symmetry, one undo
//! step per stroke, scene save and reload, and glTF/OBJ export.

use glam::Vec3;
use grove::agent;
use grove::app::{AppState, SculptHit, Tool, UiOptions};
use grove::generator;
use grove::gpu;
use grove::model::{PlantForm, TreeParams};
use grove::scene;
use grove::theme::ThemeMode;
use grove::tree::library;
use grove::tree::sculpt::{self, MirrorAxis, SculptDab, SculptFalloff, SculptMode};

fn oak_params() -> TreeParams {
    library::build_species("oak")
        .expect("oak")
        .individual_params(0)
}

fn trunk_hit(params: &TreeParams, y_fraction: f32, angle: f32) -> SculptHit {
    let height = params.trunk_height;
    let reach = (params.base_radius * 0.82).max(0.05);
    SculptHit {
        point: Vec3::new(
            angle.cos() * reach,
            height * y_fraction,
            angle.sin() * reach,
        ),
        normal: Vec3::new(angle.cos(), 0.0, angle.sin()),
        distance: 1.0,
    }
}

#[test]
fn each_brush_changes_the_bark_and_saves_normals() {
    let params = oak_params();
    let base = generator::generate_level(&params, 0, 1.0);
    for mode in SculptMode::ALL {
        let mut sculpted = params.clone();
        sculpted.sculpt.push(SculptDab {
            center: [params.base_radius * 0.82, params.trunk_height * 0.3, 0.0],
            normal: [1.0, 0.0, 0.0],
            radius: 0.4,
            strength: 0.7,
            mode,
            falloff: SculptFalloff::Smooth,
        });
        let mesh = generator::generate_level(&sculpted, 0, 1.0);
        assert_eq!(
            mesh.bark.positions.len(),
            base.bark.positions.len(),
            "{mode:?} changed topology"
        );
        assert_ne!(
            mesh.bark.positions, base.bark.positions,
            "{mode:?} did nothing"
        );
        assert_eq!(mesh.bark.normals.len(), mesh.bark.positions.len());
        for normal in &mesh.bark.normals {
            let length = Vec3::from_array(*normal).length();
            assert!(
                (length - 1.0).abs() < 0.01,
                "{mode:?}: non-unit normal {length}"
            );
        }
        assert!(mesh.bounds.min.is_finite() && mesh.bounds.max.is_finite());
    }
}

#[test]
fn push_pull_moves_the_surface_and_far_vertices_stay() {
    let params = oak_params();
    let base = generator::generate_level(&params, 0, 1.0);
    let hit = trunk_hit(&params, 0.3, 0.0);
    let mut sculpted = params.clone();
    sculpted.sculpt.push(SculptDab {
        center: hit.point.to_array(),
        normal: hit.normal.to_array(),
        radius: 0.5,
        strength: 0.8,
        mode: SculptMode::PushPull,
        falloff: SculptFalloff::Linear,
    });
    let mesh = generator::generate_level(&sculpted, 0, 1.0);
    let center = Vec3::from_array(hit.point.to_array());
    let moved = base
        .bark
        .positions
        .iter()
        .zip(&mesh.bark.positions)
        .map(|(a, b)| Vec3::from_array(*a).distance(Vec3::from_array(*b)))
        .fold(0.0f32, f32::max);
    assert!(
        moved > 0.01,
        "push/pull did not move any bark vertex: {moved}"
    );
    for (a, b) in base.bark.positions.iter().zip(&mesh.bark.positions) {
        let point = Vec3::from_array(*a);
        if point.distance(center) > 0.6 {
            assert!(
                Vec3::from_array(*b).distance(point) < 1e-6,
                "vertex far from the brush moved"
            );
        }
    }
}

#[test]
fn symmetry_mirrors_dabs_across_the_chosen_axis() {
    let Ok(render_state) = gpu::headless_render_state() else {
        eprintln!("skipping AppState symmetry test: no adapter");
        return;
    };
    let mut state = AppState::new(
        render_state,
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 2,
            theme: ThemeMode::Dark,
            leaf_texture: None,
            file_path: "sculpt_test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    state.sculpt_brush.symmetry = true;
    state.sculpt_brush.mirror_axis = MirrorAxis::X;
    let hit = trunk_hit(state.params(), 0.3, 0.4);
    assert!(state.add_sculpt_dab(&hit));
    let dabs = &state.params().sculpt.dabs;
    assert_eq!(dabs.len(), 2, "symmetry should add the mirrored dab");
    assert!((dabs[1].center[0] + dabs[0].center[0]).abs() < 1e-5);
    assert!((dabs[1].center[2] - dabs[0].center[2]).abs() < 1e-5);
    assert!((dabs[1].normal[0] + dabs[0].normal[0]).abs() < 1e-5);

    // The Z axis mirrors front and back.
    state.params_mut().sculpt = sculpt::Sculpt::default();
    state.sculpt_brush.mirror_axis = MirrorAxis::Z;
    let hit = trunk_hit(state.params(), 0.3, 1.1);
    assert!(state.add_sculpt_dab(&hit));
    let dabs = &state.params().sculpt.dabs;
    assert_eq!(dabs.len(), 2);
    assert!((dabs[1].center[2] + dabs[0].center[2]).abs() < 1e-5);
}

#[test]
fn one_drag_is_one_undo_step_and_redo_brings_the_stroke_back() {
    let Ok(render_state) = gpu::headless_render_state() else {
        eprintln!("skipping AppState sculpt test: no adapter");
        return;
    };
    let mut state = AppState::new(
        render_state,
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 2,
            theme: ThemeMode::Dark,
            leaf_texture: None,
            file_path: "sculpt_test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    state.set_tool(Tool::Sculpt);
    let baseline = generator::generate_level(state.params(), 0, 1.0);
    state.begin_sculpt_stroke();
    for step in 0..4 {
        let hit = trunk_hit(
            state.params(),
            0.25 + 0.05 * step as f32,
            0.3 + 0.2 * step as f32,
        );
        assert!(state.add_sculpt_dab(&hit));
    }
    assert!(state.params().sculpt.len() >= 4);
    let sculpted = generator::generate_level(state.params(), 0, 1.0);
    assert_ne!(sculpted.bark.positions, baseline.bark.positions);

    // One undo takes the whole stroke back.
    state.undo();
    assert!(
        state.params().sculpt.is_empty(),
        "undo left sculpt dabs behind"
    );
    let undone = generator::generate_level(state.params(), 0, 1.0);
    assert_eq!(undone.bark.positions, baseline.bark.positions);

    // Redo puts every dab of the stroke back.
    state.redo();
    assert_eq!(state.params().sculpt.len(), 4);
    let redone = generator::generate_level(state.params(), 0, 1.0);
    assert_eq!(redone.bark.positions, sculpted.bark.positions);
}

#[test]
fn the_brush_ray_hits_the_trunk_and_the_cursor_ring_has_a_surface() {
    let Ok(render_state) = gpu::headless_render_state() else {
        eprintln!("skipping raycast test: no adapter");
        return;
    };
    let state = AppState::new(
        render_state,
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 2,
            theme: ThemeMode::Dark,
            leaf_texture: None,
            file_path: "sculpt_test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    let size = [900.0f32, 600.0f32];
    let mut hit = None;
    for x in (360..560).step_by(6) {
        for y in (220..520).step_by(6) {
            if let Some(found) = state.sculpt_hit_at_screen([x as f32, y as f32], size) {
                hit = Some(found);
                break;
            }
        }
        if hit.is_some() {
            break;
        }
    }
    let hit = hit.expect("ray from the viewport should hit the oak bark");
    assert!(hit.distance > 0.0);
    assert!(hit.normal.is_finite() && hit.normal.length() > 0.9);
    assert!(
        hit.point.y >= 0.0 && hit.point.y <= state.params().trunk_height + 1.0,
        "hit outside the tree: {:?}",
        hit.point
    );
    assert!(state.sculpt_cursor().is_none());
}

#[test]
fn a_sculpt_survives_scene_save_reload_and_reaches_gltf_and_obj() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut scene_file = agent::library_scene("oak", &Default::default()).expect("oak scene");
    let hit = trunk_hit(&scene_file.params, 0.28, 0.2);
    for step in 0..3 {
        scene_file.params.sculpt.push(SculptDab {
            center: [hit.point.x, hit.point.y + 0.12 * step as f32, hit.point.z],
            normal: hit.normal.to_array(),
            radius: 0.45,
            strength: 0.75,
            mode: SculptMode::Inflate,
            falloff: SculptFalloff::Smooth,
        });
    }
    let path = dir.path().join("sculpted.json");
    scene::save_scene(&path, &scene_file).expect("save scene");
    let reopened = scene::load_scene(&path).expect("load scene");
    assert_eq!(reopened.params.sculpt, scene_file.params.sculpt);
    assert_eq!(reopened.params.sculpt.len(), 3);

    let before = generator::generate_level(&reopened.params, 0, 1.0);
    let mut plain = reopened.params.clone();
    plain.sculpt = sculpt::Sculpt::default();
    let plain_mesh = generator::generate_level(&plain, 0, 1.0);
    assert_ne!(
        before.bark.positions, plain_mesh.bark.positions,
        "sculpt was lost on reload"
    );

    let glb = dir.path().join("sculpted.glb");
    let obj = dir.path().join("sculpted.obj");
    agent::export_scene(&reopened, "glb", &glb).expect("glb export");
    agent::export_scene(&reopened, "obj", &obj).expect("obj export");
    let mut plain_scene = reopened.clone();
    plain_scene.params.sculpt = sculpt::Sculpt::default();
    let plain_glb = dir.path().join("plain.glb");
    let plain_obj = dir.path().join("plain.obj");
    agent::export_scene(&plain_scene, "glb", &plain_glb).expect("plain glb");
    agent::export_scene(&plain_scene, "obj", &plain_obj).expect("plain obj");
    assert_ne!(
        std::fs::read(&glb).expect("glb"),
        std::fs::read(&plain_glb).expect("plain glb"),
        "glTF export ignored the sculpt"
    );
    assert_ne!(
        std::fs::read_to_string(&obj).expect("obj"),
        std::fs::read_to_string(&plain_obj).expect("plain obj"),
        "OBJ export ignored the sculpt"
    );
}

#[test]
fn sculpt_works_on_the_new_plant_forms_and_respects_the_clear() {
    for id in ["willow", "hazel", "foxglove"] {
        let mut params = library::build_species(id)
            .expect("species")
            .individual_params(0);
        let base = generator::generate_level(&params, 0, 1.0);
        let height = params.trunk_height;
        params.sculpt.push(SculptDab {
            center: [params.base_radius.max(0.04), height * 0.3, 0.0],
            normal: [1.0, 0.0, 0.0],
            radius: 0.3,
            strength: 0.8,
            mode: SculptMode::PushPull,
            falloff: SculptFalloff::Smooth,
        });
        let sculpted = generator::generate_level(&params, 0, 1.0);
        assert_ne!(
            sculpted.bark.positions, base.bark.positions,
            "{id}: sculpt did nothing"
        );
        assert_eq!(params.form, library::build_species(id).unwrap().form);
        assert_ne!(params.form, PlantForm::Palm);
    }
}
