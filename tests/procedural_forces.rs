//! Procedural habit controls: gravity droop, wind-swept lean, clipped forms
//! (pollard, hedgerow cut and topiary shapes), saved files and exports.

use grove::agent;
use grove::app::{AppState, UiOptions};
use grove::export::{gltf, obj};
use grove::generator;
use grove::gpu;
use grove::model::{Materials, TreeParams, Wind};
use grove::preview;
use grove::scene::{SceneFile, load_scene, save_scene};
use grove::species::{SpeciesFile, load_species_file, save_species_file};
use grove::theme::ThemeMode;
use grove::tree::habit::{self, ClipForm, Habit};
use grove::tree::library;

fn oak_params() -> (TreeParams, Materials) {
    let entry = library::find("oak").expect("oak is in the library");
    let species = entry.species();
    let mut params = species.individual_params(0);
    params.forces = Default::default();
    params.custom_leaf = None;
    params.overrides = Default::default();
    params.prune = Default::default();
    params.habit = Habit::default();
    (params, species.materials.clone())
}

fn all_positions(mesh: &grove::mesh::TreeMesh) -> Vec<[f32; 3]> {
    mesh.bark
        .positions
        .iter()
        .chain(mesh.leaves.positions.iter())
        .copied()
        .collect()
}

#[test]
fn smoke_report_passes_on_desktop() {
    let report: serde_json::Value =
        serde_json::from_str(&habit::smoke_report()).expect("smoke json");
    assert_eq!(report["ok"], true, "habit smoke failed: {report}");
    assert_eq!(report["failed"].as_array().map(Vec::len), Some(0));
    assert_eq!(report["clips_checked"], 5);
    assert!(report["droop_outer_drop"].as_f64().unwrap() > 0.25);
    assert!(report["wind_shift_mean"].as_f64().unwrap() > 0.15);
    assert_eq!(report["json_roundtrip"], true);
    assert!(report["render_pixels"].as_u64().unwrap() >= 100);
    assert_eq!(report["glb_differs"], true);

    // The default habit is inert and skipped in saved JSON.
    let default_json = serde_json::to_string(&Habit::default()).expect("habit json");
    assert!(default_json.contains("\"clip\":\"none\""));
    let params_json = serde_json::to_string(&TreeParams::default()).expect("params");
    assert!(!params_json.contains("\"habit\""));
    assert_eq!(ClipForm::ALL.len(), 6);
}

/// The default habit changes nothing: the same mesh, vertex for vertex. Every
/// clip form and direction parses, and bad values clamp or fail cleanly.
#[test]
fn default_habit_is_inert_and_values_clamp() {
    let (params, _) = oak_params();
    let base = generator::generate_level(&params, 0, 1.0);
    let mut explicit = params.clone();
    explicit.habit = Habit::default();
    let same = generator::generate_level(&explicit, 0, 1.0);
    assert_eq!(same.bark.positions, base.bark.positions);
    assert_eq!(same.leaves.positions, base.leaves.positions);
    assert_eq!(same.leaves.indices, base.leaves.indices);
    assert!(!Habit::default().is_active());

    for (name, form) in [
        ("none", ClipForm::None),
        ("pollard", ClipForm::Pollard),
        ("hedge", ClipForm::Hedge),
        ("ball", ClipForm::Ball),
        ("cone", ClipForm::Cone),
        ("cube", ClipForm::Cube),
    ] {
        assert_eq!(ClipForm::parse(name), Some(form));
        assert_eq!(form.id(), name);
        assert_eq!(
            serde_json::from_str::<ClipForm>(&format!("\"{name}\"")).expect("clip json"),
            form
        );
    }
    assert_eq!(ClipForm::parse("HEDGEROW"), Some(ClipForm::Hedge));
    assert_eq!(ClipForm::parse("teapot"), None);
    for form in ClipForm::ALL {
        assert_eq!(
            serde_json::from_str::<ClipForm>(&format!("\"{}\"", form.id())).expect("clip json"),
            form
        );
    }

    // Out-of-range and broken values clamp to the panel ranges.
    let wild = Habit {
        gravity_droop: 4.0,
        wind_sweep: -2.0,
        wind_direction: 725.0,
        clip: ClipForm::Ball,
        clip_height: 99.0,
        clip_radius: 0.01,
    }
    .clamped();
    assert_eq!(wild.gravity_droop, 1.0);
    assert_eq!(wild.wind_sweep, 0.0);
    assert_eq!(wild.wind_direction, 5.0);
    assert_eq!(wild.clip_height, 12.0);
    assert_eq!(wild.clip_radius, 0.3);
    let broken = Habit {
        gravity_droop: f32::NAN,
        wind_sweep: f32::INFINITY,
        wind_direction: f32::NEG_INFINITY,
        clip_height: f32::NAN,
        clip_radius: f32::NAN,
        ..Habit::default()
    }
    .clamped();
    assert_eq!(broken, Habit::default());
    let mut clamped = params.clone();
    clamped.habit = Habit {
        clip: ClipForm::Cone,
        clip_height: 50.0,
        clip_radius: 0.0,
        ..Habit::default()
    };
    let clamped = clamped.clamped();
    assert_eq!(clamped.habit.clip_height, 12.0);
    assert_eq!(clamped.habit.clip_radius, 0.3);
    assert!(clamped.habit.is_active());
}

