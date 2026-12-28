//! The Settings screen in the reference layout: a slim title bar with
//! "Grove Settings" and Reset to defaults, a narrow category sidebar, and one
//! right pane with a search field, a collapsible category section, rows with
//! the label on the left and the control on the right, and a live preview
//! section below the rows.
//!
//! Every control edits [`crate::settings::Settings`] and calls
//! [`AppState::commit_settings`], so the change reaches the token layer and
//! every real widget at once and is saved to the desktop file or browser
//! localStorage. The right pane scrolls on its own; the sidebar and header
//! stay fixed.

use crate::app::AppState;
use crate::settings::{self, Settings};
use crate::theme::{self, ThemeMode};
use crate::ui::kit::{self, ButtonKind, Segment, Tone};
use crate::ui::tokens::{self, ButtonStyle, Density, PanelHeaderStyle, TagStyle, ToggleStyle};
use crate::ui::typography::{self, TypeRole, paint_in};
use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, Layout, Rect, RichText, Sense, Ui, WidgetInfo, pos2,
    vec2,
};

fn key(name: &str) -> egui::Id {
    egui::Id::unique(("grove_settings", name))
}

/// The id under which the screen stores whether its right pane scrolled.
pub fn scrolls_id() -> egui::Id {
    key("scrolls")
}

/// The five settings categories shown in the sidebar, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsCategory {
    Appearance,
    Colour,
    Shape,
    Spacing,
    Components,
}

impl SettingsCategory {
    pub const ALL: [SettingsCategory; 5] = [
        Self::Appearance,
        Self::Colour,
        Self::Shape,
        Self::Spacing,
        Self::Components,
    ];

    /// The zero-based slot in `AppState::settings_collapsed`.
    pub fn index(self) -> usize {
        match self {
            Self::Appearance => 0,
            Self::Colour => 1,
            Self::Shape => 2,
            Self::Spacing => 3,
            Self::Components => 4,
        }
    }

    /// The single-line sidebar label and right pane heading.
    pub fn label(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Colour => "Colour",
            Self::Shape => "Shape",
            Self::Spacing => "Spacing",
            Self::Components => "Components",
        }
    }

    /// Read a category name from a flag or a saved place, case-insensitive.
    pub fn from_label(value: &str) -> Option<Self> {
        let value = value.trim();
        Self::ALL.into_iter().find(|category| {
            category.label().eq_ignore_ascii_case(value)
                || format!("{category:?}").eq_ignore_ascii_case(value)
        })
    }
}

/// One row of a category: the label, a short one-line help text and the key
/// it edits in the settings document.
struct RowSpec {
    label: &'static str,
    help: &'static str,
    key: &'static str,
}

fn rows(category: SettingsCategory) -> &'static [RowSpec] {
    match category {
        SettingsCategory::Appearance => &[
            RowSpec {
                label: "Theme",
                help: "Light or dark for every screen.",
                key: "theme",
            },
            RowSpec {
                label: "Density",
                help: "Dense fits more; Comfortable adds space.",
                key: "density",
            },
        ],
        SettingsCategory::Colour => &[
            RowSpec {
                label: "Accent",
                help: "Primary actions, focus rings, links and selection.",
                key: "accent",
            },
            RowSpec {
                label: "Success",
                help: "Done and positive states.",
                key: "success",
            },
            RowSpec {
                label: "Warning",
                help: "Caution, drafts and pending states.",
                key: "warning",
            },
            RowSpec {
                label: "Danger",
                help: "Danger buttons and error states.",
                key: "danger",
            },
            RowSpec {
                label: "Info",
                help: "Neutral notices and hints.",
                key: "info",
            },
        ],
        SettingsCategory::Shape => &[
            RowSpec {
                label: "Radius",
                help: "Corner rounding across the interface.",
                key: "radius",
            },
            RowSpec {
                label: "Border weight",
                help: "Thickness of borders, dividers and focus rings.",
                key: "border_weight",
            },
        ],
        SettingsCategory::Spacing => &[
            RowSpec {
                label: "Gap",
                help: "Space between controls in a row.",
                key: "toolbar_gap",
            },
            RowSpec {
                label: "Panel pad",
                help: "Inset around panels, headers and panes.",
                key: "toolbar_pad",
            },
            RowSpec {
                label: "Row height",
                help: "Height of list, table and property rows.",
                key: "row_height",
            },
            RowSpec {
                label: "Control height",
                help: "Height of buttons, fields and inputs.",
                key: "control_height",
            },
        ],
        SettingsCategory::Components => &[
            RowSpec {
                label: "Button style",
                help: "Look of Primary and Danger buttons.",
                key: "button_style",
            },
            RowSpec {
                label: "Toggle style",
                help: "Checkboxes draw as tick boxes or as switches.",
                key: "toggle_style",
            },
            RowSpec {
                label: "Tag style",
                help: "Look of badges and status pills.",
                key: "tag_style",
            },
            RowSpec {
                label: "Panel header style",
                help: "Colour style of panel title bars.",
                key: "panel_header_style",
            },
        ],
    }
}

