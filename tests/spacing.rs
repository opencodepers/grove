//! Layout checks for the Settings screen and the Workbench.
//!
//! The Settings screen must fit without scrolling at dense 1280x800 and
//! comfortable 1440x900, at 100 % and 125 % type, for every category; nothing
//! may paint outside the frame; a click on a section header collapses it; and
//! the search filters the sidebar categories and the rows.

use eframe::egui;
use grove::app::{AppState, UiOptions};
use grove::gpu;
use grove::settings::Settings;
use grove::theme;
use grove::ui;
use grove::ui::settings_screen::{self, SettingsCategory};
use grove::ui::tokens::Density;
use grove::ui::workbench;

static GPU: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn gpu_guard() -> std::sync::MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// No shape may paint outside the logical frame (plus a hairline of slack).
fn check_inside_frame(output: &egui::FullOutput, logical: egui::Vec2) -> Result<(), String> {
    for clipped in &output.shapes {
        let r = clipped.clip_rect;
        if !r.is_positive() {
            // An empty clip paints nothing, wherever it sits.
            continue;
        }
        if r.min.x < -1.0
            || r.min.y < -1.0
            || r.max.x > logical.x + 1.0
            || r.max.y > logical.y + 1.0
        {
            let shape: String = format!("{:?}", clipped.shape).chars().take(240).collect();
            return Err(format!(
                "a shape paints outside the {}x{} frame: {r:?} :: {shape}",
                logical.x, logical.y
            ));
        }
    }
    Ok(())
}

fn raw_input(logical: egui::Vec2) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, logical)),
        ..Default::default()
    }
}

fn run_frames(
    ctx: &egui::Context,
    state: &mut AppState,
    logical: egui::Vec2,
    frames: usize,
) -> Result<(), String> {
    for _ in 0..frames {
        let mut output = ctx.run_pass(raw_input(logical), |ctx| {
            ctx.root_ui(|ui| ui::build(ui, state))
        });
        output.textures_delta.clear();
        check_inside_frame(&output, logical)?;
    }
    Ok(())
}

fn click(
    ctx: &egui::Context,
    state: &mut AppState,
    logical: egui::Vec2,
    pos: egui::Pos2,
) -> Result<(), String> {
    let mut input = raw_input(logical);
    input.events = vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        },
    ];
    let mut output = ctx.run_pass(input, |ctx| ctx.root_ui(|ui| ui::build(ui, state)));
    output.textures_delta.clear();
    check_inside_frame(&output, logical)?;
    let mut input = raw_input(logical);
    input.events = vec![
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::default(),
        },
        egui::Event::PointerGone,
    ];
    let mut output = ctx.run_pass(input, |ctx| ctx.root_ui(|ui| ui::build(ui, state)));
    output.textures_delta.clear();
    check_inside_frame(&output, logical)?;
    // One quiet frame settles hover and focus.
    run_frames(ctx, state, logical, 1)
}

fn configure_settings(state: &mut AppState, ctx: &egui::Context, density: Density, zoom: f32) {
    theme::install_fonts(ctx);
    state.set_persist_settings(false);
    state.settings_open = true;
    let mut settings = Settings::default();
    settings.set_density(density);
    state.settings = settings;
    state.commit_settings(ctx);
    if (zoom - 1.0).abs() > f32::EPSILON {
        ctx.set_zoom_factor(zoom);
    }
}

#[test]
fn settings_screen_fits_without_scrolling_at_both_sizes_and_densities() {
    let _gpu = gpu_guard();
    let Ok(render_state) = gpu::headless_render_state() else {
        return;
    };
    for (width, height, density) in [
        (1280.0f32, 800.0f32, Density::Dense),
        (1440.0, 900.0, Density::Comfortable),
    ] {
        for zoom in [1.0f32, 1.25] {
            let logical = egui::vec2(width / zoom, height / zoom);
            for category in SettingsCategory::ALL {
                let ctx = egui::Context::default();
                let mut state =
                    AppState::new(render_state.clone(), UiOptions::showcase()).expect("app state");
                configure_settings(&mut state, &ctx, density, zoom);
                state.settings_category = category;
                run_frames(&ctx, &mut state, logical, 3).unwrap_or_else(|error| {
                    panic!(
                        "Settings {category:?} at {width}x{height} {density:?} at {:.0}%: {error}",
                        zoom * 100.0
                    )
                });
                let scrolls = ctx.data(|d| d.get_temp::<bool>(settings_screen::scrolls_id()));
                assert_eq!(
                    scrolls,
                    Some(false),
                    "the Settings right pane scrolls at {width}x{height} {density:?} in {category:?} at {:.0}%",
                    zoom * 100.0
                );
            }
        }
    }
}

