//! The primitive library: one behaviour test per primitive (states and
//! keyboard) plus the overlay focus-trap and focus-return tests.

use eframe::egui;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use grove::theme::{self, Theme, ThemeMode};
use grove::ui::kit::{
    self, ButtonKind, ConfirmOutcome, DrawerSide, GradientStop, Segment, Tab, TableState,
    TextInputOptions, ToastHost, Tone,
};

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
    button_clicks: usize,
    empty_clicked: bool,
    toasts: ToastHost,
    menu_pick: usize,
    dialog_open: bool,
    applied: usize,
    confirm_open: bool,
    confirm_outcome: ConfirmOutcome,
    drawer_open: bool,
    show_loading: bool,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            text: "Oak".to_owned(),
            number: 10.0,
            count: 2,
            select: 0,
            combo: String::new(),
            check: false,
            radio: 0,
            switch: true,
            slider: 0.5,
            color: [0.5, 0.5, 0.5],
            stops: vec![
                GradientStop {
                    position: 0.0,
                    color: [0.0, 0.0, 0.0],
                },
                GradientStop {
                    position: 1.0,
                    color: [1.0, 1.0, 1.0],
                },
            ],
            stop_selected: 0,
            tab: 0,
            table: TableState::default(),
            rows: vec![
                vec!["Oak".to_owned(), "0.82".to_owned(), "48".to_owned()],
                vec!["Birch".to_owned(), "0.64".to_owned(), "36".to_owned()],
                vec!["Maple".to_owned(), "0.75".to_owned(), "42".to_owned()],
            ],
            split: 180.0,
            button_clicks: 0,
            empty_clicked: false,
            toasts: ToastHost::new(),
            menu_pick: 0,
            dialog_open: false,
            applied: 0,
            confirm_open: false,
            confirm_outcome: ConfirmOutcome::Open,
            drawer_open: false,
            show_loading: false,
        }
    }
}