/// Droop pulls outer foliage and wood down and leaves the inner trunk alone.
#[test]
fn gravity_droop_lowers_the_outer_crown() {
    let (params, _) = oak_params();
    let base = generator::generate_level(&params, 0, 1.0);
    let mut droop_params = params.clone();
    droop_params.habit.gravity_droop = 0.85;
    let droop = generator::generate_level(&droop_params, 0, 1.0);

    assert_eq!(base.leaves.indices, droop.leaves.indices);
    assert_eq!(base.bark.positions.len(), droop.bark.positions.len());
    assert_eq!(base.leaves.positions.len(), droop.leaves.positions.len());
    assert_ne!(base.leaves.positions, droop.leaves.positions);

    let reach = base
        .leaves
        .positions
        .iter()
        .map(|p| p[0].hypot(p[2]))
        .fold(0.0f32, f32::max);
    assert!(reach > 3.0);
    let mut outer_drop = 0.0f32;
    let mut outer_count = 0usize;
    let mut inner_drop = 0.0f32;
    let mut inner_count = 0usize;
    for (before, after) in base
        .leaves
        .positions
        .iter()
        .zip(droop.leaves.positions.iter())
    {
        let radius = before[0].hypot(before[2]);
        let drop = before[1] - after[1];
        if radius > 0.6 * reach {
            outer_drop += drop;
            outer_count += 1;
        } else if radius < 0.12 * reach {
            inner_drop += drop.abs();
            inner_count += 1;
        }
    }
    assert!(outer_count > 500 && inner_count > 10);
    let outer_mean = outer_drop / outer_count as f32;
    let inner_mean = inner_drop / inner_count as f32;
    assert!(
        outer_mean > 0.5,
        "outer leaves only dropped {outer_mean:.3} m on average"
    );
    assert!(
        inner_mean < 0.15,
        "droop moved the inner crown by {inner_mean:.3} m"
    );
    assert!(
        droop.leaves.positions.iter().all(|p| p[1] >= 0.0),
        "droop pushed a leaf below the ground"
    );

    // Droop is zero at 0 and grows with the control.
    let mut half = params.clone();
    half.habit.gravity_droop = 0.4;
    let half = generator::generate_level(&half, 0, 1.0);
    let full_max = base
        .leaves
        .positions
        .iter()
        .zip(droop.leaves.positions.iter())
        .map(|(a, b)| (a[1] - b[1]).abs())
        .fold(0.0f32, f32::max);
    let half_max = base
        .leaves
        .positions
        .iter()
        .zip(half.leaves.positions.iter())
        .map(|(a, b)| (a[1] - b[1]).abs())
        .fold(0.0f32, f32::max);
    assert!(half_max > 0.05 && half_max < full_max);
}

