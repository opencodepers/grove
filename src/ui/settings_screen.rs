//! The Settings screen: the Workbench opened as a real settings page.
//!
//! Every control edits [`crate::settings::Settings`] and calls
//! [`AppState::commit_settings`], so the change reaches the token layer and
//! every real widget at once and is saved to the desktop file or browser
//! localStorage. Each row has its own Reset, the header has Reset to defaults
//! and a Workbench button opens the specimen gallery below the same controls.

use crate::app::AppState;
use crate::settings::{self, Settings};
use crate::theme::{self, ThemeMode};
use crate::ui::kit::{self, ButtonKind, Segment, Tone};
use crate::ui::tokens::{self, ButtonStyle, Density, PanelHeaderStyle, TagStyle, ToggleStyle};
use crate::ui::workbench;
use eframe::egui;
use egui::{Align, Color32, Layout, Rect, RichText, Ui, pos2, vec2};

fn key(name: &str) -> egui::Id {
    egui::Id::unique(("grove_settings", name))
}

/// The id under which the screen stores whether its body scrolled.
pub fn scrolls_id() -> egui::Id {
    key("scrolls")
}

/// Draw the Settings screen into `ui`.
pub fn draw(state: &mut AppState, ui: &mut Ui) {
    let t = tokens::tokens(ui);
    let full = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(full, 0.0, t.semantic.surface.canvas);
    let tb = t.components.toolbar;
    let scale = t.density_scale();
    let pane = full.shrink(tb.pad);

    // Header: one control row. The subtitle names where changes are stored.
    let header_rect = Rect::from_min_size(pane.min, vec2(pane.width(), scale.control_h));
    let mut header = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(header_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    header.spacing_mut().item_spacing.x = tb.gap;
    header.label(
        RichText::new("Settings")
            .font(theme::heading())
            .color(t.semantic.ink.primary),
    );
    header.label(
        RichText::new(format!(
            "Live component settings \u{00b7} {}",
            settings::storage_label()
        ))
        .font(theme::caption())
        .color(t.semantic.ink.secondary),
    );
    header.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = tb.gap;
        if kit::button(ui, "Back to Grove", ButtonKind::Primary).clicked() {
            state.settings_open = false;
        }
        if kit::button(ui, "Workbench", ButtonKind::Secondary)
            .on_hover_text("Open the specimen gallery of every primitive.")
            .clicked()
        {
            state.settings_open = false;
            state.workbench_open = true;
        }
        if kit::button(ui, "Reset to defaults", ButtonKind::Secondary)
            .on_hover_text("Reset every setting to its default.")
            .clicked()
        {
            state.settings.reset_all();
            state.commit_settings(ui.ctx());
        }
    });
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.settings_open = false;
    }

    let rule = Rect::from_min_size(
        pos2(pane.left(), header_rect.bottom() + tb.gap),
        vec2(pane.width(), t.core.border.thin),
    );
    ui.painter()
        .rect_filled(rule, 0.0, t.semantic.border.subtle);
    let body = Rect::from_min_max(pos2(pane.left(), rule.bottom() + tb.gap), pane.max);
    let mut body_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body)
            .layout(Layout::top_down(Align::Min)),
    );
    let output = egui::ScrollArea::vertical()
        .id_salt("grove_settings_scroll")
        .auto_shrink([false, false])
        .show_viewport(&mut body_ui, |ui, viewport| {
            ui.spacing_mut().item_spacing = vec2(tb.gap, tb.gap);
            ui.set_width(viewport.width());
            settings_band(ui, state);
            ui.add_space(tb.gap);
            workbench::gallery_inline(state, ui);
        });
    let scrolls = output.content_size.y > output.inner_rect.height() + 0.5;
    ui.data_mut(|d| d.insert_temp(scrolls_id(), scrolls));
}

// ---- settings band ---------------------------------------------------------