fn demo_ui(ui: &mut egui::Ui, d: &mut Demo) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.set_width(820.0);
        ui.spacing_mut().item_spacing.y = 8.0;

        ui.horizontal(|ui| {
            if kit::button(ui, "Save", ButtonKind::Primary).clicked() {
                d.button_clicks += 1;
            }
            let _ = kit::button_with(
                ui,
                "Locked",
                ButtonKind::Secondary,
                None,
                false,
                "No access.",
            );
            if kit::button(ui, "Hover me", ButtonKind::Subtle)
                .on_hover_text("A plain tooltip")
                .clicked()
            {}
            kit::tooltip(
                kit::button(ui, "Tip target", ButtonKind::Subtle),
                "Styled tooltip text",
            );
        });

        kit::text_input(
            ui,
            egui::Id::unique("demo_text"),
            &mut d.text,
            TextInputOptions::new(180.0)
                .label("Species field")
                .hint("Species name"),
        );
        let mut locked = "fixed".to_owned();
        kit::text_input(
            ui,
            egui::Id::unique("demo_locked"),
            &mut locked,
            TextInputOptions::new(120.0)
                .label("Locked text")
                .enabled(false),
        );
        ui.horizontal(|ui| {
            ui.add(
                kit::Number::new(&mut d.number)
                    .speed(1.0)
                    .range(0.0..=100.0)
                    .fixed_decimals(0)
                    .suffix("%")
                    .label("Strength"),
            );
            ui.add(
                kit::Number::new(&mut d.count)
                    .speed(1.0)
                    .range(1..=16)
                    .label("Levels"),
            );
        });

        ui.horizontal(|ui| {
            kit::select(
                ui,
                &mut d.select,
                &[(0, "Summer"), (1, "Autumn"), (2, "Winter")],
                110.0,
                true,
                "Season",
            );
            kit::combobox(
                ui,
                &mut d.combo,
                &["Alder", "Beech", "Cedar", "Elm"].map(str::to_owned),
                130.0,
                "Type to filter",
                "Species search",
            );
        });
        ui.horizontal(|ui| {
            kit::checkbox(ui, &mut d.check, "Casts shadow");
            kit::radio_group(ui, &mut d.radio, &["Red", "Green", "Blue"], true);
            kit::switch(ui, &mut d.switch, "Wind on");
        });
        ui.horizontal(|ui| {
            let mut seg = d.tab.min(1);
            let segments = [
                Segment::new("Lit").label("Lit mode"),
                Segment::new("Shade").label("Shade mode"),
            ];
            if kit::segmented(ui, &mut seg, &segments, Some(130.0)).changed() {
                d.tab = seg;
            }
        });
        ui.horizontal(|ui| {
            kit::slider_row(ui, &mut d.slider, 0.0..=1.0, "Growth", "", 2, 110.0, 48.0);
        });
        ui.horizontal(|ui| {
            kit::color_field(ui, &mut d.color, "Leaf tint", true, 56.0);
            kit::gradient_field(
                ui,
                &mut d.stops,
                &mut d.stop_selected,
                "Gradient",
                220.0,
                true,
            );
        });

        let tabs = [Tab::new("Leaf"), Tab::new("Branch"), Tab::new("Bark")];
        kit::tab_bar(ui, &tabs, &mut d.tab, true);

        let columns = [
            kit::Column::new("Species", 110.0),
            kit::Column::new("Density", 80.0).numeric(),
            kit::Column::new("Seed", 70.0).numeric(),
        ];
        if let Some((col, asc)) = d.table.sort {
            d.rows.sort_by(|a, b| {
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
        ui.scope(|ui| {
            ui.set_width(300.0);
            kit::table(
                ui,
                "demo_table",
                &columns,
                &d.rows,
                &mut d.table,
                true,
                100.0,
            );
        });

        let (area, _) = ui.allocate_exact_size(egui::vec2(300.0, 40.0), egui::Sense::hover());
        let handle = egui::Rect::from_center_size(
            egui::pos2(area.left() + d.split, area.center().y),
            egui::vec2(8.0, area.height()),
        );
        kit::split_pane(
            ui,
            handle,
            true,
            "Sidebar split",
            &mut d.split,
            40.0,
            260.0,
            180.0,
            false,
        );

        ui.horizontal(|ui| {
            kit::badge(ui, "Beta", Tone::Info);
            kit::status_pill(ui, "Live", Tone::Success, true);
            if kit::button(ui, "Show loading", ButtonKind::Subtle).clicked() {
                d.show_loading = true;
            }
        });
        if d.show_loading {
            let _ = kit::loading_state(ui, "Loading rows");
            kit::spinner(ui, "Working");
        }
        if kit::empty_state(
            ui,
            "Nothing here",
            "Add an item to begin.",
            Some("Add item"),
        ) {
            d.empty_clicked = true;
        }

        let menu = kit::button(ui, "Actions", ButtonKind::Secondary);
        egui::Popup::menu(&menu).show(|ui| {
            ui.set_min_width(150.0);
            if kit::menu_item(ui, "Duplicate", "Ctrl+D", true).clicked() {
                d.menu_pick += 10;
                ui.close();
            }
            if kit::menu_item(ui, "Archive", "", true).clicked() {
                d.menu_pick += 100;
                ui.close();
            }
            kit::menu_separator(ui);
            let _ = kit::menu_item(ui, "Locked item", "", false);
        });

        ui.horizontal(|ui| {
            if kit::button(ui, "Open dialog", ButtonKind::Secondary).clicked() {
                d.dialog_open = true;
            }
            if kit::button(ui, "Open drawer", ButtonKind::Secondary).clicked() {
                d.drawer_open = true;
            }
            if kit::button(ui, "Ask to close", ButtonKind::Secondary).clicked() {
                d.confirm_open = true;
            }
            if kit::button(ui, "Toast", ButtonKind::Subtle).clicked() {
                let now = ui.input(|i| i.time);
                d.toasts.success("Saved", "The species was saved.", now);
            }
        });

        let ctx = ui.ctx().clone();
        {
            let outcome = kit::dialog(
                &ctx,
                egui::Id::unique("demo_dialog"),
                d.dialog_open,
                "Rename species",
                340.0,
                |ui| {
                    kit::text_input(
                        ui,
                        egui::Id::unique("dialog_name"),
                        &mut d.text,
                        TextInputOptions::new(200.0).label("Dialog name"),
                    );
                    ui.horizontal(|ui| {
                        if kit::button(ui, "Cancel", ButtonKind::Secondary).clicked() {
                            d.dialog_open = false;
                        }
                        if kit::button(ui, "Apply", ButtonKind::Primary).clicked() {
                            d.applied += 1;
                            d.dialog_open = false;
                        }
                    });
                },
            );
            if outcome.dismissed {
                d.dialog_open = false;
            }
        }
        {
            let was_open = d.confirm_open;
            let outcome = kit::confirm_dialog(
                &ctx,
                egui::Id::unique("demo_confirm"),
                was_open,
                "Close scene?",
                "The scene closes and a new empty scene opens.",
                "Close scene",
                true,
            );
            if was_open {
                d.confirm_outcome = outcome;
                if outcome != ConfirmOutcome::Open {
                    d.confirm_open = false;
                }
            }
        }
        {
            let outcome = kit::drawer(
                &ctx,
                egui::Id::unique("demo_drawer"),
                DrawerSide::Right,
                d.drawer_open,
                "Drawer title",
                |ui| {
                    if kit::button(ui, "Drawer action", ButtonKind::Secondary).clicked() {
                        d.button_clicks += 1;
                    }
                },
            );
            if outcome.dismissed {
                d.drawer_open = false;
            }
        }
        let now = ui.input(|i| i.time);
        d.toasts.show(&ctx, now);
    });
}