fn normalise(query: &str) -> String {
    query.trim().to_ascii_lowercase()
}

fn row_matches_query(spec: &RowSpec, query: &str) -> bool {
    let query = normalise(query);
    if query.is_empty() {
        return true;
    }
    spec.label.to_ascii_lowercase().contains(&query)
        || spec.help.to_ascii_lowercase().contains(&query)
}

fn category_name_matches(category: SettingsCategory, query: &str) -> bool {
    let query = normalise(query);
    query.is_empty() || category.label().to_ascii_lowercase().contains(&query)
}

/// Whether one row of a category matches the search text (label or help).
/// An empty or blank query matches every row.
pub fn row_matches(category: SettingsCategory, index: usize, query: &str) -> bool {
    rows(category)
        .get(index)
        .is_some_and(|spec| row_matches_query(spec, query))
}

/// Whether a category appears in the sidebar for this search. A category
/// matches when its own name matches or any of its rows matches.
pub fn category_matches(category: SettingsCategory, query: &str) -> bool {
    category_name_matches(category, query)
        || rows(category)
            .iter()
            .any(|spec| row_matches_query(spec, query))
}

/// The categories the sidebar lists for this search, in order.
pub fn visible_categories(query: &str) -> Vec<SettingsCategory> {
    SettingsCategory::ALL
        .into_iter()
        .filter(|category| category_matches(*category, query))
        .collect()
}

/// Every setting row that passes the search in a category: all rows when the
/// query is blank or matches the category name, otherwise only matching rows.
pub fn visible_rows(category: SettingsCategory, query: &str) -> Vec<usize> {
    if category_name_matches(category, query) {
        return (0..rows(category).len()).collect();
    }
    (0..rows(category).len())
        .filter(|index| row_matches(category, *index, query))
        .collect()
}

