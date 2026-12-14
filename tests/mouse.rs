//! Headless mouse and keyboard tests.
//!
//! `egui_kittest` builds the real interface with AccessKit, so a click is a real
//! pointer event, a drag is a real drag and Tab is a real key. No window opens.
//! A machine without a GPU adapter skips these tests, like the other ones.

use eframe::egui;
use egui_kittest::Harness;
#[allow(unused_imports)]
use egui_kittest::kittest::NodeT as _;
use egui_kittest::kittest::Queryable;
use grove::app::{AppState, UiOptions};
use grove::gpu;
use grove::presets;
use grove::theme::{self, Theme, ThemeMode};
use grove::ui;

/// The window size the shell is designed for.
const WIDTH: f32 = 1280.0;
const HEIGHT: f32 = 720.0;

fn harness() -> Option<Harness<'static, AppState>> {
    let render_state = gpu::headless_render_state().ok()?;
    let state = AppState::new(
        render_state,
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 3,
            theme: ThemeMode::Light,
            leaf_texture: Some("assets/textures/leaf.png".to_owned()),
            file_path: "grove_test_scene.json".to_owned(),
            // Wind on would ask for a repaint every frame, so `run` would never
            // settle.
            wind_strength: 0.0,
        },
    )
    .ok()?;
    let mut harness = Harness::builder()
        // A glyph only Windows' emoji font draws would stop every test here.
        .allow_missing_glyphs()
        .with_size(egui::vec2(WIDTH, HEIGHT))
        // The sliders and the seed field draw their name beside them instead of
        // telling AccessKit, so kittest's name check does not apply here.
        .with_accessibility_check(false)
        .with_context_setup(|ctx| {
            let theme = Theme::for_mode(ThemeMode::Light);
            theme::install_fonts(ctx);
            theme::apply(ctx, &theme);
        })
        .build_ui_state(|ui, state| ui::build(ui, state), state);
    harness.run();
    Some(harness)
}

/// The slider in the same row as `label`, to the left of its text.
fn slider_in_row(harness: &Harness<'_, AppState>, label: &str) -> egui::Rect {
    let row = harness.root().get_by_label(label).rect();
    harness
        .root()
        .get_all_by_role(egui::Role::Slider)
        .map(|node| node.rect())
        .find(|rect| (rect.center().y - row.center().y).abs() < 8.0 && rect.right() <= row.left())
        .unwrap_or_else(|| panic!("no slider in the {label} row"))
}

#[test]
fn the_export_button_and_the_window_menu_stay_on_screen() {
    let Some(harness) = harness() else {
        return;
    };
    for label in ["Export…", "Window"] {
        let rect = harness.root().get_by_label(label).rect();
        assert!(
            rect.top() >= 0.0 && rect.bottom() <= HEIGHT,
            "{label} is not on screen at {WIDTH}x{HEIGHT}: {rect:?}"
        );
    }
}

#[test]
fn clicking_the_theme_switch_changes_the_theme() {
    let Some(mut harness) = harness() else {
        return;
    };
    assert_eq!(harness.state().theme_mode(), ThemeMode::Light);
    harness.root().get_by_label("Window").click();
    harness.run();
    harness.root().get_by_label("Dark theme").click();
    harness.run();
    assert_eq!(harness.state().theme_mode(), ThemeMode::Dark);
    harness.root().get_by_label("Window").click();
    harness.run();
    harness.root().get_by_label("Light theme").click();
    harness.run();
    assert_eq!(harness.state().theme_mode(), ThemeMode::Light);
}

#[test]
fn clicking_a_preset_selects_it() {
    let Some(mut harness) = harness() else {
        return;
    };
    assert_eq!(harness.state().selected_preset(), Some("oak"));
    harness.root().get_by_label("Global properties…").click();
    harness.run();
    for id in ["pine", "birch"] {
        let preset = presets::find_builtin(id).expect("built-in preset");
        harness.root().get_by_label(preset.name).click();
        harness.run();
        assert_eq!(
            harness.state().selected_preset(),
            Some(id),
            "{id} is not selected after a click"
        );
        // A preset now carries its zones too: the trunk, a zone per branch
        // level and the leaves.
        let mut expected = preset.params.clone();
        expected.seed_zones();
        assert_eq!(
            harness.state().params(),
            &expected,
            "{id} did not load its values"
        );
    }
}

#[test]
fn dragging_a_slider_moves_the_value_and_keeps_its_label() {
    let Some(mut harness) = harness() else {
        return;
    };
    let before = harness.state().wind_strength();
    let before_label = harness.root().get_by_label("Wind strength").rect();
    let slider = slider_in_row(&harness, "Wind strength");
    let start = egui::pos2(slider.left() + slider.width() * 0.3, slider.center().y);
    let end = egui::pos2(slider.right(), slider.center().y);

    harness.hover_at(start);
    harness.drag_at(start);
    harness.run_steps(2);
    harness.hover_at(end);
    harness.run_steps(2);
    harness.drop_at(end);
    harness.run_steps(2);

    let after = harness.state().wind_strength();
    assert!(
        after > before + 0.3,
        "the drag did not move the value: {before} -> {after}"
    );
    let after_label = harness.root().get_by_label("Wind strength").rect();
    assert_eq!(
        before_label.left(),
        after_label.left(),
        "the label shifted when the value changed"
    );
}

#[test]
fn tab_reaches_a_button_and_enter_presses_it() {
    let Some(mut harness) = harness() else {
        return;
    };
    let framed = harness.state().camera().yaw;

    // Orbit the viewport with the mouse, so the camera leaves its framed pose.
    // A live drag asks for a repaint every frame, so step instead of run.
    harness.drag_at(egui::pos2(640.0, 400.0));
    harness.run_steps(2);
    harness.hover_at(egui::pos2(700.0, 420.0));
    harness.run_steps(2);
    harness.drop_at(egui::pos2(700.0, 420.0));
    harness.run();
    assert_ne!(
        harness.state().camera().yaw,
        framed,
        "the orbit drag did not move the camera"
    );

    // Start the walk at the File menu, so the test does not depend on where
    // the last click left the focus.
    harness.root().get_by_label("File").focus();
    harness.run();
    let mut reached = false;
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..60 {
        harness.key_press(egui::Key::Tab);
        harness.run();
        seen.insert(format!("{:?}", harness.ctx.memory(|m| m.focused())));
        if harness.root().get_by_label("Wind").is_focused() {
            reached = true;
            break;
        }
    }
    if !reached {
        panic!(
            "Tab never focused the Wind toggle; {} distinct stops: {:?}",
            seen.len(),
            seen.iter().take(10).collect::<Vec<_>>()
        );
    }

    let before = harness.state().wind_on();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert_eq!(
        harness.state().wind_on(),
        !before,
        "Enter did not press the focused toggle"
    );
}
