//! The workbench: a live specimen of every Grove primitive and state in the
//! active theme and density. Reach it from Window → Workbench; "Back to Grove"
//! returns to the shell. All spacing reads `components.toolbar`: one gap in
//! every control row, one pad around the pane, and the row token for lists.
//! At 1440x900 the gallery fits without scrolling in both densities.

use crate::app::AppState;
use crate::theme::{self, ThemeMode};
use crate::ui::kit::{self, ButtonKind, GradientStop, Segment, Tab, TableState, Tone};
use crate::ui::tokens::{self, Density};
use crate::ui::typography;
use crate::ui::typography::TypeRole;
use eframe::egui;
use egui::{Align2, Color32, Rect, RichText, Sense, Ui, pos2, vec2};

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

/// The id under which the workbench stores whether the gallery scrolled this
/// frame. The fit test reads it after `draw`.
pub fn scrolls_id() -> egui::Id {
    key("scrolls")
}

/// Draw the workbench view into `ui`.
pub fn draw(state: &mut AppState, ui: &mut Ui) {
    let t = tokens::tokens(ui);
    let full = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(full, 0.0, t.semantic.surface.canvas);
    let tb = t.components.toolbar;
    let scale = t.density_scale();
    let pane = full.shrink(tb.pad);

    // Header: one row height (the density control height) for the title, the
    // theme toggle, the density switch and the Back button.
    let header_rect = Rect::from_min_size(pane.min, vec2(pane.width(), scale.control_h));
    let mut header = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(header_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    header.spacing_mut().item_spacing.x = tb.gap;
    header.label(
        RichText::new("Workbench")
            .font(theme::heading())
            .color(t.semantic.ink.primary),
    );
    header.label(
        RichText::new("Live specimen of every primitive and state")
            .font(theme::caption())
            .color(t.semantic.ink.secondary),
    );
    header.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = tb.gap;
        if kit::button(ui, "Back to Grove", ButtonKind::Primary).clicked() {
            state.workbench_open = false;
        }
        let theme_label = if state.theme_mode == ThemeMode::Dark {
            "Theme: Dark"
        } else {
            "Theme: Light"
        };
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
        let segments = [Segment::new("Dense"), Segment::new("Comfortable")];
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
            RichText::new(format!("{:.0} px controls", scale.control_h))
                .font(theme::micro())
                .color(t.semantic.ink.muted),
        );
    });
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.workbench_open = false;
    }

    // A hairline rule under the header, then the gallery body on the same gap.
    let rule = Rect::from_min_size(
        pos2(pane.left(), header_rect.bottom() + tb.gap),
        vec2(pane.width(), t.core.border.thin),
    );
    ui.painter()
        .rect_filled(rule, 0.0, t.semantic.border.subtle);
    let body = Rect::from_min_max(pos2(pane.left(), rule.bottom() + tb.gap), pane.max);
    draw_gallery_section(state, ui, body, "grove_workbench_scroll", true);
}

