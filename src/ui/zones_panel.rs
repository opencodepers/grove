//! The zones list of the Generation panel and the zone, force, pruning and
//! quality sections of the Properties panel.
//!
//! Everything drawn here reaches the tree: the numbers and the curves are the
//! generator's input, and the build line prints the triangles and the time of
//! the last rebuild.

use super::panels::{CurveAction, count_row, curve_widget, section_title};
use crate::app::{AppState, LogLevel};
use crate::theme;
use crate::theme::Theme;
use crate::tree::habit::ClipForm;
use crate::tree::zones::{Force, ZoneCurve, ZoneKind, flat_curve};
use eframe::egui;

/// The height of one row of the zones list.
const ZONE_ROW: f32 = 22.0;

/// The zones list at the top of the Generation panel: one row per zone, with
/// New, Duplicate and Delete above it.
pub(super) fn zones_strip(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    let mut add: Option<ZoneKind> = None;
    let mut copy = false;
    let mut remove = false;
    let mut select: Option<usize> = None;

    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new("Zones")
                .font(theme::caption())
                .font(theme::caption_strong())
                .color(theme.palette.text_muted),
        );
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        let has_trunk = state.params.zone(ZoneKind::Trunk, 0).is_some();
        let has_leaves = state.params.zone(ZoneKind::Leaves, 0).is_some();
        let levels = state
            .params
            .zones
            .iter()
            .filter(|zone| zone.kind == ZoneKind::Branches)
            .map(|zone| zone.level)
            .max()
            .unwrap_or(0);
        let trigger = crate::ui::kit::button(ui, "New", crate::ui::kit::ButtonKind::Subtle);
        egui::Popup::menu(&trigger).show(|ui| {
            ui.set_min_width(130.0);
            if crate::ui::kit::menu_item(ui, "Branch zone", "", levels < 4)
                .on_hover_text("Add a zone for the next branch level.")
                .clicked()
            {
                add = Some(ZoneKind::Branches);
                ui.close();
            }
            if crate::ui::kit::menu_item(ui, "Trunk zone", "", !has_trunk)
                .on_hover_text("The tree has one trunk zone.")
                .clicked()
            {
                add = Some(ZoneKind::Trunk);
                ui.close();
            }
            if crate::ui::kit::menu_item(ui, "Leaves zone", "", !has_leaves)
                .on_hover_text("The tree has one leaves zone.")
                .clicked()
            {
                add = Some(ZoneKind::Leaves);
                ui.close();
            }
        });
        let can_copy = state
            .selected_zone()
            .is_some_and(|zone| zone.kind == ZoneKind::Branches);
        let copy_button = ui.add_enabled(
            can_copy,
            egui::Button::new(egui::RichText::new("Duplicate").font(theme::caption())),
        );
        if can_copy {
            if copy_button
                .on_hover_text("Copy the selected branches zone as the next level.")
                .clicked()
            {
                copy = true;
            }
        } else {
            copy_button.on_disabled_hover_text(
                "Only a branches zone can be copied: the tree has one trunk and one leaves zone.",
            );
        }
        let can_delete = state.zone_count() > 1;
        let delete_button = ui.add_enabled(
            can_delete,
            egui::Button::new(egui::RichText::new("Delete").font(theme::caption())),
        );
        if can_delete {
            if delete_button
                .on_hover_text("Remove the selected zone. The branch levels close the gap.")
                .clicked()
            {
                remove = true;
            }
        } else {
            delete_button.on_disabled_hover_text("The tree keeps one zone, so the last one stays.");
        }
    });

    // Whole rows only, so the list never cuts one in half.
    let rows = ((ui.available_height() * 0.34) / ZONE_ROW)
        .floor()
        .clamp(2.0, 6.0);
    egui::ScrollArea::vertical()
        .id_salt("zone_list")
        .max_height(rows * ZONE_ROW + 2.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for index in 0..state.zone_count() {
                let Some(zone) = state.zone(index) else {
                    continue;
                };
                let selected = state.selected_zone_index() == index;
                let row = ui.add_sized(
                    [ui.available_width() - 8.0, ZONE_ROW],
                    egui::Button::new(egui::RichText::new(&zone.name).font(theme::caption()))
                        .selected(selected),
                );
                if row
                    .on_hover_text("Select this zone. The Properties panel edits it.")
                    .clicked()
                {
                    select = Some(index);
                }
            }
        });

    if let Some(index) = select {
        state.select_zone(index);
    }
    if let Some(kind) = add {
        state.add_zone(kind);
    }
    if copy {
        if let Err(reason) = state.duplicate_zone() {
            state.log(LogLevel::Warning, reason);
        }
    }
    if remove {
        if let Err(reason) = state.delete_zone() {
            state.log(LogLevel::Warning, reason);
        }
    }
}