/// Draw the Settings screen into `ui`.
pub fn draw(state: &mut AppState, ui: &mut Ui) {
    let t = tokens::tokens(ui);
    let full = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(full, 0.0, t.semantic.surface.canvas);
    let tb = t.components.toolbar;
    let scale = t.density_scale();

    // Slim title bar: "Grove Settings", the store subtitle and the actions,
    // with Reset to defaults at the right end.
    let header_h = scale.control_h + 2.0 * tb.gap;
    let header_rect = Rect::from_min_size(full.min, vec2(full.width(), header_h));
    let reset_all_w = kit::button_width(ui, "Reset to defaults");
    let workbench_w = kit::button_width(ui, "Workbench");
    let back_w = kit::button_width(ui, "Back to Grove");
    let reserve = reset_all_w + workbench_w + back_w + 2.0 * tb.gap;
    let subtitle = settings::storage_label();
    kit::screen_header(
        ui,
        header_rect,
        "Grove Settings",
        Some(&subtitle),
        reserve,
        |ui| {
            if kit::button(ui, "Reset to defaults", ButtonKind::Secondary)
                .on_hover_text("Reset every setting to its default.")
                .clicked()
            {
                state.settings.reset_all();
                state.commit_settings(ui.ctx());
            }
            if kit::button(ui, "Workbench", ButtonKind::Secondary)
                .on_hover_text("Open the specimen gallery of every primitive.")
                .clicked()
            {
                state.settings_open = false;
                state.workbench_open = true;
            }
            if kit::button(ui, "Back to Grove", ButtonKind::Primary).clicked() {
                state.settings_open = false;
            }
        },
    );
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.settings_open = false;
    }

    // Body: a fixed narrow sidebar on the left, the scrolling pane on the right.
    let body = Rect::from_min_max(pos2(full.left(), header_rect.bottom()), full.max);
    let sidebar_w = (body.width() * 0.20).clamp(168.0, 220.0);
    let sidebar = Rect::from_min_max(body.min, pos2(body.left() + sidebar_w, body.bottom()));
    let pane = Rect::from_min_max(pos2(sidebar.right(), body.top()), body.max);
    ui.painter()
        .rect_filled(pane, 0.0, t.semantic.surface.panel);
    let line = t.core.border.thin.max(0.5);
    ui.painter().rect_filled(
        Rect::from_min_max(
            pos2(sidebar.right() - line, body.top()),
            pos2(sidebar.right(), body.bottom()),
        ),
        0.0,
        t.semantic.border.subtle,
    );

    let pad = tb.pad;
    let mut pane_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(pane)
            .layout(Layout::top_down(Align::Min)),
    );
    pane_ui.set_clip_rect(pane);
    let output = egui::ScrollArea::vertical()
        .id_salt("grove_settings_scroll")
        .auto_shrink([false, false])
        .show_viewport(&mut pane_ui, |ui, viewport| {
            ui.set_width(viewport.width());
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.add_space(pad);
            let content_w = (viewport.width() - 2.0 * pad).max(120.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                ui.add_space(pad);
                ui.allocate_ui_with_layout(
                    vec2(content_w, 0.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(content_w);
                        ui.set_max_width(content_w);
                        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                        settings_content(ui, state, content_w);
                    },
                );
            });
            ui.add_space(pad);
        });
    let scrolls = output.content_size.y > output.inner_rect.height() + 0.5;
    ui.data_mut(|d| d.insert_temp(scrolls_id(), scrolls));

    // The sidebar is drawn after the pane so it uses the search text typed in
    // this same frame.
    let visible = visible_categories(&state.settings_search);
    draw_sidebar(ui, sidebar, state, &visible);
}

fn settings_content(ui: &mut Ui, state: &mut AppState, content_w: f32) {
    let t = tokens::tokens(ui);
    let tb = t.components.toolbar;

    // Search field across the top of the right pane.
    kit::text_field(ui, &mut state.settings_search, content_w, "Search settings");
    ui.add_space(tb.gap);

    let query = state.settings_search.clone();
    let visible = visible_categories(&query);
    if visible.is_empty() {
        ui.add_space(tb.gap * 2.0);
        kit::empty_state(
            ui,
            "No settings match",
            "Try another word, or clear the search field.",
            None,
        );
        return;
    }

    // Keep a visible category selected: when a search hides the current one,
    // move to the first category that still matches.
    let mut category = state.settings_category;
    if !visible.contains(&category) {
        category = visible[0];
        state.settings_category = category;
    }

    let collapsed = state.settings_collapsed[category.index()];
    let searching = !normalise(&query).is_empty();
    // A search opens the section so every matching row is visible.
    let open = if searching { true } else { !collapsed };
    ui.add_space(tb.gap);
    if kit::section_header(
        ui,
        ("settings_category", category.label()),
        category.label(),
        open,
        true,
    ) && !searching
    {
        state.settings_collapsed[category.index()] = !collapsed;
    }
    if open {
        for index in visible_rows(category, &query) {
            let spec = &rows(category)[index];
            draw_row(ui, state, spec);
        }
    }
    ui.add_space(tb.gap * 2.0);

    // The live component preview stays in its own collapsible section below
    // the rows.
    let preview_open = !state.settings_preview_collapsed;
    if kit::section_header(ui, "settings_preview", "Live preview", preview_open, false) {
        state.settings_preview_collapsed = !preview_open;
    }
    if preview_open {
        ui.add_space(tb.gap * 2.0);
        preview_section(ui, state, content_w);
    }
}