/// Draw the specimen gallery and its live overlays inside `body`. The
/// Workbench and the Settings screen use this same gallery. `salt` names the
/// scroll area state.
pub(super) fn draw_gallery_section(
    state: &mut AppState,
    ui: &mut Ui,
    body: Rect,
    salt: &str,
    track_scroll: bool,
) {
    let t = tokens::tokens(ui);
    let tb = t.components.toolbar;
    let mut demo = ui
        .data(|d| d.get_temp::<Demo>(demo_key()))
        .unwrap_or_default();
    let mut dialog_open = ui
        .data(|d| d.get_temp::<bool>(key("dialog_open")))
        .unwrap_or(false);
    let mut drawer_open = ui
        .data(|d| d.get_temp::<bool>(key("drawer_open")))
        .unwrap_or(false);
    let mut body_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let output = egui::ScrollArea::vertical()
        .id_salt(salt.to_owned())
        .auto_shrink([false, false])
        .show_viewport(&mut body_ui, |ui, viewport| {
            ui.spacing_mut().item_spacing = vec2(tb.gap, tb.gap);
            ui.set_width(viewport.width());
            display_gallery(ui, &mut demo, &t, &mut dialog_open, &mut drawer_open);
        });
    if track_scroll {
        let scrolls = output.content_size.y > output.inner_rect.height() + 0.5;
        ui.data_mut(|d| d.insert_temp(scrolls_id(), scrolls));
    }
    ui.data_mut(|d| d.insert_temp(demo_key(), demo));
    ui.data_mut(|d| d.insert_temp(key("dialog_open"), dialog_open));
    ui.data_mut(|d| d.insert_temp(key("drawer_open"), drawer_open));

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
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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

/// Draw the gallery into the current scroll body, with no scroll area of its
/// own. The Settings screen places it under the settings band.
pub(super) fn gallery_inline(_state: &mut AppState, ui: &mut Ui) {
    let t = tokens::tokens(ui);
    let mut demo = ui
        .data(|d| d.get_temp::<Demo>(demo_key()))
        .unwrap_or_default();
    let mut dialog_open = false;
    let mut drawer_open = false;
    ui.spacing_mut().item_spacing = vec2(t.components.toolbar.gap, t.components.toolbar.gap);
    display_gallery(ui, &mut demo, &t, &mut dialog_open, &mut drawer_open);
    ui.data_mut(|d| {
        d.insert_temp(demo_key(), demo);
        d.insert_temp(key("dialog_open"), false);
        d.insert_temp(key("drawer_open"), false);
        d.remove_temp::<bool>(key("want_toast"));
    });
}

// ---- gallery ----------------------------------------------------------------

fn display_gallery(
    ui: &mut Ui,
    demo: &mut Demo,
    t: &tokens::Theme,
    dialog_open: &mut bool,
    drawer_open: &mut bool,
) {
    let tb = t.components.toolbar;
    ui.spacing_mut().item_spacing = vec2(tb.gap, tb.gap);
    ui.columns(4, |cols| {
        column_surfaces(&mut cols[0], demo, t, dialog_open);
        column_colour(&mut cols[1], demo, t);
        column_controls(&mut cols[2], demo, t);
        column_data(&mut cols[3], demo, t, dialog_open, drawer_open);
    });
}

/// A column heading in the micro role, the way every specimen group starts.
fn caption(ui: &mut Ui, title: &str) {
    let t = tokens::tokens(ui);
    ui.label(
        RichText::new(title)
            .font(theme::micro())
            .color(t.semantic.ink.muted),
    );
}

/// One row of controls on the shared gap token: the only horizontal spacing
/// used in the gallery.
fn controls_row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let tb = theme::toolbar(ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(tb.gap, tb.gap);
        add(ui);
    });
}

fn wrapped_row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let tb = theme::toolbar(ui);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(tb.gap, tb.gap);
        add(ui);
    });
}

/// A row of a fixed height on the shared list row token.
fn token_row(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui)) {
    let tb = theme::toolbar(ui);
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        vec2(width, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = tb.gap;
            ui.set_max_width(width);
            add(ui);
        },
    );
}

fn paint_swatch(ui: &mut Ui, color: Color32, size: egui::Vec2) {
    let t = tokens::tokens(ui);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let radius = kit::corner(t.components.color.swatch_radius.min(size.y * 0.5));
    ui.painter().rect_filled(rect, radius, color);
    ui.painter().rect_stroke(
        rect,
        radius,
        egui::Stroke::new(t.core.border.thin, t.semantic.border.strong),
        egui::StrokeKind::Inside,
    );
}

fn hex(color: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b())
}

fn swatch_dot(t: &tokens::Theme) -> f32 {
    (t.density_scale().row_h - t.components.toolbar.gap).max(t.components.toolbar.gap * 2.0)
}

