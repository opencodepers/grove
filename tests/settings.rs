//! Settings checks: one JSON document with the same keys and defaults,
//! persistence across a restart, live token overrides, per-component resets
//! and the Settings screen drawn headless.

use eframe::egui;
use grove::app::{AppState, UiOptions};
use grove::gpu;
use grove::settings::{self, Settings};
use grove::theme::{self, ThemeMode};
use grove::ui;
use grove::ui::tokens::{self, ButtonStyle, Density, PanelHeaderStyle, TagStyle, ToggleStyle};

static GPU: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn gpu_guard() -> std::sync::MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[test]
fn the_settings_file_keeps_every_key_and_the_theme_contract() {
    let directory = tempfile::tempdir().expect("temporary folder");
    let path = directory.path().join("grove").join("settings.json");

    // The old theme-only contract still round trips through the same file.
    assert_eq!(theme::load_saved_mode(&path), None);
    theme::save_mode_to(&path, ThemeMode::Light).expect("save light");
    assert_eq!(theme::load_saved_mode(&path), Some(ThemeMode::Light));

    // A full document saves and loads unchanged, with every key present.
    let saved = Settings::demo();
    settings::save_to(&path, &saved).expect("save settings");
    let text = std::fs::read_to_string(&path).expect("read settings");
    for key in [
        "version",
        "theme",
        "density",
        "accent",
        "success",
        "warning",
        "danger",
        "info",
        "toolbar_gap",
        "toolbar_pad",
        "row_height",
        "control_height",
        "radius",
        "border_weight",
        "button_style",
        "toggle_style",
        "tag_style",
        "panel_header_style",
    ] {
        assert!(text.contains(&format!("\"{key}\"")), "missing key {key}");
    }
    assert_eq!(settings::load_from(&path), Some(saved.clone()));

    // Saving the theme again keeps the other settings.
    theme::save_mode_to(&path, ThemeMode::Dark).expect("save dark");
    let reloaded = settings::load_from(&path).expect("settings after theme save");
    assert_eq!(reloaded.mode(), ThemeMode::Dark);
    assert_eq!(reloaded.accent, saved.accent);

    // Bad files give None, so the caller falls back to defaults.
    std::fs::write(&path, "not json").expect("write bad settings");
    assert_eq!(theme::load_saved_mode(&path), None);
}

#[test]
fn settings_apply_live_and_survive_a_restart_and_reset() {
    let _gpu = gpu_guard();
    let Ok(render_state) = gpu::headless_render_state() else {
        return;
    };
    let directory = tempfile::tempdir().expect("temporary folder");
    let path = directory.path().join("grove").join("settings.json");
    let mut saved = Settings::demo();
    saved.set_mode(ThemeMode::Light);

    // First run: save the changed settings, load them and commit them.
    settings::save_to(&path, &saved).expect("save settings");
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    let mut state = AppState::new(render_state.clone(), UiOptions::showcase()).expect("app state");
    state.set_persist_settings(false);
    state.settings = settings::load_from(&path).expect("load settings");
    state.commit_settings(&ctx);

    // The real tokens carry every kind of change.
    assert_eq!(state.theme_mode(), ThemeMode::Light);
    assert_eq!(state.density(), Density::Dense);
    assert_eq!(
        state.current_theme().tokens.components.button_style,
        ButtonStyle::Outline
    );
    assert_eq!(
        state.current_theme().tokens.components.toggle_style,
        ToggleStyle::Switch
    );
    assert_eq!(
        state.current_theme().tokens.components.tag_style,
        TagStyle::Solid
    );
    assert_eq!(
        state.current_theme().tokens.components.panel_header_style,
        PanelHeaderStyle::Accent
    );
    assert!((state.current_theme().tokens.components.button.radius - 8.0).abs() < 0.01);
    assert!((state.current_theme().tokens.core.border.thin - 2.0).abs() < 0.01);
    let default = tokens::Theme::with(tokens::Mode::Light, Density::Dense, false);
    assert_ne!(
        state.current_theme().tokens.components.button.primary.fg,
        default.components.button.primary.fg
    );
    let default_theme = tokens::Theme::light().with_density(Density::Dense);
    assert_ne!(
        state.current_theme().tokens.components.badge.accent_bg,
        default_theme.components.badge.accent_bg
    );

    // Second run: a new app state reads the same file and gets the same look.
    let mut restarted = AppState::new(render_state, UiOptions::showcase()).expect("app state");
    restarted.set_persist_settings(false);
    restarted.settings = settings::load_from(&path).expect("reload settings");
    restarted.commit_settings(&ctx);
    assert_eq!(restarted.theme_mode(), ThemeMode::Light);
    assert_eq!(
        restarted.current_theme().tokens.components.button_style,
        ButtonStyle::Outline
    );
    assert_eq!(
        restarted.settings.accent,
        Some("#7C3AED".to_owned()),
        "the changed accent survives a restart"
    );

    // Reset one component, then everything: defaults come back.
    restarted.settings.button_style = ButtonStyle::Solid;
    restarted.settings.radius = None;
    restarted.commit_settings(&ctx);
    assert_eq!(
        restarted.current_theme().tokens.components.button_style,
        ButtonStyle::Solid
    );
    assert!(
        (restarted.current_theme().tokens.components.button.radius
            - default.components.button.radius)
            .abs()
            < 0.01
    );
    // The other changed settings are still in place.
    assert_eq!(
        restarted.current_theme().tokens.components.toggle_style,
        ToggleStyle::Switch
    );

    restarted.settings.reset_all();
    restarted.commit_settings(&ctx);
    assert_eq!(restarted.settings, Settings::default());
    assert_eq!(restarted.theme_mode(), ThemeMode::Dark);
    assert_eq!(
        restarted.current_theme().tokens.components.button_style,
        ButtonStyle::Solid
    );
    assert_eq!(
        restarted.current_theme().tokens.components.toggle_style,
        ToggleStyle::Checkbox
    );
    assert_eq!(
        restarted.current_theme().tokens.components.tag_style,
        TagStyle::Soft
    );
    assert_eq!(
        restarted
            .current_theme()
            .tokens
            .components
            .panel_header_style,
        PanelHeaderStyle::Flat
    );
    assert_eq!(
        restarted.current_theme().tokens.components.badge.accent_bg,
        tokens::Theme::dark().components.badge.accent_bg
    );
}