/// Wind-swept lean follows the wind direction: the crown shifts downwind and
/// the tree stays on the ground plane origin.
#[test]
fn wind_sweep_leans_the_crown_downwind() {
    let (params, _) = oak_params();
    let base = generator::generate_level(&params, 0, 1.0);
    let mean = |mesh: &grove::mesh::TreeMesh| -> [f32; 3] {
        let count = mesh.leaves.positions.len() as f32;
        let sum = mesh.leaves.positions.iter().fold([0.0f32; 3], |acc, p| {
            [acc[0] + p[0], acc[1] + p[1], acc[2] + p[2]]
        });
        [sum[0] / count, sum[1] / count, sum[2] / count]
    };
    let base_mean = mean(&base);
    let mut shifts = Vec::new();
    for (degrees, key) in [(0.0f32, 0usize), (90.0, 2), (180.0, 0), (270.0, 2)] {
        let mut swept = params.clone();
        swept.habit.wind_sweep = 0.8;
        swept.habit.wind_direction = degrees;
        let mesh = generator::generate_level(&swept, 0, 1.0);
        assert_eq!(base.leaves.indices, mesh.leaves.indices);
        let mean = mean(&mesh);
        let shift = mean[key] - base_mean[key];
        let sign = if degrees == 0.0 || degrees == 90.0 {
            1.0
        } else {
            -1.0
        };
        assert!(
            shift * sign > 0.25,
            "wind at {degrees} deg moved the crown by {shift:.3} m on axis {key}"
        );
        shifts.push((degrees, shift));
    }
    // Opposite directions move the crown opposite ways.
    assert!(shifts[0].1 > 0.25 && shifts[2].1 < -0.25);
    assert!(shifts[1].1 > 0.25 && shifts[3].1 < -0.25);
    // The trunk foot stays put: the lean starts above the ground.
    let mut swept = params.clone();
    swept.habit.wind_sweep = 0.8;
    let mesh = generator::generate_level(&swept, 0, 1.0);
    let mut foot_count = 0usize;
    let mut max_foot_move = 0.0f32;
    for (before, after) in base.bark.positions.iter().zip(mesh.bark.positions.iter()) {
        if before[1] < 0.6 && before[0].hypot(before[2]) < 1.5 {
            let move_x = after[0] - before[0];
            let move_z = after[2] - before[2];
            max_foot_move = max_foot_move.max(move_x.hypot(move_z));
            foot_count += 1;
        }
    }
    assert!(foot_count > 10, "no trunk foot vertices found");
    assert!(
        max_foot_move < 0.35,
        "the trunk foot moved {max_foot_move:.2} m in the wind"
    );
}