/// A labelled number: the name first, then the value, so the row reads in a
/// narrow panel.
#[allow(clippy::too_many_arguments)]
fn value_row(
    ui: &mut egui::Ui,
    theme: &Theme,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    speed: f32,
    suffix: &str,
    started: &mut bool,
    changed: &mut bool,
) {
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        let name = ui.add_sized(
            [76.0, 20.0],
            egui::Label::new(
                egui::RichText::new(label)
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            )
            .halign(egui::Align::LEFT),
        );
        name.on_hover_text(label);
        let response = ui.add_sized(
            [84.0, 24.0],
            crate::ui::kit::Number::new(value)
                .range(range)
                .speed(speed)
                .suffix(suffix)
                .fixed_decimals(2),
        );
        *started |= response.drag_started() || response.clicked();
        *changed |= response.changed();
    });
}

/// The selected zone: its name, its numbers, its quality and its curves.
pub(super) fn zone_section(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    section_title(ui, theme, "Zone");
    let Some(index) = state.selected_zone().map(|_| state.selected_zone_index()) else {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("No zone is selected. Add one in the Generation panel.")
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
        });
        return;
    };
    let Some(mut zone) = state.zone(index).cloned() else {
        return;
    };
    let mut started = false;
    let mut changed = false;

    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new("Name")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        let name = ui.add(
            egui::Label::new(egui::RichText::new(&zone.name).font(theme::caption()))
                .sense(egui::Sense::hover()),
        );
        if name.changed() {
            started = true;
            changed = true;
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(format!("{} zone", zone.kind.label()))
                .font(theme::caption())
                .color(theme.palette.text_disabled),
        );
    });

    match zone.kind {
        ZoneKind::Trunk => {
            let p = &mut zone.properties;
            value_row(
                ui,
                theme,
                "Height",
                &mut p.height,
                1.0..=40.0,
                0.02,
                " m",
                &mut started,
                &mut changed,
            );
            value_row(
                ui,
                theme,
                "Radius",
                &mut p.radius,
                0.02..=2.0,
                0.005,
                " m",
                &mut started,
                &mut changed,
            );
            value_row(
                ui,
                theme,
                "Taper",
                &mut p.taper,
                0.02..=1.0,
                0.005,
                "",
                &mut started,
                &mut changed,
            );
            value_row(
                ui,
                theme,
                "Curve",
                &mut p.curve,
                -1.0..=1.0,
                0.01,
                "",
                &mut started,
                &mut changed,
            );
            value_row(
                ui,
                theme,
                "Lean",
                &mut p.lean,
                -45.0..=45.0,
                0.1,
                "°",
                &mut started,
                &mut changed,
            );
        }
        ZoneKind::Branches => {
            let p = &mut zone.properties;
            count_row(
                ui,
                "Branches",
                &mut p.count,
                1..=3,
                &mut started,
                &mut changed,
            );
            value_row(
                ui,
                theme,
                "Angle",
                &mut p.angle,
                5.0..=85.0,
                0.1,
                "°",
                &mut started,
                &mut changed,
            );
            value_row(
                ui,
                theme,
                "Length",
                &mut p.length,
                0.3..=0.9,
                0.005,
                "",
                &mut started,
                &mut changed,
            );
            value_row(
                ui,
                theme,
                "Taper",
                &mut p.branch_taper,
                0.0..=1.0,
                0.005,
                "",
                &mut started,
                &mut changed,
            );
            value_row(
                ui,
                theme,
                "Spacing",
                &mut p.spacing,
                0.1..=2.0,
                0.01,
                "",
                &mut started,
                &mut changed,
            );
        }
        ZoneKind::Leaves => {
            let p = &mut zone.properties;
            value_row(
                ui,
                theme,
                "Density",
                &mut p.density,
                0.0..=1.0,
                0.01,
                "",
                &mut started,
                &mut changed,
            );
            value_row(
                ui,
                theme,
                "Size",
                &mut p.leaf_size,
                0.05..=1.0,
                0.005,
                " m",
                &mut started,
                &mut changed,
            );
            value_row(
                ui,
                theme,
                "Aspect",
                &mut p.aspect,
                0.05..=1.0,
                0.005,
                "",
                &mut started,
                &mut changed,
            );
        }
    }

    // Quality of this zone: the resolution and how many LOD levels keep it.
    // A leaves zone writes no tubes, so it has neither sides nor segments.
    if zone.kind != ZoneKind::Leaves {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.add_sized(
                [76.0, 20.0],
                egui::Label::new(
                    egui::RichText::new("Sides")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                )
                .halign(egui::Align::LEFT),
            );
            let mut sides = zone.properties.sides;
            if ui
                .add_sized(
                    [84.0, 24.0],
                    crate::ui::kit::Number::new(&mut sides).range(3..=12),
                )
                .on_hover_text(
                    "Sides of the tubes this zone writes. Fewer sides is coarser and faster.",
                )
                .changed()
            {
                zone.properties.sides = sides.clamp(3, 12);
                started = true;
                changed = true;
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.add_sized(
                [76.0, 20.0],
                egui::Label::new(
                    egui::RichText::new("Segments")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                )
                .halign(egui::Align::LEFT),
            );
            let range = zone.segment_range();
            let mut segments = zone.properties.segments;
            if ui
                .add_sized(
                    [84.0, 24.0],
                    crate::ui::kit::Number::new(&mut segments).range(range.clone()),
                )
                .on_hover_text("Segments along this zone. A dense tree uses more.")
                .changed()
            {
                zone.properties.segments = segments.clamp(*range.start(), *range.end());
                started = true;
                changed = true;
            }
            ui.label(
                egui::RichText::new(format!("{} to {}", range.start(), range.end()))
                    .font(theme::caption())
                    .color(theme.palette.text_disabled),
            );
        });
    }
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.add_sized(
            [76.0, 20.0],
            egui::Label::new(
                egui::RichText::new("LODs")
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            )
            .halign(egui::Align::LEFT),
        );
        let mut lods = zone.properties.lods;
        if ui
            .add_sized(
                [84.0, 24.0],
                crate::ui::kit::Number::new(&mut lods).range(0..=4),
            )
            .on_hover_text("How many LOD levels keep this zone. 0 drops it from every LOD.")
            .changed()
        {
            zone.properties.lods = lods.min(4);
            started = true;
            changed = true;
        }
        ui.label(
            egui::RichText::new("levels that keep it")
                .font(theme::caption())
                .color(theme.palette.text_disabled),
        );
    });

    // Wind response of this zone: its own sway and flutter multipliers and its
    // own phase offset. 0 keeps the zone still.
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new("Wind response")
                .font(theme::caption())
                .color(theme.palette.text_disabled),
        );
    });
    value_row(
        ui,
        theme,
        "Sway",
        &mut zone.properties.wind_sway,
        0.0..=1.0,
        0.01,
        "",
        &mut started,
        &mut changed,
    );
    value_row(
        ui,
        theme,
        "Flutter",
        &mut zone.properties.wind_flutter,
        0.0..=1.0,
        0.01,
        "",
        &mut started,
        &mut changed,
    );
    value_row(
        ui,
        theme,
        "Phase",
        &mut zone.properties.wind_phase,
        -180.0..=180.0,
        1.0,
        "°",
        &mut started,
        &mut changed,
    );

    // The curves of this zone. 0.5 in the middle of the graph is the number as
    // it is; 1 doubles it and 0 removes it.
    let curves = ZoneCurve::for_kind(zone.kind);
    if !curves.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("Curves: 0.5 keeps the number, 1 doubles it, 0 removes it.")
                    .font(theme::caption())
                    .color(theme.palette.text_disabled),
            );
        });
    }
    for which in curves {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(format!("{} curve", which.label()))
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
        });
        let mut curve = zone.curves.get(*which).clone();
        match curve_widget(ui, theme, &mut curve, which.label()) {
            CurveAction::Changed => {
                *zone.curves.get_mut(*which) = curve;
                started = true;
                changed = true;
            }
            CurveAction::Reset => {
                *zone.curves.get_mut(*which) = flat_curve(0.5);
                started = true;
                changed = true;
            }
            CurveAction::Unchanged => {}
        }
    }

    if changed {
        if started {
            state.begin_edit();
        }
        state.zone_edited(index, zone);
    }
}