fn caption(ui: &mut Ui, text: &str, t: &tokens::Theme) {
    ui.label(
        RichText::new(text)
            .font(theme::micro())
            .color(t.semantic.ink.muted),
    );
}

/// One settings row: label, control, and a Reset button that is enabled only
/// when the setting is away from its default.
fn row(
    ui: &mut Ui,
    state: &mut AppState,
    label: &str,
    changed: bool,
    reset: impl FnOnce(&mut Settings),
    control: impl FnOnce(&mut Ui, &mut AppState, &tokens::Theme),
) {
    let t = tokens::tokens(ui);
    let tb = t.components.toolbar;
    let scale = t.density_scale();
    let full_w = ui.available_width();
    let reset_w = 44.0;
    let label_w = (full_w * 0.28).clamp(48.0, 84.0);
    let ctrl_w = (full_w - label_w - reset_w - 2.0 * tb.gap).max(40.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tb.gap;
        ui.allocate_ui_with_layout(
            vec2(label_w, scale.control_h),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(
                    RichText::new(label)
                        .font(theme::body())
                        .color(t.semantic.ink.secondary),
                );
            },
        );
        ui.allocate_ui_with_layout(
            vec2(ctrl_w, scale.control_h),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(ctrl_w);
                control(ui, state, &t);
            },
        );
        if kit::button_with(
            ui,
            "Reset",
            ButtonKind::Ghost,
            Some(reset_w),
            changed,
            "This setting is at its default.",
        )
        .clicked()
        {
            reset(&mut state.settings);
            state.commit_settings(ui.ctx());
        }
    });
}

fn theme_row(ui: &mut Ui, state: &mut AppState) {
    row(
        ui,
        state,
        "Theme",
        state.settings.theme != "dark",
        |s| s.set_mode(ThemeMode::Dark),
        |ui, state, _t| {
            // Segment 0 is Light and segment 1 is Dark.
            let mut selected = usize::from(state.settings.mode() == ThemeMode::Dark);
            let segments = [Segment::new("Light"), Segment::new("Dark")];
            if kit::segmented(ui, &mut selected, &segments, None).changed() {
                state.settings.set_mode(if selected == 0 {
                    ThemeMode::Light
                } else {
                    ThemeMode::Dark
                });
                state.commit_settings(ui.ctx());
            }
        },
    );
}

fn density_row(ui: &mut Ui, state: &mut AppState) {
    row(
        ui,
        state,
        "Density",
        state.settings.density() != Density::Dense,
        |s| s.set_density(Density::Dense),
        |ui, state, _t| {
            let mut selected = usize::from(state.settings.density() == Density::Comfortable);
            let segments = [Segment::new("Dense"), Segment::new("Comfortable")];
            if kit::segmented(ui, &mut selected, &segments, None).changed() {
                state.settings.set_density(if selected == 1 {
                    Density::Comfortable
                } else {
                    Density::Dense
                });
                state.commit_settings(ui.ctx());
            }
        },
    );
}

/// Each colour row: a real colour field, the stored hex value, and Reset.
fn colour_row(ui: &mut Ui, state: &mut AppState, label: &str, colour_key: &'static str) {
    let changed = state.settings.colour_slot(colour_key).is_some();
    row(
        ui,
        state,
        label,
        changed,
        move |s| *s.colour_slot(colour_key) = None,
        move |ui, state, t| {
            let current = state
                .settings
                .colour_slot(colour_key)
                .as_deref()
                .and_then(settings::parse_hex)
                .unwrap_or_else(|| default_status_colour(colour_key, t));
            let mut rgb = settings::colour_to_unit(current);
            let response = kit::color_field(ui, &mut rgb, label, true, 44.0);
            if response.changed() {
                let colour = settings::colour_from_unit(rgb);
                *state.settings.colour_slot(colour_key) = Some(settings::hex(colour));
                state.commit_settings(ui.ctx());
            }
            ui.label(
                RichText::new(settings::hex(current))
                    .font(theme::micro())
                    .color(t.semantic.ink.muted),
            );
        },
    );
}

