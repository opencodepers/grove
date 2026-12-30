//! Ecosystem timeline in the app and in `forest.json`: scrubbing a mixed
//! stand rebuilds the viewport scene for the chosen year, playback steps it,
//! and the saved timeline comes back unchanged.

use grove::agent;
use grove::app::{AppState, UiOptions};
use grove::gpu;
use grove::theme::ThemeMode;
use grove::tree::ecosystem_preset;
use grove::tree::forest::{self, ForestParams, SceneMode};
use grove::tree::timeline::{self, EcosystemTimeline};
use std::collections::BTreeSet;

fn timeline_preset(seed: u64) -> ecosystem_preset::EcosystemPreset {
    let mut preset = ecosystem_preset::builtin("Oak woodland").expect("Oak woodland");
    preset.name = "Timeline app".to_owned();
    preset.width = 22.0;
    preset.depth = 22.0;
    preset.density = 1.6;
    preset.spacing = 0.8;
    preset.hill_height = 2.0;
    preset.hill_scale = 20.0;
    preset.seed = seed;
    preset.mix.retain(|entry| {
        matches!(
            entry.species.as_str(),
            "oak" | "hawthorn" | "hazel" | "meadow_grass"
        )
    });
    preset
}

fn mixed_forest(seed: u64) -> ForestParams {
    let mut forest = timeline_preset(seed)
        .build(Some(seed))
        .expect("preset build");
    forest.timeline = EcosystemTimeline {
        on: true,
        years: 50.0,
        year: 0.0,
        seed_fall: 0.5,
        spread: 12.0,
        die_off: 0.35,
    };
    forest.competition.on = false;
    forest.soil.on = false;
    forest.ecosystem.on = false;
    forest.ground_layer.on = false;
    forest.ground_layer.density = 0.0;
    forest.streaming.on = false;
    forest
}

fn living_at(forest: &ForestParams, year: u32) -> (usize, Vec<(u32, u64, Option<f32>)>) {
    let base = forest::base_instances(forest);
    let frame = timeline::at_year(forest, &base, year);
    let signature = frame
        .trees
        .iter()
        .map(|tree| (tree.index, tree.seed_offset, tree.age))
        .collect();
    (frame.living, signature)
}

#[test]
fn forest_json_lists_the_timeline_and_reloads_to_the_same_year() {
    let forest = mixed_forest(41);
    let text = grove::export::forest::forest_json_text_with(&forest, &[]).expect("forest json");
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(value["timeline"]["on"], true);
    assert_eq!(value["timeline"]["years"], 50.0);
    assert_eq!(value["timeline"]["spread"], 12.0);
    assert_eq!(value["forest"]["timeline"]["seed_fall"], 0.5);
    assert!(
        value.get("streaming").is_none(),
        "default streaming stays out"
    );

    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("forest.json");
    std::fs::write(&path, &text).expect("write");
    let loaded = agent::load_forest_file(&path).expect("load forest");
    assert_eq!(loaded.timeline, forest.timeline);
    assert_eq!(
        forest::instances(&loaded),
        forest::instances(&forest),
        "reloaded timeline gives the same stand"
    );

    // A default forest carries no top-level timeline or streaming noise.
    let default_text = grove::export::forest::forest_json_text_with(&ForestParams::default(), &[])
        .expect("default json");
    let default_value: serde_json::Value = serde_json::from_str(&default_text).expect("json");
    assert!(default_value.get("timeline").is_none());
    assert!(default_value.get("streaming").is_none());
}