#[test]
fn search_filters_the_sidebar_categories_and_the_rows() {
    assert_eq!(
        settings_screen::visible_categories(""),
        SettingsCategory::ALL
    );
    assert_eq!(
        settings_screen::visible_categories("appearance"),
        vec![SettingsCategory::Appearance]
    );
    assert_eq!(
        settings_screen::visible_categories("theme"),
        vec![SettingsCategory::Appearance]
    );
    assert_eq!(
        settings_screen::visible_categories("radius"),
        vec![SettingsCategory::Shape]
    );
    assert_eq!(
        settings_screen::visible_categories("height"),
        vec![SettingsCategory::Spacing]
    );
    assert_eq!(
        settings_screen::visible_categories("button"),
        vec![
            SettingsCategory::Colour,
            SettingsCategory::Spacing,
            SettingsCategory::Components
        ]
    );
    assert_eq!(
        settings_screen::visible_categories("components"),
        vec![SettingsCategory::Components]
    );
    assert!(settings_screen::visible_categories("zzzz").is_empty());

    assert_eq!(
        settings_screen::visible_rows(SettingsCategory::Spacing, "height"),
        vec![2, 3]
    );
    assert_eq!(
        settings_screen::visible_rows(SettingsCategory::Colour, "accent"),
        vec![0]
    );
    assert_eq!(
        settings_screen::visible_rows(SettingsCategory::Shape, "shape"),
        vec![0, 1]
    );
    assert_eq!(
        settings_screen::visible_rows(SettingsCategory::Shape, "radius"),
        vec![0]
    );
}

#[test]
fn clicking_a_settings_category_header_collapses_and_opens_it() {
    let _gpu = gpu_guard();
    let Ok(render_state) = gpu::headless_render_state() else {
        return;
    };
    let ctx = egui::Context::default();
    let mut state = AppState::new(render_state.clone(), UiOptions::showcase()).expect("app state");
    configure_settings(&mut state, &ctx, Density::Dense, 1.0);
    let logical = egui::vec2(1280.0, 800.0);
    run_frames(&ctx, &mut state, logical, 2).expect("first frames");
    let theme = state.current_theme().tokens;
    let scale = theme.density_scale();
    let header_h = scale.control_h + 2.0 * theme.components.toolbar.gap;
    let search_h = theme.components.input.height;
    let sec_h = (16.0f32 + 2.0 * scale.pad_y).max(scale.section_h);
    let pad = theme.components.toolbar.pad;
    let gap = theme.components.toolbar.gap;
    let y = header_h + pad + search_h + gap + gap + sec_h * 0.5;
    // The right pane spans the width beside the sidebar.
    click(&ctx, &mut state, logical, egui::pos2(800.0, y)).expect("collapse click");
    assert!(
        state.settings_collapsed[0],
        "clicking the Appearance section header must collapse it"
    );
    click(&ctx, &mut state, logical, egui::pos2(800.0, y)).expect("open click");
    assert!(
        !state.settings_collapsed[0],
        "clicking the collapsed section header again must open it"
    );
}

#[test]
fn workbench_groups_stay_inside_the_frame_and_collapse() {
    let _gpu = gpu_guard();
    let Ok(render_state) = gpu::headless_render_state() else {
        return;
    };
    for (width, height, density) in [
        (1280.0f32, 800.0f32, Density::Dense),
        (1440.0, 900.0, Density::Comfortable),
    ] {
        for zoom in [1.0f32, 1.25] {
            let logical = egui::vec2(width / zoom, height / zoom);
            let ctx = egui::Context::default();
            let mut state =
                AppState::new(render_state.clone(), UiOptions::showcase()).expect("app state");
            configure_settings(&mut state, &ctx, density, zoom);
            state.settings_open = false;
            state.workbench_open = true;
            run_frames(&ctx, &mut state, logical, 2).unwrap_or_else(|error| {
                panic!(
                    "Workbench at {width}x{height} {density:?} at {:.0}%: {error}",
                    zoom * 100.0
                )
            });
            let collapsed = ctx.data(|d| d.get_temp::<u32>(workbench::collapsed_id()));
            assert_eq!(collapsed.unwrap_or(0), 0, "every group starts open");
            if (zoom - 1.0).abs() < f32::EPSILON {
                // Click the first group header: it collapses, then opens again.
                let theme = state.current_theme().tokens;
                let scale = theme.density_scale();
                let tb = theme.components.toolbar;
                let header_h = scale.control_h + 2.0 * tb.gap;
                let sec_h = (16.0f32 + 2.0 * scale.pad_y).max(scale.section_h);
                let y = header_h + tb.pad + sec_h * 0.5;
                click(&ctx, &mut state, logical, egui::pos2(400.0, y))
                    .expect("workbench collapse click");
                let collapsed = ctx
                    .data(|d| d.get_temp::<u32>(workbench::collapsed_id()))
                    .unwrap_or(0);
                assert_eq!(collapsed & 1, 1, "the Surfaces group collapses on click");
                click(&ctx, &mut state, logical, egui::pos2(400.0, y))
                    .expect("workbench open click");
                let collapsed = ctx
                    .data(|d| d.get_temp::<u32>(workbench::collapsed_id()))
                    .unwrap_or(0);
                assert_eq!(collapsed & 1, 0, "the Surfaces group opens again");
            }
        }
    }
}