fn default_status_colour(colour_key: &str, t: &tokens::Theme) -> Color32 {
    match colour_key {
        "accent" => t.semantic.status.accent.fill,
        "success" => t.semantic.status.success.fill,
        "warning" => t.semantic.status.warning.fill,
        "danger" => t.semantic.status.danger.fill,
        _ => t.semantic.status.info.fill,
    }
}

fn spacing_row(
    ui: &mut Ui,
    state: &mut AppState,
    label: &str,
    spacing_key: &'static str,
    range: std::ops::RangeInclusive<f32>,
    integer: bool,
) {
    let stored = *state.settings.spacing_slot(spacing_key);
    let lo = *range.start();
    let hi = *range.end();
    row(
        ui,
        state,
        label,
        stored.is_some(),
        move |s| *s.spacing_slot(spacing_key) = None,
        move |ui, state, t| {
            let base = tokens::Theme::with(
                state.settings.mode().to_tokens(),
                state.settings.density(),
                false,
            );
            let scale = base.density_scale();
            let default_v = match spacing_key {
                "toolbar_gap" => scale.gap,
                "toolbar_pad" => scale.panel_pad,
                "row_height" => scale.row_h,
                _ => scale.control_h,
            };
            let value = stored.unwrap_or(default_v);
            let mut edited = value;
            let width = (ui.available_width() - 36.0).max(60.0);
            let response = kit::slider_inline(ui, &mut edited, range, width);
            if response.changed() {
                let snapped = if integer {
                    edited.round()
                } else {
                    (edited * 2.0).round() / 2.0
                };
                *state.settings.spacing_slot(spacing_key) = Some(snapped.clamp(lo, hi));
                state.commit_settings(ui.ctx());
            }
            ui.label(
                RichText::new(format!("{:.0}", value))
                    .font(theme::micro())
                    .color(t.semantic.ink.muted),
            );
        },
    );
}

fn radius_row(ui: &mut Ui, state: &mut AppState) {
    let stored = state.settings.radius;
    row(
        ui,
        state,
        "Radius",
        stored.is_some(),
        |s| s.radius = None,
        move |ui, state, t| {
            let mut value = stored.unwrap_or(4) as f32;
            let width = (ui.available_width() - 36.0).max(60.0);
            if kit::slider_inline(ui, &mut value, 0.0..=16.0, width).changed() {
                state.settings.radius = Some(value.round().clamp(0.0, 16.0) as u8);
                state.commit_settings(ui.ctx());
            }
            ui.label(
                RichText::new(format!("{:.0} px", stored.unwrap_or(4)))
                    .font(theme::micro())
                    .color(t.semantic.ink.muted),
            );
        },
    );
}

fn border_row(ui: &mut Ui, state: &mut AppState) {
    let stored = state.settings.border_weight;
    row(
        ui,
        state,
        "Border weight",
        stored.is_some(),
        |s| s.border_weight = None,
        move |ui, state, t| {
            let mut value = stored.unwrap_or(1.0);
            let width = (ui.available_width() - 36.0).max(60.0);
            if kit::slider_inline(ui, &mut value, 0.5..=4.0, width).changed() {
                let snapped = ((value * 2.0).round() / 2.0).clamp(0.5, 4.0);
                state.settings.border_weight = Some(snapped);
                state.commit_settings(ui.ctx());
            }
            ui.label(
                RichText::new(format!("{:.1} px", stored.unwrap_or(1.0)))
                    .font(theme::micro())
                    .color(t.semantic.ink.muted),
            );
        },
    );
}