/// One force: its switch, its strength, its direction and its curve by height.
fn force_rows(
    ui: &mut egui::Ui,
    theme: &Theme,
    label: &str,
    force: &mut Force,
    direction: bool,
    started: &mut bool,
    changed: &mut bool,
) {
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        let tick = crate::ui::kit::checkbox(ui, &mut force.on, label);
        *started |= tick.clicked();
        *changed |= tick.changed();
    });
    value_row(
        ui,
        theme,
        "Strength",
        &mut force.strength,
        if direction { -4.0..=4.0 } else { -90.0..=90.0 },
        0.02,
        if direction { " m" } else { "°" },
        started,
        changed,
    );
    if direction {
        value_row(
            ui,
            theme,
            "Direction",
            &mut force.direction,
            0.0..=360.0,
            1.0,
            "°",
            started,
            changed,
        );
    }
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(format!("{label} by height"))
                .font(theme::caption())
                .color(theme.palette.text_disabled),
        );
    });
    match curve_widget(ui, theme, &mut force.curve, "force curve") {
        CurveAction::Changed => {
            *started = true;
            *changed = true;
        }
        CurveAction::Reset => {
            force.curve = vec![[0.0, 0.0], [1.0, 1.0]];
            *started = true;
            *changed = true;
        }
        CurveAction::Unchanged => {}
    }
}

