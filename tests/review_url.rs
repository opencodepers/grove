//! Review URL guards: unknown or missing scene selectors fall back to the
//! default scene with a status message, numbers clamp to their control
//! ranges, and bad text is ignored with a note. The browser smoke script
//! `tests/browser_review_smoke.mjs` calls the same parser in the wasm build.

use grove::app::{AppState, UiOptions};
use grove::gpu;
use grove::review_url::{
    self, REVIEW_MAX_TREES, ReviewQuery, ReviewReader, SceneChoice, check_scene,
};
use grove::tree::forest::SceneMode;

fn state() -> Option<AppState> {
    let render_state = match gpu::headless_render_state() {
        Ok(state) => state,
        Err(error) if gpu::is_no_adapter(&error) => return None,
        Err(error) => panic!("headless GPU: {error}"),
    };
    let state = AppState::new(
        render_state,
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 1,
            ..UiOptions::app()
        },
    )
    .expect("app state");
    Some(state)
}

#[test]
fn smoke_report_passes_in_the_desktop_build() {
    let report: serde_json::Value =
        serde_json::from_str(&review_url::smoke_report()).expect("smoke report JSON");
    assert_eq!(report["ok"], true, "{report}");
    assert_eq!(report["bad_ecosystem"]["fallback"], true);
    assert!(
        report["bad_ecosystem"]["notices"][0]
            .as_str()
            .is_some_and(|line| line.contains("Showing the default scene"))
    );
    assert_eq!(report["clamped"]["exposure"], 3.0);
    assert_eq!(report["clamped"]["forest_count"], 1.0);
    assert_eq!(report["clamped"]["sun_elevation"], 90.0);
    assert_eq!(report["bad_number_ignored"], true);
    assert_eq!(report["bad_colour_ignored"], true);
    assert_eq!(report["bad_switch_ignored"], true);
}

#[test]
fn numbers_clamp_and_bad_values_leave_notes() {
    let mut reader = ReviewReader::new(
        "?exposure=99&forest-count=-5&sun-elevation=999&fog-density=abc&sun-colour=1,2&grid=maybe&theme=dark",
    );
    assert_eq!(reader.number("exposure", -3.0..=3.0), Some(3.0));
    assert_eq!(reader.number("forest-count", 1.0..=10.0), Some(1.0));
    assert_eq!(reader.number("sun-elevation", -10.0..=90.0), Some(90.0));
    assert_eq!(reader.number("fog-density", 0.0..=0.15), None);
    assert_eq!(reader.colour("sun-colour"), None);
    assert_eq!(reader.switch("grid"), None);
    // Reading a key twice does not lose the fallback notes.
    let notices = reader.take_notices();
    assert_eq!(notices.len(), 3, "{notices:?}");
    assert!(notices.iter().any(|line| line.contains("fog-density")));
    assert!(notices.iter().any(|line| line.contains("sun-colour")));
    assert!(notices.iter().any(|line| line.contains("grid")));
}

#[test]
fn unknown_and_missing_selectors_fall_back_pure() {
    let presets = Vec::new();
    for (query, needle) in [
        (
            "?ecosystem-preset=No+Such+Preset",
            "Unknown ecosystem preset",
        ),
        ("?ecosystem-preset", "Missing ecosystem preset"),
        ("?ecosystem-preset=", "Missing ecosystem preset"),
        ("?species-library=no_such_species", "Unknown species"),
        ("?species=", "Missing species"),
        (
            "?forest-species=oak,no_such_species",
            "Unknown forest species",
        ),
        ("?preset=no_such_preset", "Unknown preset"),
        ("?forest-file=forest.json", "cannot open local file"),
        ("?scene-file=scene.json", "cannot open local file"),
        ("?preset-file=preset.json", "cannot open local file"),
    ] {
        let selection = check_scene(&ReviewQuery::parse(query), &presets);
        assert!(selection.fallback, "{query} should fall back");
        assert_eq!(selection.choice, SceneChoice::Default, "{query}");
        assert!(
            selection
                .notices
                .iter()
                .any(|line| line.contains(needle) && line.contains("default scene")),
            "{query}: {:?}",
            selection.notices
        );
    }
    let valid = check_scene(
        &ReviewQuery::parse("?ecosystem-preset=Tropical+jungle&ecosystem-density=0.4"),
        &presets,
    );
    assert!(!valid.fallback);
    assert_eq!(
        valid.choice,
        SceneChoice::Ecosystem {
            name: "Tropical jungle".to_owned(),
            width: None,
            depth: None,
            density: Some(0.4),
        }
    );
}