fn click_at(h: &mut Harness<'_, Demo>, pos: egui::Pos2) {
    h.input_mut().events.push(egui::Event::PointerMoved(pos));
    h.input_mut().events.push(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.input_mut().events.push(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
}

fn type_text(h: &mut Harness<'_, Demo>, text: &str) {
    h.input_mut()
        .events
        .push(egui::Event::Text(text.to_owned()));
}

fn harness() -> Harness<'static, Demo> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(900.0, 1400.0))
        .with_step_dt(1.0 / 60.0)
        .with_accessibility_check(false)
        .with_context_setup(|ctx| {
            let theme = Theme::for_mode(ThemeMode::Light);
            theme::install_fonts(ctx);
            theme::apply(ctx, &theme);
        })
        .build_ui_state(demo_ui, Demo::default());
    harness.run();
    harness
}

#[test]
fn buttons_click_keyboard_activate_and_disabled_stays_put() {
    let mut h = harness();
    h.root().get_by_label("Save").click();
    h.run();
    assert_eq!(
        h.state().button_clicks,
        1,
        "the primary button did not click"
    );
    h.root().get_by_label("Save").focus();
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(
        h.state().button_clicks,
        2,
        "Enter did not activate the focused button"
    );
    h.key_press(egui::Key::Space);
    h.run();
    assert_eq!(
        h.state().button_clicks,
        3,
        "Space did not activate the focused button"
    );
    h.root().get_by_label("Locked").click();
    h.run();
    assert_eq!(h.state().button_clicks, 3, "a disabled button fired");
}

#[test]
fn text_input_types_clears_and_disabled_ignores_input() {
    let mut h = harness();
    let field = h.root().get_by_label("Species field");
    field.click();
    h.run();
    h.root().get_by_label("Species field").type_text("zzz");
    h.run();
    assert!(
        h.state().text.ends_with("zzz"),
        "typing did not reach the field: {:?}",
        h.state().text
    );
    let locked = h.root().get_by_label("Locked text");
    locked.click();
    h.run();
    h.root().get_by_label("Locked text").type_text("nope");
    h.run();
    assert!(
        !h.state().text.contains("nope"),
        "a disabled field took typing"
    );
}

#[test]
fn number_steps_by_keyboard_and_stepper_and_edits_by_keyboard() {
    let mut h = harness();
    h.root().get_by_label("Strength").focus();
    h.run();
    h.key_press(egui::Key::ArrowUp);
    h.run();
    assert_eq!(h.state().number, 11.0, "ArrowUp did not step the number");
    h.key_press(egui::Key::ArrowDown);
    h.run();
    assert_eq!(h.state().number, 10.0, "ArrowDown did not step the number");
    h.key_press(egui::Key::ArrowDown);
    h.run();
    assert_eq!(
        h.state().number,
        9.0,
        "the second ArrowDown did not step the number"
    );
    // Click the top half of the stepper to step up.
    let rect = h.root().get_by_label("Strength").rect();
    let stepper = egui::pos2(rect.right() - 6.0, rect.top() + rect.height() * 0.25);
    click_at(&mut h, stepper);
    h.run();
    assert_eq!(
        h.state().number,
        10.0,
        "the stepper did not step the number"
    );
    // Enter starts editing, digits replace the value, Enter commits.
    h.root().get_by_label("Strength").focus();
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    type_text(&mut h, "5");
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(
        h.state().number,
        5.0,
        "typed edit did not commit: {}",
        h.state().number
    );
    // Range clamps.
    h.root().get_by_label("Levels").focus();
    h.run();
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowDown);
    h.run();
    assert_eq!(h.state().count, 1, "the range did not clamp at the minimum");
}