/// Every clipped form stays inside its shape, keeps real bark and leaves, and
/// differs from the full oak and from the other forms.
#[test]
fn clipped_forms_fit_their_volumes() {
    let (params, _) = oak_params();
    let base = generator::generate_level(&params, 0, 1.0);
    let base_max_y = all_positions(&base)
        .iter()
        .map(|p| p[1])
        .fold(0.0f32, f32::max);
    let base_leaves = base.leaves.triangle_count();
    let base_tris = base.bark.triangle_count() + base_leaves;
    assert!(base_leaves > 20_000);

    let mut meshes = Vec::new();

    // Pollard: a cut trunk with a knuckle and a dense head of shoots.
    let mut pollard = params.clone();
    pollard.habit.clip = ClipForm::Pollard;
    pollard.habit.clip_height = 2.4;
    let mesh = generator::generate_level(&pollard, 0, 1.0);
    let max_y = all_positions(&mesh)
        .iter()
        .map(|p| p[1])
        .fold(0.0f32, f32::max);
    assert!(
        max_y < base_max_y - 2.0 && max_y < 4.2,
        "pollard height {max_y:.2} m is not a cut tree (base {base_max_y:.2} m)"
    );
    assert!(mesh.bark.triangle_count() > 1000);
    assert!(mesh.leaves.triangle_count() > 1000);
    assert!(mesh.leaves.triangle_count() < base_leaves);
    meshes.push(("pollard", mesh));

    // Hedge: a leafy box 2.6 m tall and 3.6 m wide.
    let mut hedge = params.clone();
    hedge.habit.clip = ClipForm::Hedge;
    hedge.habit.clip_height = 2.6;
    hedge.habit.clip_radius = 1.8;
    let mesh = generator::generate_level(&hedge, 0, 1.0);
    for p in all_positions(&mesh) {
        assert!(
            p[1] <= 2.66 && p[1] >= -0.08 && p[0].abs() <= 1.86 && p[2].abs() <= 1.86,
            "hedge vertex {p:?} left the 2.6 m x 3.6 m box"
        );
    }
    assert!(mesh.bark.triangle_count() > 500);
    assert!(
        mesh.leaves.triangle_count() > 20_000,
        "hedge has only {} leaf triangles",
        mesh.leaves.triangle_count()
    );
    meshes.push(("hedge", mesh));

    // Ball: a ball of radius 1.4 m on a 1.2 m stem.
    let mut ball = params.clone();
    ball.habit.clip = ClipForm::Ball;
    ball.habit.clip_height = 1.2;
    ball.habit.clip_radius = 1.4;
    let mesh = generator::generate_level(&ball, 0, 1.0);
    let center = [0.0f32, 2.6, 0.0];
    for p in all_positions(&mesh) {
        assert!(p[1] <= 4.06, "ball vertex {p:?} is above the top");
        if p[1] >= 1.14 {
            let d = ((p[0] - center[0]).powi(2)
                + (p[1] - center[1]).powi(2)
                + (p[2] - center[2]).powi(2))
            .sqrt();
            assert!(d <= 1.46, "ball vertex {p:?} is {d:.2} m from the center");
        }
    }
    assert!(mesh.bark.triangle_count() > 500);
    assert!(
        mesh.leaves.triangle_count() > 20_000,
        "ball has only {} leaf triangles",
        mesh.leaves.triangle_count()
    );
    // The stem below the ball stays as wood.
    let stem_bark = mesh.bark.positions.iter().filter(|p| p[1] < 1.0).count();
    assert!(stem_bark > 20, "the ball lost its stem");
    meshes.push(("ball", mesh));

    // Cone: a cone of base radius 1.4 m and height 2.8 m on a 1.2 m stem.
    let mut cone = params.clone();
    cone.habit.clip = ClipForm::Cone;
    cone.habit.clip_height = 1.2;
    cone.habit.clip_radius = 1.4;
    let mesh = generator::generate_level(&cone, 0, 1.0);
    let top = 4.0f32;
    for p in all_positions(&mesh) {
        assert!(p[1] <= 4.06, "cone vertex {p:?} is above the top");
        if p[1] >= 1.14 {
            let limit = 1.4 * ((top - p[1]) / 2.8).clamp(0.0, 1.0) + 0.06;
            assert!(
                p[0].hypot(p[2]) <= limit,
                "cone vertex {p:?} is outside its cone"
            );
        }
    }
    assert!(mesh.bark.triangle_count() > 200);
    assert!(
        mesh.leaves.triangle_count() > 20_000,
        "cone has only {} leaf triangles",
        mesh.leaves.triangle_count()
    );
    meshes.push(("cone", mesh));

    // Cube: a cube of half size 1.2 m on a 1.2 m stem.
    let mut cube = params.clone();
    cube.habit.clip = ClipForm::Cube;
    cube.habit.clip_height = 1.2;
    cube.habit.clip_radius = 1.2;
    let mesh = generator::generate_level(&cube, 0, 1.0);
    for p in all_positions(&mesh) {
        assert!(p[1] <= 3.66, "cube vertex {p:?} is above the cube");
        if p[1] >= 1.14 {
            assert!(
                p[0].abs() <= 1.26 && p[2].abs() <= 1.26,
                "cube vertex {p:?} is outside the cube"
            );
        }
    }
    assert!(mesh.bark.triangle_count() > 200);
    assert!(
        mesh.leaves.triangle_count() > 20_000,
        "cube has only {} leaf triangles",
        mesh.leaves.triangle_count()
    );
    meshes.push(("cube", mesh));

    // Every form changes the tree and differs from every other form.
    assert!(
        meshes.iter().all(
            |(_, mesh)| mesh.bark.triangle_count() + mesh.leaves.triangle_count() != base_tris
        )
    );
    for (i, (name_a, a)) in meshes.iter().enumerate() {
        for (name_b, b) in meshes.iter().skip(i + 1) {
            assert_ne!(
                a.bark.positions, b.bark.positions,
                "{name_a} and {name_b} built the same wood"
            );
            assert_ne!(
                a.leaves.positions, b.leaves.positions,
                "{name_a} and {name_b} built the same leaves"
            );
        }
    }

    // Clearing the habit returns the exact base mesh.
    let mut cleared = cube.clone();
    cleared.habit = Habit::default();
    let cleared = generator::generate_level(&cleared, 0, 1.0);
    assert_eq!(cleared.bark.positions, base.bark.positions);
    assert_eq!(cleared.leaves.positions, base.leaves.positions);
}

