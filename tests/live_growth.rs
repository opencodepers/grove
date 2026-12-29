//! Live growth and environment controls: slider previews update the viewport
//! before release, release settles the rebuild, every control is wired to a
//! real value, the scrub row plays, pauses and steps, and age spread gives a
//! forest mixed ages.

use grove::app::{AppState, LiveControl, UiOptions};
use grove::gpu;
use grove::theme::{self, Theme, ThemeMode};
use grove::tree::ecosystem_preset::{self, EcosystemPreset, NamedPreset};
use std::path::PathBuf;

fn small_preset() -> EcosystemPreset {
    let mut preset = ecosystem_preset::builtin("Oak woodland").expect("Oak woodland");
    preset.name = "Live growth test".to_owned();
    preset.width = 26.0;
    preset.depth = 26.0;
    preset.density = 1.1;
    preset.spacing = 0.7;
    preset.hill_height = 2.5;
    preset.hill_scale = 20.0;
    preset.seed = 31;
    preset.ecosystem.spacing = 0.8;
    preset.ecosystem.exclusions.clear();
    preset.mix.retain(|entry| {
        matches!(
            entry.species.as_str(),
            "oak" | "hawthorn" | "hazel" | "meadow_grass"
        )
    });
    preset
}

fn state_with_forest() -> Option<AppState> {
    let render_state = match gpu::headless_render_state() {
        Ok(state) => state,
        Err(error) if gpu::is_no_adapter(&error) => return None,
        Err(error) => panic!("headless GPU: {error}"),
    };
    let mut state = AppState::new(
        render_state,
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 2,
            theme: ThemeMode::Light,
            leaf_texture: Some("assets/textures/leaf.png".to_owned()),
            file_path: "live-growth-test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    let preset = small_preset();
    state.ecosystem_presets.push(NamedPreset {
        preset: preset.clone(),
        builtin: false,
        path: Some(PathBuf::from("live_growth_test.ecosystem.json")),
    });
    state
        .load_ecosystem_preset(&preset.name)
        .expect("load small ecosystem");
    assert!(state.forest_scene().is_some_and(|scene| scene.len() >= 2));
    Some(state)
}

#[test]
fn sliders_preview_live_then_settle_and_every_control_is_wired() {
    let Some(mut state) = state_with_forest() else {
        return;
    };
    state.set_age_spread(None);
    state.set_age(5.0);
    state.set_growth_rate(1.0);
    let sapling_stage = state.stage();

    // Live preview while the slider moves: the viewport scene changes at once,
    // before release.
    state.begin_live_edit();
    state.preview_control(LiveControl::Age, 150.0);
    assert!(state.live_edit);
    assert_eq!(state.live_preview_frames, 1);
    assert_ne!(
        state.stage(),
        sapling_stage,
        "age crossed into an older stage"
    );
    // Each species clamps the age to its own lifespan; every tree moves.
    let preview_ages = |state: &AppState, wanted: f32| {
        state.forest_scene().is_some_and(|scene| {
            let ages: Vec<f32> = scene.trees.iter().filter_map(|tree| tree.age).collect();
            ages.len() == scene.len()
                && ages.iter().all(|age| *age > 5.0 && *age <= wanted + 0.01)
                && ages.iter().any(|age| (age - wanted).abs() < 0.01)
        })
    };
    assert!(
        preview_ages(&state, 150.0),
        "preview updates tree ages before release: state age {:?}, forest age {:?}, scene ages {:?}",
        state.age(),
        state.forest_params().age,
        state.forest_scene().map(|scene| scene
            .trees
            .iter()
            .take(6)
            .map(|tree| (tree.age, tree.stage, tree.instance.species))
            .collect::<Vec<_>>())
    );
    assert!(
        state.last_rebuild_note().starts_with("Live preview"),
        "note: {}",
        state.last_rebuild_note()
    );
    state.preview_control(LiveControl::Age, 170.0);
    assert_eq!(state.live_preview_frames, 2);
    assert!(preview_ages(&state, 170.0));

    // Release: settled rebuild.
    let before_settled = state.settled_rebuilds;
    state.settle_live_edit();
    assert!(!state.live_edit);
    assert_eq!(state.settled_rebuilds, before_settled + 1);
    assert!(
        state.last_rebuild_note().starts_with("Settled rebuild"),
        "note: {}",
        state.last_rebuild_note()
    );
    assert!(preview_ages(&state, 170.0));

    // Max age and growth rate are wired to the lifespan and age curve.
    state.begin_live_edit();
    state.preview_control(LiveControl::MaxAge, 320.0);
    assert!((state.age_max() - 320.0).abs() < 0.01);
    assert!((state.forest_params().lifespan - 320.0).abs() < 0.01);
    state.settle_live_edit();
    state.preview_control(LiveControl::GrowthRate, 1.75);
    assert!((state.growth_rate - 1.75).abs() < 0.001);
    assert!((state.forest_params().growth_rate - 1.75).abs() < 0.001);
    state.settle_live_edit();

    // Site conditions: stored on the forest environment and real for growth.
    state.set_age(80.0);
    state.preview_control(LiveControl::Light, 1.0);
    let speed_bright = state.forest_scene().expect("scene").trees[0].growth_speed;
    state.preview_control(LiveControl::Light, 0.0);
    let speed_dim = state.forest_scene().expect("scene").trees[0].growth_speed;
    assert!((state.forest_params().environment.light - 0.0).abs() < 1e-6);
    assert!(
        speed_dim < speed_bright,
        "low light slows growth: {speed_dim} vs {speed_bright}"
    );
    state.settle_live_edit();

    state.preview_control(LiveControl::Light, 0.5);
    state.preview_control(LiveControl::Moisture, 1.0);
    let speed_wet = state.forest_scene().expect("scene").trees[0].growth_speed;
    state.preview_control(LiveControl::Moisture, 0.0);
    let speed_dry = state.forest_scene().expect("scene").trees[0].growth_speed;
    assert!((state.forest_params().environment.moisture - 0.0).abs() < 1e-6);
    assert!(
        speed_dry < speed_wet,
        "dry site slows growth: {speed_dry} vs {speed_wet}"
    );
    state.settle_live_edit();

    state.preview_control(LiveControl::Moisture, 0.5);
    state.preview_control(LiveControl::Nutrients, 1.0);
    let speed_rich = state.forest_scene().expect("scene").trees[0].growth_speed;
    state.preview_control(LiveControl::Nutrients, 0.0);
    let speed_poor = state.forest_scene().expect("scene").trees[0].growth_speed;
    assert!((state.forest_params().environment.nutrients - 0.0).abs() < 1e-6);
    assert!(
        speed_poor < speed_rich,
        "poor soil slows growth: {speed_poor} vs {speed_rich}"
    );
    state.settle_live_edit();

    state.preview_control(LiveControl::Nutrients, 0.5);
    state.preview_control(LiveControl::Temperature, 15.0);
    let speed_warm = state.forest_scene().expect("scene").trees[0].growth_speed;
    state.preview_control(LiveControl::Temperature, -20.0);
    let speed_cold = state.forest_scene().expect("scene").trees[0].growth_speed;
    assert!((state.forest_params().environment.temperature - (-20.0)).abs() < 0.01);
    assert!(
        speed_cold < speed_warm,
        "cold slows growth: {speed_cold} vs {speed_warm}"
    );
    state.settle_live_edit();

    state.preview_control(LiveControl::Temperature, 15.0);
    state.preview_control(LiveControl::SlopeLimit, 12.0);
    assert!((state.forest_params().environment.slope_limit - 12.0).abs() < 0.01);
    assert!((state.live_control_value(LiveControl::SlopeLimit) - 12.0).abs() < 0.01);
    state.settle_live_edit();
}

#[test]
fn growth_scrub_plays_pauses_steps_and_age_spread_mixes_ages() {
    let Some(mut state) = state_with_forest() else {
        return;
    };
    // Age spread: the stand shows mixed ages from the scatter seed.
    let max_age = state.age_max();
    state.set_age_spread(Some([4.0, (max_age - 10.0).max(20.0)]));
    let ages: Vec<f32> = state
        .forest_scene()
        .expect("scene")
        .trees
        .iter()
        .filter_map(|tree| tree.age)
        .collect();
    let mut distinct = ages.clone();
    distinct.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    distinct.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    assert!(ages.len() >= 2);
    assert!(distinct.len() >= 2, "mixed ages from age spread: {ages:?}");
    assert!(ages.iter().all(|age| *age >= 4.0 - 0.01));
    state.set_age_spread(None);

    // Play seed to old age on the timeline.
    state.set_age(0.0);
    let start_age = state.age();
    state.set_growth_playing(true);
    assert!(state.growth_playing());
    for _ in 0..12 {
        state.tick_growth_playback(0.1);
    }
    let played_age = state.age();
    assert!(
        played_age > start_age,
        "play advances the age: {start_age} -> {played_age}"
    );
    assert!(
        state.forest_scene().is_some_and(|scene| scene
            .trees
            .iter()
            .all(|tree| tree.age.is_some_and(|age| (age - played_age).abs() < 0.01))),
        "the viewport follows playback"
    );
    // Pause: playback stops and settles where it is.
    state.set_growth_playing(false);
    assert!(!state.growth_playing());
    let paused_age = state.age();
    state.tick_growth_playback(0.1);
    assert!((state.age() - paused_age).abs() < 1e-4);

    // Step: moves to the next stage and settles.
    let before_step = state.age();
    let settled_before = state.settled_rebuilds;
    state.step_growth_age();
    assert!(!state.growth_playing());
    assert_ne!(state.age(), before_step, "step moves the age");
    assert!(state.settled_rebuilds > settled_before);
    assert!(
        state.last_rebuild_note().starts_with("Settled rebuild"),
        "note: {}",
        state.last_rebuild_note()
    );
}

#[test]
fn live_growth_window_and_scrub_controls_are_on_screen() {
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    let Some(mut state) = state_with_forest() else {
        return;
    };
    state.live_growth_window = true;
    let mut harness = Harness::builder()
        .allow_missing_glyphs()
        .with_size(eframe::egui::vec2(1440.0, 900.0))
        .with_accessibility_check(false)
        .with_context_setup(|ctx| {
            let theme = Theme::for_mode(ThemeMode::Light);
            theme::install_fonts(ctx);
            theme::apply(ctx, &theme);
        })
        .build_ui_state(grove::ui::build, state);
    harness.run();
    for label in [
        "Play growth",
        "Pause growth",
        "Step",
        "Live growth",
        "Growth rate",
        "Max age",
        "Nutrients",
        "Moisture",
        "Slope limit",
    ] {
        assert!(
            harness.root().query_all_by_label(label).next().is_some(),
            "missing control {label}"
        );
    }
    // Pressing Step moves the age through the real button.
    let before = harness.state().age();
    harness.root().get_by_label("Step").click();
    harness.run();
    assert_ne!(
        harness.state().age(),
        before,
        "Step is wired to the timeline"
    );
    assert!(harness.state().settled_rebuilds > 0);
}
