//! The workbench: a live specimen of every Grove primitive and state in the
//! active theme and density. Reach it from Window -> Workbench; "Back to Grove"
//! returns to the shell and "Settings" opens the Settings screen. Every
//! specimen group is a collapsible section in the same style as the Settings
//! categories, with one uniform four-column gallery grid per group, even
//! gutters and one consistent cell size. All size, colour and radius values
//! come from the Full Spectrum tokens.

use crate::app::AppState;
use crate::theme::{self, ThemeMode};
use crate::ui::kit::{self, ButtonKind, GradientStop, Segment, Tab, TableState, Tone};
use crate::ui::tokens::{self, Density};
use crate::ui::typography::{self, TypeRole};
use eframe::egui;
use egui::{Align2, Color32, Layout, Rect, RichText, Sense, Ui, pos2, vec2};

fn key(name: &str) -> egui::Id {
    egui::Id::unique(("grove_workbench", name))
}

#[derive(Clone)]
struct Demo {
    text: String,
    number: f64,
    count: u32,
    select: usize,
    combo: String,
    check: bool,
    radio: usize,
    switch: bool,
    slider: f64,
    color: [f32; 3],
    stops: Vec<GradientStop>,
    stop_selected: usize,
    tab: usize,
    table: TableState,
    rows: Vec<Vec<String>>,
    split: f32,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            text: "Grove".to_owned(),
            number: 42.0,
            count: 3,
            select: 1,
            combo: String::new(),
            check: true,
            radio: 0,
            switch: true,
            slider: 0.6,
            color: [0.45, 0.72, 0.36],
            stops: vec![
                GradientStop {
                    position: 0.0,
                    color: [0.08, 0.22, 0.12],
                },
                GradientStop {
                    position: 1.0,
                    color: [0.55, 0.82, 0.38],
                },
            ],
            stop_selected: 0,
            tab: 0,
            table: TableState::default(),
            rows: vec![
                vec!["Oak".to_owned(), "0.82".to_owned(), "48".to_owned()],
                vec!["Birch".to_owned(), "0.64".to_owned(), "36".to_owned()],
                vec!["Maple".to_owned(), "0.75".to_owned(), "42".to_owned()],
                vec!["Pine".to_owned(), "0.91".to_owned(), "54".to_owned()],
            ],
            split: 180.0,
        }
    }
}

fn demo_key() -> egui::Id {
    key("demo")
}

/// The id under which the workbench stores its collapsed-group bit mask.
pub fn collapsed_id() -> egui::Id {
    key("collapsed")
}

const GROUPS: [&str; 16] = [
    "Surfaces",
    "Typography",
    "Ink and accent",
    "Status",
    "Gradient",
    "Badges and pills",
    "Text and code",
    "Selection",
    "Tabs",
    "Buttons",
    "Property grid",
    "Table",
    "Split pane",
    "States",
    "Empty and loading",
    "Overlays",
];

/// Draw the workbench view into `ui`.
pub fn draw(state: &mut AppState, ui: &mut Ui) {
    let t = tokens::tokens(ui);
    let full = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(full, 0.0, t.semantic.surface.panel);
    let tb = t.components.toolbar;
    let scale = t.density_scale();

    // Slim header: title and subtitle on the left, the Settings button and
    // the other controls on the right.
    let header_h = scale.control_h + 2.0 * tb.gap;
    let header_rect = Rect::from_min_size(full.min, vec2(full.width(), header_h));
    let theme_label = if state.theme_mode == ThemeMode::Dark {
        "Theme: Dark"
    } else {
        "Theme: Light"
    };
    let segments = [Segment::new("Dense"), Segment::new("Comfortable")];
    let token_text = format!("{:.0} px controls", scale.control_h);
    let reserve = kit::button_width(ui, "Back to Grove")
        + kit::button_width(ui, "Theme: Dark").max(kit::button_width(ui, "Theme: Light"))
        + kit::segmented_width(ui, &segments)
        + kit::button_width(ui, "Settings")
        + typography::measure(ui.ctx(), &token_text, TypeRole::Micro)
        + 4.0 * tb.gap;
    kit::screen_header(
        ui,
        header_rect,
        "Workbench",
        Some("Live specimen of every primitive and state"),
        reserve,
        |ui| {
            if kit::button(ui, "Back to Grove", ButtonKind::Primary).clicked() {
                state.workbench_open = false;
            }
            if kit::button(ui, theme_label, ButtonKind::Secondary)
                .on_hover_text("Switch between the light and dark theme.")
                .clicked()
            {
                let mode = if state.theme_mode == ThemeMode::Dark {
                    ThemeMode::Light
                } else {
                    ThemeMode::Dark
                };
                state.set_theme_mode(ui.ctx(), mode);
            }
            let mut selected = usize::from(state.density == Density::Comfortable);
            if kit::segmented(ui, &mut selected, &segments, None).changed() {
                let next = if selected == 1 {
                    Density::Comfortable
                } else {
                    Density::Dense
                };
                state.set_density(next);
                state.commit_settings(ui.ctx());
            }
            if kit::button(ui, "Settings", ButtonKind::Secondary).clicked() {
                state.settings_open = true;
                state.workbench_open = false;
            }
            ui.label(
                RichText::new(token_text)
                    .font(theme::micro())
                    .color(t.semantic.ink.muted),
            );
        },
    );
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.workbench_open = false;
    }

    let body = Rect::from_min_max(pos2(full.left(), header_rect.bottom()), full.max);
    draw_gallery(state, ui, body);
}