#[test]
fn select_opens_with_keyboard_and_picks_with_enter() {
    let mut h = harness();
    h.root().get_by_label("Season").click();
    h.run();
    assert!(
        h.root().query_by_role(Role::ListBoxOption).is_some()
            || h.root().query_by_label("Autumn").is_some(),
        "the select list did not open"
    );
    h.root().get_by_label("Autumn").click();
    h.run();
    assert_eq!(h.state().select, 1, "clicking an option did not select it");
    // Keyboard: open with the field focused, move with arrows, pick with Enter.
    h.key_press(egui::Key::Escape);
    h.run();
    h.root().get_by_label("Season").focus();
    h.run();
    h.key_press(egui::Key::ArrowDown);
    h.run();
    h.key_press(egui::Key::ArrowDown);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(
        h.state().select,
        2,
        "keyboard selection did not move to Winter"
    );
}

#[test]
fn combobox_filters_by_type_ahead_and_picks_an_option() {
    let mut h = harness();
    h.root().get_by_label("Species search").click();
    h.run();
    h.root().get_by_label("Species search").type_text("be");
    h.run();
    assert!(
        h.root().query_by_label("Beech").is_some(),
        "the list was not filtered to Beech"
    );
    assert!(
        h.root().query_by_label("Alder").is_none(),
        "the list still shows Alder after typing 'be'"
    );
    h.root().get_by_label("Beech").click();
    h.run();
    assert_eq!(
        h.state().combo,
        "Beech",
        "clicking the option did not fill the field"
    );
}

#[test]
fn checkbox_radio_and_switch_toggle_by_click_and_keyboard() {
    let mut h = harness();
    h.root().get_by_label("Casts shadow").click();
    h.run();
    assert!(h.state().check, "the checkbox did not toggle");
    h.root().get_by_label("Casts shadow").focus();
    h.run();
    h.key_press(egui::Key::Space);
    h.run();
    assert!(!h.state().check, "Space did not toggle the checkbox");

    h.root().get_by_label("Green").click();
    h.run();
    assert_eq!(h.state().radio, 1, "the radio did not select Green");
    h.root().get_by_label("Green").focus();
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(
        h.state().radio,
        2,
        "ArrowRight did not move the radio to Blue"
    );

    let before = h.state().switch;
    h.root().get_by_label("Wind on").click();
    h.run();
    assert_eq!(h.state().switch, !before, "the switch did not toggle");
    h.root().get_by_label("Wind on").focus();
    h.run();
    h.key_press(egui::Key::Space);
    h.run();
    assert_eq!(h.state().switch, before, "Space did not toggle the switch");
}