/// A shaped oak reaches the software render, the billboard bake, glTF/GLB,
/// OBJ, and its habit survives scene and species save and load with the same
/// rebuilt mesh.
#[test]
fn habit_reaches_outputs_and_survives_files() {
    let (params, materials) = oak_params();
    let base = generator::generate_level(&params, 0, 1.0);

    let mut shaped_params = params.clone();
    shaped_params.habit = Habit {
        gravity_droop: 0.25,
        wind_sweep: 0.5,
        wind_direction: 30.0,
        clip: ClipForm::Pollard,
        clip_height: 2.4,
        clip_radius: 1.2,
    };
    let shaped = generator::generate_level(&shaped_params, 0, 1.0);
    assert!(shaped.bark.triangle_count() < base.bark.triangle_count());
    assert!(shaped.leaves.triangle_count() < base.leaves.triangle_count());

    // Software render.
    let base_image = preview::render_tree_materials(&base, &materials, 96, 72, base.bounds);
    let shaped_image = preview::render_tree_materials(&shaped, &materials, 96, 72, shaped.bounds);
    let render_pixels = base_image
        .as_raw()
        .chunks_exact(3)
        .zip(shaped_image.as_raw().chunks_exact(3))
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        render_pixels > 200,
        "the software render ignored the habit: {render_pixels} pixels changed"
    );

    // Billboard bake.
    let base_billboard = grove::billboard::bake(&base, &materials).expect("base billboard");
    let shaped_billboard = grove::billboard::bake(&shaped, &materials).expect("shaped billboard");
    assert_ne!(
        base_billboard.texture.as_raw(),
        shaped_billboard.texture.as_raw(),
        "the billboard bake ignored the habit"
    );

    // glTF/GLB.
    let dir = tempfile::tempdir().expect("temp dir");
    let base_glb_path = dir.path().join("base.glb");
    let shaped_glb_path = dir.path().join("shaped.glb");
    gltf::export_gltf(&base_glb_path, &base, &materials).expect("base GLB");
    gltf::export_gltf(&shaped_glb_path, &shaped, &materials).expect("shaped GLB");
    let base_glb = std::fs::read(&base_glb_path).expect("base GLB bytes");
    let shaped_glb = std::fs::read(&shaped_glb_path).expect("shaped GLB bytes");
    assert_eq!(&shaped_glb[..4], b"glTF");
    assert_ne!(base_glb, shaped_glb, "the GLB export ignored the habit");
    assert!(
        shaped_glb.len() < base_glb.len(),
        "the shaped GLB kept the full tree size: {} vs {}",
        shaped_glb.len(),
        base_glb.len()
    );

    // OBJ and MTL.
    let base_obj_path = dir.path().join("base.obj");
    let shaped_obj_path = dir.path().join("shaped.obj");
    obj::export_obj(&base_obj_path, &base, &materials).expect("base OBJ");
    obj::export_obj(&shaped_obj_path, &shaped, &materials).expect("shaped OBJ");
    let base_obj = std::fs::read_to_string(&base_obj_path).expect("base OBJ text");
    let shaped_obj = std::fs::read_to_string(&shaped_obj_path).expect("shaped OBJ text");
    assert_ne!(base_obj, shaped_obj, "the OBJ export ignored the habit");
    let count = |text: &str, prefix: &str| text.lines().filter(|l| l.starts_with(prefix)).count();
    assert!(
        count(&shaped_obj, "v ") < count(&base_obj, "v "),
        "the OBJ export kept the full tree vertices"
    );

    // Scene file: the habit words and values are in the JSON and rebuild the
    // same mesh after loading.
    let scene = SceneFile::new(
        shaped_params.clone(),
        materials.clone(),
        Wind::default(),
        3,
        1.0,
    );
    let scene_path = dir.path().join("scene.json");
    save_scene(&scene_path, &scene).expect("save scene");
    let scene_text = std::fs::read_to_string(&scene_path).expect("scene text");
    assert!(
        scene_text.contains("\"habit\"")
            && scene_text.contains("\"pollard\"")
            && scene_text.contains("\"wind_sweep\""),
        "the scene file drops the habit"
    );
    let loaded_scene = load_scene(&scene_path).expect("load scene");
    assert_eq!(loaded_scene.params.habit, shaped_params.habit);
    let scene_mesh = generator::generate_level(&loaded_scene.individual_params(), 0, 1.0);
    assert_eq!(scene_mesh.bark.positions, shaped.bark.positions);
    assert_eq!(scene_mesh.leaves.positions, shaped.leaves.positions);

    // Species file.
    let species_file = SpeciesFile::from_plant("Pollard Oak", &shaped_params, &materials);
    let species_path = dir.path().join("pollard_oak.species.json");
    save_species_file(&species_path, &species_file).expect("save species");
    let species_text = std::fs::read_to_string(&species_path).expect("species text");
    assert!(
        species_text.contains("\"pollard\"") && species_text.contains("\"wind_sweep\""),
        "the species file drops the habit"
    );
    let loaded_species = load_species_file(&species_path).expect("load species");
    assert_eq!(loaded_species.generator.habit, shaped_params.habit);
    let species_mesh = generator::generate_level(&loaded_species.params(), 0, 1.0);
    assert_eq!(species_mesh.bark.positions, shaped.bark.positions);
    assert_eq!(species_mesh.leaves.indices, shaped.leaves.indices);
}

