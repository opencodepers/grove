//! Spacing polish checks: the workbench fits at 1440x900 in comfortable
//! density without scrolling, at both sizes and in both densities.

use eframe::egui;
use grove::app::{AppState, UiOptions};
use grove::gpu;
use grove::theme::{self, Theme, ThemeMode};
use grove::ui;
use grove::ui::tokens::Density;
use grove::ui::workbench;

static GPU: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn gpu_guard() -> std::sync::MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[test]
fn workbench_fits_without_scrolling_at_both_sizes_and_densities() {
    let _gpu = gpu_guard();
    let Ok(render_state) = gpu::headless_render_state() else {
        return;
    };
    for (width, height) in [(1440.0f32, 900.0f32), (1280.0, 800.0)] {
        for density in Density::ALL {
            let ctx = egui::Context::default();
            let theme = Theme::for_mode(ThemeMode::Dark);
            theme::install_fonts(&ctx);
            theme::apply(&ctx, &theme);
            let mut state =
                AppState::new(render_state.clone(), UiOptions::showcase()).expect("app state");
            state.workbench_open = true;
            state.set_density(density);
            let raw_input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, height),
                )),
                ..Default::default()
            };
            let mut scrolls = None;
            for _ in 0..3 {
                let mut output = ctx.run_pass(raw_input.clone(), |ctx| {
                    ctx.root_ui(|ui| ui::build(ui, &mut state))
                });
                output.textures_delta.clear();
                scrolls = ctx.data(|d| d.get_temp::<bool>(workbench::scrolls_id()));
            }
            assert_eq!(
                scrolls,
                Some(false),
                "the workbench scrolls at {width}x{height} in {density:?}"
            );
        }
    }
}