fn draw_gallery(state: &mut AppState, ui: &mut Ui, body: Rect) {
    let t = tokens::tokens(ui);
    let tb = t.components.toolbar;
    let pad = tb.pad;
    let gutter = tb.gap * 2.0;
    let mut demo = ui
        .data(|d| d.get_temp::<Demo>(demo_key()))
        .unwrap_or_default();
    let mut dialog_open = ui
        .data(|d| d.get_temp::<bool>(key("dialog_open")))
        .unwrap_or(false);
    let mut drawer_open = ui
        .data(|d| d.get_temp::<bool>(key("drawer_open")))
        .unwrap_or(false);
    let mut collapsed = ui
        .data(|d| d.get_temp::<u32>(key("collapsed")))
        .unwrap_or(0);

    let mut body_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body)
            .layout(Layout::top_down(egui::Align::Min)),
    );
    body_ui.set_clip_rect(body);
    egui::ScrollArea::vertical()
        .id_salt("grove_workbench_scroll")
        .auto_shrink([false, false])
        .show_viewport(&mut body_ui, |ui, viewport| {
            ui.set_width(viewport.width());
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let content_w = (viewport.width() - 2.0 * pad).max(120.0);
            ui.add_space(pad);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                ui.add_space(pad);
                ui.allocate_ui_with_layout(
                    vec2(content_w, 0.0),
                    Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(content_w);
                        ui.set_max_width(content_w);
                        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                        gallery_groups(
                            ui,
                            &mut demo,
                            &t,
                            content_w,
                            gutter,
                            &mut collapsed,
                            &mut dialog_open,
                            &mut drawer_open,
                        );
                    },
                );
            });
            ui.add_space(pad);
        });

    ui.data_mut(|d| {
        d.insert_temp(demo_key(), demo);
        d.insert_temp(key("collapsed"), collapsed);
        d.insert_temp(key("dialog_open"), dialog_open);
        d.insert_temp(key("drawer_open"), drawer_open);
    });

    // Live overlays, drawn once over the whole body.
    let ctx = ui.ctx().clone();
    if drawer_open {
        let outcome = kit::drawer(
            &ctx,
            key("drawer"),
            kit::DrawerSide::Right,
            true,
            "Panel drawer",
            |ui| {
                ui.label(
                    RichText::new("Drawers slide in over the canvas and close with Escape.")
                        .font(theme::body()),
                );
                ui.add_space(tb.gap);
                if kit::button(ui, "Close drawer", ButtonKind::Secondary).clicked() {
                    ui.close();
                }
            },
        );
        if outcome.dismissed {
            drawer_open = false;
        }
        ui.data_mut(|d| d.insert_temp(key("drawer_open"), drawer_open));
    }
    if dialog_open {
        let id = key("dialog");
        let outcome = kit::dialog(&ctx, id, true, "Rename species", 380.0, |ui| {
            ui.label(
                RichText::new("The dialog traps Tab inside while it is open and returns focus to the button that opened it.")
                    .font(theme::body()),
            );
            ui.add_space(tb.gap);
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = tb.gap;
                if kit::button_sized(ui, "Rename", ButtonKind::Primary, 84.0).clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::Enter))
                {
                    ui.close();
                }
                if kit::button_sized(ui, "Cancel", ButtonKind::Secondary, 84.0).clicked() {
                    ui.close();
                }
            });
        });
        if outcome.dismissed || !outcome.open {
            dialog_open = false;
        }
        ui.data_mut(|d| d.insert_temp(key("dialog_open"), dialog_open));
    }
    let want_toast: bool = ui
        .data_mut(|d| d.remove_temp::<bool>(key("want_toast")))
        .unwrap_or(false);
    let now = ui.input(|i| i.time);
    if want_toast {
        state.toasts.success(
            "Preview toast",
            "Toasts stack at the bottom right and dismiss themselves.",
            now,
        );
    }
    state.toasts.show(&ctx, now);
}