/// The agent, CLI and MCP parameter path sets every habit field through its
/// direct names and dotted aliases, and rejects a bad clip form or number.
#[test]
fn set_param_accepts_habit_keys_and_aliases() {
    let mut params = TreeParams::default();
    agent::set_param(&mut params, "habit.droop", "0.35").expect("habit.droop");
    assert_eq!(params.habit.gravity_droop, 0.35);
    agent::set_param(&mut params, "force.wind", "0.6").expect("force.wind");
    assert_eq!(params.habit.wind_sweep, 0.6);
    agent::set_param(&mut params, "wind.direction", "120").expect("wind.direction");
    assert_eq!(params.habit.wind_direction, 120.0);
    agent::set_param(&mut params, "habit.clip", "hedge").expect("habit.clip");
    assert_eq!(params.habit.clip, ClipForm::Hedge);
    agent::set_param(&mut params, "clip.height", "2.8").expect("clip.height");
    assert_eq!(params.habit.clip_height, 2.8);
    agent::set_param(&mut params, "clip.radius", "2.0").expect("clip.radius");
    assert_eq!(params.habit.clip_radius, 2.0);

    agent::set_param(&mut params, "habit_gravity_droop", "0.5").expect("direct droop");
    agent::set_param(&mut params, "habit_wind_sweep", "0.25").expect("direct wind");
    agent::set_param(&mut params, "habit_wind_direction", "45").expect("direct dir");
    agent::set_param(&mut params, "habit_clip", "pyramid").expect("direct clip");
    assert_eq!(params.habit.clip, ClipForm::Cone);
    agent::set_param(&mut params, "habit_clip_height", "1.5").expect("direct height");
    agent::set_param(&mut params, "habit_clip_radius", "1.3").expect("direct radius");
    assert_eq!(params.habit.gravity_droop, 0.5);
    assert_eq!(params.habit.wind_sweep, 0.25);
    assert_eq!(params.habit.wind_direction, 45.0);
    assert_eq!(params.habit.clip_height, 1.5);
    assert_eq!(params.habit.clip_radius, 1.3);
    agent::set_param(&mut params, "habit.form", "none").expect("habit.form none");
    assert_eq!(params.habit.clip, ClipForm::None);

    assert!(agent::set_param(&mut params, "habit.clip", "teapot").is_err());
    assert!(agent::set_param(&mut params, "habit.droop", "strong").is_err());
    assert!(agent::set_param(&mut params, "habit.height", "tall").is_err());
    assert_eq!(params.habit.clip, ClipForm::None);
}