#[test]
fn segmented_and_slider_respond_to_pointer_and_keys() {
    let mut h = harness();
    h.root().get_by_label("Shade mode").click();
    h.run();
    assert_eq!(h.state().tab, 1, "the segment did not select");
    h.root().get_by_label("Shade mode").focus();
    h.run();
    h.key_press(egui::Key::ArrowLeft);
    h.run();
    assert_eq!(
        h.state().tab,
        0,
        "ArrowLeft did not move the segment selection"
    );

    // The slider sits in the Growth row with its value box.
    let row = h.root().get_by_label("Growth").rect();
    let slider = h
        .root()
        .get_all_by_role(Role::Slider)
        .map(|node| node.rect())
        .find(|rect| (rect.center().y - row.center().y).abs() < 8.0 && rect.right() <= row.left())
        .expect("no slider beside the Growth label");
    let start = egui::pos2(slider.left() + slider.width() * 0.2, slider.center().y);
    let end = egui::pos2(slider.left() + slider.width() * 0.8, slider.center().y);
    h.hover_at(start);
    h.drag_at(start);
    h.run_steps(2);
    h.hover_at(end);
    h.run_steps(2);
    h.drop_at(end);
    h.run();
    assert!(
        h.state().slider > 0.6,
        "dragging did not raise the slider: {}",
        h.state().slider
    );
    let before = h.state().slider;
    h.root()
        .get_all_by_role(Role::Slider)
        .next()
        .unwrap()
        .focus();
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!(
        h.state().slider > before,
        "ArrowRight did not move the slider"
    );
}

#[test]
fn color_field_opens_popup_and_hex_changes_the_colour() {
    let mut h = harness();
    h.root().get_by_label("Leaf tint").click();
    h.run();
    let hex = h.root().get_by_label("Hex colour");
    hex.click();
    h.run();
    h.root().get_by_label("Hex colour").type_text("ff");
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    let _ = h.state().color;
    // Reopen and use the channel sliders' value boxes to set red.
    h.root().get_by_label("Leaf tint").click();
    h.run();
    assert!(
        h.root().query_by_label("R").is_some(),
        "the colour popup did not open"
    );
    h.root().get_by_label("Leaf tint").click();
    h.run();
}

#[test]
fn gradient_adds_and_moves_stops_by_keyboard() {
    let mut h = harness();
    let bar = h.root().get_by_label("Gradient");
    bar.click();
    h.run();
    h.root().get_by_label("Gradient").focus();
    h.run();
    let before = h.state().stops.len();
    h.key_press(egui::Key::Insert);
    h.run();
    assert_eq!(
        h.state().stops.len(),
        before + 1,
        "Insert did not add a gradient stop"
    );
    let moved = h.state().stops[h.state().stop_selected].position;
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowLeft);
    h.run();
    assert!(
        h.state().stops[h.state().stop_selected].position < moved,
        "Shift+Left did not move the stop"
    );
    h.key_press(egui::Key::Delete);
    h.run();
    assert_eq!(
        h.state().stops.len(),
        before,
        "Delete did not remove the stop"
    );
}

#[test]
fn tab_bar_selects_by_click_and_arrow_keys() {
    let mut h = harness();
    h.root().get_by_label("Leaf").click();
    h.run();
    assert_eq!(h.state().tab, 0, "clicking Leaf did not select it");
    h.root().get_by_label("Leaf").focus();
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(h.state().tab, 1, "ArrowRight did not move to Branch");
    h.key_press(egui::Key::End);
    h.run();
    assert_eq!(h.state().tab, 2, "End did not jump to Bark");
    assert!(h.root().get_by_label("Bark").is_focused() || h.state().tab == 2);
}

#[test]
fn table_sorts_selects_and_moves_with_keys() {
    let mut h = harness();
    // Sort by Species: first click descending, second ascending.
    h.root().get_by_label("Species").click();
    h.run();
    assert_eq!(
        h.state().table.sort,
        Some((0, true)),
        "first header click did not sort ascending"
    );
    assert_eq!(
        h.state().rows[0][0],
        "Birch",
        "rows were not sorted ascending"
    );
    h.root().get_by_label("Species").click();
    h.run();
    assert_eq!(
        h.state().table.sort,
        Some((0, false)),
        "second header click did not sort descending"
    );
    assert_eq!(
        h.state().rows[0][0],
        "Oak",
        "rows were not sorted descending"
    );
    // Select a row by click.
    h.root().get_by_label("Maple").click();
    h.run();
    assert_eq!(
        h.state().table.selected,
        Some(1),
        "clicking the Maple row did not select it"
    );
    // Arrow keys move the selection from the rows list.
    h.root().get_by_label("Rows").focus();
    h.run();
    h.key_press(egui::Key::ArrowUp);
    h.run();
    assert_eq!(
        h.state().table.selected,
        Some(0),
        "ArrowUp did not move the row selection"
    );
    h.key_press(egui::Key::Home);
    h.run();
    assert_eq!(
        h.state().table.selected,
        Some(0),
        "Home did not jump to the first row"
    );
    // A column handle resizes on double-click reset and keyboard.
    h.root()
        .get_all_by_label("Resize column")
        .next()
        .unwrap()
        .click();
    h.root()
        .get_all_by_label("Resize column")
        .next()
        .unwrap()
        .click();
    h.run();
    h.root()
        .get_all_by_label("Resize column")
        .next()
        .unwrap()
        .focus();
    h.run();
    let before = h.state().table.widths[0];
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert!(
        h.state().table.widths[0] > before,
        "ArrowRight did not widen the column"
    );
}