#[test]
fn the_settings_store_writes_the_platform_file_and_reloads_it() {
    let directory = tempfile::tempdir().expect("temporary folder");
    // SAFETY: this test is the only one in this binary that touches the
    // variable, and cargo runs the test binaries one at a time.
    unsafe {
        std::env::set_var("GROVE_SETTINGS_DIR", directory.path());
    }
    let _ = settings::save(&Settings::default());
    let mut changed = Settings::demo();
    changed.set_density(Density::Comfortable);
    settings::save(&changed).expect("save to the settings dir");
    let file = directory.path().join("settings.json");
    assert!(file.exists(), "the file must live in GROVE_SETTINGS_DIR");
    assert_eq!(settings::load(), changed);
    assert!(settings::storage_label().contains(&file.display().to_string()));
    unsafe {
        std::env::remove_var("GROVE_SETTINGS_DIR");
    }
}

#[test]
fn settings_screen_draws_in_both_themes_without_errors() {
    let _gpu = gpu_guard();
    let Ok(render_state) = gpu::headless_render_state() else {
        return;
    };
    for (mode, density) in [
        (ThemeMode::Dark, Density::Dense),
        (ThemeMode::Light, Density::Comfortable),
    ] {
        let ctx = egui::Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, &tokens_theme(mode));
        let mut state =
            AppState::new(render_state.clone(), UiOptions::showcase()).expect("app state");
        state.set_persist_settings(false);
        state.settings_open = true;
        let mut changed = Settings::demo();
        changed.set_mode(mode);
        changed.set_density(density);
        state.settings = changed;
        state.commit_settings(&ctx);
        let raw_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440.0, 900.0),
            )),
            ..Default::default()
        };
        let mut frames = 0;
        for _ in 0..3 {
            let mut output = ctx.run_pass(raw_input.clone(), |ctx| {
                ctx.root_ui(|ui| ui::build(ui, &mut state))
            });
            assert!(
                !output.shapes.is_empty(),
                "the Settings screen drew nothing"
            );
            frames += 1;
            output.textures_delta.clear();
        }
        assert_eq!(frames, 3);
        assert_eq!(state.theme_mode(), mode);
        assert_eq!(state.density(), density);
    }
}

fn tokens_theme(mode: ThemeMode) -> theme::Theme {
    let token_theme = tokens::Theme::with(mode.to_tokens(), Density::Dense, false);
    theme::Theme::from_tokens(token_theme, mode)
}