/// Bend, twist and gravity, and the pruning with its knots.
pub(super) fn forces_and_pruning(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    let mut started = false;
    let mut changed = false;

    section_title(ui, theme, "Forces");
    {
        let forces = &mut state.params.forces;
        force_rows(
            ui,
            theme,
            "Bend",
            &mut forces.bend,
            true,
            &mut started,
            &mut changed,
        );
        force_rows(
            ui,
            theme,
            "Twist",
            &mut forces.twist,
            false,
            &mut started,
            &mut changed,
        );
        force_rows(
            ui,
            theme,
            "Gravity",
            &mut forces.gravity,
            false,
            &mut started,
            &mut changed,
        );
    }

    section_title(ui, theme, "Habit");
    {
        let habit = &mut state.params.habit;
        value_row(
            ui,
            theme,
            "Gravity droop",
            &mut habit.gravity_droop,
            0.0..=1.0,
            0.01,
            "",
            &mut started,
            &mut changed,
        );
        value_row(
            ui,
            theme,
            "Wind sweep",
            &mut habit.wind_sweep,
            0.0..=1.0,
            0.01,
            "",
            &mut started,
            &mut changed,
        );
        value_row(
            ui,
            theme,
            "Wind dir",
            &mut habit.wind_direction,
            0.0..=360.0,
            1.0,
            "°",
            &mut started,
            &mut changed,
        );
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("Clip form")
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            ui.add_space(10.0);
            for form in ClipForm::ALL {
                let selected = habit.clip == form;
                let width = match form {
                    ClipForm::None => 46.0,
                    ClipForm::Pollard => 62.0,
                    ClipForm::Hedge => 54.0,
                    ClipForm::Ball => 44.0,
                    ClipForm::Cone => 46.0,
                    ClipForm::Cube => 46.0,
                };
                if theme::compact_button(ui, form.label(), selected, width)
                    .on_hover_text(form.hint())
                    .clicked()
                    && !selected
                {
                    habit.clip = form;
                    started = true;
                    changed = true;
                }
            }
        });
        if habit.clip != ClipForm::None {
            ui.label(
                egui::RichText::new(habit.clip.hint())
                    .font(theme::caption())
                    .color(theme.palette.text_disabled),
            );
        }
        if habit.clip.uses_height() {
            let label = if habit.clip == ClipForm::Pollard {
                "Cut height"
            } else if habit.clip == ClipForm::Hedge {
                "Hedge height"
            } else {
                "Stem height"
            };
            value_row(
                ui,
                theme,
                label,
                &mut habit.clip_height,
                0.6..=12.0,
                0.05,
                " m",
                &mut started,
                &mut changed,
            );
        }
        if habit.clip.uses_radius() {
            value_row(
                ui,
                theme,
                if habit.clip == ClipForm::Hedge {
                    "Half width"
                } else {
                    "Clip radius"
                },
                &mut habit.clip_radius,
                0.3..=6.0,
                0.05,
                " m",
                &mut started,
                &mut changed,
            );
        }
    }

    section_title(ui, theme, "Pruning");
    {
        let prune = &mut state.params.prune;
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            let tick = crate::ui::kit::checkbox(ui, &mut prune.on, "Prune growth");
            started |= tick.clicked();
            changed |= tick.changed();
        });
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.add_sized(
                [76.0, 20.0],
                egui::Label::new(
                    egui::RichText::new("Below height")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                )
                .halign(egui::Align::LEFT),
            );
            let mut height = prune.height;
            if ui
                .add_sized(
                    [84.0, 24.0],
                    crate::ui::kit::Number::new(&mut height)
                        .range(0.0..=20.0)
                        .speed(0.05)
                        .suffix(" m")
                        .fixed_decimals(2),
                )
                .on_hover_text("Branches that start below this height are removed.")
                .changed()
            {
                prune.height = height;
                started = true;
                changed = true;
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.add_sized(
                [76.0, 20.0],
                egui::Label::new(
                    egui::RichText::new("Under radius")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                )
                .halign(egui::Align::LEFT),
            );
            let mut radius = prune.radius;
            if ui
                .add_sized(
                    [84.0, 24.0],
                    crate::ui::kit::Number::new(&mut radius)
                        .range(0.0..=0.5)
                        .speed(0.002)
                        .suffix(" m")
                        .fixed_decimals(3),
                )
                .on_hover_text("Branches that grow from wood thinner than this are removed.")
                .changed()
            {
                prune.radius = radius;
                started = true;
                changed = true;
            }
        });
        let knots = &mut state.params.knots;
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            let tick = crate::ui::kit::checkbox(ui, &mut knots.on, "Knots");
            started |= tick.clicked();
            changed |= tick.changed();
        });
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.add_sized(
                [76.0, 20.0],
                egui::Label::new(
                    egui::RichText::new("Knot size")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                )
                .halign(egui::Align::LEFT),
            );
            let mut size = knots.size;
            if ui
                .add_sized(
                    [84.0, 24.0],
                    crate::ui::kit::Number::new(&mut size)
                        .range(0.02..=0.6)
                        .speed(0.005)
                        .suffix(" m")
                        .fixed_decimals(3),
                )
                .on_hover_text("The length of the stub left where a branch was pruned.")
                .changed()
            {
                knots.size = size;
                started = true;
                changed = true;
            }
        });
    }

    // A zone edit and a force edit both rebuild, so the tree follows at once.
    if changed && started {
        state.begin_edit();
    }
    if changed {
        state.params_changed();
    }
}

