//! The workbench: every primitive in every state, at both densities and in
//! both themes, with the token names printed beside each group. Reach it
//! from Window → Workbench; "Back to Grove" returns to the shell.

use crate::app::AppState;
use crate::theme::{self, ThemeMode};
use crate::ui::kit::{self, ButtonKind, GradientStop, Segment, Tab, TableState, Tone};
use crate::ui::tokens::{self, Density};
use eframe::egui;
use egui::{Rect, RichText, Sense, Ui, pos2, vec2};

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

/// Draw the workbench view into `ui`.
pub fn draw(state: &mut AppState, ui: &mut Ui) {
    let restore = tokens::tokens(ui);
    let t = restore;
    let full = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(full, 0.0, t.semantic.surface.canvas);
    let mut demos: Vec<Demo> = ui
        .data(|d| d.get_temp::<Vec<Demo>>(demo_key()))
        .unwrap_or_else(|| (0..4).map(|_| Demo::default()).collect());
    if demos.len() != 4 {
        demos = (0..4).map(|_| Demo::default()).collect();
    }
    let mut dialog_open = ui
        .data(|d| d.get_temp::<bool>(key("dialog_open")))
        .unwrap_or(false);
    let mut drawer_open = ui
        .data(|d| d.get_temp::<bool>(key("drawer_open")))
        .unwrap_or(false);

    // Header.
    let header = Rect::from_min_size(full.min, vec2(full.width(), 46.0));
    ui.painter()
        .rect_filled(header, 0.0, t.semantic.surface.panel);
    ui.painter().rect_filled(
        Rect::from_min_size(
            pos2(header.left(), header.bottom() - 1.0),
            vec2(header.width(), 1.0),
        ),
        0.0,
        t.semantic.border.subtle,
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(header.shrink2(vec2(12.0, 8.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.label(
                RichText::new("Workbench")
                    .font(theme::display())
                    .color(t.semantic.ink.primary),
            );
            ui.label(
                RichText::new(
                    "Light and dark · dense and comfortable · token names beside each group",
                )
                .font(theme::caption())
                .color(t.semantic.ink.secondary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::button(ui, "Back to Grove", ButtonKind::Primary).clicked() {
                    state.workbench_open = false;
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    state.workbench_open = false;
                }
            });
        },
    );

    // Gallery.
    let body = Rect::from_min_max(pos2(full.left(), header.bottom()), full.max);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body.shrink2(vec2(12.0, 8.0)))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(body);
    egui::ScrollArea::vertical()
        .id_salt("grove_workbench_scroll")
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let mut index = 0usize;
            // The active app theme comes first, so a dark app opens on the
            // dark specimens and a light app on the light ones.
            let modes = if state.theme.mode.is_dark() {
                [ThemeMode::Dark, ThemeMode::Light]
            } else {
                [ThemeMode::Light, ThemeMode::Dark]
            };
            for mode in modes {
                for density in Density::ALL {
                    let variant = tokens::Theme::with(mode.to_tokens(), density, false);
                    let label = format!(
                        "{} · {}",
                        mode.label(),
                        match density {
                            Density::Dense => "Dense",
                            Density::Comfortable => "Comfortable",
                        }
                    );
                    let frame = egui::Frame::new()
                        .fill(variant.semantic.surface.panel)
                        .stroke(egui::Stroke::new(1.0, variant.semantic.border.default))
                        .corner_radius(8)
                        .inner_margin(egui::Margin::same(10));
                    let inner = frame.show(ui, |ui| {
                        tokens::set_current(ui.ctx(), variant);
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(&label)
                                .font(theme::heading())
                                .color(variant.semantic.ink.primary),
                        );
                        gallery(
                            ui,
                            &mut demos[index],
                            &variant,
                            &mut dialog_open,
                            &mut drawer_open,
                        );
                    });
                    tokens::set_current(ui.ctx(), restore);
                    let _ = inner;
                    index += 1;
                }
            }
        });

    ui.data_mut(|d| d.insert_temp(demo_key(), demos));
    ui.data_mut(|d| d.insert_temp(key("dialog_open"), dialog_open));
    ui.data_mut(|d| d.insert_temp(key("drawer_open"), drawer_open));

    // Live overlays, drawn once over the whole workbench.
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
                ui.add_space(6.0);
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
            ui.label(RichText::new("The dialog traps Tab inside while it is open and returns focus to the button that opened it.").font(theme::body()));
            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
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