/// A component variant cell: title and Reset on one line, the segmented
/// control and a live specimen of the same real component beside it.
fn component_cell(
    ui: &mut Ui,
    state: &mut AppState,
    title: &str,
    changed: bool,
    reset: impl FnOnce(&mut Settings),
    control: impl FnOnce(&mut Ui, &mut AppState),
    preview: impl FnOnce(&mut Ui, &AppState),
) {
    let t = tokens::tokens(ui);
    let tb = t.components.toolbar;
    let scale = t.density_scale();
    let width = ui.available_width();
    ui.spacing_mut().item_spacing.y = tb.gap;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tb.gap;
        let title_w = (width - 44.0 - tb.gap).max(40.0);
        ui.allocate_ui_with_layout(
            vec2(title_w, scale.control_h),
            Layout::left_to_right(Align::Center),
            |ui| {
                caption(ui, title, &t);
            },
        );
        if kit::button_with(
            ui,
            "Reset",
            ButtonKind::Ghost,
            Some(44.0),
            changed,
            "This component is at its default.",
        )
        .clicked()
        {
            reset(&mut state.settings);
            state.commit_settings(ui.ctx());
        }
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = tb.gap;
        ui.allocate_ui_with_layout(
            vec2(176.0, scale.control_h),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.set_width(176.0);
                control(ui, state);
            },
        );
        preview(ui, state);
    });
}

fn button_cell(ui: &mut Ui, state: &mut AppState) {
    component_cell(
        ui,
        state,
        "BUTTON STYLE",
        state.settings.button_style != ButtonStyle::Solid,
        |s| s.button_style = ButtonStyle::Solid,
        |ui, state| {
            let mut selected = ButtonStyle::ALL
                .iter()
                .position(|style| *style == state.settings.button_style)
                .unwrap_or(0);
            let segments = [
                Segment::new("Solid"),
                Segment::new("Outline"),
                Segment::new("Soft"),
            ];
            if kit::segmented(ui, &mut selected, &segments, None).changed() {
                state.settings.button_style = ButtonStyle::ALL[selected.min(2)];
                state.commit_settings(ui.ctx());
            }
        },
        |ui, _state| {
            ui.spacing_mut().item_spacing.x = tokens::tokens(ui).components.toolbar.gap;
            let _ = kit::button(ui, "Primary", ButtonKind::Primary);
            let _ = kit::button(ui, "Secondary", ButtonKind::Secondary);
            let _ = kit::button(ui, "Danger", ButtonKind::Danger);
        },
    );
}

fn toggle_cell(ui: &mut Ui, state: &mut AppState) {
    component_cell(
        ui,
        state,
        "TOGGLE STYLE",
        state.settings.toggle_style != ToggleStyle::Checkbox,
        |s| s.toggle_style = ToggleStyle::Checkbox,
        |ui, state| {
            let mut selected = ToggleStyle::ALL
                .iter()
                .position(|style| *style == state.settings.toggle_style)
                .unwrap_or(0);
            let segments = [Segment::new("Checkbox"), Segment::new("Switch")];
            if kit::segmented(ui, &mut selected, &segments, None).changed() {
                state.settings.toggle_style = ToggleStyle::ALL[selected.min(1)];
                state.commit_settings(ui.ctx());
            }
        },
        |ui, _state| {
            ui.spacing_mut().item_spacing.x = tokens::tokens(ui).components.toolbar.gap * 2.0;
            let mut on = true;
            let _ = kit::checkbox(ui, &mut on, "Checked");
            let mut off = false;
            let _ = kit::checkbox(ui, &mut off, "Unchecked");
        },
    );
}