/// The LOD count, the switch sizes and the numbers of the last build.
pub(super) fn quality_section(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    section_title(ui, theme, "Resolution");
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.add_sized(
            [76.0, 20.0],
            egui::Label::new(
                egui::RichText::new("LOD count")
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            )
            .halign(egui::Align::LEFT),
        );
        let mut count = state.lod_count;
        if ui
            .add_sized(
                [84.0, 24.0],
                crate::ui::kit::Number::new(&mut count).range(1..=4),
            )
            .on_hover_text("How many levels of detail each zone is built into.")
            .changed()
        {
            state.lod_count = count.clamp(1, 4);
            changed = true;
        }
        ui.label(
            egui::RichText::new("1 to 4")
                .font(theme::caption())
                .color(theme.palette.text_disabled),
        );
    });
    for (index, name) in ["LOD 1 at", "LOD 2 at", "LOD 3 at"].iter().enumerate() {
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.add_sized(
                [76.0, 20.0],
                egui::Label::new(
                    egui::RichText::new(*name)
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                )
                .halign(egui::Align::LEFT),
            );
            let mut value = state.params.lod_switch[index];
            if ui
                .add_sized(
                    [84.0, 24.0],
                    crate::ui::kit::Number::new(&mut value)
                        .speed(0.01)
                        .range(0.0..=1.0)
                        .fixed_decimals(2),
                )
                .changed()
            {
                state.params.lod_switch[index] = value.clamp(0.0, 1.0);
                changed = true;
            }
            ui.label(
                egui::RichText::new("screen height, 0 to 1")
                    .font(theme::caption())
                    .color(theme.palette.text_disabled),
            );
        });
    }
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(format!(
                "Last build: {} triangles in {:.2} ms",
                state.built_triangles(),
                state.build_ms()
            ))
            .font(theme::caption())
            .color(theme.palette.text_secondary),
        );
    });
    if changed {
        state.params_changed();
    }
}