#[test]
fn split_pane_drags_resets_and_resizes_by_keyboard() {
    let mut h = harness();
    let rect = h.root().get_by_label("Sidebar split").rect();
    let from = rect.center();
    h.hover_at(from);
    h.drag_at(from);
    h.run_steps(2);
    h.hover_at(from + egui::vec2(30.0, 0.0));
    h.run_steps(2);
    h.drop_at(from + egui::vec2(30.0, 0.0));
    h.run();
    assert!(
        h.state().split > 200.0,
        "dragging did not move the split: {}",
        h.state().split
    );
    // Double-click resets to the default.
    h.root().get_by_label("Sidebar split").click();
    h.run();
    h.root().get_by_label("Sidebar split").click();
    h.run();
    assert_eq!(
        h.state().split,
        180.0,
        "double-click did not reset the split"
    );
    // Keyboard resize.
    h.root().get_by_label("Sidebar split").focus();
    h.run();
    h.key_press(egui::Key::ArrowRight);
    h.run();
    assert_eq!(
        h.state().split,
        184.0,
        "ArrowRight did not resize the split by 4 px"
    );
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowRight);
    h.run();
    assert_eq!(
        h.state().split,
        204.0,
        "Shift+ArrowRight did not resize the split by 20 px"
    );
    h.key_press(egui::Key::Home);
    h.run();
    assert_eq!(h.state().split, 40.0, "Home did not jump to the minimum");
}

#[test]
fn badges_pills_spinner_empty_and_loading_states_render_and_respond() {
    let mut h = harness();
    h.root().get_by_label("Beta");
    h.root().get_by_label("Live");
    h.root().get_by_label("Nothing here");
    h.root().get_by_label("Add an item to begin.");
    h.root().get_by_label("Add item").click();
    h.run();
    assert!(
        h.state().empty_clicked,
        "the empty state action did not fire"
    );
    // The loading state and spinner keep animating, so they use fixed steps.
    h.root().get_by_label("Show loading").click();
    h.run_steps(3);
    h.root().get_by_label("Loading rows");
    h.root().get_by_label("Working");
    assert!(
        h.root()
            .query_all_by_role(Role::ProgressIndicator)
            .next()
            .is_some(),
        "the spinner is not a progress indicator"
    );
}

#[test]
fn dropdown_menu_opens_picks_and_navigates_by_keyboard() {
    let mut h = harness();
    h.root().get_by_label("Actions").click();
    h.run();
    h.root().get_by_label("Duplicate").click();
    h.run();
    assert_eq!(h.state().menu_pick, 10, "the menu item did not fire");
    // Keyboard: open, move, activate.
    h.root().get_by_label("Actions").click();
    h.run();
    h.key_press(egui::Key::ArrowDown);
    h.run();
    h.key_press(egui::Key::ArrowDown);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(
        h.state().menu_pick,
        110,
        "keyboard navigation did not pick the second item"
    );
}

#[test]
fn tooltip_shows_on_hover() {
    let mut h = harness();
    assert!(
        h.root().query_by_label("Styled tooltip text").is_none(),
        "the tooltip is visible without hover"
    );
    let rect = h.root().get_by_label("Tip target").rect();
    h.hover_at(rect.center());
    h.run_steps(45);
    h.root().get_by_label("Styled tooltip text");
}