fn card(ui: &mut Ui, title: &str, token_names: &str, add: impl FnOnce(&mut Ui)) {
    let t = tokens::tokens(ui);
    let frame = egui::Frame::new()
        .fill(t.semantic.surface.raised)
        .stroke(egui::Stroke::new(1.0, t.semantic.border.subtle))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(6));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(title)
                    .font(theme::body_strong())
                    .color(t.semantic.ink.primary),
            );
            ui.label(
                RichText::new(token_names)
                    .font(theme::micro())
                    .color(t.semantic.ink.muted),
            );
        });
        ui.add_space(2.0);
        add(ui);
    });
}

fn gallery(
    ui: &mut Ui,
    demo: &mut Demo,
    variant: &tokens::Theme,
    dialog_open: &mut bool,
    drawer_open: &mut bool,
) {
    let t = variant;
    ui.add_space(4.0);

    // ---- tokens ------------------------------------------------------------
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (name, color) in [
            ("surface.canvas", t.semantic.surface.canvas),
            ("surface.panel", t.semantic.surface.panel),
            ("surface.raised", t.semantic.surface.raised),
            ("surface.sunken", t.semantic.surface.sunken),
            ("surface.overlay", t.semantic.surface.overlay),
            ("ink.primary", t.semantic.ink.primary),
            ("ink.secondary", t.semantic.ink.secondary),
            ("ink.muted", t.semantic.ink.muted),
            ("border.default", t.semantic.border.default),
            ("status.accent", t.semantic.status.accent.fill),
            ("status.success", t.semantic.status.success.fill),
            ("status.warning", t.semantic.status.warning.fill),
            ("status.danger", t.semantic.status.danger.fill),
            ("status.info", t.semantic.status.info.fill),
        ] {
            let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
            ui.painter().rect_filled(rect, 3.0, color);
            ui.painter().rect_stroke(
                rect,
                3.0,
                egui::Stroke::new(1.0, t.semantic.border.strong),
                egui::StrokeKind::Inside,
            );
            ui.label(
                RichText::new(name)
                    .font(theme::micro())
                    .color(t.semantic.ink.secondary),
            );
        }
    });

    // ---- buttons -----------------------------------------------------------
    card(
        ui,
        "Buttons",
        "components.button.{primary,secondary,subtle,ghost,danger}.{bg,hover,active,fg,border} · .disabled_* · .radius · .height · .pad_x",
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                kit::button(ui, "Primary", ButtonKind::Primary);
                kit::button(ui, "Secondary", ButtonKind::Secondary);
                kit::button(ui, "Subtle", ButtonKind::Subtle);
                kit::button(ui, "Ghost", ButtonKind::Ghost);
                kit::button(ui, "Danger", ButtonKind::Danger);
                kit::button_with(
                    ui,
                    "Disabled",
                    ButtonKind::Primary,
                    None,
                    false,
                    "Disabled buttons explain why on hover.",
                );
            });
            ui.add_space(2.0);
            ui.label(
                RichText::new("Hover, press and Tab to see the focus ring; disabled shows the disabled tokens.")
                    .font(theme::micro())
                    .color(t.semantic.ink.muted),
            );
        },
    );

    // ---- text and numeric inputs ------------------------------------------
    card(
        ui,
        "Text and numeric inputs",
        "components.input.{bg,bg_hover,bg_focus,bg_disabled,bg_error,fg,placeholder,border,border_focus,border_error,radius,height,pad_x,stepper_w,value_w}",
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                let id = ui.next_auto_id();
                ui.skip_ahead_auto_ids(1);
                kit::text_input(
                    ui,
                    id,
                    &mut demo.text,
                    kit::TextInputOptions::new(140.0)
                        .label("Species name")
                        .hint("Species name"),
                );
                let id = ui.next_auto_id();
                ui.skip_ahead_auto_ids(1);
                kit::text_input(
                    ui,
                    id,
                    &mut demo.text.clone(),
                    kit::TextInputOptions::new(120.0)
                        .label("Error field")
                        .error(true),
                );
                let id = ui.next_auto_id();
                ui.skip_ahead_auto_ids(1);
                kit::text_input(
                    ui,
                    id,
                    &mut demo.text.clone(),
                    kit::TextInputOptions::new(120.0)
                        .label("Disabled field")
                        .enabled(false),
                );
                ui.add(
                    kit::Number::new(&mut demo.number)
                        .speed(1.0)
                        .range(0.0..=100.0)
                        .fixed_decimals(0)
                        .suffix("%")
                        .label("Strength"),
                );
                ui.add(
                    kit::Number::new(&mut demo.count)
                        .speed(0.2)
                        .range(1..=16)
                        .label("Levels"),
                );
                ui.add(
                    kit::Number::new(&mut demo.number)
                        .speed(0.1)
                        .range(0.0..=100.0)
                        .enabled(false)
                        .label("Disabled number"),
                );
            });
            ui.label(
                RichText::new(
                    "Text: default · error · disabled placeholder. Number: percent · integer steps · decimals · disabled.",
                )
                .font(theme::micro())
                .color(t.semantic.ink.muted),
            );
        },
    );

    // ---- select, combobox, checkbox, radio, switch -------------------------
    card(
        ui,
        "Selection controls",
        "components.select.* · components.checkbox.* · components.radio.* · components.switch.* · components.segmented.*",
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                let options = [
                    (0usize, "Summer"),
                    (1, "Autumn"),
                    (2, "Winter"),
                    (3, "Spring"),
                ];
                let mut muted = 1usize;
                kit::select(ui, &mut demo.select, &options, 110.0, true, "Season");
                kit::select(ui, &mut muted, &options, 110.0, false, "Disabled select");
                let species = ["Oak", "Birch", "Maple", "Pine", "Willow"].map(str::to_owned);
                kit::combobox(
                    ui,
                    &mut demo.combo,
                    &species,
                    120.0,
                    "Type to filter",
                    "Species",
                );
                kit::checkbox(ui, &mut demo.check, "Checkbox");
                let mut off = false;
                kit::checkbox(ui, &mut off, "Unchecked");
                let mut disabled = true;
                kit::checkbox_with(
                    ui,
                    false,
                    &mut disabled,
                    "Disabled",
                    "Disabled checkboxes use the disabled tokens.",
                );
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(12.0, 6.0);
                kit::radio_group(ui, &mut demo.radio, &["Dense", "Comfortable"], true);
                kit::switch(ui, &mut demo.switch, "Switch on");
                let mut off = false;
                let _ = kit::switch(ui, &mut off, "Switch off");
                let mut seg = demo.tab.min(1);
                let segments = [Segment::new("Lit"), Segment::new("Shade")];
                if kit::segmented(ui, &mut seg, &segments, Some(120.0)).changed() {
                    demo.tab = seg;
                }
            });
        },
    );

    // ---- slider, colour, gradient -----------------------------------------
    card(
        ui,
        "Sliders, colour and gradient",
        "components.slider.{track_bg,track_fill,thumb,thumb_fg,thumb_border,value_w} · components.color.*",
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(10.0, 6.0);
                ui.scope(|ui| {
                    ui.set_width(250.0);
                    kit::slider_row(
                        ui,
                        &mut demo.slider,
                        0.0..=1.0,
                        "Strength",
                        "",
                        2,
                        110.0,
                        48.0,
                    );
                });
                kit::color_field(ui, &mut demo.color, "Leaf tint", true, 56.0);
                let mut disabled_color = [0.5, 0.5, 0.5];
                kit::color_field(ui, &mut disabled_color, "Disabled colour", false, 56.0);
                ui.scope(|ui| {
                    ui.set_width(260.0);
                    kit::gradient_field(
                        ui,
                        &mut demo.stops,
                        &mut demo.stop_selected,
                        "Gradient",
                        240.0,
                        true,
                    );
                });
            });
            ui.label(
                RichText::new(
                    "Slider row: label · track · value box. Colour: enabled · disabled. Gradient: two stops, the selected stop ringed.",
                )
                .font(theme::micro())
                .color(t.semantic.ink.muted),
            );
        },
    );

    // ---- tabs, table, split pane ------------------------------------------
    card(
        ui,
        "Tabs, table and split pane",
        "components.tabs.* · components.table.* · components.split.*",
        |ui| {
            let tabs = [
                Tab::new("Leaf"),
                Tab::new("Branch"),
                Tab::new("Bark"),
                Tab::new("Masks"),
            ];
            kit::tab_bar(ui, &tabs, &mut demo.tab, true);
            let columns = [
                kit::Column::new("Species", 110.0),
                kit::Column::new("Density", 80.0).numeric(),
                kit::Column::new("Seed", 70.0).numeric(),
            ];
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
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.vertical(|ui| {
                    ui.scope(|ui| {
                        ui.set_width(300.0);
                        kit::table(
                            ui,
                            "workbench_table",
                            &columns,
                            &demo.rows,
                            &mut demo.table,
                            true,
                            110.0,
                        );
                    });
                    ui.label(
                        RichText::new(
                            "Table: sortable header, resizable columns, striped rows, selected row, tabular numerals.",
                        )
                        .font(theme::micro())
                        .color(t.semantic.ink.muted),
                    );
                });
                ui.vertical(|ui| {
                    ui.add_space(2.0);
                    let (area, _) = ui.allocate_exact_size(vec2(300.0, 76.0), Sense::hover());
                    let left = Rect::from_min_size(area.min, vec2(demo.split.min(280.0), area.height()));
                    let right = Rect::from_min_max(
                        pos2(area.left() + demo.split.min(280.0), area.top()),
                        area.max,
                    );
                    let handle = Rect::from_center_size(
                        pos2(area.left() + demo.split.min(280.0), area.center().y),
                        vec2(8.0, area.height()),
                    );
                    ui.painter()
                        .rect_filled(left.shrink(1.0), 4.0, t.semantic.surface.sunken);
                    ui.painter()
                        .rect_filled(right.shrink(1.0), 4.0, t.semantic.surface.sunken);
                    let _ = kit::split_pane(
                        ui,
                        handle,
                        true,
                        "Workbench split",
                        &mut demo.split,
                        60.0,
                        260.0,
                        180.0,
                        false,
                    );
                    ui.label(
                        RichText::new(
                            "Split pane: drag, double-click to reset, or Tab to the handle and use the arrows.",
                        )
                        .font(theme::micro())
                        .color(t.semantic.ink.muted),
                    );
                });
            });
        },
    );

    // ---- feedback and overlays ---------------------------------------------
    card(
        ui,
        "Badges, loading, empty, tooltips, overlays",
        "components.badge.* · components.tooltip.* · components.toast.* · components.dialog.* · components.drawer.* · components.empty.* · components.loading.*",
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                kit::badge(ui, "Neutral", Tone::Neutral);
                kit::badge(ui, "Live", Tone::Success);
                kit::badge(ui, "Draft", Tone::Warning);
                kit::status_pill(ui, "Exporting", Tone::Info, true);
                kit::status_pill(ui, "Ready", Tone::Success, true);
                kit::spinner(ui, "Working");
            });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
                kit::tooltip(
                    kit::button(ui, "Hover for a tooltip", ButtonKind::Subtle),
                    "Tooltips use the components.tooltip tokens.",
                );
                if kit::button(ui, "Open dialog", ButtonKind::Secondary).clicked() {
                    *dialog_open = true;
                }
                if kit::button(ui, "Open drawer", ButtonKind::Secondary).clicked() {
                    *drawer_open = true;
                }
                if kit::button(ui, "Show toast", ButtonKind::Subtle).clicked() {
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(key("want_toast"), true));
                }
                let _ = kit::loading_state(ui, "Loading preview…");
            });
            ui.add_space(4.0);
            ui.scope(|ui| {
                ui.set_width(260.0);
                if kit::empty_state(
                    ui,
                    "No output yet",
                    "Run an export to see its files here.",
                    Some("Export"),
                ) {
                    *dialog_open = true;
                }
            });
        },
    );
}