// ---- rows ------------------------------------------------------------------

fn row_changed(settings: &Settings, key: &str) -> bool {
    match key {
        "theme" => settings.theme != "dark",
        "density" => settings.density() != Density::Dense,
        "accent" => settings.accent.is_some(),
        "success" => settings.success.is_some(),
        "warning" => settings.warning.is_some(),
        "danger" => settings.danger.is_some(),
        "info" => settings.info.is_some(),
        "toolbar_gap" => settings.toolbar_gap.is_some(),
        "toolbar_pad" => settings.toolbar_pad.is_some(),
        "row_height" => settings.row_height.is_some(),
        "control_height" => settings.control_height.is_some(),
        "radius" => settings.radius.is_some(),
        "border_weight" => settings.border_weight.is_some(),
        "button_style" => settings.button_style != ButtonStyle::Solid,
        "toggle_style" => settings.toggle_style != ToggleStyle::Checkbox,
        "tag_style" => settings.tag_style != TagStyle::Soft,
        "panel_header_style" => settings.panel_header_style != PanelHeaderStyle::Flat,
        _ => false,
    }
}

fn reset_setting(settings: &mut Settings, key: &str) {
    match key {
        "theme" => settings.set_mode(ThemeMode::Dark),
        "density" => settings.set_density(Density::Dense),
        "accent" | "success" | "warning" | "danger" | "info" => {
            *settings.colour_slot(key) = None;
        }
        "toolbar_gap" | "toolbar_pad" | "row_height" | "control_height" => {
            *settings.spacing_slot(key) = None;
        }
        "radius" => settings.radius = None,
        "border_weight" => settings.border_weight = None,
        "button_style" => settings.button_style = ButtonStyle::Solid,
        "toggle_style" => settings.toggle_style = ToggleStyle::Checkbox,
        "tag_style" => settings.tag_style = TagStyle::Soft,
        "panel_header_style" => settings.panel_header_style = PanelHeaderStyle::Flat,
        _ => {}
    }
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

/// One settings row: label and help on the left, the control in one fixed
/// right-hand column and Reset at the right edge, with one hairline below.
fn draw_row(ui: &mut Ui, state: &mut AppState, spec: &RowSpec) {
    let t = tokens::tokens(ui);
    let tb = t.components.toolbar;
    let scale = t.density_scale();
    let full_w = ui.available_width();
    let reset_w = kit::button_width(ui, "Reset");
    let gutter = tb.gap * 2.0;
    let ctrl_max = (full_w * 0.38).clamp(180.0, 340.0);
    let ctrl_room = (full_w - reset_w - 2.0 * gutter - 120.0).max(120.0);
    let ctrl_w = ctrl_max.min(ctrl_room);
    let label_w = (full_w - ctrl_w - reset_w - 2.0 * gutter).max(80.0);
    let help_line = tb.gap * 0.5;
    let help_lh = TypeRole::Caption.line_height();
    let row_h = scale.control_h + help_line + help_lh;
    let (rect, _) = ui.allocate_exact_size(vec2(full_w, row_h), Sense::hover());
    let line = t.core.border.thin.max(0.5);
    ui.painter().rect_filled(
        Rect::from_min_max(pos2(rect.left(), rect.bottom() - line), rect.max),
        0.0,
        t.semantic.border.subtle,
    );

    // Label line aligns with the control; the help text sits under the label.
    let label_rect = Rect::from_min_size(rect.min, vec2(label_w, scale.control_h));
    paint_in(
        ui.painter(),
        ui.ctx(),
        label_rect,
        spec.label,
        TypeRole::Body,
        t.semantic.ink.primary,
        Align2::LEFT_CENTER,
        true,
    );
    let help_rect = Rect::from_min_size(
        pos2(rect.left(), rect.top() + scale.control_h + help_line),
        vec2(label_w, help_lh),
    );
    paint_in(
        ui.painter(),
        ui.ctx(),
        help_rect,
        spec.help,
        TypeRole::Caption,
        t.semantic.ink.muted,
        Align2::LEFT_CENTER,
        true,
    );

    // Control column, left-aligned on one edge for every row.
    let ctrl_rect = Rect::from_min_size(
        pos2(rect.left() + label_w + gutter, rect.top()),
        vec2(ctrl_w, scale.control_h),
    );
    {
        let mut ctrl = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(ctrl_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        ctrl.set_width(ctrl_w);
        ctrl.set_clip_rect(rect);
        ctrl.spacing_mut().item_spacing = vec2(tb.gap, tb.gap);
        control_for(&mut ctrl, state, spec);
    }

    // Reset button column at the right edge.
    let changed = row_changed(&state.settings, spec.key);
    let reset_rect = Rect::from_min_size(
        pos2(rect.right() - reset_w, rect.top()),
        vec2(reset_w, scale.control_h),
    );
    let mut reset_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(reset_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    reset_ui.set_clip_rect(rect);
    reset_ui.spacing_mut().item_spacing.x = tb.gap;
    if kit::button_with(
        &mut reset_ui,
        "Reset",
        ButtonKind::Ghost,
        Some(reset_w),
        changed,
        "This setting is at its default.",
    )
    .clicked()
    {
        reset_setting(&mut state.settings, spec.key);
        state.commit_settings(ui.ctx());
    }
}

fn value_label(ui: &mut Ui, text: String, width: f32, t: &tokens::Theme) {
    let h = t.density_scale().control_h;
    ui.allocate_ui_with_layout(vec2(width, h), Layout::left_to_right(Align::Center), |ui| {
        ui.label(
            RichText::new(text)
                .font(theme::micro())
                .color(t.semantic.ink.muted),
        );
    });
}

fn value_width(ui: &Ui, sample: &str, tb: &tokens::ToolbarTokens) -> f32 {
    typography::measure(ui.ctx(), sample, TypeRole::Micro) + tb.gap
}

fn control_for(ui: &mut Ui, state: &mut AppState, spec: &RowSpec) {
    let t = tokens::tokens(ui);
    let tb = t.components.toolbar;
    match spec.key {
        "theme" => {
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
        }
        "density" => {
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
        }
        "accent" | "success" | "warning" | "danger" | "info" => {
            let current = state
                .settings
                .colour_slot(spec.key)
                .as_deref()
                .and_then(settings::parse_hex)
                .unwrap_or_else(|| default_status_colour(spec.key, &t));
            let mut rgb = settings::colour_to_unit(current);
            if kit::color_field(ui, &mut rgb, spec.label, true, 44.0).changed() {
                let colour = settings::colour_from_unit(rgb);
                *state.settings.colour_slot(spec.key) = Some(settings::hex(colour));
                state.commit_settings(ui.ctx());
            }
            let t = tokens::tokens(ui);
            let shown = state
                .settings
                .colour_slot(spec.key)
                .as_deref()
                .and_then(settings::parse_hex)
                .unwrap_or_else(|| default_status_colour(spec.key, &t));
            let w = value_width(ui, "#7C3AED", &tb);
            value_label(ui, settings::hex(shown), w, &t);
        }
        "radius" => {
            let stored = state.settings.radius;
            let w = value_width(ui, "16 px", &tb);
            let track = (ui.available_width() - w - tb.gap).max(48.0);
            let mut value = stored.unwrap_or(4) as f32;
            if kit::slider_inline(ui, &mut value, 0.0..=16.0, track).changed() {
                state.settings.radius = Some(value.round().clamp(0.0, 16.0) as u8);
                state.commit_settings(ui.ctx());
            }
            let shown = state.settings.radius.unwrap_or(4);
            let t = tokens::tokens(ui);
            value_label(ui, format!("{shown:.0} px"), w, &t);
        }
        "border_weight" => {
            let stored = state.settings.border_weight;
            let w = value_width(ui, "2.0 px", &tb);
            let track = (ui.available_width() - w - tb.gap).max(48.0);
            let mut value = stored.unwrap_or(1.0);
            if kit::slider_inline(ui, &mut value, 0.5..=4.0, track).changed() {
                let snapped = ((value * 2.0).round() / 2.0).clamp(0.5, 4.0);
                state.settings.border_weight = Some(snapped);
                state.commit_settings(ui.ctx());
            }
            let shown = state.settings.border_weight.unwrap_or(1.0);
            let t = tokens::tokens(ui);
            value_label(ui, format!("{shown:.1} px"), w, &t);
        }
        "toolbar_gap" | "toolbar_pad" | "row_height" | "control_height" => {
            let (range, integer) = match spec.key {
                "toolbar_gap" => (0.0..=16.0, false),
                "toolbar_pad" => (0.0..=32.0, false),
                "row_height" => (16.0..=48.0, true),
                _ => (16.0..=48.0, true),
            };
            let lo = *range.start();
            let hi = *range.end();
            let base = tokens::Theme::with(
                state.settings.mode().to_tokens(),
                state.settings.density(),
                false,
            );
            let base_scale = base.density_scale();
            let default_v = match spec.key {
                "toolbar_gap" => base_scale.gap,
                "toolbar_pad" => base_scale.panel_pad,
                "row_height" => base_scale.row_h,
                _ => base_scale.control_h,
            };
            let stored = *state.settings.spacing_slot(spec.key);
            let w = value_width(ui, "48", &tb);
            let track = (ui.available_width() - w - tb.gap).max(48.0);
            let mut edited = stored.unwrap_or(default_v);
            if kit::slider_inline(ui, &mut edited, range, track).changed() {
                let snapped = if integer {
                    edited.round()
                } else {
                    (edited * 2.0).round() / 2.0
                };
                *state.settings.spacing_slot(spec.key) = Some(snapped.clamp(lo, hi));
                state.commit_settings(ui.ctx());
            }
            let shown = (*state.settings.spacing_slot(spec.key)).unwrap_or(default_v);
            let t = tokens::tokens(ui);
            value_label(ui, format!("{shown:.0}"), w, &t);
        }
        "button_style" => {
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
        }
        "toggle_style" => {
            let mut selected = ToggleStyle::ALL
                .iter()
                .position(|style| *style == state.settings.toggle_style)
                .unwrap_or(0);
            let segments = [Segment::new("Checkbox"), Segment::new("Switch")];
            if kit::segmented(ui, &mut selected, &segments, None).changed() {
                state.settings.toggle_style = ToggleStyle::ALL[selected.min(1)];
                state.commit_settings(ui.ctx());
            }
        }
        "tag_style" => {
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
        }
        "panel_header_style" => {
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
        }
        _ => {}
    }
}

// ---- sidebar ---------------------------------------------------------------

fn draw_sidebar(ui: &mut Ui, rect: Rect, state: &mut AppState, visible: &[SettingsCategory]) {
    let t = tokens::tokens(ui);
    let tb = t.components.toolbar;
    let scale = t.density_scale();
    let mut sb = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
    );
    sb.set_clip_rect(rect);
    sb.set_width(rect.width());
    sb.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let pad_x = tb.gap;
    let item_w = (rect.width() - 2.0 * pad_x).max(40.0);
    let item_h = (scale.control_h + tb.gap).max(tb.row);
    let item_gap = tb.gap * 0.5;
    sb.add_space(tb.pad);
    if visible.is_empty() {
        sb.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(pad_x + tb.pad);
            ui.label(
                RichText::new("No categories match")
                    .font(theme::caption())
                    .color(t.semantic.ink.muted),
            );
        });
        return;
    }
    for category in visible {
        let selected = state.settings_category == *category;
        let mut picked = false;
        sb.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(pad_x);
            let (item_rect, _) = ui.allocate_exact_size(vec2(item_w, item_h), Sense::hover());
            let id = egui::Id::unique(("grove_settings_sidebar", category.label()));
            let response = ui.interact(item_rect, id, Sense::click());
            if response.clicked() || kit::key_activated(ui, &response) {
                picked = true;
                response.request_focus();
            }
            let radius = t.core.radius.sm;
            if selected {
                ui.painter().rect_filled(
                    item_rect,
                    kit::corner(radius),
                    t.semantic.surface.selected,
                );
            } else if response.hovered() {
                ui.painter()
                    .rect_filled(item_rect, kit::corner(radius), t.semantic.surface.hover);
            }
            let fg = if selected {
                t.semantic.ink.primary
            } else {
                t.semantic.ink.secondary
            };
            let text_rect = item_rect.shrink2(vec2(tb.pad, 0.0));
            let role = if selected {
                TypeRole::BodyStrong
            } else {
                TypeRole::Body
            };
            paint_in(
                ui.painter(),
                ui.ctx(),
                text_rect,
                category.label(),
                role,
                fg,
                Align2::LEFT_CENTER,
                true,
            );
            response.widget_info(|| {
                WidgetInfo::selected(
                    egui::accesskit::Role::Button,
                    true,
                    selected,
                    category.label(),
                )
            });
            if response.has_focus() {
                ui.painter().rect_stroke(
                    item_rect,
                    kit::corner(radius),
                    egui::Stroke::new(
                        t.core.border.focus.max(t.core.border.thin),
                        t.semantic.focus.color,
                    ),
                    egui::StrokeKind::Inside,
                );
            }
            if response.hovered() {
                let _ = response.on_hover_cursor(CursorIcon::PointingHand);
            }
        });
        if picked && state.settings_category != *category {
            state.settings_category = *category;
        }
        sb.add_space(item_gap);
    }
}