/// The uniform gallery grid size shared by every group: column count, cell
/// width and cell height, all derived from the token scale.
struct Grid {
    cols: usize,
    cell_w: f32,
    cell_h: f32,
    gutter: f32,
    table_h: f32,
    empty_h: f32,
}

fn grid_metrics(t: &tokens::Theme, content_w: f32, gutter: f32) -> Grid {
    let tb = t.components.toolbar;
    let scale = t.density_scale();
    let c = &t.components;
    // One cell size across the whole gallery: the widest specimen (the table
    // columns) and the tallest one (the empty state and the table) fit.
    let min_cell = 250.0f32;
    let cols = (1..=4)
        .rev()
        .find(|cols| content_w >= *cols as f32 * min_cell + (*cols as f32 - 1.0) * gutter)
        .unwrap_or(1);
    let cell_w = ((content_w - gutter * (cols as f32 - 1.0)) / cols as f32).floor();
    let table_h =
        c.table.header_h.max(scale.table_row_h) + 4.0 * c.table.row_h.max(scale.table_row_h);
    let empty = &c.empty;
    let empty_h = 2.0 * empty.pad
        + empty.icon_size
        + 2.0 * empty.gap
        + TypeRole::BodyStrong.line_height()
        + TypeRole::Caption.line_height()
        + c.button.height;
    let base_need = 3.0 * tb.row + 2.0 * tb.gap;
    let cell_h = table_h.max(empty_h).max(base_need) + tb.gap;
    Grid {
        cols,
        cell_w,
        cell_h,
        gutter,
        table_h,
        empty_h,
    }
}

#[allow(clippy::too_many_arguments)]
fn gallery_groups(
    ui: &mut Ui,
    demo: &mut Demo,
    t: &tokens::Theme,
    content_w: f32,
    gutter: f32,
    collapsed: &mut u32,
    dialog_open: &mut bool,
    drawer_open: &mut bool,
) {
    let tb = t.components.toolbar;
    let grid = grid_metrics(t, content_w, gutter);
    for (index, title) in GROUPS.iter().enumerate() {
        let bit = 1u32 << index;
        let open = *collapsed & bit == 0;
        if kit::section_header(ui, ("workbench_group", title), title, open, false) {
            *collapsed ^= bit;
        }
        if *collapsed & bit != 0 {
            ui.add_space(gutter);
            continue;
        }
        ui.add_space(tb.gap);
        group_contents(ui, index, demo, t, &grid, dialog_open, drawer_open);
        ui.add_space(gutter);
    }

    // The spacing tokens in use close the gallery.
    let scale = t.density_scale();
    ui.label(
        RichText::new(format!(
            "gap {:.0} · pad {:.0} · row {:.0} · control {:.0} · icon {:.0}",
            tb.gap, tb.pad, tb.row, scale.control_h, scale.icon
        ))
        .font(theme::code())
        .color(t.semantic.ink.secondary),
    );
}

/// Draw `count` specimens into the shared grid: `cols` cells per row, one
/// cell size, even gutters between cells and between rows.
fn grid(ui: &mut Ui, count: usize, grid: &Grid, mut draw: impl FnMut(&mut Ui, usize)) {
    let tb = theme::toolbar(ui);
    let viewport_clip = ui.clip_rect();
    let rows = count.div_ceil(grid.cols);
    for row in 0..rows {
        let (row_rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), grid.cell_h), Sense::hover());
        for col in 0..grid.cols {
            let index = row * grid.cols + col;
            if index >= count {
                break;
            }
            let rect = Rect::from_min_size(
                pos2(
                    row_rect.left() + col as f32 * (grid.cell_w + grid.gutter),
                    row_rect.top(),
                ),
                vec2(grid.cell_w, grid.cell_h),
            );
            let mut cell = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::top_down(egui::Align::Min)),
            );
            cell.set_clip_rect(viewport_clip);
            cell.set_width(grid.cell_w);
            cell.spacing_mut().item_spacing = vec2(tb.gap, tb.gap);
            draw(&mut cell, index);
        }
        if row + 1 < rows {
            ui.add_space(grid.gutter);
        }
    }
}