fn colour_cell(ui: &mut Ui, width: f32, name: &str, color: Color32) {
    let t = tokens::tokens(ui);
    let tb = t.components.toolbar;
    let height = tb.row;
    let dot = swatch_dot(&t);
    ui.allocate_ui_with_layout(
        vec2(width, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = tb.gap;
            ui.set_max_width(width);
            paint_swatch(ui, color, vec2(dot, dot));
            // The name truncates and the hex stays right-aligned, so the two
            // never overlap when the column is narrow.
            let hex_text = hex(color);
            let hex_w = typography::measure(ui.ctx(), &hex_text, TypeRole::Micro);
            let name_w = (width - dot - 2.0 * tb.gap - hex_w).max(12.0);
            let (name_rect, _) = ui.allocate_exact_size(vec2(name_w, height), Sense::hover());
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
            let (hex_rect, _) = ui.allocate_exact_size(vec2(hex_w, height), Sense::hover());
            typography::paint_in(
                ui.painter(),
                ui.ctx(),
                hex_rect,
                &hex_text,
                TypeRole::Micro,
                t.semantic.ink.muted,
                Align2::RIGHT_CENTER,
                true,
            );
        },
    );
}

fn column_surfaces(ui: &mut Ui, _demo: &mut Demo, t: &tokens::Theme, dialog_open: &mut bool) {
    let tb = t.components.toolbar;
    let scale = t.density_scale();

    caption(ui, "SURFACES");
    let chip = vec2(
        (scale.icon * 2.0).max(20.0),
        (scale.icon + tb.gap).max(14.0),
    );
    wrapped_row(ui, |ui| {
        for (_, color) in t.semantic.surface.all() {
            paint_swatch(ui, color, chip);
        }
    });

    caption(ui, "TYPOGRAPHY");
    for role in TypeRole::ALL {
        let h = role.line_height().max(tb.row);
        let info = format!(
            "{} {:.0}/{:.0}",
            role.name(),
            role.size(),
            role.line_height()
        );
        let info_w = typography::measure(ui.ctx(), &info, TypeRole::Micro);
        token_row(ui, h, |ui| {
            let sample_w = (ui.available_width() - info_w - tb.gap).max(20.0);
            let (sample_rect, _) = ui.allocate_exact_size(vec2(sample_w, h), Sense::hover());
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
            let (info_rect, _) = ui.allocate_exact_size(vec2(info_w, h), Sense::hover());
            typography::paint_in(
                ui.painter(),
                ui.ctx(),
                info_rect,
                &info,
                TypeRole::Micro,
                t.semantic.ink.muted,
                Align2::RIGHT_CENTER,
                true,
            );
        });
    }

    caption(ui, "STATES");
    controls_row(ui, |ui| {
        let _ = kit::spinner(ui, "Loading");
        let mut off = false;
        let _ = kit::checkbox(ui, &mut off, "Unchecked");
        let mut disabled = true;
        let _ = kit::checkbox_with(
            ui,
            false,
            &mut disabled,
            "Disabled",
            "Disabled controls use the disabled tokens.",
        );
    });
    if kit::empty_state(
        ui,
        "No output yet",
        "Run an export to see its files here.",
        Some("Export"),
    ) {
        *dialog_open = true;
    }
}

fn column_colour(ui: &mut Ui, demo: &mut Demo, t: &tokens::Theme) {
    let tb = t.components.toolbar;
    let s = &t.semantic.status;

    caption(ui, "INK AND ACCENT");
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
    let cell_w = ((ui.available_width() - tb.gap) * 0.5).floor().max(40.0);
    for pair in list.chunks(2) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = tb.gap;
            for (name, color) in pair {
                colour_cell(ui, cell_w, name, *color);
            }
        });
    }

    caption(ui, "STATUS");
    let dot = swatch_dot(t);
    for (name, family) in [
        ("accent", &s.accent),
        ("success", &s.success),
        ("warning", &s.warning),
        ("danger", &s.danger),
        ("info", &s.info),
    ] {
        let family = *family;
        token_row(ui, tb.row, |ui| {
            paint_swatch(ui, family.fill, vec2(dot, dot));
            ui.label(
                RichText::new(name)
                    .font(theme::caption())
                    .color(t.semantic.ink.secondary),
            );
            ui.label(
                RichText::new(hex(family.fill))
                    .font(theme::micro())
                    .color(t.semantic.ink.muted),
            );
            ui.label(
                RichText::new(hex(family.soft))
                    .font(theme::micro())
                    .color(t.semantic.ink.muted),
            );
            ui.label(
                RichText::new(hex(family.text))
                    .font(theme::micro())
                    .color(t.semantic.ink.secondary),
            );
        });
    }

    caption(ui, "GRADIENT");
    let width = ui.available_width();
    ui.scope(|ui| {
        ui.set_width(width);
        let track_w = (width - 2.0 * t.components.color.swatch_w).max(80.0);
        kit::gradient_field(
            ui,
            &mut demo.stops,
            &mut demo.stop_selected,
            "Gradient",
            track_w,
            true,
        );
    });
}

