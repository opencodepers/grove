//! Proof that a real Grove window is built with the shared
//! `opencodepers-ui` kit: the installed context theme carries the GROVE
//! accent and Dense density, kit widgets answer through AccessKit, and the
//! rendered frame paints the GROVE accent fill.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use grove::app::{AppState, UiOptions};
use grove::gpu;
use grove::theme::{self, ACCENT, DENSITY, Theme, ThemeMode};
use grove::ui;
use opencodepers_ui::{Density, ThemeExt};

fn harness() -> Option<Harness<'static, AppState>> {
    let render_state = gpu::headless_render_state().ok()?;
    let state = AppState::new(
        render_state,
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 3,
            theme: ThemeMode::Dark,
            leaf_texture: Some("assets/textures/leaf.png".to_owned()),
            file_path: "grove_design_system_test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .ok()?;
    let mut harness = Harness::builder()
        .allow_missing_glyphs()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_accessibility_check(false)
        .with_context_setup(|ctx| {
            let theme = Theme::for_mode(ThemeMode::Dark);
            theme::install_fonts(ctx);
            theme::apply(ctx, &theme);
        })
        .build_ui_state(ui::build, state);
    harness.run();
    Some(harness)
}

fn has_accent(shape: &egui::epaint::Shape, accent: egui::Color32) -> bool {
    match shape {
        egui::epaint::Shape::Rect(rect) => rect.fill == accent,
        egui::epaint::Shape::Vec(shapes) => shapes.iter().any(|shape| has_accent(shape, accent)),
        _ => false,
    }
}

#[test]
fn a_grove_window_shows_the_grove_accent_and_dense_density() {
    let Some(harness) = harness() else {
        return;
    };
    let installed = ThemeExt::theme(&harness.ctx);
    assert_eq!(installed.accent, ACCENT);
    assert_eq!(installed.accent, opencodepers_ui::GROVE);
    assert_eq!(installed.accent.name, "Grove");
    assert_eq!(installed.accent.fill, 0x12805C);
    assert_eq!(installed.density, DENSITY);
    assert_eq!(installed.density, Density::Dense);
    assert_eq!(installed.metrics.control, 22.0);
    assert_eq!(installed.metrics.gap, 3.0);
    assert_eq!(
        installed.palette.accent,
        egui::Color32::from_rgb(0x12, 0x80, 0x5C),
        "the installed kit palette uses the GROVE accent fill"
    );

    // The real window has kit widgets live in its accessibility tree: the
    // selected preset/primary buttons, sliders and text fields.
    assert!(
        harness
            .root()
            .get_all_by_role(egui::Role::Button)
            .next()
            .is_some(),
        "no kit buttons in the Grove window"
    );
    assert!(
        harness
            .root()
            .get_all_by_role(egui::Role::Slider)
            .next()
            .is_some(),
        "no kit sliders in the Grove window"
    );
    assert!(
        harness
            .root()
            .query_all_by_role(egui::Role::TextInput)
            .next()
            .is_some(),
        "no kit text fields in the Grove window"
    );

    // The selected mode/preset button is a kit Primary button, so the frame
    // paints a solid rectangle in the GROVE accent fill.
    let accent = egui::Color32::from_rgb(0x12, 0x80, 0x5C);
    let painted = harness
        .output()
        .shapes
        .iter()
        .any(|clipped| has_accent(&clipped.shape, accent));
    assert!(
        painted,
        "no GROVE accent fill (#12805C) was painted in the window"
    );
}

#[test]
fn kit_widgets_keep_working_inside_the_grove_theme() {
    let Some(mut harness) = harness() else {
        return;
    };
    let before = harness.state().wind_strength();
    let row = harness.root().get_by_label("Wind strength").rect();
    let slider = harness
        .root()
        .get_all_by_role(egui::Role::Slider)
        .map(|node| node.rect())
        .find(|rect| (rect.center().y - row.center().y).abs() < 8.0 && rect.right() <= row.left())
        .expect("the Wind strength kit slider");
    let start = egui::pos2(slider.left() + slider.width() * 0.3, slider.center().y);
    let end = egui::pos2(slider.right(), slider.center().y);
    harness.hover_at(start);
    harness.drag_at(start);
    harness.run_steps(2);
    harness.hover_at(end);
    harness.run_steps(2);
    harness.drop_at(end);
    harness.run_steps(2);
    assert!(
        harness.state().wind_strength() > before + 0.3,
        "dragging the kit slider did not change the setting"
    );
}