/// In the real app: set a topiary ball with the habit fields, rebuild, check
/// the viewport mesh changed, then undo and redo it as one edit step.
#[test]
fn habit_edit_rebuilds_in_the_app_and_undoes() {
    let render_state = match gpu::headless_render_state() {
        Ok(state) => state,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("headless GPU: {error}"),
    };
    let mut state = AppState::new(
        render_state,
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 2,
            theme: ThemeMode::Dark,
            leaf_texture: None,
            file_path: "habit-test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    let base_bark = state.tree().bark.positions.clone();
    let base_leaves = state.tree().leaves.positions.clone();
    let base_tris = state.tree().triangle_count();
    assert!(base_tris > 100);

    state.begin_edit();
    {
        let habit = &mut state.params_mut().habit;
        habit.clip = ClipForm::Ball;
        habit.clip_height = 1.2;
        habit.clip_radius = 1.4;
        habit.wind_sweep = 0.4;
        habit.wind_direction = 60.0;
    }
    state.params_changed();
    state.full_rebuild();
    assert_eq!(state.params().habit.clip, ClipForm::Ball);
    assert_ne!(state.tree().bark.positions, base_bark);
    assert_ne!(state.tree().leaves.positions, base_leaves);
    assert!(state.tree().triangle_count() > 100);

    state.undo();
    assert_eq!(state.params().habit, Habit::default());
    assert_eq!(state.tree().bark.positions, base_bark);
    assert_eq!(state.tree().leaves.positions, base_leaves);
    assert_eq!(state.tree().triangle_count(), base_tris);

    state.redo();
    assert_eq!(state.params().habit.clip, ClipForm::Ball);
    assert_eq!(state.params().habit.clip_height, 1.2);
    assert_eq!(state.params().habit.clip_radius, 1.4);
    assert_eq!(state.params().habit.wind_sweep, 0.4);
    assert_ne!(state.tree().bark.positions, base_bark);
    assert_ne!(state.tree().leaves.positions, base_leaves);
}