#[test]
fn app_scrub_moves_a_mixed_stand_and_playback_steps_the_years() {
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
            leaf_texture: Some("assets/textures/leaf.png".to_owned()),
            file_path: "timeline-test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    {
        let camera = state.camera_mut();
        camera.target = glam::Vec3::new(0.0, 3.0, 0.0);
        camera.distance = 48.0;
        camera.yaw = 0.6;
        camera.pitch = 0.32;
        camera.fov_degrees = 50.0;
    }
    let mut forest = mixed_forest(41);
    forest.timeline.on = false;
    let base_living = living_at(&forest, 0).0;
    assert!(base_living >= 4, "the mixed stand has {base_living} trees");

    // Open the forest with the timeline off, then turn it on at year 0.
    state.set_forest_params(forest.clone());
    state.set_scene_mode(SceneMode::Forest);
    assert_eq!(
        state.forest_scene().expect("scene").trees.len(),
        base_living,
        "the scattered stand is the year-0 forest"
    );
    state.set_timeline_on(true);
    state.set_timeline(EcosystemTimeline {
        on: true,
        years: 50.0,
        year: 0.0,
        seed_fall: 0.5,
        spread: 12.0,
        die_off: 0.35,
    });
    assert_eq!(state.timeline_settings().whole_year(), 0);
    let year0 = state.forest_scene().expect("scene").trees.len();
    assert_eq!(year0, base_living, "year 0 matches the scattered stand");

    // Scrub to year 25: the scene shows exactly the trees alive that year.
    state.scrub_timeline(25.0);
    assert_eq!(state.timeline_settings().whole_year(), 25);
    let (living25, _) = living_at(&state.forest_params().clone(), 25);
    let scene = state.forest_scene().expect("scene");
    assert_eq!(scene.trees.len(), living25, "year 25 living trees");
    let signature25: BTreeSet<(u32, u64, u64)> = scene
        .trees
        .iter()
        .map(|tree| {
            (
                tree.instance.index,
                tree.instance.seed_offset,
                tree.age.map(f32::to_bits).unwrap_or(0) as u64,
            )
        })
        .collect();
    let forest_now = state.forest_params().clone();
    let base_now = forest::base_instances(&forest_now);
    let base_indices: BTreeSet<u32> = base_now.iter().map(|tree| tree.index).collect();
    assert!(
        scene
            .trees
            .iter()
            .any(|tree| !base_indices.contains(&tree.instance.index)),
        "no children were born by year 25"
    );
    // A tree alive in two neighbouring years grows by about one year.
    state.scrub_timeline(24.0);
    let (living24, _) = living_at(&state.forest_params().clone(), 24);
    let ages24: std::collections::BTreeMap<(u32, u64), f32> = state
        .forest_scene()
        .expect("scene")
        .trees
        .iter()
        .map(|tree| {
            (
                (tree.instance.index, tree.instance.seed_offset),
                tree.age.unwrap_or(0.0),
            )
        })
        .collect();
    assert_eq!(
        state.forest_scene().expect("scene").trees.len(),
        living24,
        "year 24 living trees"
    );
    state.scrub_timeline(25.0);
    let scene = state.forest_scene().expect("scene");
    let grown = scene
        .trees
        .iter()
        .filter(|tree| {
            tree.age.is_some_and(|age| {
                ages24
                    .get(&(tree.instance.index, tree.instance.seed_offset))
                    .is_some_and(|before| age > before + 0.5)
            })
        })
        .count();
    assert!(
        grown > 0,
        "no tree grew between year 24 and year 25 of {} trees",
        scene.trees.len()
    );
    // The scene ages match the timeline frame for year 25 exactly.
    let mut probe = forest_now.clone();
    probe.timeline.year = 25.0;
    let base_probe = forest::base_instances(&probe);
    let frame25 = timeline::at_year(&probe, &base_probe, 25);
    let frame_ages: std::collections::BTreeMap<(u32, u64), f32> = frame25
        .trees
        .iter()
        .map(|tree| ((tree.index, tree.seed_offset), tree.age.unwrap_or(0.0)))
        .collect();
    for tree in scene.trees.iter() {
        let key = (tree.instance.index, tree.instance.seed_offset);
        let expected = frame_ages.get(&key).copied();
        assert!(
            expected.is_some(),
            "scene tree {key:?} is not alive in the year 25 frame"
        );
        assert!(
            (tree.age.unwrap_or(0.0) - expected.unwrap()).abs() < 0.01,
            "scene age {:?} differs from the year 25 frame {:?}",
            tree.age,
            expected
        );
    }

    // Scrub away and back: the same year gives the same stand from the seed.
    state.scrub_timeline(7.0);
    let (living7, _) = living_at(&state.forest_params().clone(), 7);
    assert_eq!(state.forest_scene().expect("scene").trees.len(), living7);
    state.scrub_timeline(25.0);
    let again: BTreeSet<(u32, u64, u64)> = state
        .forest_scene()
        .expect("scene")
        .trees
        .iter()
        .map(|tree| {
            (
                tree.instance.index,
                tree.instance.seed_offset,
                tree.age.map(f32::to_bits).unwrap_or(0) as u64,
            )
        })
        .collect();
    assert_eq!(again, signature25, "scrubbing back to year 25 differs");

    // Year 50 has its own stand; Step and Playback advance the year.
    state.scrub_timeline(50.0);
    let (living50, _) = living_at(&state.forest_params().clone(), 50);
    assert_eq!(state.forest_scene().expect("scene").trees.len(), living50);
    state.step_ecosystem_year();
    assert_eq!(
        state.timeline_settings().whole_year(),
        0,
        "Step wraps after the last year"
    );
    state.scrub_timeline(24.0);
    state.step_ecosystem_year();
    assert_eq!(state.timeline_settings().whole_year(), 25);
    // Playback near the end: the year moves forward and stops at the last year.
    state.scrub_timeline(49.0);
    state.set_ecosystem_playing(true);
    assert!(state.ecosystem_playing());
    state.tick_ecosystem_playback(0.1);
    assert!(
        state.timeline_settings().year > 49.0,
        "playback did not move the year"
    );
    for _ in 0..10 {
        if !state.ecosystem_playing() {
            break;
        }
        state.tick_ecosystem_playback(0.1);
    }
    assert!(!state.ecosystem_playing(), "playback stopped at the end");
    let end_year = state.timeline_settings().year;
    assert!(
        (end_year - 50.0).abs() < 0.05,
        "playback ended at {end_year}"
    );
    assert_eq!(state.forest_scene().expect("scene").trees.len(), living50);

    // Saving and reopening keeps the timeline and the scrubbed year.
    state.set_timeline(EcosystemTimeline {
        on: true,
        years: 50.0,
        year: 25.0,
        seed_fall: 0.5,
        spread: 12.0,
        die_off: 0.35,
    });
    assert_eq!(state.forest_scene().expect("scene").trees.len(), living25);
    let dir = tempfile::tempdir().expect("temp dir");
    let scene_path = dir.path().join("timeline-scene.json");
    state.save_scene_to(&scene_path).expect("save scene");
    let saved_text = std::fs::read_to_string(&scene_path).expect("saved text");
    let saved = grove::scene::SceneFile::from_json(&saved_text).expect("saved scene");
    assert_eq!(saved.forest.timeline.whole_year(), 25);
    assert_eq!(saved.forest.timeline.years, 50.0);
    assert_eq!(saved.forest.timeline.on, true);

    // Turning the timeline off returns to the scattered stand.
    state.set_timeline_on(false);
    assert!(!state.timeline_settings().on);
    assert!(!state.ecosystem_playing());
    assert_eq!(
        state.forest_scene().expect("scene").trees.len(),
        base_living,
        "timeline off returns to the scattered stand"
    );
}