fn tag_cell(ui: &mut Ui, state: &mut AppState) {
    component_cell(
        ui,
        state,
        "TAG STYLE",
        state.settings.tag_style != TagStyle::Soft,
        |s| s.tag_style = TagStyle::Soft,
        |ui, state| {
            let mut selected = TagStyle::ALL
                .iter()
                .position(|style| *style == state.settings.tag_style)
                .unwrap_or(0);
            let segments = [
                Segment::new("Soft"),
                Segment::new("Outline"),
                Segment::new("Solid"),
            ];
            if kit::segmented(ui, &mut selected, &segments, None).changed() {
                state.settings.tag_style = TagStyle::ALL[selected.min(2)];
                state.commit_settings(ui.ctx());
            }
        },
        |ui, _state| {
            ui.spacing_mut().item_spacing.x = tokens::tokens(ui).components.toolbar.gap;
            let _ = kit::status_pill(ui, "Live", Tone::Accent, true);
            let _ = kit::badge(ui, "Draft", Tone::Warning);
            let _ = kit::badge(ui, "Failed", Tone::Danger);
        },
    );
}

fn panel_header_cell(ui: &mut Ui, state: &mut AppState) {
    component_cell(
        ui,
        state,
        "PANEL HEADER STYLE",
        state.settings.panel_header_style != PanelHeaderStyle::Flat,
        |s| s.panel_header_style = PanelHeaderStyle::Flat,
        |ui, state| {
            let mut selected = PanelHeaderStyle::ALL
                .iter()
                .position(|style| *style == state.settings.panel_header_style)
                .unwrap_or(0);
            let segments = [
                Segment::new("Flat"),
                Segment::new("Filled"),
                Segment::new("Accent"),
            ];
            if kit::segmented(ui, &mut selected, &segments, None).changed() {
                state.settings.panel_header_style = PanelHeaderStyle::ALL[selected.min(2)];
                state.commit_settings(ui.ctx());
            }
        },
        |ui, state| {
            let width = 200.0;
            ui.allocate_ui_with_layout(vec2(width, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(width);
                ui.set_max_width(width);
                crate::ui::widgets::header(
                    ui,
                    &state.theme,
                    "Panel",
                    Some("Preview settings"),
                    None,
                );
            });
        },
    );
}

fn settings_band(ui: &mut Ui, state: &mut AppState) {
    let t = tokens::tokens(ui);
    let tb = t.components.toolbar;
    let gap = tb.gap * 2.0;
    let cols = 4usize;
    let col_w = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32)
        .floor()
        .max(120.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for col in 0..cols {
            ui.allocate_ui_with_layout(vec2(col_w, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(col_w);
                ui.spacing_mut().item_spacing.y = tb.gap;
                match col {
                    0 => {
                        caption(ui, "THEME & DENSITY", &t);
                        theme_row(ui, state);
                        density_row(ui, state);
                    }
                    1 => {
                        caption(ui, "COLOUR", &t);
                        colour_row(ui, state, "Accent", "accent");
                        colour_row(ui, state, "Success", "success");
                        colour_row(ui, state, "Warning", "warning");
                        colour_row(ui, state, "Danger", "danger");
                        colour_row(ui, state, "Info", "info");
                    }
                    2 => {
                        caption(ui, "SHAPE", &t);
                        radius_row(ui, state);
                        border_row(ui, state);
                    }
                    _ => {
                        caption(ui, "SPACING", &t);
                        spacing_row(ui, state, "Gap", "toolbar_gap", 0.0..=16.0, false);
                        spacing_row(ui, state, "Panel pad", "toolbar_pad", 0.0..=32.0, false);
                        spacing_row(ui, state, "Row height", "row_height", 16.0..=48.0, true);
                        spacing_row(
                            ui,
                            state,
                            "Control height",
                            "control_height",
                            16.0..=48.0,
                            true,
                        );
                    }
                }
            });
        }
    });
    ui.add_space(tb.gap);
    let wide = col_w * 2.0 + gap;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for pair in 0..2 {
            ui.allocate_ui_with_layout(vec2(wide, 0.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(wide);
                ui.spacing_mut().item_spacing.y = tb.gap * 2.0;
                if pair == 0 {
                    button_cell(ui, state);
                    toggle_cell(ui, state);
                } else {
                    tag_cell(ui, state);
                    panel_header_cell(ui, state);
                }
            });
        }
    });
}