#[test]
fn app_state_falls_back_for_unknown_ecosystem_preset() {
    let Some(mut state) = state() else {
        return;
    };
    let params_before = state.params().clone();
    let materials_before = state.effective_materials();
    let query = ReviewQuery::parse("?ecosystem-preset=No+Such+Preset&theme=light");
    let applied = review_url::apply_scene_selection(&query, &mut state);
    assert!(applied.fallback, "unknown preset must fall back");
    assert!(!applied.ecosystem_loaded);
    assert_eq!(state.scene_mode(), SceneMode::SingleTree);
    assert_eq!(state.params(), &params_before, "the default scene stays");
    assert_eq!(state.effective_materials(), materials_before);
    let status = state.status_message();
    assert!(
        status.contains("Unknown ecosystem preset")
            && status.contains("No Such Preset")
            && status.contains("Showing the default scene"),
        "status bar: {status}"
    );
}

#[test]
fn app_state_falls_back_for_unknown_species_and_forest_species() {
    let Some(mut state) = state() else {
        return;
    };
    let params_before = state.params().clone();
    let query = ReviewQuery::parse("?species-library=no_such_species");
    let applied = review_url::apply_scene_selection(&query, &mut state);
    assert!(applied.fallback);
    assert_eq!(state.params(), &params_before);
    assert!(state.selected_library.is_none());
    let status = state.status_message();
    assert!(
        status.contains("Unknown species \"no_such_species\"")
            && status.contains("Showing the default scene"),
        "status bar: {status}"
    );

    let query = ReviewQuery::parse("?mode=forest&forest-species=oak,no_such_species");
    let applied = review_url::apply_scene_selection(&query, &mut state);
    assert!(applied.fallback);
    assert_eq!(state.scene_mode(), SceneMode::SingleTree);
    assert_eq!(state.params(), &params_before);
    let status = state.status_message();
    assert!(
        status.contains("Unknown forest species \"no_such_species\"")
            && status.contains("Showing the default scene"),
        "status bar: {status}"
    );
}

#[test]
fn app_state_loads_a_valid_species_and_a_small_ecosystem() {
    let Some(mut state) = state() else {
        return;
    };
    let query = ReviewQuery::parse("?species-library=monstera");
    let selection = check_scene(&query, &state.ecosystem_presets);
    assert!(!selection.fallback);
    let applied = review_url::apply_scene_selection(&query, &mut state);
    assert!(!applied.fallback, "{:?}", applied.notices);
    assert_eq!(state.selected_library.as_deref(), Some("monstera"));
    assert!(state.status_message().contains("Loaded species"));

    // A small valid ecosystem preset: 20 x 20 m at 0.25 plants per 100 m2
    // rounds up to the two-tree floor and builds a real forest.
    let query = ReviewQuery::parse(
        "?ecosystem-preset=Oak+woodland&ecosystem-width=20&ecosystem-depth=20&ecosystem-density=0.25",
    );
    let applied = review_url::apply_scene_selection(&query, &mut state);
    assert!(!applied.fallback, "{:?}", applied.notices);
    assert!(applied.ecosystem_loaded);
    assert_eq!(state.scene_mode(), SceneMode::Forest);
    let trees = state.forest_scene().map_or(0, |scene| scene.len());
    assert!(trees >= 2, "ecosystem built {trees} trees");
    assert!(trees <= REVIEW_MAX_TREES as usize);
    assert_eq!(state.ecosystem_preset_name, "Oak woodland");
    assert!(
        state.status_message().contains("Loaded ecosystem")
            && state.status_message().contains("Oak woodland"),
        "status bar: {}",
        state.status_message()
    );
}

#[test]
fn a_large_ecosystem_is_capped_for_review_urls() {
    let Some(mut state) = state() else {
        return;
    };
    let query = ReviewQuery::parse(
        "?ecosystem-preset=Oak+woodland&ecosystem-width=40&ecosystem-depth=40&ecosystem-density=1.0",
    );
    let applied = review_url::apply_scene_selection(&query, &mut state);
    assert!(!applied.fallback, "{:?}", applied.notices);
    assert!(
        applied
            .notices
            .iter()
            .any(|line| line.contains("caps the forest at")),
        "{:?}",
        applied.notices
    );
    let trees = state.forest_scene().map_or(0, |scene| scene.len());
    assert!(
        trees >= 1 && trees <= REVIEW_MAX_TREES as usize,
        "trees={trees} mode={:?} forest_count={} status={}",
        state.scene_mode(),
        state.forest_params().count,
        state.status_message()
    );
}