fn column_controls(ui: &mut Ui, demo: &mut Demo, t: &tokens::Theme) {
    caption(ui, "BADGES, PILLS AND KEYS");
    wrapped_row(ui, |ui| {
        kit::badge(ui, "Neutral", Tone::Neutral);
        kit::badge(ui, "Live", Tone::Success);
        kit::badge(ui, "Draft", Tone::Warning);
        kit::badge(ui, "Failed", Tone::Danger);
        kit::badge(ui, "Note", Tone::Info);
        kit::status_pill(ui, "Exporting", Tone::Info, true);
        kit::status_pill(ui, "Ready", Tone::Success, true);
    });

    caption(ui, "TEXT AND CODE");
    wrapped_row(ui, |ui| {
        kit::text_input(
            ui,
            key("wb_text"),
            &mut demo.text,
            kit::TextInputOptions::new(104.0).label("Name"),
        );
        let mut invalid = "oak?".to_owned();
        kit::text_input(
            ui,
            key("wb_error"),
            &mut invalid,
            kit::TextInputOptions::new(96.0)
                .label("Invalid")
                .error(true),
        );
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
    wrapped_row(ui, |ui| {
        let mut strength = 0.75f64;
        let _ = ui.add(
            kit::Number::new(&mut strength)
                .speed(0.01)
                .range(0.0..=1.0)
                .fixed_decimals(2)
                .label("Strength"),
        );
        let _ = ui.add(
            kit::Number::new(&mut demo.number)
                .speed(1.0)
                .range(0.0..=100.0)
                .suffix("%")
                .label("Amount"),
        );
        let _ = ui.add(
            kit::Number::new(&mut demo.count)
                .speed(1.0)
                .range(0..=99)
                .label("Levels"),
        );
        let mut locked = 12u32;
        let _ = ui.add(
            kit::Number::new(&mut locked)
                .range(0..=99)
                .enabled(false)
                .label("Disabled number"),
        );
    });
    ui.label(
        RichText::new("let oak = Species::new(\"Oak\");")
            .font(theme::code())
            .color(t.semantic.ink.primary),
    );

    caption(ui, "SELECTION");
    wrapped_row(ui, |ui| {
        let options = [
            (0usize, "Summer"),
            (1, "Autumn"),
            (2, "Winter"),
            (3, "Spring"),
        ];
        kit::select(ui, &mut demo.select, &options, 104.0, true, "Season");
        let species = ["Oak", "Birch", "Maple", "Pine", "Willow"].map(str::to_owned);
        kit::combobox(
            ui,
            &mut demo.combo,
            &species,
            104.0,
            "Type to filter",
            "Species",
        );
    });
    wrapped_row(ui, |ui| {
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
    wrapped_row(ui, |ui| {
        kit::radio_group(ui, &mut demo.radio, &["Dense", "Comfortable"], true);
    });
    wrapped_row(ui, |ui| {
        kit::switch(ui, &mut demo.switch, "Switch on");
        let mut off = false;
        let _ = kit::switch(ui, &mut off, "Switch off");
    });
    wrapped_row(ui, |ui| {
        let mut seg = demo.tab.min(1);
        let segments = [Segment::new("Lit"), Segment::new("Shade")];
        if kit::segmented(ui, &mut seg, &segments, Some(112.0)).changed() {
            demo.tab = seg;
        }
    });
    ui.scope(|ui| {
        let width = ui.available_width().min(260.0);
        ui.set_width(width);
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
    wrapped_row(ui, |ui| {
        kit::color_field(ui, &mut demo.color, "Leaf tint", true, 56.0);
        let mut disabled = [0.5, 0.5, 0.5];
        let _ = kit::color_field(ui, &mut disabled, "Disabled colour", false, 56.0);
    });

    caption(ui, "TABS");
    let tabs = [
        Tab::new("Leaf"),
        Tab::new("Branch"),
        Tab::new("Bark"),
        Tab::new("Masks"),
    ];
    kit::tab_bar(ui, &tabs, &mut demo.tab, true);
}

fn column_data(
    ui: &mut Ui,
    demo: &mut Demo,
    t: &tokens::Theme,
    dialog_open: &mut bool,
    drawer_open: &mut bool,
) {
    let tb = t.components.toolbar;
    let scale = t.density_scale();

    caption(ui, "BUTTONS");
    wrapped_row(ui, |ui| {
        kit::button(ui, "Primary", ButtonKind::Primary);
        kit::button(ui, "Secondary", ButtonKind::Secondary);
        kit::button(ui, "Subtle", ButtonKind::Subtle);
        kit::button(ui, "Ghost", ButtonKind::Ghost);
        kit::button(ui, "Danger", ButtonKind::Danger);
    });
    wrapped_row(ui, |ui| {
        let _ = kit::button_with(
            ui,
            "Disabled",
            ButtonKind::Secondary,
            None,
            false,
            "Disabled buttons use the disabled tokens.",
        );
        kit::tooltip(
            kit::button(ui, "Tooltip", ButtonKind::Subtle),
            "Tooltips use the components.tooltip tokens.",
        );
    });

    caption(ui, "PROPERTY GRID");
    let label_col = kit::property_label_col(ui);
    let row_h = theme::row_height(t);
    kit::property_row(ui, "Species", label_col, row_h, |ui| {
        ui.label(
            RichText::new("Quercus robur")
                .font(theme::body())
                .color(t.semantic.ink.primary),
        );
    });
    kit::property_row(ui, "Density", label_col, row_h, |ui| {
        let _ = ui.add(
            kit::Number::new(&mut demo.number)
                .speed(1.0)
                .range(0.0..=100.0)
                .suffix("%")
                .label("Wood density"),
        );
    });

    caption(ui, "TABLE");
    let columns = [
        kit::Column::new("Species", 104.0),
        kit::Column::new("Density", 72.0).numeric(),
        kit::Column::new("Seed", 56.0).numeric(),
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

    caption(ui, "SPLIT PANE");
    let (area, _) = ui.allocate_exact_size(vec2(table_w, 3.0 * tb.row), Sense::hover());
    let min_left = t.core.radius.md + 2.0 * tb.pad;
    let left_w = demo.split.min((area.width() - min_left).max(min_left));
    let left = Rect::from_min_size(area.min, vec2(left_w, area.height()));
    let right = Rect::from_min_max(pos2(area.left() + left_w, area.top()), area.max);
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

    caption(ui, "OVERLAYS AND TOASTS");
    wrapped_row(ui, |ui| {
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
    });
    let _ = kit::loading_state(ui, "Loading preview…");

    // A small scale note closes the gallery: the control height is the row
    // height, so the panel says which tokens it is drawn from.
    caption(ui, "TOKENS");
    wrapped_row(ui, |ui| {
        ui.label(
            RichText::new(format!(
                "gap {:.0} · pad {:.0} · row {:.0} · control {:.0} · icon {:.0}",
                tb.gap, tb.pad, tb.row, scale.control_h, scale.icon
            ))
            .font(theme::code())
            .color(t.semantic.ink.secondary),
        );
    });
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