/// Draw a specimen of known height `content_h`, centered vertically in its
/// grid cell so each tile reads as one calm, evenly weighted specimen.
fn slot(ui: &mut Ui, content_h: f32, add: impl FnOnce(&mut Ui)) {
    let t = tokens::tokens(ui);
    let tb = t.components.toolbar;
    let cell = ui.max_rect();
    let h = content_h.min(cell.height());
    let rect = Rect::from_min_size(
        pos2(cell.left(), cell.top() + (cell.height() - h) * 0.5),
        vec2(cell.width(), h),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(egui::Align::Min)),
    );
    child.set_width(cell.width());
    child.set_max_width(cell.width());
    child.spacing_mut().item_spacing = vec2(tb.gap, tb.gap);
    add(&mut child);
}

fn hex(color: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b())
}

/// A palette tile: a wide swatch block with the token name on the left and
/// optional hex values on the right, both under the block.
fn colour_tile(ui: &mut Ui, name: &str, color: Color32, details: &[String]) {
    let t = tokens::tokens(ui);
    let tb = t.components.toolbar;
    let c = &t.components;
    let block_h = c.color.swatch_h * 2.0;
    let info_h = TypeRole::Caption.line_height();
    let content_h = block_h + tb.gap + info_h;
    slot(ui, content_h, |ui| {
        let width = ui.available_width();
        let radius = kit::corner(c.color.swatch_radius);
        let (rect, _) = ui.allocate_exact_size(vec2(width, block_h), Sense::hover());
        ui.painter().rect_filled(rect, radius, color);
        ui.painter().rect_stroke(
            rect,
            radius,
            egui::Stroke::new(t.core.border.thin, t.semantic.border.strong),
            egui::StrokeKind::Inside,
        );
        let (line, _) = ui.allocate_exact_size(vec2(width, info_h), Sense::hover());
        let detail_text = details.join("  ");
        let detail_w = if details.is_empty() {
            0.0
        } else {
            typography::measure(ui.ctx(), &detail_text, TypeRole::Micro)
        };
        let detail_gap = if details.is_empty() { 0.0 } else { tb.gap };
        let name_w = (width - detail_w - detail_gap).max(20.0);
        let name_rect = Rect::from_min_size(line.min, vec2(name_w, info_h));
        typography::paint_in(
            ui.painter(),
            ui.ctx(),
            name_rect,
            name,
            TypeRole::Caption,
            t.semantic.ink.secondary,
            Align2::LEFT_CENTER,
            true,
        );
        if !details.is_empty() {
            let detail_rect =
                Rect::from_min_max(pos2(line.right() - detail_w, line.top()), line.max);
            typography::paint_in(
                ui.painter(),
                ui.ctx(),
                detail_rect,
                &detail_text,
                TypeRole::Micro,
                t.semantic.ink.muted,
                Align2::RIGHT_CENTER,
                true,
            );
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn group_contents(
    ui: &mut Ui,
    group: usize,
    demo: &mut Demo,
    t: &tokens::Theme,
    grid_metrics: &Grid,
    dialog_open: &mut bool,
    drawer_open: &mut bool,
) {
    let tb = t.components.toolbar;
    let scale = t.density_scale();
    let c = &t.components;
    let input_h = c.input.height.max(scale.control_h);
    match group {
        0 => {
            // Surfaces.
            let list = t.semantic.surface.all();
            grid(ui, list.len(), grid_metrics, |ui, index| {
                let (name, color) = list[index];
                colour_tile(ui, name, color, &[]);
            });
        }
        1 => {
            // Typography: every role with its size and line height.
            grid(ui, TypeRole::ALL.len(), grid_metrics, |ui, index| {
                let role = TypeRole::ALL[index];
                let h = role.line_height();
                let info_h = TypeRole::Micro.line_height();
                let info = format!("{} {:.0}/{:.0}", role.name(), role.size(), h);
                slot(ui, h + tb.gap + info_h, |ui| {
                    let width = ui.available_width();
                    let (sample_rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
                    typography::paint_in(
                        ui.painter(),
                        ui.ctx(),
                        sample_rect,
                        "Pack my box 0123",
                        role,
                        t.semantic.ink.primary,
                        Align2::LEFT_CENTER,
                        true,
                    );
                    ui.label(
                        RichText::new(info)
                            .font(theme::micro())
                            .color(t.semantic.ink.muted),
                    );
                });
            });
        }
        2 => {
            // Ink and accent.
            let s = &t.semantic.status;
            let list: [(&str, Color32); 12] = [
                ("ink.primary", t.semantic.ink.primary),
                ("ink.secondary", t.semantic.ink.secondary),
                ("ink.muted", t.semantic.ink.muted),
                ("ink.disabled", t.semantic.ink.disabled),
                ("ink.on_accent", t.semantic.ink.on_accent),
                ("ink.on_status", t.semantic.ink.on_status),
                ("ink.link", t.semantic.ink.link),
                ("accent.fill", s.accent.fill),
                ("accent.hover", s.accent.hover),
                ("accent.active", s.accent.active),
                ("accent.soft", s.accent.soft),
                ("accent.text", s.accent.text),
            ];
            grid(ui, list.len(), grid_metrics, |ui, index| {
                let (name, color) = list[index];
                colour_tile(ui, name, color, &[hex(color)]);
            });
        }
        3 => {
            // Status families: fill, soft and text values.
            let s = &t.semantic.status;
            let families = |index: usize| -> (&'static str, tokens::StatusRole) {
                match index {
                    0 => ("accent", s.accent),
                    1 => ("success", s.success),
                    2 => ("warning", s.warning),
                    3 => ("danger", s.danger),
                    _ => ("info", s.info),
                }
            };
            grid(ui, 5, grid_metrics, |ui, index| {
                let (name, family) = families(index);
                colour_tile(
                    ui,
                    name,
                    family.fill,
                    &[hex(family.soft), hex(family.text), hex(family.fill)],
                );
            });
        }
        4 => {
            // Gradient.
            let col = &t.components.color;
            let total_h = col.gradient_track.max(8.0) + col.gradient_stop.max(8.0) + 8.0;
            let width = grid_metrics.cell_w;
            grid(ui, 1, grid_metrics, |ui, _| {
                slot(ui, total_h, |ui| {
                    kit::gradient_field(
                        ui,
                        &mut demo.stops,
                        &mut demo.stop_selected,
                        "Gradient",
                        width,
                        true,
                    );
                });
            });
        }
        5 => {
            // Badges, pills and keys.
            let badge_h = c.badge.height.max(scale.control_h);
            grid(ui, 7, grid_metrics, |ui, index| {
                slot(ui, badge_h, |ui| match index {
                    0 => {
                        kit::badge(ui, "Neutral", Tone::Neutral);
                    }
                    1 => {
                        kit::badge(ui, "Live", Tone::Success);
                    }
                    2 => {
                        kit::badge(ui, "Draft", Tone::Warning);
                    }
                    3 => {
                        kit::badge(ui, "Failed", Tone::Danger);
                    }
                    4 => {
                        kit::badge(ui, "Note", Tone::Info);
                    }
                    5 => {
                        kit::status_pill(ui, "Exporting", Tone::Info, true);
                    }
                    _ => {
                        kit::status_pill(ui, "Ready", Tone::Success, true);
                    }
                });
            });
        }
        6 => {
            // Text and code: inputs, numbers and a code sample.
            let code_h = TypeRole::Code.line_height();
            grid(ui, 8, grid_metrics, |ui, index| match index {
                0 => {
                    slot(ui, input_h, |ui| {
                        kit::text_input(
                            ui,
                            key("wb_text"),
                            &mut demo.text,
                            kit::TextInputOptions::new(104.0).label("Name"),
                        );
                    });
                }
                1 => {
                    slot(ui, input_h, |ui| {
                        let mut invalid = "oak?".to_owned();
                        kit::text_input(
                            ui,
                            key("wb_error"),
                            &mut invalid,
                            kit::TextInputOptions::new(96.0)
                                .label("Invalid")
                                .error(true),
                        );
                    });
                }
                2 => {
                    slot(ui, input_h, |ui| {
                        let mut locked = "Locked".to_owned();
                        let _ = kit::text_input(
                            ui,
                            key("wb_disabled"),
                            &mut locked,
                            kit::TextInputOptions::new(88.0)
                                .label("Disabled")
                                .enabled(false),
                        );
                    });
                }
                3 => {
                    slot(ui, input_h, |ui| {
                        let mut strength = 0.75f64;
                        let _ = ui.add(
                            kit::Number::new(&mut strength)
                                .speed(0.01)
                                .range(0.0..=1.0)
                                .fixed_decimals(2)
                                .label("Strength"),
                        );
                    });
                }
                4 => {
                    slot(ui, input_h, |ui| {
                        let _ = ui.add(
                            kit::Number::new(&mut demo.number)
                                .speed(1.0)
                                .range(0.0..=100.0)
                                .suffix("%")
                                .label("Amount"),
                        );
                    });
                }
                5 => {
                    slot(ui, input_h, |ui| {
                        let _ = ui.add(
                            kit::Number::new(&mut demo.count)
                                .speed(1.0)
                                .range(0..=99)
                                .label("Levels"),
                        );
                    });
                }
                6 => {
                    slot(ui, input_h, |ui| {
                        let mut locked = 12u32;
                        let _ = ui.add(
                            kit::Number::new(&mut locked)
                                .range(0..=99)
                                .enabled(false)
                                .label("Disabled number"),
                        );
                    });
                }
                _ => {
                    slot(ui, code_h, |ui| {
                        ui.label(
                            RichText::new("let oak = Species::new(\"Oak\");")
                                .font(theme::code())
                                .color(t.semantic.ink.primary),
                        );
                    });
                }
            });
        }
        7 => {
            // Selection controls.
            grid(ui, 12, grid_metrics, |ui, index| {
                slot(ui, input_h, |ui| match index {
                    0 => {
                        let options = [
                            (0usize, "Summer"),
                            (1, "Autumn"),
                            (2, "Winter"),
                            (3, "Spring"),
                        ];
                        kit::select(ui, &mut demo.select, &options, 104.0, true, "Season");
                    }
                    1 => {
                        let species =
                            ["Oak", "Birch", "Maple", "Pine", "Willow"].map(str::to_owned);
                        kit::combobox(
                            ui,
                            &mut demo.combo,
                            &species,
                            104.0,
                            "Type to filter",
                            "Species",
                        );
                    }
                    2 => {
                        kit::checkbox(ui, &mut demo.check, "Checkbox");
                    }
                    3 => {
                        let mut off = false;
                        kit::checkbox(ui, &mut off, "Unchecked");
                    }
                    4 => {
                        let mut disabled = true;
                        kit::checkbox_with(
                            ui,
                            false,
                            &mut disabled,
                            "Disabled",
                            "Disabled checkboxes use the disabled tokens.",
                        );
                    }
                    5 => {
                        kit::radio_group(ui, &mut demo.radio, &["Dense", "Comfortable"], true);
                    }
                    6 => {
                        kit::switch(ui, &mut demo.switch, "Switch on");
                    }
                    7 => {
                        let mut off = false;
                        let _ = kit::switch(ui, &mut off, "Switch off");
                    }
                    8 => {
                        let mut seg = demo.tab.min(1);
                        let segments = [Segment::new("Lit"), Segment::new("Shade")];
                        if kit::segmented(ui, &mut seg, &segments, Some(112.0)).changed() {
                            demo.tab = seg;
                        }
                    }
                    9 => {
                        // The slider row with a track that fits the shared cell.
                        let inp = &t.components.input;
                        let label_w = typography::measure(ui.ctx(), "Strength", TypeRole::Body);
                        let value_sample = "1.00";
                        let value_w = typography::measure(ui.ctx(), value_sample, TypeRole::Data)
                            + 2.0 * inp.pad_x
                            + inp.stepper_w
                            + 4.0;
                        let row_spacing = 6.0;
                        let track =
                            (grid_metrics.cell_w - label_w - value_w - 2.0 * row_spacing - tb.gap)
                                .max(40.0);
                        kit::slider_row(
                            ui,
                            &mut demo.slider,
                            0.0..=1.0,
                            "Strength",
                            "",
                            2,
                            track,
                            48.0,
                        );
                    }
                    10 => {
                        kit::color_field(ui, &mut demo.color, "Leaf tint", true, 56.0);
                    }
                    _ => {
                        let mut disabled = [0.5, 0.5, 0.5];
                        let _ = kit::color_field(ui, &mut disabled, "Disabled colour", false, 56.0);
                    }
                });
            });
        }
        8 => {
            // Tabs.
            let tabs = [
                Tab::new("Leaf"),
                Tab::new("Branch"),
                Tab::new("Bark"),
                Tab::new("Masks"),
            ];
            let tab_h = c.tabs.height.max(scale.tab_h);
            grid(ui, 1, grid_metrics, |ui, _| {
                slot(ui, tab_h, |ui| {
                    kit::tab_bar(ui, &tabs, &mut demo.tab, true);
                });
            });
        }
        9 => {
            // Buttons.
            grid(ui, 7, grid_metrics, |ui, index| {
                slot(ui, c.button.height, |ui| match index {
                    0 => {
                        kit::button(ui, "Primary", ButtonKind::Primary);
                    }
                    1 => {
                        kit::button(ui, "Secondary", ButtonKind::Secondary);
                    }
                    2 => {
                        kit::button(ui, "Subtle", ButtonKind::Subtle);
                    }
                    3 => {
                        kit::button(ui, "Ghost", ButtonKind::Ghost);
                    }
                    4 => {
                        kit::button(ui, "Danger", ButtonKind::Danger);
                    }
                    5 => {
                        let _ = kit::button_with(
                            ui,
                            "Disabled",
                            ButtonKind::Secondary,
                            None,
                            false,
                            "Disabled buttons use the disabled tokens.",
                        );
                    }
                    _ => {
                        kit::tooltip(
                            kit::button(ui, "Tooltip", ButtonKind::Subtle),
                            "Tooltips use the components.tooltip tokens.",
                        );
                    }
                });
            });
        }
        10 => {
            // Property grid rows.
            let row_h = theme::row_height(t);
            grid(ui, 2, grid_metrics, |ui, index| {
                slot(ui, row_h.max(input_h), |ui| {
                    let label_col = kit::property_label_col(ui);
                    if index == 0 {
                        kit::property_row(ui, "Species", label_col, row_h, |ui| {
                            ui.label(
                                RichText::new("Quercus robur")
                                    .font(theme::body())
                                    .color(t.semantic.ink.primary),
                            );
                        });
                    } else {
                        kit::property_row(ui, "Density", label_col, row_h, |ui| {
                            let _ = ui.add(
                                kit::Number::new(&mut demo.number)
                                    .speed(1.0)
                                    .range(0.0..=100.0)
                                    .suffix("%")
                                    .label("Wood density"),
                            );
                        });
                    }
                });
            });
        }
        11 => {
            // Table.
            if let Some((col, asc)) = demo.table.sort {
                demo.rows.sort_by(|a, b| {
                    let order = if col == 0 {
                        a[0].cmp(&b[0])
                    } else {
                        let x: f64 = a[col].parse().unwrap_or(0.0);
                        let y: f64 = b[col].parse().unwrap_or(0.0);
                        x.total_cmp(&y)
                    };
                    if asc { order } else { order.reverse() }
                });
            }
            let columns = [
                kit::Column::new("Species", 104.0),
                kit::Column::new("Density", 72.0).numeric(),
                kit::Column::new("Seed", 56.0).numeric(),
            ];
            grid(ui, 1, grid_metrics, |ui, _| {
                slot(ui, grid_metrics.table_h, |ui| {
                    let table_w = ui.available_width();
                    ui.scope(|ui| {
                        ui.set_width(table_w);
                        let _ = kit::table(
                            ui,
                            "workbench_table",
                            &columns,
                            &demo.rows,
                            &mut demo.table,
                            true,
                            demo.rows.len() as f32 * tb.row,
                        );
                    });
                });
            });
        }
        12 => {
            // Split pane.
            let split_h = 3.0 * tb.row;
            grid(ui, 1, grid_metrics, |ui, _| {
                slot(ui, split_h, |ui| {
                    let (area, _) =
                        ui.allocate_exact_size(vec2(grid_metrics.cell_w, split_h), Sense::hover());
                    let min_left = t.core.radius.md + 2.0 * tb.pad;
                    let left_w = demo.split.min((area.width() - min_left).max(min_left));
                    let left = Rect::from_min_size(area.min, vec2(left_w, area.height()));
                    let right =
                        Rect::from_min_max(pos2(area.left() + left_w, area.top()), area.max);
                    let handle = Rect::from_center_size(
                        pos2(area.left() + left_w, area.center().y),
                        vec2(tb.gap * 2.0, area.height()),
                    );
                    let radius = kit::corner(t.components.button.radius);
                    ui.painter().rect_filled(
                        left.shrink(t.core.border.thin),
                        radius,
                        t.semantic.surface.sunken,
                    );
                    ui.painter().rect_filled(
                        right.shrink(t.core.border.thin),
                        radius,
                        t.semantic.surface.sunken,
                    );
                    ui.painter().line_segment(
                        [
                            pos2(handle.center().x, area.top()),
                            pos2(handle.center().x, area.bottom()),
                        ],
                        egui::Stroke::new(t.core.border.thin, t.semantic.border.subtle),
                    );
                    let _ = kit::split_pane(
                        ui,
                        handle,
                        true,
                        "Workbench split",
                        &mut demo.split,
                        min_left,
                        area.width() - min_left,
                        area.width() * 0.5,
                        false,
                    );
                });
            });
        }
        13 => {
            // States.
            grid(ui, 3, grid_metrics, |ui, index| {
                slot(ui, scale.control_h, |ui| match index {
                    0 => {
                        kit::spinner(ui, "Loading");
                    }
                    1 => {
                        let mut off = false;
                        kit::checkbox(ui, &mut off, "Unchecked");
                    }
                    _ => {
                        let mut disabled = true;
                        kit::checkbox_with(
                            ui,
                            false,
                            &mut disabled,
                            "Disabled",
                            "Disabled controls use the disabled tokens.",
                        );
                    }
                });
            });
        }
        14 => {
            // Empty and loading.
            let loading_h = c.loading.size + 16.0;
            grid(ui, 2, grid_metrics, |ui, index| {
                if index == 0 {
                    slot(ui, grid_metrics.empty_h, |ui| {
                        if kit::empty_state(
                            ui,
                            "No output yet",
                            "Run an export to see its files here.",
                            Some("Export"),
                        ) {
                            *dialog_open = true;
                        }
                    });
                } else {
                    slot(ui, loading_h, |ui| {
                        let _ = kit::loading_state(ui, "Loading preview…");
                    });
                }
            });
        }
        _ => {
            // Overlays and toasts.
            grid(ui, 3, grid_metrics, |ui, index| {
                slot(ui, c.button.height, |ui| match index {
                    0 => {
                        if kit::button(ui, "Open dialog", ButtonKind::Secondary).clicked() {
                            *dialog_open = true;
                        }
                    }
                    1 => {
                        if kit::button(ui, "Open drawer", ButtonKind::Secondary).clicked() {
                            *drawer_open = true;
                        }
                    }
                    _ => {
                        if kit::button(ui, "Show toast", ButtonKind::Subtle).clicked() {
                            ui.ctx()
                                .data_mut(|d| d.insert_temp(key("want_toast"), true));
                        }
                    }
                });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn workbench_spacing_has_no_one_off_numbers() {
        let source = include_str!("workbench.rs");
        for (index, line) in source.lines().enumerate() {
            let code = line.trim();
            if code.starts_with("//") {
                continue;
            }
            let spacing_call = code.contains("add_space(")
                || code.contains("item_spacing")
                || code.contains("Margin::same(")
                || code.contains("Margin::symmetric(");
            if !spacing_call {
                continue;
            }
            assert!(
                !has_number_literal(code),
                "line {} uses a numeric spacing literal: {code}",
                index + 1
            );
        }
    }

    /// True for `4`, `4.0`, `0.5` and false for `vec2(...)` and `tb.gap`.
    fn has_number_literal(code: &str) -> bool {
        let bytes = code.as_bytes();
        for (i, byte) in bytes.iter().enumerate() {
            if !byte.is_ascii_digit() {
                continue;
            }
            let prev_ident =
                i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if prev_ident {
                continue;
            }
            let next = bytes.get(i + 1).copied().unwrap_or(b' ');
            let next_ident = next.is_ascii_alphanumeric() || next == b'_';
            if next == b'.' || next.is_ascii_digit() || !next_ident {
                return true;
            }
        }
        false
    }
}