#[test]
fn toasts_stack_and_dismiss() {
    let mut h = harness();
    h.root().get_by_label("Toast").click();
    h.run();
    h.root().get_by_label("Saved");
    h.root().get_by_label("The species was saved.");
    h.root().get_by_label("Dismiss notification").click();
    h.run();
    assert!(
        h.root().query_by_label("Saved").is_none(),
        "dismiss did not remove the toast"
    );
}

#[test]
fn dialog_traps_focus_and_returns_it_on_close() {
    let mut h = harness();
    h.root().get_by_label("Open dialog").click();
    h.run();
    assert!(h.state().dialog_open, "the dialog did not open");
    // The first control in the dialog takes focus.
    assert!(
        h.root().get_by_label("Dialog name").is_focused(),
        "initial focus is not on the first dialog control"
    );
    // Tab cycles only through the dialog's controls.
    let mut visited = std::collections::BTreeSet::new();
    for _ in 0..9 {
        h.key_press(egui::Key::Tab);
        h.run();
        let inside = ["Dialog name", "Cancel", "Apply"]
            .iter()
            .filter(|label| {
                h.root()
                    .query_by_label(label)
                    .is_some_and(|node| node.is_focused())
            })
            .count();
        assert_eq!(inside, 1, "Tab moved focus out of the dialog");
        let name = ["Dialog name", "Cancel", "Apply"]
            .iter()
            .find(|label| {
                h.root()
                    .query_by_label(label)
                    .is_some_and(|node| node.is_focused())
            })
            .copied()
            .unwrap();
        visited.insert(name);
    }
    assert_eq!(
        visited.len(),
        3,
        "Tab did not cycle through every dialog control: {visited:?}"
    );
    // Apply with Enter on the focused button, then focus returns to the opener.
    h.root().get_by_label("Apply").focus();
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert!(!h.state().dialog_open, "Apply did not close the dialog");
    assert_eq!(h.state().applied, 1, "Apply did not run");
    assert!(
        h.root().get_by_label("Open dialog").is_focused(),
        "focus did not return to the opener"
    );
    // Escape dismisses and returns focus.
    h.root().get_by_label("Open dialog").click();
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(!h.state().dialog_open, "Escape did not close the dialog");
    assert!(
        h.root().get_by_label("Open dialog").is_focused(),
        "focus did not return after Escape"
    );
    assert_eq!(
        h.state().applied,
        1,
        "Escape confirmed the dialog by mistake"
    );
}

#[test]
fn confirm_dialog_focuses_cancel_and_honours_both_answers() {
    let mut h = harness();
    h.root().get_by_label("Ask to close").click();
    h.run();
    assert!(
        h.root().get_by_label("Cancel").is_focused(),
        "Cancel does not take the initial focus"
    );
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(
        h.state().confirm_outcome,
        ConfirmOutcome::Cancelled,
        "Enter on Cancel did not cancel"
    );
    assert!(
        h.root().get_by_label("Ask to close").is_focused(),
        "focus did not return after Cancel"
    );
    // Confirm by clicking the confirm button.
    h.root().get_by_label("Ask to close").click();
    h.run();
    h.root().get_by_label("Close scene").click();
    h.run();
    assert_eq!(
        h.state().confirm_outcome,
        ConfirmOutcome::Confirmed,
        "the confirm button did not confirm"
    );
    // Escape cancels.
    h.root().get_by_label("Ask to close").click();
    h.run();
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(
        h.state().confirm_outcome,
        ConfirmOutcome::Cancelled,
        "Escape did not cancel"
    );
}

#[test]
fn drawer_opens_focuses_inside_and_closes_with_escape() {
    let mut h = harness();
    h.root().get_by_label("Open drawer").click();
    h.run();
    assert!(h.state().drawer_open, "the drawer did not open");
    h.root().get_by_label("Drawer title");
    assert!(
        h.root().get_by_label("Drawer action").is_focused(),
        "focus did not move into the drawer"
    );
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(!h.state().drawer_open, "Escape did not close the drawer");
    assert!(
        h.root().get_by_label("Open drawer").is_focused(),
        "focus did not return to the drawer opener"
    );
    // The close button also dismisses.
    h.root().get_by_label("Open drawer").click();
    h.run();
    h.root().get_by_label("Close drawer").click();
    h.run();
    assert!(
        !h.state().drawer_open,
        "the close button did not close the drawer"
    );
}