// ---- live preview ----------------------------------------------------------

fn preview_caption(ui: &mut Ui, text: &str, t: &tokens::Theme) {
    ui.label(
        RichText::new(text)
            .font(theme::micro())
            .color(t.semantic.ink.muted),
    );
}

/// Real components drawn with the live tokens, so every setting shows on
/// actual widgets at once: a panel header, buttons, toggles and tags.
fn preview_section(ui: &mut Ui, state: &mut AppState, content_w: f32) {
    let t = tokens::tokens(ui);
    let tb = t.components.toolbar;
    let gap = tb.gap;
    preview_caption(ui, "PANEL HEADER", &t);
    ui.add_space(gap);
    let panel_w = (content_w * 0.42).clamp(220.0, 360.0).min(content_w);
    ui.allocate_ui_with_layout(vec2(panel_w, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.set_width(panel_w);
        ui.set_max_width(panel_w);
        crate::ui::widgets::header(ui, &state.theme, "Panel", Some("Preview settings"), None);
    });
    ui.add_space(gap * 2.0);

    preview_caption(ui, "BUTTONS", &t);
    ui.add_space(gap);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        let _ = kit::button(ui, "Primary", ButtonKind::Primary);
        let _ = kit::button(ui, "Secondary", ButtonKind::Secondary);
        let _ = kit::button(ui, "Danger", ButtonKind::Danger);
    });
    ui.add_space(gap * 2.0);

    preview_caption(ui, "TOGGLES", &t);
    ui.add_space(gap);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap * 2.0, gap);
        let mut on = true;
        let _ = kit::checkbox(ui, &mut on, "Checked");
        let mut off = false;
        let _ = kit::checkbox(ui, &mut off, "Unchecked");
    });
    ui.add_space(gap * 2.0);

    preview_caption(ui, "TAGS", &t);
    ui.add_space(gap);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(gap, gap);
        let _ = kit::status_pill(ui, "Live", Tone::Accent, true);
        let _ = kit::badge(ui, "Draft", Tone::Warning);
        let _ = kit::badge(ui, "Failed", Tone::Danger);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_round_trip_their_labels() {
        for category in SettingsCategory::ALL {
            assert_eq!(
                SettingsCategory::from_label(category.label()),
                Some(category)
            );
            assert!(category_matches(category, ""));
        }
        assert_eq!(
            SettingsCategory::from_label("colour"),
            Some(SettingsCategory::Colour)
        );
        assert_eq!(SettingsCategory::from_label("nope"), None);
    }
}
