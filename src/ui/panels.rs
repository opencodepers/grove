//! The five panels: Generation, Properties, Timeline, Materials and Output.

use super::widgets::*;
use crate::app::{AppState, GrowthStage, LogLevel, Panel, SceneObject, Season, Tool};
use crate::generator::GraphKind;
use crate::theme::{self, Theme};
use crate::tree::forest::{ForestParams, ForestSpecies, ScatterMode, SceneMode};
use crate::tree::paint::{PaintBrush, PaintMode};
use crate::tree::terrain::GroundKind;
use eframe::egui;
use egui::{Align2, FontId, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

// ---- Generation panel ------------------------------------------------------

/// A button that opens a menu.
fn menu_button(
    ui: &mut egui::Ui,
    theme: &Theme,
    rect: Rect,
    icon_kind: Icon,
    label: &str,
    add: impl FnOnce(&mut egui::Ui),
) {
    let response = ui.interact(rect, egui::Id::unique(("menu", label)), Sense::click());
    let (fill, border, text) = if response.hovered() {
        (
            theme.palette.accent_faint,
            theme.palette.accent_default,
            theme.palette.text_primary,
        )
    } else {
        (
            theme.palette.bg_raised,
            theme.palette.border_strong,
            theme.palette.text_primary,
        )
    };
    ui.painter().rect_filled(rect, 6.0, fill);
    ui.painter()
        .rect_stroke(rect, 6.0, Stroke::new(1.0, border), StrokeKind::Inside);
    icon(
        ui.painter(),
        Rect::from_center_size(pos2(rect.left() + 14.0, rect.center().y), vec2(12.0, 12.0)),
        icon_kind,
        text,
    );
    ui.painter().text(
        pos2(rect.left() + 26.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        theme::body_strong(),
        text,
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.to_owned()));
    egui::Popup::menu(&response).show(add);
}

/// The name of a tile, for the settings panel.
fn node_title(node: &crate::graph::GraphNodeDoc) -> String {
    match node.kind {
        GraphKind::Trunk => "Trunk".to_owned(),
        GraphKind::Branch => format!("Branch {}", node.level),
        GraphKind::Fronds => "Fronds".to_owned(),
        GraphKind::LeafMesh => "Leaf mesh".to_owned(),
    }
}

pub(super) fn slider_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    started: &mut bool,
    changed: &mut bool,
) {
    let lo = *range.start();
    let hi = *range.end();
    let mut v = (*value).clamp(lo, hi) as f64;
    let response =
        crate::ui::kit::slider_row(ui, &mut v, lo as f64..=hi as f64, label, "", 2, 84.0, 46.0);
    *started |= response.drag_started() || response.clicked();
    if response.changed() {
        *value = (v as f32).clamp(lo, hi);
        *changed = true;
    }
}

pub(super) fn count_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    started: &mut bool,
    changed: &mut bool,
) {
    let lo = *range.start();
    let hi = *range.end();
    let mut v = (*value).clamp(lo, hi) as f64;
    let response =
        crate::ui::kit::slider_row(ui, &mut v, lo as f64..=hi as f64, label, "", 0, 84.0, 46.0);
    *started |= response.drag_started() || response.clicked();
    if response.changed() {
        let n = (v.round() as u32).clamp(lo, hi);
        if n != *value {
            *value = n;
            *changed = true;
        }
    }
}

/// The settings of the selected tile, inside the Generation panel.
fn node_settings_panel(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    let theme = state.theme;
    ui.painter().rect_filled(rect, 0.0, theme.palette.bg_raised);
    ui.painter().rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, theme.palette.border_subtle),
        StrokeKind::Inside,
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(10.0, 6.0)))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.spacing_mut().item_spacing.y = 1.0;
    let scroll = state.settings_scroll;
    egui::ScrollArea::vertical()
        .id_salt("node_settings_scroll")
        .vertical_scroll_offset(scroll)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(&mut child, |child| {
            let Some(index) = state.selected_node() else {
                child.label(
                    egui::RichText::new("Select a tile to edit it.")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                return;
            };
            let Some(node) = state.graph_doc.nodes.get(index).cloned() else {
                return;
            };
            child.label(
                egui::RichText::new(format!("{} settings", node_title(&node)))
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
            let mut edited = node.clone();
            let mut started = false;
            let mut changed = false;
            match node.kind {
                GraphKind::Trunk => {
                    let mut height = state.params.trunk_height;
                    let mut radius = state.params.base_radius;
                    let mut taper = state.params.taper;
                    let mut bark_depth = state.materials.bark_depth.clamp(0.0, 1.0);
                    let mut bark_type = state.materials.bark_type;
                    slider_row(
                        child,
                        "Height",
                        &mut height,
                        1.0..=20.0,
                        &mut started,
                        &mut changed,
                    );
                    slider_row(
                        child,
                        "Radius",
                        &mut radius,
                        0.05..=1.0,
                        &mut started,
                        &mut changed,
                    );
                    slider_row(
                        child,
                        "Taper",
                        &mut taper,
                        0.02..=1.0,
                        &mut started,
                        &mut changed,
                    );
                    child.add_space(4.0);
                    child.label(
                        egui::RichText::new("Bark pattern")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    for kind in crate::model::BarkType::ALL {
                        if crate::ui::kit::selectable_label(
                            child,
                            bark_type == kind,
                            kind.label(),
                        )
                        .on_hover_text("Each bark type has its own plate pattern on every trunk and branch.")
                        .clicked()
                        {
                            bark_type = kind;
                            changed = true;
                        }
                    }
                    slider_row(
                        child,
                        "Bark depth",
                        &mut bark_depth,
                        0.0..=1.0,
                        &mut started,
                        &mut changed,
                    );
                    if started {
                        state.begin_edit();
                    }
                    if changed {
                        state.params.trunk_height = height;
                        state.params.base_radius = radius;
                        state.params.taper = taper;
                        state.materials.bark_type = bark_type;
                        state.materials.bark_depth = bark_depth;
                        state.apply_graph();
                    }
                }
                GraphKind::Branch => {
                    // Without its own numbers a level follows the shared ones.
                    let shared = (
                        state.params.children_per_split.clamp(1, 3),
                        state.params.split_angle,
                        state.params.length_ratio,
                    );
                    let mut custom = edited.custom;
                    let toggle = crate::ui::kit::checkbox(child, &mut custom, "Own numbers")
                        .on_hover_text(
                            "Off follows the shared count, angle and length. On sets this level apart.",
                        );
                    if toggle.changed() {
                        started = true;
                        changed = true;
                        edited.custom = custom;
                        if custom {
                            edited.count = shared.0;
                            edited.angle = shared.1;
                            edited.length = shared.2;
                        }
                    }
                    let mut count = if edited.custom { edited.count } else { shared.0 };
                    let mut angle = if edited.custom { edited.angle } else { shared.1 };
                    let mut length = if edited.custom { edited.length } else { shared.2 };
                    let was = changed;
                    count_row(
                        child,
                        "Branches",
                        &mut count,
                        1..=3,
                        &mut started,
                        &mut changed,
                    );
                    if changed != was && !edited.custom {
                        edited.custom = true;
                    }
                    let was = changed;
                    slider_row(
                        child,
                        "Angle",
                        &mut angle,
                        5.0..=85.0,
                        &mut started,
                        &mut changed,
                    );
                    if changed != was && !edited.custom {
                        edited.custom = true;
                    }
                    let was = changed;
                    slider_row(
                        child,
                        "Length",
                        &mut length,
                        0.3..=0.9,
                        &mut started,
                        &mut changed,
                    );
                    if changed != was && !edited.custom {
                        edited.custom = true;
                    }
                    if edited.custom {
                        edited.count = count;
                        edited.angle = angle;
                        edited.length = length;
                    }
                    slider_row(
                        child,
                        "Taper",
                        &mut edited.taper,
                        0.0..=1.0,
                        &mut started,
                        &mut changed,
                    );
                    // The two curves of this level, from the base of the
                    // branch to its tip. With no curve the branch keeps the
                    // narrowing and the shape it had.
                    let level_index = (node.level.max(1) - 1) as usize;
                    let tip = edited.taper.clamp(0.05, 1.0);
                    let mut curves = state.params.level_curves.clone();
                    curves.resize((level_index + 1).max(curves.len()), None);
                    let mut taper_curve = curves[level_index].clone().unwrap_or_else(|| {
                        vec![[0.0, 1.0], [0.5, 1.0 - (1.0 - tip) * 0.5], [1.0, tip]]
                    });
                    child.label(
                        egui::RichText::new("Taper curve")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    match curve_widget(child, &theme, &mut taper_curve, "level taper") {
                        CurveAction::Changed => {
                            curves[level_index] = Some(taper_curve);
                            state.params.level_curves = curves;
                            started = true;
                            changed = true;
                        }
                        CurveAction::Reset => {
                            curves[level_index] = None;
                            state.params.level_curves = curves;
                            started = true;
                            changed = true;
                        }
                        CurveAction::Unchanged => {}
                    }
                    child.label(
                        egui::RichText::new("Bend curve")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    let mut bend = edited.bend_curve.clone().unwrap_or_else(straight_bend);
                    match curve_widget(child, &theme, &mut bend, "level bend") {
                        CurveAction::Changed => {
                            edited.bend_curve = Some(bend);
                            started = true;
                            changed = true;
                        }
                        CurveAction::Reset => {
                            edited.bend_curve = None;
                            started = true;
                            changed = true;
                        }
                        CurveAction::Unchanged => {}
                    }
                    if started {
                        state.begin_edit();
                    }
                    if changed {
                        state.graph_doc.nodes[index] = edited;
                        state.apply_graph();
                    }
                }
                GraphKind::Fronds => {
                    let mut vein_depth = state.materials.leaf_vein_depth.clamp(0.0, 1.0);
                    child.label(
                        egui::RichText::new("Leaves")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    slider_row(
                        child,
                        "Density",
                        &mut edited.density,
                        0.0..=1.0,
                        &mut started,
                        &mut changed,
                    );
                    slider_row(
                        child,
                        "Size",
                        &mut edited.size,
                        0.05..=1.0,
                        &mut started,
                        &mut changed,
                    );
                    slider_row(
                        child,
                        "Curl",
                        &mut edited.curl,
                        0.0..=1.0,
                        &mut started,
                        &mut changed,
                    );
                    slider_row(
                        child,
                        "Cup",
                        &mut edited.cup,
                        0.0..=1.0,
                        &mut started,
                        &mut changed,
                    );
                    slider_row(
                        child,
                        "Twist",
                        &mut edited.twist,
                        0.0..=90.0,
                        &mut started,
                        &mut changed,
                    );
                    slider_row(
                        child,
                        "Vein depth",
                        &mut vein_depth,
                        0.0..=1.0,
                        &mut started,
                        &mut changed,
                    );
                    child.add_space(4.0);
                    child.label(
                        egui::RichText::new("Plant fill and crown")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    slider_row(
                        child,
                        "Fill",
                        &mut edited.fill,
                        0.0..=1.0,
                        &mut started,
                        &mut changed,
                    );
                    slider_row(
                        child,
                        "Crown variance",
                        &mut edited.crown_variance,
                        0.0..=1.0,
                        &mut started,
                        &mut changed,
                    );
                    if started {
                        state.begin_edit();
                    }
                    if changed {
                        state.materials.leaf_vein_depth = vein_depth;
                        state.graph_doc.nodes[index] = edited;
                        state.apply_graph();
                    }
                }
                GraphKind::LeafMesh => {
                    child.label(
                        egui::RichText::new("The leaf mesh is on while this tile is linked.")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    if child.button("Turn off").clicked() {
                        state.delete_selected_node();
                    }
                }
            }
        });
}

/// The Single tree / Forest switch. It is two preset buttons, so it looks like
/// every other two-way choice in the app.
fn mode_switch(ui: &mut egui::Ui, state: &mut AppState) {
    let mut chosen = None;
    let mut open_library = false;
    ui.horizontal(|ui| {
        let spacing = ui.spacing().item_spacing.x;
        let buttons = if state.library_open { 2.0 } else { 3.0 };
        let width = ((ui.available_width() - spacing * (buttons - 1.0)) / buttons).max(56.0);
        if !state.library_open
            && theme::button(ui, "Presets", width)
                .on_hover_text("Open the preset library.")
                .clicked()
        {
            open_library = true;
        }
        for mode in SceneMode::ALL {
            if theme::preset_button(ui, mode.label(), state.scene_mode() == mode, width).clicked() {
                chosen = Some(mode);
            }
        }
    });
    if open_library {
        state.library_open = true;
    }
    if let Some(mode) = chosen {
        state.set_scene_mode(mode);
    }
    ui.add_space(6.0);
}

/// One small section heading inside the Forest panel.
fn forest_heading(ui: &mut egui::Ui, theme: &Theme, text: &str) {
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(text)
            .font(theme::micro())
            .strong()
            .color(theme.palette.text_muted),
    );
}

/// One compact brush slider row in the Forest panel.
fn paint_slider_row(
    ui: &mut egui::Ui,
    theme: &Theme,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
    decimals: usize,
    hint: &str,
) -> bool {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let label_width = text_width(ui, label, 10.0);
        let value_width = text_width(ui, "000.00", 10.0);
        let fixed = label_width + value_width + 10.0;
        ui.spacing_mut().slider_width = (ui.available_width() - fixed).clamp(50.0, 190.0);
        ui.label(
            egui::RichText::new(label)
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        let response = crate::ui::kit::slider_inline(ui, value, range, ui.spacing().slider_width)
            .on_hover_text(hint);
        ui.label(
            egui::RichText::new(format!("{value:.decimals$}{suffix}"))
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        response.changed()
    })
    .inner
}

/// The paint section of the Forest panel: Paint on/off, Add/Erase, brush
/// radius, density, scale, rotation, species picker, Undo/Redo and the soft
/// edge note. Every change writes back into `forest.paint`.
fn paint_controls(ui: &mut egui::Ui, state: &mut AppState, forest: &mut ForestParams) -> bool {
    let theme = state.theme;
    let mut brush = forest.paint.clamped();
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let width = ((ui.available_width() - 8.0) / 3.0).max(36.0);
        let active = state.paint_active();
        if theme::compact_button(
            ui,
            if active { "Stop paint" } else { "Paint" },
            active,
            width,
        )
        .on_hover_text(
            "Drag on the ground in the viewport to paint the forest. Paint works in Forest mode; right drag or middle drag pans the camera.",
        )
        .clicked()
        {
            state.set_paint_active(!active);
        }
        let can_undo = state.can_undo_paint();
        let undo = ui
            .add_enabled_ui(can_undo, |ui| {
                ui.add_sized(
                    [width, 21.0],
                    egui::Button::new(egui::RichText::new("Undo").font(theme::micro())),
                )
            })
            .inner
            .on_hover_text("Undo the last paint stroke. One drag is one undo step.");
        if undo.clicked() && state.undo_paint_stroke() {
            *forest = state.forest.clone();
            brush = forest.paint.clamped();
        }
        let can_redo = state.can_redo_paint();
        let redo = ui
            .add_enabled_ui(can_redo, |ui| {
                ui.add_sized(
                    [width, 21.0],
                    egui::Button::new(egui::RichText::new("Redo").font(theme::micro())),
                )
            })
            .inner
            .on_hover_text("Redo the last undone paint stroke.");
        if redo.clicked() && state.redo_paint_stroke() {
            *forest = state.forest.clone();
            brush = forest.paint.clamped();
        }
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let width = ((ui.available_width() - 4.0) / 2.0).max(48.0);
        for target in crate::tree::paint::PaintTarget::ALL {
            let hint = match target {
                crate::tree::paint::PaintTarget::Trees => {
                    "Paint trees with the brush: Add places trees, Erase removes them."
                }
                crate::tree::paint::PaintTarget::Ground => {
                    "Paint ground species (grass, flowers, moss, ferns, bushes) with the same brush: Add places them, Erase removes them."
                }
            };
            if theme::compact_button(ui, target.label(), forest.paint_target == target, width)
                .on_hover_text(hint)
                .clicked()
            {
                forest.paint_target = target;
                changed = true;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let width = ((ui.available_width() - 4.0) / 2.0).max(48.0);
        let ground = forest.paint_target == crate::tree::paint::PaintTarget::Ground;
        for mode in PaintMode::ALL {
            let hint = match (mode, ground) {
                (PaintMode::Add, false) => {
                    "Place trees of the chosen species. Density fills the brush and pressure falls to 0 at the rim."
                }
                (PaintMode::Erase, false) => {
                    "Remove trees under the brush. Pressure falls to 0 at the rim, so the edge thins out."
                }
                (PaintMode::Add, true) => {
                    "Place ground plants of the chosen species. Density fills the brush and pressure falls to 0 at the rim."
                }
                (PaintMode::Erase, true) => {
                    "Remove ground plants under the brush. Pressure falls to 0 at the rim, so the edge thins out."
                }
            };
            if theme::compact_button(ui, mode.label(), brush.mode == mode, width)
                .on_hover_text(hint)
                .clicked()
            {
                brush.mode = mode;
                changed = true;
            }
        }
    });
    changed |= paint_slider_row(
        ui,
        &theme,
        "Radius",
        &mut brush.radius,
        PaintBrush::RADIUS,
        " m",
        1,
        "Brush radius on the ground, in meters. The soft edge falls from full pressure at the centre to zero at the rim.",
    );
    changed |= paint_slider_row(
        ui,
        &theme,
        "Density",
        &mut brush.density,
        PaintBrush::DENSITY,
        "",
        2,
        "How densely the Add brush fills the ground. Higher density places more trees inside the same radius.",
    );
    changed |= paint_slider_row(
        ui,
        &theme,
        "Scale",
        &mut brush.scale,
        PaintBrush::SCALE,
        "x",
        2,
        "Size of every tree the brush places, as a scale of the species.",
    );
    changed |= paint_slider_row(
        ui,
        &theme,
        "Rotation",
        &mut brush.rotation,
        PaintBrush::ROTATION,
        "°",
        0,
        "Heading of every tree the brush places, in degrees around the vertical axis.",
    );
    if forest.paint_target == crate::tree::paint::PaintTarget::Ground {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(
                egui::RichText::new("Ground species")
                    .font(theme::micro())
                    .color(theme.palette.text_secondary),
            );
            for kind in crate::tree::ground::GroundPlant::ALL {
                if theme::compact_button(
                    ui,
                    kind.label(),
                    forest.ground_paint_species == kind,
                    52.0,
                )
                .on_hover_text(format!(
                    "Place {} with the ground brush.",
                    kind.label().to_lowercase()
                ))
                .clicked()
                {
                    forest.ground_paint_species = kind;
                    changed = true;
                }
            }
        });
    }
    if forest.paint_target == crate::tree::paint::PaintTarget::Trees {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(
                egui::RichText::new("Species")
                    .font(theme::micro())
                    .color(theme.palette.text_secondary),
            );
            if forest.species.is_empty() {
                ui.label(
                egui::RichText::new(format!("Current tree · {}", state.current_species_label()))
                    .font(theme::micro())
                    .strong()
                    .color(theme.palette.text_primary),
            )
            .on_hover_text(
                "The brush places the current tree. Add species entries to pick another species.",
            );
                brush.species = 0;
            } else {
                let fallback = state.current_species_label();
                let names: Vec<String> = forest
                    .species
                    .iter()
                    .map(|entry| entry.label(&fallback))
                    .collect();
                let count = names.len() as f32;
                let width = ((ui.available_width() - 4.0 * (count - 1.0).max(0.0))
                    / count.max(1.0))
                .clamp(44.0, 110.0);
                for (index, name) in names.iter().enumerate() {
                    if theme::compact_button(ui, name, brush.species == index, width)
                        .on_hover_text(format!("Place {name} with the brush."))
                        .clicked()
                    {
                        brush.species = index;
                        changed = true;
                    }
                }
            }
        });
    }
    ui.label(
        egui::RichText::new("Soft edge: pressure falls from 1 at the centre to 0 at the rim.")
            .font(theme::micro())
            .color(theme.palette.text_muted),
    );
    let changed = changed || brush != forest.paint;
    if changed {
        brush.species = brush.species.min(forest.species.len().saturating_sub(1));
        forest.paint = brush.clamped();
    }
    changed
}

/// The STREAMING section of the Forest panel: On/Off, tile size, view
/// distance and the live resident tile readout.
fn streaming_controls(ui: &mut egui::Ui, state: &mut AppState, forest: &mut ForestParams) -> bool {
    let theme = state.theme;
    let mut streaming = forest.streaming.clamped();
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let width = ((ui.available_width() - 4.0) / 2.0).max(48.0);
        for on in [false, true] {
            let label = if on { "On" } else { "Off" };
            if theme::compact_button(ui, label, streaming.on == on, width)
                .on_hover_text(
                    "Streaming builds only the tiles in the camera view. Off keeps every tree built.",
                )
                .clicked()
            {
                streaming.on = on;
                changed = true;
            }
        }
    });
    if streaming.on {
        changed |= paint_slider_row(
            ui,
            &theme,
            "Tile size",
            &mut streaming.tile_size,
            crate::tree::streaming::Streaming::TILE_SIZE_RANGE,
            " m",
            0,
            "Side of one stream tile, in meters. Only tiles in view hold meshes.",
        );
        changed |= paint_slider_row(
            ui,
            &theme,
            "View dist",
            &mut streaming.view_distance,
            crate::tree::streaming::Streaming::VIEW_DISTANCE_RANGE,
            " m",
            0,
            "Camera distance beyond which a tile is not built, in meters.",
        );
        if let Some((resident_tiles, total_tiles, resident_trees, total_trees)) = state.stream_stats
        {
            ui.label(
                egui::RichText::new(format!(
                    "Visible tiles: {resident_tiles} of {total_tiles} · trees built: {resident_trees} of {total_trees}"
                ))
                .font(theme::micro())
                .color(theme.palette.text_muted),
            );
        }
        ui.label(
            egui::RichText::new(
                "Count goes up to 200,000 trees and 10 km a side while streaming is on.",
            )
            .font(theme::micro())
            .color(theme.palette.text_muted),
        );
    } else {
        ui.label(
            egui::RichText::new(
                "Off: every tree is built. Streaming builds only the visible tiles and allows 100 km² and 200,000 trees.",
            )
            .font(theme::micro())
            .color(theme.palette.text_muted),
        );
    }
    if changed {
        forest.streaming = streaming.clamped();
    }
    changed
}

/// The ECOSYSTEM TIMELINE section of the Forest panel: On/Off, Play, Step,
/// Reset, years, scrub year, seed fall, spread, die-off and the stand readout.
fn timeline_controls(ui: &mut egui::Ui, state: &mut AppState, forest: &mut ForestParams) -> bool {
    let theme = state.theme;
    let mut timeline = forest.timeline.clamped();
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let width = ((ui.available_width() - 4.0) / 2.0).max(48.0);
        for on in [false, true] {
            let label = if on { "On" } else { "Off" };
            if theme::compact_button(ui, label, timeline.on == on, width)
                .on_hover_text(
                    "Run the whole mixed stand through years with growth, spread, seed fall and die-off.",
                )
                .clicked()
            {
                timeline.on = on;
                changed = true;
            }
        }
    });
    if timeline.on {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let playing = state.ecosystem_playing();
            if theme::compact_button(ui, if playing { "Pause" } else { "Play" }, playing, 52.0)
                .on_hover_text("Play the ecosystem timeline year by year.")
                .clicked()
            {
                state.set_ecosystem_playing(!playing);
                timeline = state.timeline_settings();
                changed = true;
            }
            if theme::compact_button(ui, "Step", false, 44.0)
                .on_hover_text(
                    "Step the ecosystem timeline one year forward. Wraps to year 0 after the last year.",
                )
                .clicked()
            {
                state.step_ecosystem_year();
                timeline = state.timeline_settings();
                changed = true;
            }
            if theme::compact_button(ui, "Year 0", false, 52.0)
                .on_hover_text("Scrub back to year 0, the scattered stand.")
                .clicked()
            {
                state.scrub_timeline(0.0);
                timeline = state.timeline_settings();
                changed = true;
            }
        });
        changed |= paint_slider_row(
            ui,
            &theme,
            "Years",
            &mut timeline.years,
            crate::tree::timeline::EcosystemTimeline::YEARS_RANGE,
            " yr",
            0,
            "Years the scrub covers, 1 to 120.",
        );
        changed |= paint_slider_row(
            ui,
            &theme,
            "Year",
            &mut timeline.year,
            0.0..=timeline.years,
            " yr",
            0,
            "Scrub the stand through years. Whole years drive growth, spread, seed fall and die-off.",
        );
        changed |= paint_slider_row(
            ui,
            &theme,
            "Seed fall",
            &mut timeline.seed_fall,
            0.0..=1.0,
            "",
            2,
            "How many offspring mature trees seed each year, 0 to 1.",
        );
        changed |= paint_slider_row(
            ui,
            &theme,
            "Spread",
            &mut timeline.spread,
            crate::tree::timeline::EcosystemTimeline::SPREAD_RANGE,
            " m",
            1,
            "How far seed falls from the parent tree, in meters.",
        );
        changed |= paint_slider_row(
            ui,
            &theme,
            "Die-off",
            &mut timeline.die_off,
            0.0..=1.0,
            "",
            2,
            "How strongly old and crowded trees die out each year, 0 to 1.",
        );
        let year = timeline.year.round() as u32;
        let years = timeline.years.round() as u32;
        let standing = state.forest_scene().map_or(0, |scene| scene.len());
        let base = forest.resolved_count();
        ui.label(
            egui::RichText::new(format!(
                "Year {year} of {years} · {standing} trees standing (base scatter {base})"
            ))
            .font(theme::micro())
            .color(theme.palette.text_muted),
        );
    } else {
        ui.label(
            egui::RichText::new(
                "Off: the stand stays as scattered. On runs growth, spread, seed fall and die-off through the years and lets you scrub them.",
            )
            .font(theme::micro())
            .color(theme.palette.text_muted),
        );
    }
    if changed {
        forest.timeline = timeline.clamped();
    }
    changed
}

/// The Forest panel values: scatter, ground, slope, spacing, wind and export.
/// Every row uses the same sliders and buttons as the rest of the app.
fn forest_controls(ui: &mut egui::Ui, state: &mut AppState, area: Rect) {
    let mut forest = state.forest.clamped();
    let mut wind = state.wind.clamped();
    let mut started = false;
    let mut changed = false;
    let mut wind_changed = false;
    let theme = state.theme;
    let mut controls = egui::ScrollArea::vertical()
        .id_salt("forest_controls")
        .max_height(area.height().max(80.0))
        .auto_shrink([false, false]);
    if let Some(offset) = state.forest_controls_scroll.take() {
        controls = controls.vertical_scroll_offset(offset);
    }
    controls.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            forest_heading(ui, &theme, "PAINT");
            changed |= paint_controls(ui, state, &mut forest);
            forest_heading(ui, &theme, "STREAMING");
            changed |= streaming_controls(ui, state, &mut forest);
            forest_heading(ui, &theme, "ECOSYSTEM TIMELINE");
            changed |= timeline_controls(ui, state, &mut forest);
            forest_heading(ui, &theme, "TREE SELECTION");
            if tree_selection_controls(ui, state, &theme) {
                forest = state.forest.clamped();
            }
            forest_heading(ui, &theme, "SPECIES");
            let fallback_label = state.current_species_label();
            if forest.species.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new(format!("Current tree · {}", fallback_label))
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    ui.label(
                        egui::RichText::new("100%")
                            .font(theme::caption())
                            .strong()
                            .color(theme.palette.text_primary),
                    );
                });
            } else {
                let total_share: f32 = forest
                    .species
                    .iter()
                    .map(|entry| entry.share.max(0.0))
                    .sum();
                let names: Vec<(String, String)> = state
                    .user_species
                    .iter()
                    .map(|entry| (entry.name.clone(), entry.path.display().to_string()))
                    .collect();
                let count = forest.species.len();
                let mut remove = None;
                for index in 0..count {
                    let name = forest.species[index].label(&fallback_label);
                    let share = forest.species[index].share.max(0.0);
                    let percent = if total_share > 0.0 {
                        share / total_share * 100.0
                    } else {
                        0.0
                    };
                    ui.horizontal(|ui| {
                        let editing = state.forest_species_edit == Some(index);
                        if theme::button(ui, if editing { "Close" } else { "Edit" }, 44.0).clicked() {
                            state.forest_species_edit = if editing {
                                None
                            } else {
                                Some(index)
                            };
                        }
                        let shown = if name.chars().count() > 18 {
                            format!("{}…", name.chars().take(17).collect::<String>())
                        } else {
                            name.clone()
                        };
                        ui.add_sized(
                            [ui.available_width() - 58.0, 16.0],
                            egui::Label::new(
                                egui::RichText::new(&shown)
                                    .font(theme::caption())
                                    .color(theme.palette.text_primary),
                            )
                            .truncate(),
                        );
                        ui.label(
                            egui::RichText::new(format!("{percent:.0}%"))
                                .font(theme::caption())
                                .strong()
                                .color(theme.palette.text_primary),
                        );
                        if ui.small_button("×").on_hover_text("Remove species").clicked() {
                            remove = Some(index);
                        }
                    });
                    if state.forest_species_edit == Some(index) {
                        ui.indent(("species_edit", index), |ui| {
                            let entry = &mut forest.species[index];
                            let mut share = entry.share as f64;
                            if crate::ui::kit::slider_row(
                                ui,
                                &mut share,
                                0.0..=10.0,
                                "Share",
                                "",
                                2,
                                84.0,
                                46.0,
                            )
                            .changed()
                            {
                                entry.share = share as f32;
                                changed = true;
                            }
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Scale")
                                        .font(theme::micro())
                                        .color(theme.palette.text_secondary),
                                );
                                if ui
                                    .add(
                                        crate::ui::kit::Number::new(&mut entry.scale_min)
                                            .speed(0.01)
                                            .range(0.4..=2.0)
                                            .prefix("min "),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                                if ui
                                    .add(
                                        crate::ui::kit::Number::new(&mut entry.scale_max)
                                            .speed(0.01)
                                            .range(0.4..=2.0)
                                            .prefix("max "),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("LOD")
                                        .font(theme::micro())
                                        .color(theme.palette.text_secondary),
                                );
                                for level in 0..=3u32 {
                                    let label = if entry.lod == level {
                                        format!("[{level}]")
                                    } else {
                                        format!("{level}")
                                    };
                                    if crate::ui::kit::selectable_label(ui, entry.lod == level, label)
                                        .on_hover_text("Highest LOD level this species uses.")
                                        .clicked()
                                    {
                                        entry.lod = level;
                                        changed = true;
                                    }
                                }
                                let mut billboards = entry.billboards;
                                if crate::ui::kit::checkbox(ui, &mut billboards, "Billboards")
                                    .on_hover_text("Let far trees of this species drop to the billboard.")
                                    .changed()
                                {
                                    entry.billboards = billboards;
                                    changed = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Tint")
                                        .font(theme::micro())
                                        .color(theme.palette.text_secondary),
                                );
                                if crate::ui::kit::color_field(ui, &mut entry.tint, "Colour", true, 52.0).changed() {
                                    changed = true;
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Elev")
                                        .font(theme::micro())
                                        .color(theme.palette.text_secondary),
                                );
                                changed |= ui
                                    .add(
                                        crate::ui::kit::Number::new(&mut entry.elevation_range[0])
                                            .speed(0.2)
                                            .prefix("min "),
                                    )
                                    .on_hover_text("Lowest ground elevation this species fits, in metres.")
                                    .changed();
                                changed |= ui
                                    .add(
                                        crate::ui::kit::Number::new(&mut entry.elevation_range[1])
                                            .speed(0.2)
                                            .prefix("max "),
                                    )
                                    .on_hover_text("Highest ground elevation this species fits, in metres.")
                                    .changed();
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Slope")
                                        .font(theme::micro())
                                        .color(theme.palette.text_secondary),
                                );
                                changed |= ui
                                    .add(
                                        crate::ui::kit::Number::new(&mut entry.slope_range[0])
                                            .speed(0.2)
                                            .range(0.0..=90.0)
                                            .prefix("min "),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(
                                        crate::ui::kit::Number::new(&mut entry.slope_range[1])
                                            .speed(0.2)
                                            .range(0.0..=90.0)
                                            .prefix("max "),
                                    )
                                    .changed();
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Moist")
                                        .font(theme::micro())
                                        .color(theme.palette.text_secondary),
                                );
                                changed |= ui
                                    .add(
                                        crate::ui::kit::Number::new(&mut entry.moisture_range[0])
                                            .speed(0.01)
                                            .range(0.0..=1.0)
                                            .prefix("min "),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(
                                        crate::ui::kit::Number::new(&mut entry.moisture_range[1])
                                            .speed(0.01)
                                            .range(0.0..=1.0)
                                            .prefix("max "),
                                    )
                                    .changed();
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Light")
                                        .font(theme::micro())
                                        .color(theme.palette.text_secondary),
                                );
                                changed |= ui
                                    .add(
                                        crate::ui::kit::Number::new(&mut entry.light_range[0])
                                            .speed(0.01)
                                            .range(0.0..=1.0)
                                            .prefix("min "),
                                    )
                                    .on_hover_text("Lowest sun exposure this species fits, 0 is deep shade and 1 is full sun.")
                                    .changed();
                                changed |= ui
                                    .add(
                                        crate::ui::kit::Number::new(&mut entry.light_range[1])
                                            .speed(0.01)
                                            .range(0.0..=1.0)
                                            .prefix("max "),
                                    )
                                    .on_hover_text("Highest sun exposure this species fits, 0 is deep shade and 1 is full sun.")
                                    .changed();
                            });
                            ui.horizontal_wrapped(|ui| {
                                use crate::tree::ecosystem_preset::EcosystemLayer;
                                ui.label(
                                    egui::RichText::new("Layer")
                                        .font(theme::micro())
                                        .color(theme.palette.text_secondary),
                                );
                                let layers: [(Option<EcosystemLayer>, &str, &str); 5] = [
                                    (None, "Auto", "No layer label; the layer follows tree height."),
                                    (Some(EcosystemLayer::Canopy), "Canopy", "Tall canopy tree layer."),
                                    (Some(EcosystemLayer::Understory), "Under", "Understory tree layer below the canopy."),
                                    (Some(EcosystemLayer::Shrub), "Shrub", "Shrub layer."),
                                    (Some(EcosystemLayer::Ground), "Ground", "Ground cover layer."),
                                ];
                                for (layer, label, hint) in layers {
                                    if crate::ui::kit::selectable_label(ui, entry.layer == layer, label)
                                        .on_hover_text(hint)
                                        .clicked()
                                    {
                                        entry.layer = layer;
                                        changed = true;
                                    }
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("Shade tol.")
                                        .font(theme::micro())
                                        .color(theme.palette.text_secondary),
                                );
                                changed |= ui
                                    .add(
                                        crate::ui::kit::Number::new(&mut entry.competition_tolerance)
                                            .speed(0.01)
                                            .range(0.0..=1.0)
                                            .fixed_decimals(2)
                                            .width(62.0)
                                            .label("Shade tolerance"),
                                    )
                                    .on_hover_text(
                                        "Shade tolerance for competition over time: 0 dies in deep shade, 1 stands almost any shade.",
                                    )
                                    .changed();
                            });
                        });
                    }
                }
                if let Some(index) = remove {
                    forest.species.remove(index);
                    state.forest_species_edit = if count <= 1 {
                        None
                    } else if index < state.forest_species_edit.unwrap_or(usize::MAX) {
                        state.forest_species_edit.map(|value| value - 1)
                    } else if state.forest_species_edit == Some(index) {
                        None
                    } else {
                        state.forest_species_edit
                    };
                    changed = true;
                }
                let mut add: Option<ForestSpecies> = None;
                ui.horizontal_wrapped(|ui| {
                    let trigger = crate::ui::kit::button(
                        ui,
                        "+ Add species",
                        crate::ui::kit::ButtonKind::Subtle,
                    );
                    egui::Popup::menu(&trigger).show(|ui| {
                        ui.set_min_width(170.0);
                        let current = format!("Current tree · {fallback_label}");
                        if crate::ui::kit::menu_item(ui, &current, "", true).clicked() {
                            add = Some(ForestSpecies {
                                share: 1.0,
                                scale_min: forest.scale_min,
                                scale_max: forest.scale_max,
                                ..ForestSpecies::default()
                            });
                            ui.close();
                        }
                        if !names.is_empty() {
                            crate::ui::kit::menu_separator(ui);
                        }
                        for (name, path) in &names {
                            if crate::ui::kit::menu_item(ui, name, "", true).clicked() {
                                let mut entry = ForestSpecies::from_file(path, 1.0);
                                entry.scale_min = forest.scale_min;
                                entry.scale_max = forest.scale_max;
                                add = Some(entry);
                                ui.close();
                            }
                        }
                    });
                });
                if let Some(entry) = add {
                    forest.species.push(entry);
                    changed = true;
                }
            }
            ui.horizontal(|ui| {
                let spacing = ui.spacing().item_spacing.x;
                let width = ((ui.available_width() - spacing) * 0.5).max(60.0);
                if theme::button(ui, "Species list…", width).clicked() {
                    state.scene_window = true;
                }
                if theme::button(ui, "Load species…", width).clicked() {
                    state.open_species_dialog();
                }
            });
            forest_heading(ui, &theme, "SCATTER");
            ui.horizontal(|ui| {
                let spacing = ui.spacing().item_spacing.x;
                let width = ((ui.available_width() - spacing) * 0.5).max(60.0);
                for mode in ScatterMode::ALL {
                    if theme::preset_button(
                        ui,
                        mode.label(),
                        forest.placement == mode,
                        width,
                    )
                    .clicked()
                    {
                        forest.placement = mode;
                        changed = true;
                    }
                }
            });
            let count_range = if forest.streaming.on {
                crate::tree::forest::MIN_COUNT..=crate::tree::streaming::MAX_STREAM_COUNT
            } else {
                ForestParams::COUNT
            };
            let area_range = if forest.streaming.on {
                *ForestParams::AREA.start()..=crate::tree::streaming::MAX_STREAM_AREA
            } else {
                ForestParams::AREA
            };
            match forest.placement {
                ScatterMode::Count => count_row(
                    ui,
                    "Trees",
                    &mut forest.count,
                    count_range,
                    &mut started,
                    &mut changed,
                ),
                ScatterMode::Density => slider_row(
                    ui,
                    "Density/100mÂ²",
                    &mut forest.density,
                    ForestParams::DENSITY,
                    &mut started,
                    &mut changed,
                ),
            }
            slider_row(
                ui,
                "Width m",
                &mut forest.width,
                area_range.clone(),
                &mut started,
                &mut changed,
            );
            slider_row(
                ui,
                "Depth m",
                &mut forest.depth,
                area_range,
                &mut started,
                &mut changed,
            );
            slider_row(
                ui,
                "Jitter",
                &mut forest.jitter,
                ForestParams::JITTER,
                &mut started,
                &mut changed,
            );
            slider_row(
                ui,
                "Spacing m",
                &mut forest.spacing,
                ForestParams::SPACING,
                &mut started,
                &mut changed,
            );
            slider_row(
                ui,
                "Cluster",
                &mut forest.cluster_strength,
                ForestParams::CLUSTER_STRENGTH,
                &mut started,
                &mut changed,
            );
            slider_row(
                ui,
                "Patch m",
                &mut forest.cluster_size,
                ForestParams::CLUSTER_SIZE,
                &mut started,
                &mut changed,
            );
            slider_row(
                ui,
                "Tilt °",
                &mut forest.tilt_degrees,
                ForestParams::TILT,
                &mut started,
                &mut changed,
            );
            slider_row(
                ui,
                "Scale min",
                &mut forest.scale_min,
                ForestParams::SCALE,
                &mut started,
                &mut changed,
            );
            slider_row(
                ui,
                "Scale max",
                &mut forest.scale_max,
                ForestParams::SCALE,
                &mut started,
                &mut changed,
            );
            slider_row(
                ui,
                "Y turn °",
                &mut forest.rotation_degrees,
                ForestParams::ROTATION,
                &mut started,
                &mut changed,
            );
            count_row(
                ui,
                "Seed step",
                &mut forest.seed_offset,
                ForestParams::SEED_STEP,
                &mut started,
                &mut changed,
            );
            ui.horizontal(|ui| {
                let mut text = forest.seed.to_string();
                ui.label(
                    egui::RichText::new("Seed")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                if theme::text_field(ui, &mut text, 96.0, "seed").changed()
                    && let Ok(value) = text.trim().parse::<u64>()
                {
                    forest.seed = value;
                    changed = true;
                }
                if theme::button(ui, "New", 56.0).clicked() {
                    forest.seed = forest.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
                    changed = true;
                }
            });

            forest_heading(ui, &theme, "LOD");
            slider_row(
                ui,
                "LOD fade",
                &mut forest.lod_fade,
                0.0..=crate::tree::forest::LOD_FADE_MAX,
                &mut started,
                &mut changed,
            );

            forest_heading(ui, &theme, "GROUND");
            ui.horizontal(|ui| {
                let spacing = ui.spacing().item_spacing.x;
                let width = ((ui.available_width() - spacing) * 0.5).max(60.0);
                for kind in GroundKind::ALL {
                    if theme::preset_button(ui, kind.label(), forest.ground == kind, width)
                        .clicked()
                    {
                        forest.ground = kind;
                        changed = true;
                    }
                }
            });
            if forest.ground.is_heightfield() {
                slider_row(
                    ui,
                    "Hill height m",
                    &mut forest.hill_height,
                    ForestParams::HILL_HEIGHT,
                    &mut started,
                    &mut changed,
                );
                slider_row(
                    ui,
                    "Hill size m",
                    &mut forest.hill_scale,
                    ForestParams::HILL_SCALE,
                    &mut started,
                    &mut changed,
                );
            }
            slider_row(
                ui,
                "Slope min Â°",
                &mut forest.slope_min,
                ForestParams::SLOPE,
                &mut started,
                &mut changed,
            );
            slider_row(
                ui,
                "Slope max Â°",
                &mut forest.slope_max,
                ForestParams::SLOPE,
                &mut started,
                &mut changed,
            );

            forest_heading(ui, &theme, "WIND");
            slider_row(
                ui,
                "Direction Â°",
                &mut wind.direction_degrees,
                0.0..=360.0,
                &mut started,
                &mut wind_changed,
            );
            slider_row(
                ui,
                "Strength",
                &mut wind.strength,
                0.0..=1.0,
                &mut started,
                &mut wind_changed,
            );
            slider_row(
                ui,
                "Speed",
                &mut wind.speed,
                0.05..=3.0,
                &mut started,
                &mut wind_changed,
            );
            slider_row(
                ui,
                "Gust",
                &mut wind.gust_amount,
                0.0..=1.0,
                &mut started,
                &mut wind_changed,
            );
            slider_row(
                ui,
                "Gust strength",
                &mut wind.gust_strength,
                0.0..=1.0,
                &mut started,
                &mut wind_changed,
            );
            slider_row(
                ui,
                "Gust length m",
                &mut wind.gust_length,
                2.0..=120.0,
                &mut started,
                &mut wind_changed,
            );
            slider_row(
                ui,
                "Gust speed m/s",
                &mut wind.gust_speed,
                0.0..=60.0,
                &mut started,
                &mut wind_changed,
            );

            forest_heading(ui, &theme, "ECOSYSTEM");
            {
                // Multi-species ecosystem presets: pick one, Load to build the
                // whole forest, edit the mix and site fit below, Save to keep it.
                let names: Vec<String> = state
                    .ecosystem_presets
                    .iter()
                    .map(|item| item.preset.name.clone())
                    .collect();
                let mut pick = state.ecosystem_selected.min(names.len().saturating_sub(1));
                let current = names.get(pick).cloned().unwrap_or_default();
                let mut action = 0u8;
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(4.0);
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label(
                        egui::RichText::new("Preset")
                            .font(theme::micro())
                            .color(theme.palette.text_secondary),
                    );
                    egui::ComboBox::from_id_salt("ecosystem_preset")
                        .width(170.0)
                        .selected_text(current.clone())
                        .show_ui(ui, |ui| {
                            for (index, name) in names.iter().enumerate() {
                                let builtin = state
                                    .ecosystem_presets
                                    .get(index)
                                    .is_some_and(|item| item.builtin);
                                let label = if builtin {
                                    name.clone()
                                } else {
                                    format!("{name} (saved)")
                                };
                                if ui.selectable_label(index == pick, label).clicked() {
                                    pick = index;
                                }
                            }
                        });
                    if pick != state.ecosystem_selected {
                        state.ecosystem_selected = pick;
                        if let Some(name) = names.get(pick) {
                            state.ecosystem_preset_name = name.clone();
                        }
                    }
                    if theme::compact_button(ui, "Load", false, 44.0)
                        .on_hover_text(
                            "Build the complete multi-species forest from this preset. The same preset and seed always give the same forest.",
                        )
                        .clicked()
                    {
                        action = 1;
                    }
                    if theme::compact_button(ui, "Save", false, 44.0)
                        .on_hover_text(
                            "Save the current species mix, layers, clustering, exclusions and site fit as an editable ecosystem preset.",
                        )
                        .clicked()
                    {
                        action = 2;
                    }
                });
                if action == 1 {
                    let name = names.get(pick).cloned().unwrap_or_default();
                    if let Err(error) = state.load_ecosystem_preset(&name) {
                        state.ecosystem_status = error.clone();
                        state.status.error(error);
                    }
                } else if action == 2 {
                    state.forest = forest.clamped();
                    let name = state.ecosystem_preset_name.clone();
                    if let Err(error) = state.save_ecosystem_preset(Some(&name)) {
                        state.ecosystem_status = error.clone();
                        state.status.error(error);
                    }
                }
                if !state.ecosystem_status.is_empty() {
                    ui.horizontal(|ui| {
                        ui.add_space(9.0);
                        ui.label(
                            egui::RichText::new(state.ecosystem_status.clone())
                                .font(theme::micro())
                                .color(theme.palette.text_secondary),
                        );
                    });
                }
            }
            ui.horizontal_wrapped(|ui| {
                if crate::ui::kit::checkbox(ui, &mut forest.ecosystem.on, "Ecosystem")
                    .on_hover_text(
                        "Place trees by an elevation band, a slope limit, moisture, exclusions and a distribution mask.",
                    )
                    .changed()
                {
                    changed = true;
                }
                if crate::ui::kit::checkbox(ui, &mut forest.environment.on, "Terrain growth")
                    .on_hover_text(
                        "Let every tree react to the terrain: steep slopes slow growth, roots follow the surface, snow shortens the season.",
                    )
                    .changed()
                {
                    changed = true;
                }
                if theme::compact_button(ui, "Ground cover", state.ground_cover_window, 92.0)
                    .on_hover_text("Draw the ecosystem density map and the canopy layers of the forest.")
                    .clicked()
                {
                    state.ground_cover_window = !state.ground_cover_window;
                }
            });
            if forest.ecosystem.on {
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Elevation")
                            .font(theme::micro())
                            .color(theme.palette.text_secondary),
                    );
                    changed |= ui
                        .add(
                            crate::ui::kit::Number::new(&mut forest.ecosystem.elevation_min)
                                .speed(0.1)
                                .prefix("min ")
                                .suffix(" m"),
                        )
                        .on_hover_text("Lowest ground elevation a tree may stand on.")
                        .changed();
                    changed |= ui
                        .add(
                            crate::ui::kit::Number::new(&mut forest.ecosystem.elevation_max)
                                .speed(0.1)
                                .prefix("max ")
                                .suffix(" m"),
                        )
                        .on_hover_text("Highest ground elevation a tree may stand on.")
                        .changed();
                });
                changed |= ground_slider(
                    ui,
                    &theme,
                    "Slope limit",
                    &mut forest.ecosystem.slope_limit,
                    0.0..=90.0,
                    0,
                    "Steepest ground slope a tree may stand on, in degrees.",
                );
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Moisture")
                            .font(theme::micro())
                            .color(theme.palette.text_secondary),
                    );
                    changed |= ui
                        .add(
                            crate::ui::kit::Number::new(&mut forest.ecosystem.moisture_min)
                                .speed(0.01)
                                .range(0.0..=1.0)
                                .prefix("min "),
                        )
                        .changed();
                    changed |= ui
                        .add(
                            crate::ui::kit::Number::new(&mut forest.ecosystem.moisture_max)
                                .speed(0.01)
                                .range(0.0..=1.0)
                                .prefix("max "),
                        )
                        .changed();
                });
                changed |= ground_slider(
                    ui,
                    &theme,
                    "Competition",
                    &mut forest.ecosystem.spacing,
                    0.0..=20.0,
                    1,
                    "Competition spacing floor in metres: trees closer than this thin out. 0 turns it off.",
                );
                for (label, value, hint) in [
                    (
                        "Mask",
                        &mut forest.ecosystem.mask,
                        "Distribution mask image path. White allows trees, black removes them.",
                    ),
                    (
                        "Moisture map",
                        &mut forest.ecosystem.moisture_map,
                        "Moisture map image path. Empty uses the seeded moisture field.",
                    ),
                ] {
                    ui.horizontal(|ui| {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new(label)
                                .font(theme::micro())
                                .color(theme.palette.text_secondary),
                        );
                        if crate::ui::kit::text_field_with(
                            ui,
                            value,
                            crate::ui::kit::TextInputOptions::new((ui.available_width() - 8.0).max(60.0)),
                        )
                        .on_hover_text(hint)
                        .changed()
                        {
                            changed = true;
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Exclusions")
                            .font(theme::micro())
                            .color(theme.palette.text_secondary),
                    );
                    if theme::compact_button(ui, "+ Circle", false, 52.0)
                        .on_hover_text("Add a circular exclusion area where no tree lands.")
                        .clicked()
                        && forest.ecosystem.exclusions.len() < 16
                    {
                        forest
                            .ecosystem
                            .exclusions
                            .push(crate::tree::ecosystem::Exclusion::Circle {
                                center: [0.0, 0.0],
                                radius: 5.0,
                            });
                        changed = true;
                    }
                    if theme::compact_button(ui, "+ Rect", false, 46.0)
                        .on_hover_text("Add a rectangular exclusion area where no tree lands.")
                        .clicked()
                        && forest.ecosystem.exclusions.len() < 16
                    {
                        forest
                            .ecosystem
                            .exclusions
                            .push(crate::tree::ecosystem::Exclusion::Rect {
                                center: [0.0, 0.0],
                                size: [8.0, 8.0],
                            });
                        changed = true;
                    }
                });
                let mut remove: Option<usize> = None;
                for (index, area) in forest.ecosystem.exclusions.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add_space(4.0);
                        match area {
                            crate::tree::ecosystem::Exclusion::Circle { center, radius } => {
                                changed |= ui
                                    .add(crate::ui::kit::Number::new(&mut center[0]).speed(0.1).prefix("x "))
                                    .changed();
                                changed |= ui
                                    .add(crate::ui::kit::Number::new(&mut center[1]).speed(0.1).prefix("z "))
                                    .changed();
                                changed |= ui
                                    .add(
                                        crate::ui::kit::Number::new(radius)
                                            .speed(0.1)
                                            .range(0.05..=500.0)
                                            .prefix("r "),
                                    )
                                    .changed();
                            }
                            crate::tree::ecosystem::Exclusion::Rect { center, size } => {
                                changed |= ui
                                    .add(crate::ui::kit::Number::new(&mut center[0]).speed(0.1).prefix("x "))
                                    .changed();
                                changed |= ui
                                    .add(crate::ui::kit::Number::new(&mut center[1]).speed(0.1).prefix("z "))
                                    .changed();
                                changed |= ui
                                    .add(
                                        crate::ui::kit::Number::new(&mut size[0])
                                            .speed(0.1)
                                            .range(0.05..=1000.0)
                                            .prefix("w "),
                                    )
                                    .changed();
                                changed |= ui
                                    .add(
                                        crate::ui::kit::Number::new(&mut size[1])
                                            .speed(0.1)
                                            .range(0.05..=1000.0)
                                            .prefix("d "),
                                    )
                                    .changed();
                            }
                        }
                        if theme::compact_button(ui, "×", false, 22.0)
                            .on_hover_text("Remove this exclusion.")
                            .clicked()
                        {
                            remove = Some(index);
                        }
                    });
                }
                if let Some(index) = remove {
                    forest.ecosystem.exclusions.remove(index);
                    changed = true;
                }
            }
            if forest.environment.on {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new("Terrain")
                            .font(theme::micro())
                            .color(theme.palette.text_secondary),
                    );
                    for source in crate::tree::environment::TerrainSource::ALL {
                        if theme::compact_button(
                            ui,
                            source.label(),
                            forest.environment.terrain == source,
                            58.0,
                        )
                        .clicked()
                            && forest.environment.terrain != source
                        {
                            forest.environment.terrain = source;
                            changed = true;
                        }
                    }
                });
                if forest.environment.terrain == crate::tree::environment::TerrainSource::Image {
                    ui.horizontal(|ui| {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("Heightmap")
                                .font(theme::micro())
                                .color(theme.palette.text_secondary),
                        );
                        if crate::ui::kit::text_field_with(
                            ui,
                            &mut forest.environment.heightmap,
                            crate::ui::kit::TextInputOptions::new((ui.available_width() - 8.0).max(60.0)),
                        )
                        .on_hover_text("Heightmap image path. White is high.")
                        .changed()
                        {
                            changed = true;
                        }
                    });
                }
                changed |= ground_slider(
                    ui,
                    &theme,
                    "Height",
                    &mut forest.environment.height_scale,
                    0.0..=80.0,
                    1,
                    "Elevation range of the terrain, in metres either side of zero.",
                );
                changed |= ground_slider(
                    ui,
                    &theme,
                    "Slope limit",
                    &mut forest.environment.slope_limit,
                    2.0..=90.0,
                    0,
                    "Slope where growth slows and stops, in degrees.",
                );
                changed |= ground_slider(
                    ui,
                    &theme,
                    "Snow shorten",
                    &mut forest.environment.snow_shorten,
                    0.0..=1.0,
                    2,
                    "How much a snow surface shortens the season.",
                );
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    if crate::ui::kit::checkbox(ui, &mut forest.environment.light_on, "Light")
                        .on_hover_text(
                            "Shaded branches stretch longer and low branches in deep shade die back.",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if crate::ui::kit::checkbox(ui, &mut forest.environment.obstacle_bend, "Branch obstacles")
                        .on_hover_text("Bend the trunk and branches around the root obstacle list.")
                        .changed()
                    {
                        changed = true;
                    }
                });
            }
            forest_heading(ui, &theme, "COMPETITION");
            {
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    if crate::ui::kit::checkbox(ui, &mut forest.competition.on, "On")
                        .on_hover_text(
                            "Let trees compete as they grow: close trees in the same canopy layer shade each other, the smaller one grows slower and can die out, and survivors get more space. Off keeps the old scatter.",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    ui.label(
                        egui::RichText::new("Competition over time")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                });
                changed |= ground_slider(
                    ui,
                    &theme,
                    "Strength",
                    &mut forest.competition.strength,
                    0.0..=1.0,
                    2,
                    "How strongly shade slows the smaller tree.",
                );
                changed |= ground_slider(
                    ui,
                    &theme,
                    "Shading",
                    &mut forest.competition.shading,
                    0.0..=1.0,
                    2,
                    "How strongly close neighbours in the same canopy layer shade each other.",
                );
                changed |= ground_slider(
                    ui,
                    &theme,
                    "Die-out",
                    &mut forest.competition.die_out,
                    0.0..=1.0,
                    2,
                    "Shade a tree can take before it dies out. 1 turns die-out off.",
                );
                if forest.competition.on && forest.resolved_count() <= 800 {
                    let list = crate::tree::forest::instances(&forest);
                    let alive = list.iter().filter(|tree| tree.survival > 0.5).count();
                    ui.label(
                        egui::RichText::new(format!(
                            "Stand: {alive} of {} trees survive · {:.2} mean shade",
                            list.len(),
                            list.iter().map(|tree| tree.shade).sum::<f32>()
                                / list.len().max(1) as f32
                        ))
                        .font(theme::micro())
                        .color(theme.palette.text_secondary),
                    );
                }
            }
            forest_heading(ui, &theme, "SOIL & WATER");
            {
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    if crate::ui::kit::checkbox(ui, &mut forest.soil.on, "On")
                        .on_hover_text(
                            "Give the ground a soil depth, soil quality and water table field. Shallow, poor or dry ground slows growth, lowers the final height, thins the leaves and can stop a tree. Off keeps growth and shape unchanged.",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    ui.label(
                        egui::RichText::new("Soil & water under the forest")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                });
                if forest.soil.on {
                    ui.horizontal(|ui| {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("Seed")
                                .font(theme::caption())
                                .color(theme.palette.text_secondary),
                        );
                        let mut text = forest.soil.seed.to_string();
                        if theme::text_field(ui, &mut text, 84.0, "soil seed").changed()
                            && let Ok(value) = text.trim().parse::<u64>()
                        {
                            forest.soil.seed = value;
                            changed = true;
                        }
                        if theme::button(ui, "New", 48.0).clicked() {
                            forest.soil.seed = forest.soil.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
                            changed = true;
                        }
                    });
                    changed |= ground_slider(
                        ui,
                        &theme,
                        "Scale",
                        &mut forest.soil.scale,
                        *crate::tree::soil::SCALE_RANGE.start()
                            ..=*crate::tree::soil::SCALE_RANGE.end(),
                        0,
                        "Feature size of the seeded soil field, in metres.",
                    );
                    changed |= ground_slider(
                        ui,
                        &theme,
                        "Depth min",
                        &mut forest.soil.depth_min,
                        *crate::tree::soil::DEPTH_RANGE.start()
                            ..=*crate::tree::soil::DEPTH_RANGE.end(),
                        2,
                        "Shallowest soil depth, in metres. Below 0.25 m growth slows; below 0.1 m it stops.",
                    );
                    changed |= ground_slider(
                        ui,
                        &theme,
                        "Depth max",
                        &mut forest.soil.depth_max,
                        *crate::tree::soil::DEPTH_RANGE.start()
                            ..=*crate::tree::soil::DEPTH_RANGE.end(),
                        2,
                        "Deepest soil depth, in metres.",
                    );
                    changed |= ground_slider(
                        ui,
                        &theme,
                        "Quality min",
                        &mut forest.soil.quality_min,
                        0.0..=1.0,
                        2,
                        "Poorest soil quality, 0 to 1.",
                    );
                    changed |= ground_slider(
                        ui,
                        &theme,
                        "Quality max",
                        &mut forest.soil.quality_max,
                        0.0..=1.0,
                        2,
                        "Richest soil quality, 0 to 1.",
                    );
                    changed |= ground_slider(
                        ui,
                        &theme,
                        "Water min",
                        &mut forest.soil.water_min,
                        *crate::tree::soil::WATER_RANGE.start()
                            ..=*crate::tree::soil::WATER_RANGE.end(),
                        2,
                        "Shallowest water table, in metres below ground. Shallow is wet.",
                    );
                    changed |= ground_slider(
                        ui,
                        &theme,
                        "Water max",
                        &mut forest.soil.water_max,
                        *crate::tree::soil::WATER_RANGE.start()
                            ..=*crate::tree::soil::WATER_RANGE.end(),
                        2,
                        "Deepest water table, in metres below ground. Past 1.2 m the ground is dry; past 2.5 m growth stops.",
                    );
                    for (label, path, hint) in [
                        (
                            "Depth map",
                            &mut forest.soil.depth_map,
                            "Greyscale image path for soil depth. Black is the shallowest depth, white the deepest. Empty uses the seeded field.",
                        ),
                        (
                            "Quality map",
                            &mut forest.soil.quality_map,
                            "Greyscale image path for soil quality. Black is the poorest, white the richest. Empty uses the seeded field.",
                        ),
                        (
                            "Water map",
                            &mut forest.soil.water_map,
                            "Greyscale image path for the water table. Black is the shallowest (wettest), white the deepest (driest). Empty uses the seeded field.",
                        ),
                    ] {
                        ui.horizontal(|ui| {
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(label)
                                    .font(theme::micro())
                                    .color(theme.palette.text_secondary),
                            );
                            if crate::ui::kit::text_field_with(
                                ui,
                                path,
                                crate::ui::kit::TextInputOptions::new((ui.available_width() - 8.0).max(60.0)),
                            )
                            .on_hover_text(hint)
                            .changed()
                            {
                                changed = true;
                            }
                        });
                    }
                    ui.horizontal(|ui| {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("Preview")
                                .font(theme::micro())
                                .color(theme.palette.text_secondary),
                        );
                        for preview in crate::tree::soil::SoilPreview::ALL {
                            if theme::compact_button(ui, preview.label(), forest.soil.preview == preview, 52.0)
                                .clicked()
                                && forest.soil.preview != preview
                            {
                                forest.soil.preview = preview;
                                changed = true;
                            }
                        }
                    });
                    // Reuse the Ground cover density map drawing for the small
                    // field preview: red is 0 and green is 1, like the density
                    // map. Water is 1 when the water table is shallow and wet.
                    let field = crate::tree::soil::SoilField::from_forest(&forest);
                    let preview = forest.soil.preview;
                    let desired = (ui.available_width() - 8.0).clamp(120.0, 300.0);
                    ui.horizontal(|ui| {
                        ui.add_space(4.0);
                        crate::ui::shell::draw_field_grid(
                            ui,
                            &theme,
                            forest.width,
                            forest.depth,
                            24,
                            desired,
                            48.0,
                            |x, z| field.preview_value(x, z, preview),
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(4.0);
                        let caption = match preview {
                            crate::tree::soil::SoilPreview::Depth => {
                                "Soil depth map: red 0 (shallow) to green 1 (deep)."
                            }
                            crate::tree::soil::SoilPreview::Quality => {
                                "Soil quality map: red 0 (poor) to green 1 (rich)."
                            }
                            crate::tree::soil::SoilPreview::Water => {
                                "Water table map: red 0 (deep, dry) to green 1 (shallow, wet)."
                            }
                        };
                        ui.label(
                            egui::RichText::new(caption)
                                .font(theme::micro())
                                .color(theme.palette.text_secondary),
                        );
                    });
                }
            }
            forest_heading(ui, &theme, "EXPORT");
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("LOD")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                for level in 0..=2u32 {
                    if crate::ui::kit::selectable_label(ui, state.forest_export_lod == level, format!("{level}"))
                        .on_hover_text("The level every tree of forest.glb is written at.")
                        .clicked()
                    {
                        state.forest_export_lod = level;
                    }
                }
                let mut separate = !state.forest_export_shared;
                if crate::ui::kit::checkbox(ui, &mut separate, "Each tree separate")
                    .on_hover_text(
                        "Write one mesh per tree instead of one shared mesh placed on every tree node.",
                    )
                    .changed()
                {
                    state.forest_export_shared = !separate;
                }
            });
            let trees = forest.resolved_count();
            let lod = state.forest_export_lod.min(2) as usize;
            let per_tree = state
                .lods
                .get(lod)
                .map(|mesh| mesh.triangle_count())
                .unwrap_or(0);
            let total = per_tree.saturating_mul(trees as usize);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(format!(
                        "Report: {} trees Â· LOD{} Â· about {} tris",
                        trees, lod, total
                    ))
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
                )
                .on_hover_text(
                    "Triangle count before the export. The exact count is logged before forest.glb is written.",
                );
            });
            ui.horizontal(|ui| {
                let running = state.export_running();
                let button = egui::Button::new(
                    egui::RichText::new(if running { "Exportingâ€¦" } else { "Export forest .glb" })
                        .font(theme::caption()),
                );
                if ui
                    .add_enabled(!running, button)
                    .on_hover_text(
                        "Write forest.glb at the chosen LOD. The triangle count goes to the Output log first.",
                    )
                    .clicked()
                {
                    state.start_export(vec![crate::export::job::ExportKind::Gltf]);
                }
            });
        });
    ui.add_space(2.0);
    if wind_changed {
        state.wind = wind.clamped();
    }
    if changed {
        // The rebuild check decides: layout fields resample the forest, while
        // environment, ecosystem, growth and root obstacle edits refresh only
        // the trees whose result changes.
        state.forest = forest.clamped();
    }
}

/// Selective forest editing for the Forest panel: pick trees in the viewport,
/// then capture, regrow, swap, age or delete only those trees. The selection
/// is saved in the forest values, so scenes and forest files reopen it.
fn tree_selection_controls(ui: &mut egui::Ui, state: &mut AppState, theme: &Theme) -> bool {
    let mut mutated = false;
    let selected = state.selected_trees();
    let count = selected.len();
    let total = state.forest_scene.as_ref().map_or(0, |scene| scene.len());
    ui.horizontal_wrapped(|ui| {
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing = vec2(4.0, 2.0);
        ui.label(
            egui::RichText::new(format!("{count} of {total} selected"))
                .font(theme::caption())
                .strong()
                .color(if count > 0 {
                    theme.palette.accent_default
                } else {
                    theme.palette.text_secondary
                }),
        )
        .on_hover_text(
            "Use Select in the forest viewport: click a tree, Shift+click to add trees, Shift+drag a box. Plain drag still orbits.",
        );
        if ui
            .add_enabled(count > 0, egui::Button::new("Capture tree"))
            .on_hover_text("Save the first selected tree to the Individuals library.")
            .clicked()
        {
            let name = state.individual_name.clone();
            match state.capture_selected_tree_individual(&name) {
                Ok(saved) => {
                    state.status.ok(format!("Captured “{saved}”."));
                    state.individuals_window = true;
                }
                Err(error) => {
                    state.status.error(error.clone());
                    state.individuals_status = error;
                }
            }
        }
        if ui
            .add_enabled(count > 0, egui::Button::new("Regrow"))
            .on_hover_text("Regrow the selected trees with new seeds. No other tree changes.")
            .clicked()
        {
            mutated = state.regrow_selected_trees() > 0 || mutated;
        }
        if ui
            .add_enabled(count > 0, egui::Button::new("Delete"))
            .on_hover_text("Delete only the selected trees. Other trees keep their keys and meshes.")
            .clicked()
        {
            mutated = state.delete_selected_trees() > 0 || mutated;
        }
        if ui
            .add_enabled(count > 0, egui::Button::new("Clear"))
            .on_hover_text("Clear the tree selection.")
            .clicked()
        {
            state.clear_tree_selection();
            mutated = true;
        }
    });
    // Species swap row: forest species entries plus every library species.
    let mut targets: Vec<(String, String)> = Vec::new();
    for (index, entry) in state.forest.species.iter().enumerate() {
        targets.push((
            format!("f:{index}"),
            format!("Forest · {}", entry.label("Current tree")),
        ));
    }
    for entry in crate::tree::library::all() {
        targets.push((
            format!("lib:{}", entry.id),
            format!("Library · {}", entry.name),
        ));
    }
    if targets.is_empty() {
        return mutated;
    }
    if !targets
        .iter()
        .any(|(value, _)| value == &state.swap_species)
    {
        state.swap_species = targets[0].0.clone();
    }
    let selected_label = targets
        .iter()
        .find(|(value, _)| value == &state.swap_species)
        .map(|(_, label)| label.clone())
        .unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing = vec2(4.0, 2.0);
        egui::ComboBox::from_id_salt("forest_swap_species")
            .selected_text(egui::RichText::new(selected_label).font(theme::caption()))
            .width(190.0)
            .show_ui(ui, |ui| {
                for (value, label) in &targets {
                    ui.selectable_value(&mut state.swap_species, value.clone(), label);
                }
            });
        if ui
            .add_enabled(count > 0, egui::Button::new("Swap species"))
            .on_hover_text("Swap only the selected trees to the chosen species. Every other tree stays as it is.")
            .clicked()
        {
            let target = state.swap_species.clone();
            let swapped = if let Some(index) = target.strip_prefix("f:") {
                index
                    .parse::<usize>()
                    .map(|index| state.swap_selected_trees(index))
                    .unwrap_or(0)
            } else if let Some(id) = target.strip_prefix("lib:") {
                state.swap_selected_trees_library(id)
            } else {
                0
            };
            mutated = swapped > 0 || mutated;
        }
    });
    // Age row: set or clear a per-tree age override for the selection.
    ui.horizontal_wrapped(|ui| {
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing = vec2(4.0, 2.0);
        ui.label(
            egui::RichText::new("Age")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        ui.add(
            crate::ui::kit::Number::new(&mut state.selected_age)
                .speed(0.5)
                .range(0.0..=state.forest.lifespan)
                .suffix(" yr"),
        );
        if ui
            .add_enabled(count > 0, egui::Button::new("Set age"))
            .on_hover_text("Grow only the selected trees at this age. Only trees whose stage or blend changes are rebuilt.")
            .clicked()
        {
            let age = state.selected_age;
            mutated = state.age_selected_trees(Some(age)) > 0 || mutated;
        }
        if ui
            .add_enabled(count > 0, egui::Button::new("Clear age"))
            .on_hover_text("Remove the age override from the selected trees.")
            .clicked()
        {
            mutated = state.age_selected_trees(None) > 0 || mutated;
        }
    });
    // Full rebuild and the last refresh note.
    ui.horizontal_wrapped(|ui| {
        ui.add_space(4.0);
        ui.spacing_mut().item_spacing = vec2(4.0, 2.0);
        if ui
            .button("Full rebuild")
            .on_hover_text("Rebuild every tree from the generator now, instead of refreshing only changed trees.")
            .clicked()
        {
            state.full_rebuild();
            mutated = true;
        }
        let note = if state.last_rebuild_note.is_empty() {
            "Edits rebuild only the trees whose result changes.".to_owned()
        } else {
            state.last_rebuild_note.clone()
        };
        ui.label(
            egui::RichText::new(note)
                .font(theme::caption())
                .color(theme.palette.text_muted),
        )
        .on_hover_text(
            "Environment, ecosystem, obstacle, age, stage and growth edits refresh only changed trees. Layout, variation and growth multiplier changes do one full pass. LOD, billboard, sculpt, material and season changes reuse stored generator output where they can, and do one full pass when a wholesale change is cheaper; press Full rebuild any time.",
        );
    });
    mutated
}

/// The Generation panel for a plant form that is not a tree. The tree zone
/// list and node graph do not shape these forms, so the panel says so and
/// points to the Properties panel instead of showing dead controls.
fn form_generation_note(ui: &mut egui::Ui, theme: &Theme, state: &AppState) {
    let form = state.params.form;
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(format!("{} form", form.label()))
                .font(theme::body_strong())
                .color(theme.palette.text_primary),
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(form.hint())
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
    });
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(
                "Tree zones, branch tiles, pruning and knots are hidden for this form. Change its height, spread, droop, density and leaf size in Properties. LODs, billboards, wind bake and export work as they do for trees.",
            )
            .font(theme::caption())
            .color(theme.palette.text_disabled),
        );
    });
}

/// The Season row of the Generation panel: the four seasons as a segmented
/// control, the blend amount slider and the button that opens the Season
/// window. It changes the same state the Season toolbar button changes.
fn season_row(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.label(
            egui::RichText::new("Season")
                .font(theme::micro())
                .font(theme::micro())
                .color(theme.palette.text_muted),
        );
        ui.add_space(2.0);
        let room = (ui.available_width() - 2.0).max(120.0);
        let button_width = ((room - 6.0) / 4.0).max(34.0);
        for season in Season::ALL {
            let selected = state.season() == season;
            let look = season.look();
            let hint = format!(
                "{}: leaves {:.0}% of the base density, leaf tint {:.2} {:.2} {:.2}, bark tint {:.2} {:.2} {:.2}, snow {:.0}%.",
                season.label(),
                look.leaf_density * 100.0,
                look.leaf_tint[0],
                look.leaf_tint[1],
                look.leaf_tint[2],
                look.bark_tint[0],
                look.bark_tint[1],
                look.bark_tint[2],
                look.snow * 100.0
            );
            if theme::compact_button(ui, season.label(), selected, button_width)
                .on_hover_text(hint)
                .clicked()
                && !selected
            {
                state.begin_season_change(season);
            }
        }
    });
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        let label_width = text_width(ui, "Season blend", 10.0);
        let value_width = text_width(ui, "0.00", 10.0);
        ui.spacing_mut().slider_width =
            (ui.available_width() - label_width - value_width - 18.0).clamp(44.0, 170.0);
        let mut blend = state.season_blend();
        ui.label(
            egui::RichText::new("Season blend")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        let response =
            crate::ui::kit::slider_inline(ui, &mut blend, 0.0..=1.0, ui.spacing().slider_width)
                .on_hover_text(format!(
                    "GPU season blend from {} (0) to {} (1), mixed per frame in the viewport without rebuilding the mesh. Changing season animates over {:.1} s; 1 is the settled season.",
                    state.season().previous().label(),
                    state.season().label(),
                    state.season_blend_seconds()
                ));
        if response.changed() {
            state.set_season_blend(blend);
        }
        ui.label(
            egui::RichText::new(format!("{:.2}", state.season_blend()))
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
    });
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        let label_width = text_width(ui, "Amount", 10.0);
        let value_width = text_width(ui, "0.00", 10.0);
        let window_width = super::typography::measure(
            ui.ctx(),
            "Season window",
            super::typography::TypeRole::BodyStrong,
        ) + 2.0 * crate::ui::kit::theme(ui).components.button.pad_x
            + 4.0;
        let fixed = label_width + value_width + window_width + 20.0;
        ui.spacing_mut().slider_width = (ui.available_width() - fixed).clamp(44.0, 150.0);
        let mut amount = state.season_amount();
        ui.label(
            egui::RichText::new("Amount")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        let response =
            crate::ui::kit::slider_inline(ui, &mut amount, 0.0..=1.0, ui.spacing().slider_width)
                .on_hover_text(format!(
                    "Blend from {} (0) to {} (1).",
                    state.season().previous().label(),
                    state.season().label()
                ));
        if response.changed() {
            state.set_season_amount(amount);
        }
        ui.label(
            egui::RichText::new(format!("{:.2}", state.season_amount()))
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        if theme::compact_button(ui, "Season window", state.season_window, window_width)
            .on_hover_text(
                "Show the same tree in all four seasons side by side, drawn by the real renderer.",
            )
            .clicked()
        {
            state.season_window = !state.season_window;
        }
    });
    ui.add_space(3.0);
}

/// The Snow row of the Generation panel, next to the Season row: the snow
/// load switch and the load amount. The weight is the season's snow amount
/// times this load, so it is 0 in summer and at season Amount 0.
fn snow_row(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(
            egui::RichText::new("Snow")
                .font(theme::micro())
                .color(theme.palette.text_muted),
        );
        let snow = state.snow();
        let mut on = snow.on;
        if crate::ui::kit::checkbox(ui, &mut on, "On")
            .on_hover_text(
                "Snow load: snow gathers on upward-facing branches and leaf cards and bends them down under its weight. Heavy snow droops the crown and thins the outer leaves. The weight is the season's snow amount times Load, so it is 0 in summer.",
            )
            .changed()
        {
            state.set_snow_load(on, snow.load);
        }
        let label_width = text_width(ui, "Load", 10.0);
        let value_width = text_width(ui, "0.00", 10.0);
        ui.spacing_mut().slider_width =
            (ui.available_width() - label_width - value_width - 24.0).clamp(40.0, 150.0);
        let mut load = state.snow().load;
        ui.label(
            egui::RichText::new("Load")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        let response =
            crate::ui::kit::slider_inline(ui, &mut load, 0.0..=1.0, ui.spacing().slider_width)
                .on_hover_text(
                    "How much of the season's snow becomes weight on the geometry, 0 to 1. 0 keeps the old shape; 1 uses the full season snow. The weight is 0 in summer and when season Amount is 0.",
                );
        if response.changed() {
            let on_now = state.snow().on;
            state.set_snow_load(on_now, load);
        }
        ui.label(
            egui::RichText::new(format!("{:.2}", state.snow().load))
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
    });
    ui.add_space(3.0);
}

/// The Growth row of the Generation panel: the five stages as a segmented
/// control, the blend slider to the next older stage, the Growth window
/// button and, in Forest mode, the stage spread slider.
fn growth_row(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 2.0;
        let room = (ui.available_width() - 2.0).max(160.0);
        let labels: Vec<&str> = GrowthStage::ALL.iter().map(|stage| stage.label()).collect();
        let text_total: f32 = labels
            .iter()
            .map(|label| text_width(ui, label, 10.5))
            .sum();
        let padding = ((room - text_total - 8.0) / labels.len() as f32).clamp(6.0, 22.0);
        for stage in GrowthStage::ALL {
            let selected = state.stage() == stage;
            let look = stage.look();
            let hint = format!(
                "{}: trunk height {:.0}%, girth {:.0}%, branches {:.0}% and length {:.0}%, leaf size {:.0}% and density {:.0}%, crown spread {:.0}%, levels {}, split angle {:.0}%, taper {:.0}%, root flare {:.0}%.",
                stage.label(),
                look.trunk_height_scale * 100.0,
                look.trunk_girth_scale * 100.0,
                look.branch_count_scale * 100.0,
                look.branch_length_scale * 100.0,
                look.leaf_size_scale * 100.0,
                look.leaf_density_factor * 100.0,
                look.crown_spread_scale * 100.0,
                look.level_offset,
                look.angle_scale * 100.0,
                look.taper_scale * 100.0,
                look.root_flare_scale * 100.0,
            );
            let width = (text_width(ui, stage.label(), 10.5) + padding).max(28.0);
            if theme::compact_button(ui, stage.label(), selected, width)
                .on_hover_text(hint)
                .clicked()
                && !selected
            {
                state.set_stage(stage);
            }
        }
    });
    // Age row: age in years from 0 to the lifespan, with the stage band it
    // falls in. Moving it moves the tree along the age curve.
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        let label_width = text_width(ui, "Age", 10.0);
        let field_width = 68.0;
        let fixed = label_width + field_width + 14.0;
        ui.spacing_mut().slider_width = (ui.available_width() - fixed).clamp(40.0, 190.0);
        let max_age = state.age_max();
        let mut age = state.age();
        // The stage band the age falls in travels in the hover text, so the
        // row costs no height and the node graph keeps its room at 720.
        let (band_stage, _) = state.effective_stage();
        let (band_from, band_to) = state.age_stage_range();
        let caption = format!(
            "{} · ages {:.0}–{:.0} yr · max {:.0} yr",
            band_stage.label(),
            band_from,
            band_to,
            max_age
        );
        ui.label(
            egui::RichText::new("Age")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        let slider = crate::ui::kit::slider_inline(ui, &mut age, 0.0..=max_age, ui.spacing().slider_width)
            .on_hover_text(format!(
                "Age in years, 0 to the lifespan of {max_age:.0} yr. A tree grows fast when young and slow when old. {caption}. Max age is the lifespan: the age the tree reaches Old."
            ));
        let mut typed = if slider.changed() { age } else { state.age() };
        let field = ui
            .add(
                crate::ui::kit::Number::new(&mut typed)
                    .speed(0.5)
                    .range(0.0..=max_age)
                    .fixed_decimals(0)
                    .suffix(" yr")
                    .width(field_width)
                    .label("Age"),
            )
            .on_hover_text(format!(
                "Type an age in years, for example 150. {caption}."
            ));
        if slider.changed() {
            state.set_age(age);
        } else if field.changed() {
            state.set_age(typed);
        }
    });
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        let mut lifespan = state.age_max();
        ui.label(
            egui::RichText::new("Max age")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        let life = ui
            .add(
                crate::ui::kit::Number::new(&mut lifespan)
                    .speed(1.0)
                    .range(1.0..=5000.0)
                    .fixed_decimals(0)
                    .prefix("")
                    .suffix(" yr")
                    .width(66.0)
                    .label("Max age"),
            )
            .on_hover_text("Lifespan in years: the age at which the plant reaches Old, 1 to 5000 yr.");
        if life.changed() {
            state.set_lifespan(lifespan);
        }
        ui.add_space(6.0);
        let mut rate = state.growth_rate;
        ui.label(
            egui::RichText::new("Growth rate")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        let rate_response = ui
            .add(
                crate::ui::kit::Number::new(&mut rate)
                    .speed(0.01)
                    .range(0.05..=10.0)
                    .fixed_decimals(2)
                    .suffix("×")
                    .width(58.0)
                    .label("Growth rate"),
            )
            .on_hover_text("Growth rate: 1 is the standard age curve. Higher reaches every stage earlier in life, lower later.");
        if rate_response.changed() {
            state.set_growth_rate(rate);
        }
    });
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        let label_width = text_width(ui, "Blend", 10.0);
        let value_width = text_width(ui, "0.00", 10.0);
        let window_width = super::typography::measure(
            ui.ctx(),
            "Growth window",
            super::typography::TypeRole::BodyStrong,
        ) + 2.0 * crate::ui::kit::theme(ui).components.button.pad_x
            + 4.0;
        let live_width = super::typography::measure(
            ui.ctx(),
            "Live growth",
            super::typography::TypeRole::BodyStrong,
        ) + 2.0 * crate::ui::kit::theme(ui).components.button.pad_x
            + 4.0;
        let fixed = label_width + value_width + window_width + live_width + 24.0;
        ui.spacing_mut().slider_width = (ui.available_width() - fixed).clamp(40.0, 150.0);
        let mut blend = state.stage_blend();
        ui.label(
            egui::RichText::new("Blend")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        let response = crate::ui::kit::slider_inline(ui, &mut blend, 0.0..=1.0, ui.spacing().slider_width)
            .on_hover_text(format!(
                "Blend from {} (0) to {} (1).",
                state.stage().label(),
                state.stage().next().label()
            ));
        if response.changed() {
            state.set_stage_blend(blend);
        }
        ui.label(
            egui::RichText::new(format!("{:.2}", state.stage_blend()))
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        if theme::compact_button(ui, "Growth window", state.growth_window, window_width)
            .on_hover_text(
                "Show the same species at Seedling, Sapling, Young, Mature and Old side by side, drawn by the real renderer.",
            )
            .clicked()
        {
            state.growth_window = !state.growth_window;
        }
        if theme::compact_button(ui, "Live growth", state.live_growth_window, live_width)
            .on_hover_text(
                "Age, Max age, Growth rate and site conditions (Light, Moisture, Nutrients, Temperature, Slope limit) with a live viewport preview and a settled rebuild on release.",
            )
            .clicked()
        {
            state.live_growth_window = !state.live_growth_window;
        }
    });
    if state.scene_mode().is_forest() {
        ui.add_space(2.0);
        let lifespan = state.age_max();
        let spread = state.age_spread();
        let mut on = spread.is_some();
        ui.horizontal(|ui| {
            ui.add_space(9.0);
            if crate::ui::kit::checkbox(ui, &mut on, "Age spread")
                .on_hover_text(
                    "Give each forest tree its own age in years from the forest seed inside the range. The same seed gives the same mix.",
                )
                .changed()
            {
                let range = spread.unwrap_or([0.0, lifespan]);
                state.set_age_spread(on.then_some(range));
            }
        });
        // The two ages sit on their own row with roomy fields, so the oldest
        // age reads in full at 1280x800 in Forest mode.
        if let Some([mut low, mut high]) = state.age_spread() {
            ui.horizontal(|ui| {
                ui.add_space(9.0);
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(
                    egui::RichText::new("Ages")
                        .font(theme::micro())
                        .color(theme.palette.text_secondary),
                );
                let mut changed = false;
                if ui
                    .add(
                        crate::ui::kit::Number::new(&mut low)
                            .speed(1.0)
                            .range(0.0..=lifespan)
                            .fixed_decimals(0)
                            .suffix(" yr")
                            .width(74.0)
                            .label("Youngest age"),
                    )
                    .on_hover_text("Youngest age in years for the stand, from 0 to Max age.")
                    .changed()
                {
                    changed = true;
                }
                ui.label(
                    egui::RichText::new("to")
                        .font(theme::micro())
                        .color(theme.palette.text_secondary),
                );
                if ui
                    .add(
                        crate::ui::kit::Number::new(&mut high)
                            .speed(1.0)
                            .range(0.0..=lifespan)
                            .fixed_decimals(0)
                            .suffix(" yr")
                            .width(74.0)
                            .label("Oldest age"),
                    )
                    .on_hover_text("Oldest age in years for the stand, from 0 to Max age.")
                    .changed()
                {
                    changed = true;
                }
                if changed {
                    state.set_age_spread(Some([low.min(high), low.max(high)]));
                }
            });
        }
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.add_space(9.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            let label_width = text_width(ui, "Stage spread", 10.0);
            let value_width = text_width(ui, "0.00", 10.0);
            let fixed = label_width + value_width + 8.0;
            ui.spacing_mut().slider_width = (ui.available_width() - fixed).clamp(60.0, 190.0);
            let mut spread = state.stage_spread();
            ui.label(
                egui::RichText::new("Stage spread")
                    .font(theme::micro())
                    .color(theme.palette.text_secondary),
            );
            let response = crate::ui::kit::slider_inline(ui, &mut spread, 0.0..=1.0, ui.spacing().slider_width)
                .on_hover_text(
                    "Give each forest tree a different stage from the forest seed. 0 keeps one age; 1 spreads Seedling to Old. The same seed gives the same forest.",
                );
            if response.changed() {
                state.set_stage_spread(spread);
            }
            ui.label(
                egui::RichText::new(format!("{:.2}", state.stage_spread()))
                    .font(theme::micro())
                    .color(theme.palette.text_secondary),
            );
        });
    }
    ui.add_space(3.0);
}

/// One small labelled slider of the Ground row. Returns true when the value
/// changed.
fn ground_slider(
    ui: &mut egui::Ui,
    theme: &Theme,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    decimals: usize,
    hint: &str,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        let label_width = text_width(ui, label, 10.0).max(text_width(ui, "Clearings", 10.0));
        let value_text = format!("{:.*}", decimals, *value);
        let value_width = text_width(ui, &value_text, 10.0).max(26.0);
        let fixed = label_width + value_width + 10.0;
        ui.spacing_mut().slider_width = (ui.available_width() - fixed).clamp(50.0, 190.0);
        ui.allocate_ui_with_layout(
            egui::vec2(label_width, 16.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(label)
                        .font(theme::micro())
                        .color(theme.palette.text_secondary),
                );
            },
        );
        let response = crate::ui::kit::slider_inline(ui, value, range, ui.spacing().slider_width)
            .on_hover_text(hint);
        if response.changed() {
            changed = true;
        }
        ui.add_sized(
            [value_width, 16.0],
            egui::Label::new(
                egui::RichText::new(format!("{:.*}", decimals, *value))
                    .font(theme::micro())
                    .color(theme.palette.text_secondary),
            ),
        );
    });
    changed
}

/// The Ground row of the Generation panel: the ground layer switch, seed and
/// the density, height, colour variation, patches and clearings sliders.
fn ground_row(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    use crate::tree::ground::GroundParams;
    ui.add_space(3.0);
    let mut ground = state.ground_params();
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.label(
            egui::RichText::new("Ground")
                .font(theme::micro())
                .font(theme::micro())
                .color(theme.palette.text_muted),
        );
        ui.add_space(1.0);
        for (label, on) in [("On", true), ("Off", false)] {
            let hint = if on {
                "Grow the ground layer: grasses, flowers, moss, ferns and bushes under the forest."
            } else {
                "Turn the ground layer off. The forest stays as it was."
            };
            if theme::compact_button(ui, label, ground.on == on, 34.0)
                .on_hover_text(hint)
                .clicked()
                && ground.on != on
            {
                ground.on = on;
                changed = true;
            }
        }
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new("Seed")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        let seed = ui
            .add(
                crate::ui::kit::Number::new(&mut ground.seed)
                    .speed(1.0)
                    .range(0..=999_999u64),
            )
            .on_hover_text(
                "Ground seed. The same seed and settings give the same ground every time.",
            );
        if seed.changed() {
            changed = true;
        }
    });
    changed |= ground_slider(
        ui,
        theme,
        "Density",
        &mut ground.density,
        GroundParams::DENSITY,
        2,
        "How much ground cover fills the forest floor, 0 to 1.",
    );
    changed |= ground_slider(
        ui,
        theme,
        "Height",
        &mut ground.height,
        GroundParams::HEIGHT,
        2,
        "Height multiplier of every ground plant, 0.2 to 2.5.",
    );
    changed |= ground_slider(
        ui,
        theme,
        "Colour",
        &mut ground.color_variation,
        GroundParams::COLOR_VARIATION,
        2,
        "Per-plant colour variation around each kind's base colour, 0 to 1.",
    );
    changed |= ground_slider(
        ui,
        theme,
        "Patches",
        &mut ground.patches,
        GroundParams::PATCHES,
        2,
        "Gather the ground into patches of one kind, 0 to 1. 0 keeps an even mix.",
    );
    changed |= ground_slider(
        ui,
        theme,
        "Clearings",
        &mut ground.clearings,
        GroundParams::CLEARINGS,
        2,
        "Leave patches of bare ground as clearings, 0 to 1.",
    );
    if changed {
        state.set_ground(ground);
    }
    ui.add_space(3.0);
}

/// One small labelled count slider of the Roots section.
fn root_count_slider(
    ui: &mut egui::Ui,
    theme: &Theme,
    label: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    hint: &str,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        let label_width = text_width(ui, label, 10.0).max(text_width(ui, "Spread", 10.0));
        let value_width = text_width(ui, "00", 10.0).max(26.0);
        let fixed = label_width + value_width + 10.0;
        ui.spacing_mut().slider_width = (ui.available_width() - fixed).clamp(50.0, 190.0);
        ui.allocate_ui_with_layout(
            egui::vec2(label_width, 16.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(
                    egui::RichText::new(label)
                        .font(theme::micro())
                        .color(theme.palette.text_secondary),
                );
            },
        );
        let mut v = *value as f32;
        if crate::ui::kit::slider_inline(
            ui,
            &mut v,
            *range.start() as f32..=*range.end() as f32,
            ui.spacing().slider_width,
        )
        .on_hover_text(hint)
        .changed()
        {
            *value = (v.round() as u32).clamp(*range.start(), *range.end());
            changed = true;
        }
        ui.add_sized(
            [value_width, 16.0],
            egui::Label::new(
                egui::RichText::new(format!("{value}"))
                    .font(theme::micro())
                    .color(theme.palette.text_secondary),
            ),
        );
    });
    changed
}

/// The Roots section of the Generation panel: On/Off, the tap, lateral and
/// fine root tabs, and the count, angle, taper, spread and depth sliders.
fn roots_section(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    let mut roots = state.roots_settings();
    let mut changed = state.roots_group > 2;
    if state.roots_group > 2 {
        state.roots_group = 0;
    }
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.label(
            egui::RichText::new("Roots")
                .font(theme::micro())
                .font(theme::micro())
                .color(theme.palette.text_muted),
        );
        ui.add_space(1.0);
        for (label, on) in [("On", true), ("Off", false)] {
            let hint = if on {
                "Grow a tap root, lateral roots and fine roots under the trunk."
            } else {
                "Turn the root system off. The tree looks exactly as it did before."
            };
            if theme::compact_button(ui, label, roots.on == on, 34.0)
                .on_hover_text(hint)
                .clicked()
                && roots.on != on
            {
                roots.on = on;
                changed = true;
            }
        }
        ui.add_space(3.0);
        // The environment switch shares the Roots row so it adds no height
        // when it is off and the node graph keeps its room.
        let mut env = state.environment_settings();
        if crate::ui::kit::checkbox(ui, &mut env.on, "Environment")
            .on_hover_text(
                "Environment-aware growth: terrain, light and obstacles. Off keeps the classic tree.",
            )
            .changed()
        {
            state.set_environment(env);
        }
        // The Ground props settings sit behind this tick, which shares the
        // Roots row, so a closed Ground props section adds no height and the
        // node graph keeps its room. The On/Off switch is the first row of
        // the controls it opens.
        crate::ui::kit::checkbox(ui, &mut state.props_open, "Props")
            .on_hover_text(
                "Ground props: grass tufts and rocks around the base. Ticking opens their On/Off switch and their species, seed and shape controls below.",
            );
    });
    if roots.on {
        // System controls: branching levels, reach, depth and the ground.
        changed |= root_count_slider(
            ui,
            theme,
            "Levels",
            &mut roots.levels,
            0..=3,
            "Branching levels beyond the tap and lateral roots. 0 grows no fine roots.",
        );
        changed |= ground_slider(
            ui,
            theme,
            "Spread",
            &mut roots.spread,
            0.05..=12.0,
            2,
            "Reach of the root system around the trunk, in metres.",
        );
        changed |= ground_slider(
            ui,
            theme,
            "Depth",
            &mut roots.depth,
            0.05..=8.0,
            2,
            "Depth of the root system, in metres.",
        );
        changed |= ground_slider(
            ui,
            theme,
            "Spread angle",
            &mut roots.spread_angle,
            0.0..=90.0,
            0,
            "How far the root tips and the lateral ring fan out, in degrees.",
        );
        changed |= ground_slider(
            ui,
            theme,
            "Length ratio",
            &mut roots.length_ratio,
            0.15..=0.95,
            2,
            "Length of a child root as a fraction of its parent.",
        );
        changed |= ground_slider(
            ui,
            theme,
            "Ground depth",
            &mut roots.ground_depth,
            0.1..=12.0,
            1,
            "No root goes deeper than this below the trunk base, in metres.",
        );
        // Ground obstacles: add, edit and remove.
        ui.horizontal(|ui| {
            ui.add_space(9.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(
                egui::RichText::new("Obstacles")
                    .font(theme::micro())
                    .color(theme.palette.text_muted),
            );
            if theme::compact_button(ui, "Add", false, 34.0)
                .on_hover_text("Add a ground obstacle the roots bend around.")
                .clicked()
                && roots.obstacles.len() < 8
            {
                let next = roots.obstacles.len() as f32;
                roots.obstacles.push(crate::model::RootObstacle {
                    center: [1.2 + next * 0.7, 0.4 * (next + 1.0)],
                    radius: 0.6,
                    height: 1.2,
                });
                changed = true;
            }
        });
        let mut remove: Option<usize> = None;
        for (index, obstacle) in roots.obstacles.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add_space(9.0);
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(
                    egui::RichText::new(format!("{}", index + 1))
                        .font(theme::micro())
                        .color(theme.palette.text_secondary),
                );
                changed |= ui
                    .add(
                        crate::ui::kit::Number::new(&mut obstacle.center[0])
                            .speed(0.05)
                            .prefix("x "),
                    )
                    .on_hover_text("Obstacle centre X, in metres.")
                    .changed();
                changed |= ui
                    .add(
                        crate::ui::kit::Number::new(&mut obstacle.center[1])
                            .speed(0.05)
                            .prefix("z "),
                    )
                    .on_hover_text("Obstacle centre Z, in metres.")
                    .changed();
                changed |= ui
                    .add(
                        crate::ui::kit::Number::new(&mut obstacle.radius)
                            .speed(0.02)
                            .range(0.05..=20.0)
                            .prefix("r "),
                    )
                    .on_hover_text("Obstacle radius, in metres.")
                    .changed();
                changed |= ui
                    .add(
                        crate::ui::kit::Number::new(&mut obstacle.height)
                            .speed(0.05)
                            .range(0.0..=12.0)
                            .prefix("h "),
                    )
                    .on_hover_text("Obstacle height below the ground, in metres.")
                    .changed();
                if theme::compact_button(ui, "Remove", false, 48.0)
                    .on_hover_text("Remove this ground obstacle.")
                    .clicked()
                {
                    remove = Some(index);
                }
            });
        }
        if let Some(index) = remove {
            roots.obstacles.remove(index);
            changed = true;
        }
        ui.horizontal(|ui| {
            ui.add_space(9.0);
            ui.spacing_mut().item_spacing.x = 3.0;
            for (index, label) in ["Tap root", "Lateral roots", "Fine roots"]
                .iter()
                .enumerate()
            {
                let hint = match index {
                    0 => "The deep tap root under the centre of the trunk.",
                    1 => "Roots that spread around the trunk near the ground.",
                    _ => "Short fine roots that branch off the tap and lateral roots.",
                };
                let width = text_width(ui, label, 10.5) + 14.0;
                if theme::compact_button(ui, label, state.roots_group as usize == index, width)
                    .on_hover_text(hint)
                    .clicked()
                {
                    state.roots_group = index as u8;
                    changed = true;
                }
            }
        });
        let group = state.roots_group.min(2) as usize;
        let mut group_gen = match group {
            0 => roots.tap,
            1 => roots.lateral,
            _ => roots.fine,
        };
        let max_count = [2u32, 16, 6][group];
        changed |= root_count_slider(
            ui,
            theme,
            "Count",
            &mut group_gen.count,
            0..=max_count,
            match group {
                0 => "How many tap roots grow down from the centre. 0 to 2.",
                1 => "How many lateral roots grow around the trunk. 0 to 16.",
                _ => "How many fine roots grow on each parent root. 0 to 6.",
            },
        );
        changed |= ground_slider(
            ui,
            theme,
            "Angle",
            &mut group_gen.angle,
            0.0..=90.0,
            0,
            "The angle of the root away from its start direction, in degrees.",
        );
        changed |= ground_slider(
            ui,
            theme,
            "Taper",
            &mut group_gen.taper,
            0.05..=0.95,
            2,
            "The tip radius as a fraction of the base radius.",
        );
        changed |= ground_slider(
            ui,
            theme,
            "Spread",
            &mut group_gen.spread,
            0.05..=12.0,
            2,
            "How far the root reaches away from the trunk, in metres.",
        );
        changed |= ground_slider(
            ui,
            theme,
            "Depth",
            &mut group_gen.depth,
            0.05..=8.0,
            2,
            "How deep the root reaches below the trunk base, in metres.",
        );
        match group {
            0 => roots.tap = group_gen,
            1 => roots.lateral = group_gen,
            _ => roots.fine = group_gen,
        }
    }
    if changed {
        state.set_roots(roots);
    }
    ui.add_space(3.0);
}

/// The Environment section of the Generation panel: terrain, surface, light
/// and branch obstacles for the single tree. Off by default, so the tree is
/// the classic tree.
fn environment_section(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    use crate::tree::environment::{SurfaceKind, TerrainSource};
    let mut env = state.environment_settings();
    if !env.on {
        return;
    }
    let mut changed = false;
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(
            egui::RichText::new("Environment")
                .font(theme::micro())
                .font(theme::micro())
                .color(theme.palette.text_muted),
        );
        if crate::ui::kit::checkbox(ui, &mut env.on, "On")
            .on_hover_text(
                "Let terrain, light and obstacles shape growth. Off keeps the classic tree.",
            )
            .changed()
        {
            changed = true;
        }
    });
    {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(9.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(
                egui::RichText::new("Terrain")
                    .font(theme::micro())
                    .color(theme.palette.text_secondary),
            );
            for source in TerrainSource::ALL {
                if theme::compact_button(ui, source.label(), env.terrain == source, 58.0)
                    .on_hover_text(match source {
                        TerrainSource::Flat => "Flat ground: no slope and no elevation.",
                        TerrainSource::Procedural => {
                            "Smooth seeded hills with elevation and slope."
                        }
                        TerrainSource::Image => "A heightmap image, white is high.",
                    })
                    .clicked()
                    && env.terrain != source
                {
                    env.terrain = source;
                    changed = true;
                }
            }
        });
        if env.terrain == TerrainSource::Image {
            ui.horizontal(|ui| {
                ui.add_space(9.0);
                ui.label(
                    egui::RichText::new("Heightmap")
                        .font(theme::micro())
                        .color(theme.palette.text_secondary),
                );
                if crate::ui::kit::text_field_with(
                    ui,
                    &mut env.heightmap,
                    crate::ui::kit::TextInputOptions::new((ui.available_width() - 14.0).max(60.0)),
                )
                .on_hover_text("Heightmap image path (PNG, JPEG or GIF). White is high.")
                .changed()
                {
                    changed = true;
                }
            });
        }
        changed |= ground_slider(
            ui,
            theme,
            "Height",
            &mut env.height_scale,
            0.0..=80.0,
            1,
            "Elevation range of the terrain, in metres either side of zero.",
        );
        if env.terrain == TerrainSource::Procedural {
            changed |= ground_slider(
                ui,
                theme,
                "Wavelength",
                &mut env.wavelength,
                2.0..=400.0,
                0,
                "Distance between hill crests, in metres.",
            );
        }
        if env.terrain == TerrainSource::Image {
            changed |= ground_slider(
                ui,
                theme,
                "Map size",
                &mut env.map_size,
                2.0..=400.0,
                0,
                "World size the heightmap covers, in metres.",
            );
        }
        ui.horizontal_wrapped(|ui| {
            ui.add_space(9.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(
                egui::RichText::new("Surface")
                    .font(theme::micro())
                    .color(theme.palette.text_secondary),
            );
            for surface in SurfaceKind::ALL {
                if theme::compact_button(ui, surface.label(), env.surface == surface, 46.0)
                    .on_hover_text(match surface {
                        SurfaceKind::Soil => {
                            "Soil: steep ground turns to rock, high ground to snow."
                        }
                        SurfaceKind::Rock => "Rock everywhere: growth still slows on slopes.",
                        SurfaceKind::Sand => "Sand everywhere.",
                        SurfaceKind::Snow => "Snow everywhere: the shorter season slows growth.",
                    })
                    .clicked()
                    && env.surface != surface
                {
                    env.surface = surface;
                    changed = true;
                }
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(9.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(
                egui::RichText::new("Temperature")
                    .font(theme::micro())
                    .color(theme.palette.text_secondary),
            );
            if ui
                .add(
                    crate::ui::kit::Number::new(&mut env.temperature)
                        .speed(0.5)
                        .range(-30.0..=45.0)
                        .fixed_decimals(0)
                        .suffix(" °C")
                        .width(66.0)
                        .label("Temperature"),
                )
                .on_hover_text(
                    "Air temperature at the site in degrees Celsius. 15 °C is neutral: cold and very hot sites grow slower. The soil type slows growth too: soil is best, then sand, rock and snow.",
                )
                .changed()
            {
                changed = true;
            }
        });
        changed |= ground_slider(
            ui,
            theme,
            "Light level",
            &mut env.light,
            0.0..=1.0,
            2,
            "Site light: 0 is deep shade, 1 is full sun, 0.5 is neutral. Low light slows growth.",
        );
        changed |= ground_slider(
            ui,
            theme,
            "Moisture",
            &mut env.moisture,
            0.0..=1.0,
            2,
            "Site moisture: 0 is dry, 1 is wet, 0.5 is neutral. Poor moisture slows growth.",
        );
        changed |= ground_slider(
            ui,
            theme,
            "Nutrients",
            &mut env.nutrients,
            0.0..=1.0,
            2,
            "Site nutrients: 0 is poor, 1 is rich, 0.5 is neutral. Poor soil slows growth.",
        );
        changed |= ground_slider(
            ui,
            theme,
            "Slope limit",
            &mut env.slope_limit,
            2.0..=90.0,
            0,
            "Growth slows on a slope and stops past this limit, in degrees.",
        );
        changed |= ground_slider(
            ui,
            theme,
            "Snow shorten",
            &mut env.snow_shorten,
            0.0..=1.0,
            2,
            "How much a snow surface shortens the season, 0 to 1.",
        );
        ui.horizontal(|ui| {
            ui.add_space(9.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            if crate::ui::kit::checkbox(ui, &mut env.light_on, "Light")
                .on_hover_text(
                    "Shaded branches stretch longer and low branches in deep shade die back.",
                )
                .changed()
            {
                changed = true;
            }
            if crate::ui::kit::checkbox(ui, &mut env.obstacle_bend, "Branch obstacles")
                .on_hover_text("Bend the trunk and branches around the root obstacle list.")
                .changed()
            {
                changed = true;
            }
        });
        if env.light_on {
            changed |= ground_slider(
                ui,
                theme,
                "Light response",
                &mut env.light_strength,
                0.0..=1.0,
                2,
                "How strongly shade stretches branches and thins low ones, 0 to 1.",
            );
            changed |= ground_slider(
                ui,
                theme,
                "Sun azimuth",
                &mut env.sun_azimuth,
                0.0..=360.0,
                0,
                "Sun compass direction in degrees.",
            );
            changed |= ground_slider(
                ui,
                theme,
                "Sun height",
                &mut env.sun_elevation,
                0.0..=90.0,
                0,
                "Sun height above the horizon in degrees.",
            );
        }
    }
    if changed {
        state.set_environment(env);
    }
    ui.add_space(3.0);
}

/// The Ground props settings rows: On/Off and Settings, then the species,
/// seed, count, radius and height controls. Drawn inside the shared scroll
/// area of the Generation panel when the Props tick is on.
fn ground_props_controls(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    use crate::tree::props::{GrassSpecies, MAX_GRASS_TUFTS, MAX_ROCKS, RockSpecies};
    let mut props = state.ground_props.clamped();
    if !state.props_open {
        return;
    }
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.label(
            egui::RichText::new("Ground props")
                .font(theme::micro())
                .color(theme.palette.text_muted),
        );
        ui.add_space(1.0);
        for (label, on) in [("On", true), ("Off", false)] {
            let hint = if on {
                "Grass tufts and rocks around the tree base. They show in the viewport and the browser, and go out with the OBJ and glTF exports."
            } else {
                "Turn the grass tufts and rocks off. The tree stays as it was."
            };
            if theme::compact_button(ui, label, props.on == on, 34.0)
                .on_hover_text(hint)
                .clicked()
                && props.on != on
            {
                props.on = on;
                changed = true;
            }
        }
        ui.add_space(3.0);
        crate::ui::kit::checkbox(ui, &mut state.props_open, "Settings")
            .on_hover_text("Show or hide these Ground props controls. The props stay on.");
    });
    if !props.on {
        if changed {
            state.set_ground_props(props);
        }
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.label(
            egui::RichText::new("Grass species")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        for species in GrassSpecies::ALL {
            if theme::compact_button(ui, species.label(), props.grass == species, 92.0)
                .on_hover_text("The grass that grows around the base.")
                .clicked()
                && props.grass != species
            {
                props.grass = species;
                changed = true;
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 3.0;
        ui.label(
            egui::RichText::new("Rock species")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        for species in RockSpecies::ALL {
            if theme::compact_button(ui, species.label(), props.rock == species, 72.0)
                .on_hover_text("The stone of the rocks and stones on the ground.")
                .clicked()
                && props.rock != species
            {
                props.rock = species;
                changed = true;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(
            egui::RichText::new("Seed")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        if ui
            .add(
                crate::ui::kit::Number::new(&mut props.seed)
                    .speed(1.0)
                    .range(0..=999_999u64),
            )
            .on_hover_text(
                "Ground props seed. The same seed and settings give the same ground every time.",
            )
            .changed()
        {
            changed = true;
        }
    });
    let mut grass_count = props.grass_count as f32;
    if ground_slider(
        ui,
        theme,
        "Grass tufts",
        &mut grass_count,
        0.0..=MAX_GRASS_TUFTS as f32,
        0,
        "Number of grass tufts around the base.",
    ) {
        props.grass_count = grass_count.round().clamp(0.0, MAX_GRASS_TUFTS as f32) as u32;
        changed = true;
    }
    changed |= ground_slider(
        ui,
        theme,
        "Grass radius",
        &mut props.grass_radius,
        0.5..=16.0,
        1,
        "Radius of the grassy patch around the trunk, in metres.",
    );
    changed |= ground_slider(
        ui,
        theme,
        "Grass height",
        &mut props.grass_height,
        0.05..=1.2,
        2,
        "Height of one grass tuft, in metres.",
    );
    let mut rock_count = props.rock_count as f32;
    if ground_slider(
        ui,
        theme,
        "Rocks",
        &mut rock_count,
        0.0..=MAX_ROCKS as f32,
        0,
        "Number of rocks and stones on the ground.",
    ) {
        props.rock_count = rock_count.round().clamp(0.0, MAX_ROCKS as f32) as u32;
        changed = true;
    }
    changed |= ground_slider(
        ui,
        theme,
        "Rock radius",
        &mut props.rock_radius,
        0.5..=16.0,
        1,
        "Radius of the rock scatter around the trunk, in metres.",
    );
    changed |= ground_slider(
        ui,
        theme,
        "Rock size",
        &mut props.rock_size,
        0.08..=1.5,
        2,
        "Base size of a rock, in metres.",
    );
    // Ground material: the soil colour, grass density and rock scatter, so a
    // scene can be shaped toward a reference look.
    changed |= ground_slider(
        ui,
        theme,
        "Grass density",
        &mut props.grass_density,
        0.0..=1.0,
        2,
        "Multiplier on the grass, clover and rosette cover, 0 to 1. 0 leaves bare ground.",
    );
    changed |= ground_slider(
        ui,
        theme,
        "Rock scatter",
        &mut props.rock_scatter,
        0.0..=1.0,
        2,
        "Multiplier on the rock scatter, 0 to 1. 0 removes the rocks.",
    );
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(
            egui::RichText::new("Ground colour")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        if crate::ui::kit::color_field(ui, &mut props.ground_color, "Ground colour", true, 52.0)
            .on_hover_text(
                "The soil colour the ground props grow from: it tints blade roots, clover stems and the soil-stained foot of each rock.",
            )
            .changed()
        {
            changed = true;
        }
    });
    if changed {
        let clamped = props.clamped();
        state.set_ground_props(clamped);
    }
}

/// The Lighting row above the Generation panel's controls: a summary of the
/// current time of day and sky and the switch that opens the full Lighting
/// controls.
fn lighting_row(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    ui.add_space(1.0);
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(
            egui::RichText::new("Lighting")
                .font(theme::micro())
                .color(theme.palette.text_muted),
        );
        ui.label(
            egui::RichText::new(format!(
                "{:.1} h · {}",
                state.look.time_of_day,
                state.look.sky_preset.label()
            ))
            .font(theme::micro())
            .color(theme.palette.text_secondary),
        );
        crate::ui::kit::checkbox(ui, &mut state.lighting_open, "Controls")
            .on_hover_text(
                "Show or hide the Lighting controls: time of day, sun, sky, ambient and fill, exposure and grade, shadows and height fog. Every value is saved with the scene and drives the viewport and the preview.",
            );
    });
    ui.add_space(1.0);
}

/// The Lighting controls: every look value as a real control with live
/// preview. Time of day drives the sun, sky and ambient together; a sky
/// preset sets the sky and fill; every value can then be tuned on its own.
fn lighting_section(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    use crate::tree::look::{LookBackdrop, SkyPreset};
    if !state.lighting_open {
        return;
    }
    let mut look = state.look.clamped();
    let mut changed = false;
    let hint = |text: &str| text.to_owned();
    // Time of day first: it moves the sun, sky and ambient together.
    let before_time = look.time_of_day;
    if ground_slider(
        ui,
        theme,
        "Time of day",
        &mut look.time_of_day,
        0.0..=24.0,
        1,
        "Hours 0 to 24. Moving it drives the sun position, sun colour, sky colours and ambient fill together: sunrise at 06:00, noon at 12:30, sunset around 19:00.",
    ) {
        changed = true;
    }
    if (look.time_of_day - before_time).abs() > 1e-6 {
        look.apply_time_of_day();
    }
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(
            egui::RichText::new("Sky")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        let options: Vec<(SkyPreset, &str)> =
            SkyPreset::ALL.iter().map(|preset| (*preset, preset.label())).collect();
        if crate::ui::kit::select(ui, &mut look.sky_preset, &options, 112.0, true, "Sky preset")
            .on_hover_text(
                "Preset skies: Clear, Golden hour, Overcast, Jungle, Studio and Night. Each sets the sky colours, brightness, ambient fill, bounce and backdrop.",
            )
            .changed()
        {
            look.apply_sky_preset(look.sky_preset);
            changed = true;
        }
        let backdrops: Vec<(LookBackdrop, &str)> = LookBackdrop::ALL
            .iter()
            .map(|backdrop| (*backdrop, backdrop.label()))
            .collect();
        if crate::ui::kit::select(
            ui,
            &mut look.backdrop,
            &backdrops,
            104.0,
            true,
            "Backdrop",
        )
        .on_hover_text("What fills the viewport behind the plant: a sky gradient, a neutral studio sweep or the dark viewport.")
        .changed()
        {
            changed = true;
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(9.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(
            egui::RichText::new("Sun colour")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
        let mut colour = look.sun_colour.map(|c| c.clamp(0.0, 1.0));
        if crate::ui::kit::color_field(ui, &mut colour, "Sun colour", true, 52.0)
            .on_hover_text("The colour of the sunlight.")
            .changed()
        {
            look.sun_colour = colour;
            changed = true;
        }
    });
    let mut row = |label: &str,
                   value: &mut f32,
                   range: std::ops::RangeInclusive<f32>,
                   decimals: usize,
                   text: &str| {
        changed |= ground_slider(ui, theme, label, value, range, decimals, &hint(text));
    };
    row(
        "Sun elevation",
        &mut look.sun_elevation,
        -10.0..=90.0,
        0,
        "Sun height above the horizon in degrees.",
    );
    row(
        "Sun azimuth",
        &mut look.sun_azimuth,
        0.0..=360.0,
        0,
        "Sun direction around the plant in degrees.",
    );
    row(
        "Sun intensity",
        &mut look.sun_intensity,
        0.0..=4.0,
        2,
        "Strength of direct sunlight.",
    );
    row(
        "Sun softness",
        &mut look.sun_softness,
        0.0..=1.0,
        2,
        "Softens the light terminator and rim light.",
    );
    row(
        "Sky brightness",
        &mut look.sky_brightness,
        0.2..=2.0,
        2,
        "Brightness multiplier of the sky and backdrop.",
    );
    row(
        "Light shafts",
        &mut look.light_shafts,
        0.0..=1.0,
        2,
        "Volumetric sun shafts through the canopy: real beams in the air with soft edges that fade with distance, and a glow near the sun. Off by default; the Jungle sky preset turns them on.",
    );
    if look.light_shafts > 0.001 {
        row(
            "Shaft length",
            &mut look.light_shaft_length,
            2.0..=80.0,
            0,
            "How far from the lens the air beams reach into the scene, in metres.",
        );
        row(
            "Shaft width",
            &mut look.light_shaft_width,
            0.2..=6.0,
            2,
            "How wide one beam band is, in metres.",
        );
    }
    row(
        "Ambient",
        &mut look.ambient_intensity,
        0.0..=2.0,
        2,
        "Strength of the sky fill light.",
    );
    row(
        "Exposure",
        &mut look.exposure,
        -3.0..=3.0,
        2,
        "Exposure in stops. 0 leaves the image as it is.",
    );
    row(
        "Contrast",
        &mut look.contrast,
        0.5..=1.8,
        2,
        "Contrast around mid grey.",
    );
    row(
        "Gamma",
        &mut look.gamma,
        0.6..=1.6,
        2,
        "Display gamma curve.",
    );
    row(
        "Saturation",
        &mut look.saturation,
        0.0..=2.0,
        2,
        "Colour saturation of the viewport image.",
    );
    row(
        "Shadow strength",
        &mut look.shadow_strength,
        0.0..=1.0,
        2,
        "Darkness of the soft ground contact shadow under the plant.",
    );
    row(
        "Shadow softness",
        &mut look.shadow_softness,
        0.0..=1.0,
        2,
        "How far the ground shadow fades out at its rim.",
    );
    row(
        "Fog density",
        &mut look.fog_density,
        0.0..=0.15,
        3,
        "Height fog density at the base height, per metre: light scattered per metre along the view ray. 0 is no fog.",
    );
    row(
        "Fog height",
        &mut look.fog_height,
        -20.0..=100.0,
        1,
        "Base height of the fog layer in metres. Density is highest here and falls off above it, so a far plant's base is more veiled than its crown.",
    );
    row(
        "Fog falloff",
        &mut look.fog_falloff,
        0.5..=100.0,
        1,
        "Height falloff in metres: density drops to 1/e of its base value every falloff metres above Fog height.",
    );
    row(
        "Fog distance",
        &mut look.fog_distance,
        5.0..=500.0,
        0,
        "How far the fog layer reaches from the camera in metres. The optical depth integrates along the view ray up to this distance.",
    );
    let mut colour_row = |ui: &mut egui::Ui, label: &str, colour: &mut [f32; 3], text: &str| {
        ui.horizontal(|ui| {
            ui.add_space(9.0);
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(
                egui::RichText::new(label)
                    .font(theme::micro())
                    .color(theme.palette.text_secondary),
            );
            let mut shown = colour.map(|c| c.clamp(0.0, 1.0));
            if crate::ui::kit::color_field(ui, &mut shown, label, true, 52.0)
                .on_hover_text(text)
                .changed()
            {
                *colour = shown;
                changed = true;
            }
        });
    };
    colour_row(
        ui,
        "Sky colour",
        &mut look.sky_colour,
        "The sky zenith colour.",
    );
    colour_row(
        ui,
        "Horizon colour",
        &mut look.horizon_colour,
        "The sky colour at the horizon.",
    );
    if look.light_shafts > 0.001 {
        colour_row(
            ui,
            "Shaft colour",
            &mut look.light_shaft_colour,
            "The colour of the sun beams in the air.",
        );
    }
    colour_row(
        ui,
        "Ambient colour",
        &mut look.ambient_colour,
        "The colour of the sky fill light.",
    );
    colour_row(
        ui,
        "Ground bounce",
        &mut look.ground_bounce,
        "Warm light reflected up from the ground.",
    );
    colour_row(
        ui,
        "Fog colour",
        &mut look.fog_colour,
        "The fog colour at the base of the layer. It warms toward the sun along view rays that look toward the sun.",
    );
    if changed {
        state.look = look.clamped();
    }
}

pub(super) fn generation_panel(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    let theme = state.theme;
    let forest_mode = state.scene_mode().is_forest();
    panel(ui, rect, &theme, |ui| {
        let (gear, close) = header(
            ui,
            &theme,
            if forest_mode { "Forest" } else { "Generation" },
            if forest_mode {
                Some("Scatter, wind and export settings for the whole forest.")
            } else {
                Some("Per-node settings for the selected tile.")
            },
            Some(Panel::Generation),
        );
        if close {
            state.layout.set_visible(Panel::Generation, false);
        }
        if gear {
            state.toggle_node_settings();
        }

        // The Season and Growth rows work in both modes and every plant
        // form, so they are always one click away.
        season_row(ui, &theme, state);
        ui.add_space(2.0);
        snow_row(ui, &theme, state);
        ui.add_space(2.0);
        growth_row(ui, &theme, state);
        ui.add_space(2.0);
        lighting_row(ui, &theme, state);
        let props_open = state.props_open;
        if state.scene_mode().is_forest() {
            ground_row(ui, &theme, state);
            ui.add_space(2.0);
        } else {
            if !state.environment_settings().on
                && !state.roots_settings().on
                && !props_open
                && !state.lighting_open
            {
                // Every section is at rest: keep the layout as it was so the
                // node graph below keeps its room.
                roots_section(ui, &theme, state);
                ui.add_space(2.0);
            } else {
                // Roots, Environment, Lighting and the Ground props together
                // are taller than the panel on a laptop screen, so they scroll
                // in their own area and stay reachable without dragging the
                // splitter.
                let max_height = (ui.available_height() - 60.0).clamp(96.0, 460.0);
                let mut area = egui::ScrollArea::vertical()
                    .id_salt("generation_controls")
                    .max_height(max_height)
                    .auto_shrink([false, true]);
                if let Some(offset) = state.generation_scroll.take() {
                    area = area.vertical_scroll_offset(offset);
                }
                area.show(ui, |ui| {
                    lighting_section(ui, &theme, state);
                    ui.add_space(2.0);
                    roots_section(ui, &theme, state);
                    ui.add_space(2.0);
                    ground_props_controls(ui, &theme, state);
                    ui.add_space(2.0);
                    environment_section(ui, &theme, state);
                    ui.add_space(2.0);
                });
            }
        }
        // Reusable presets sit at the top of the panel, never over Materials.
        state.preset_library_section(ui);
        ui.add_space(4.0);
        // Single tree or Forest, below the library.
        mode_switch(ui, state);
        if state.scene_mode().is_forest() {
            // Forest mode fills the column with the scatter. The zones and the
            // node graph belong to the single tree, and Properties still edits
            // the zone the whole forest follows.
            let area = Rect::from_min_max(
                pos2(ui.max_rect().left(), ui.min_rect().bottom()),
                ui.max_rect().max,
            );
            forest_controls(ui, state, area);
            return;
        }

        if !state.params.form.is_tree() {
            form_generation_note(ui, &theme, state);
            return;
        }

        // The zones list sits below the switch: the trunk, each branch level
        // and the leaves, with New, Duplicate and Delete.
        super::zones_panel::zones_strip(ui, &theme, state);

        // Control row.
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
        let mut x = row.left() + 10.0;
        let add = Rect::from_min_size(
            pos2(x, row.center().y - 13.0),
            vec2(text_width(ui, "+ Add", 12.0) + 34.0, 26.0),
        );
        x += add.width() + 7.0;
        let actions = Rect::from_min_size(
            pos2(x, row.center().y - 13.0),
            vec2(text_width(ui, "Actions", 12.0) + 34.0, 26.0),
        );
        x += actions.width() + 7.0;
        let randomize = Rect::from_min_size(
            pos2(x, row.center().y - 13.0),
            vec2(text_width(ui, "Randomize", 12.0) + 34.0, 26.0),
        );
        x += randomize.width() + 7.0;
        let settings = Rect::from_min_size(pos2(x, row.center().y - 13.0), vec2(30.0, 26.0));

        menu_button(ui, &theme, add, Icon::Plus, "+ Add", |ui| {
            if ui.button("Branch level").clicked() {
                state.add_node(GraphKind::Branch);
                ui.close();
            }
            if ui.button("Fronds").clicked() {
                state.add_node(GraphKind::Fronds);
                ui.close();
            }
            if ui.button("Leaf mesh").clicked() {
                state.add_node(GraphKind::LeafMesh);
                ui.close();
            }
        });
        menu_button(ui, &theme, actions, Icon::List, "Actions", |ui| {
            let (enabled, reason) = match state.can_delete_selected() {
                Ok(()) => (true, ""),
                Err(reason) => (false, reason),
            };
            let item = ui.add_enabled(enabled, egui::Button::new("Delete selected node"));
            if !enabled {
                item.on_hover_text(reason);
            } else if item.clicked() {
                state.delete_selected_node();
                ui.close();
            }
            let cut = ui.add_enabled(
                state.selected_link().is_some(),
                egui::Button::new("Cut selected link"),
            );
            if cut.clicked() {
                if let Some(link) = state.selected_link() {
                    state.cut_link(link);
                }
                ui.close();
            }
            if ui.button("Tidy graph").clicked() {
                state.tidy_graph();
                ui.close();
            }
            if ui
                .button("Fit graph")
                .on_hover_text("Reset the canvas pan and zoom.")
                .clicked()
            {
                state.fit_graph();
                ui.close();
            }
            if ui
                .add_enabled(state.can_undo(), egui::Button::new("Undo"))
                .clicked()
            {
                state.undo();
                ui.close();
            }
            if ui
                .add_enabled(state.can_redo(), egui::Button::new("Redo"))
                .clicked()
            {
                state.redo();
                ui.close();
            }
        });
        if toggle(
            ui,
            &theme,
            randomize,
            Icon::Shuffle,
            "Randomize",
            false,
            true,
            "",
        ) {
            state.randomize();
        }
        if toggle(
            ui,
            &theme,
            settings,
            Icon::Gear,
            "",
            state.node_settings_open(),
            true,
            "",
        ) {
            state.toggle_node_settings();
        }

        // The settings of the selected tile, when the gear is on.
        let mut canvas_top = row.bottom() + 2.0;
        if state.node_settings_open() {
            // Six rows plus the title and the scrollbar. The room comes from
            // the empty space under the graph, so the panel keeps its height.
            let settings_rect = Rect::from_min_max(
                pos2(ui.max_rect().left() + 8.0, canvas_top),
                pos2(
                    ui.max_rect().right() - 8.0,
                    canvas_top + crate::ui::SETTINGS_HEIGHT,
                ),
            );
            node_settings_panel(ui, state, settings_rect);
            canvas_top += crate::ui::SETTINGS_HEIGHT + 2.0;
        }

        // The canvas fills the rest of the panel.
        let canvas = Rect::from_min_max(
            pos2(ui.max_rect().left() + 8.0, canvas_top),
            pos2(ui.max_rect().right() - 8.0, ui.max_rect().bottom() - 8.0),
        );
        node_canvas(ui, state, canvas);
    });
}

/// Distance from `point` to the link between two tiles.
fn link_distance(from: Rect, to: Rect, point: egui::Pos2) -> f32 {
    let start = pos2(from.right(), from.center().y);
    let end = pos2(to.left(), to.center().y);
    let mid = (start.x + end.x) * 0.5;
    let segments = [
        (start, pos2(mid, start.y)),
        (pos2(mid, start.y), pos2(mid, end.y)),
        (pos2(mid, end.y), end),
    ];
    segments
        .iter()
        .map(|(a, b)| {
            let ab = *b - *a;
            let length = ab.length_sq();
            if length <= f32::EPSILON {
                return a.distance(point);
            }
            let t = ((point - *a).dot(ab) / length).clamp(0.0, 1.0);
            (*a + ab * t).distance(point)
        })
        .fold(f32::INFINITY, f32::min)
}

/// The size of the whole tile layout at `zoom`, in pixels, as `(low, span)`.
fn tile_layout(state: &AppState, zoom: f32) -> (egui::Vec2, egui::Vec2) {
    let tile = vec2(132.0, 46.0) * zoom;
    let column = 168.0 * zoom;
    let row = 62.0 * zoom;
    let mut low = egui::vec2(f32::MAX, f32::MAX);
    let mut high = egui::vec2(f32::MIN, f32::MIN);
    for (index, node) in state.graph_doc.nodes.iter().enumerate() {
        let base = state.graph_doc.default_pos(index);
        let saved = node.pos.unwrap_or([0.0, 0.0]);
        let origin = egui::vec2(
            base[0] * column + saved[0] * zoom,
            base[1] * row + saved[1] * zoom,
        );
        low = low.min(origin);
        high = high.max(origin + tile);
    }
    if low.x > high.x {
        return (egui::Vec2::ZERO, egui::Vec2::ZERO);
    }
    (low, high - low)
}

/// Fit the tiles to the canvas the first time and after an Add, then keep the
/// pan inside the tile bounds.
fn fit_graph_canvas(state: &mut AppState, rect: Rect) {
    // A short canvas (1280x720) gets a smaller margin, so every tile centre
    // still lands inside it.
    let margin = (rect.height() * 0.05).clamp(2.0, 14.0);
    let (mut low, mut span) = tile_layout(state, state.node_view.zoom);
    if span.x <= 0.0 {
        return;
    }
    if state.node_view.auto_fit {
        // Shrink the zoom until the whole layout fits, then centre it.
        // The floor lets a short column still show every tile, which matters
        // at 1280x720 where the canvas is about a hundred pixels tall.
        let fit = ((rect.width() - margin * 2.0) / span.x)
            .min((rect.height() - margin * 2.0) / span.y)
            .clamp(0.06, 1.2);
        if fit < state.node_view.zoom {
            state.node_view.zoom = fit;
            let layout = tile_layout(state, state.node_view.zoom);
            low = layout.0;
            span = layout.1;
        }
        state.node_view.pan = (rect.size() - span) * 0.5 - low;
        return;
    }
    // The pan is clamped, so a tile never leaves the canvas on its own.
    let start = rect.min.to_vec2() + state.node_view.pan + low;
    let end = start + span;
    if span.x <= rect.width() - margin * 2.0 {
        if start.x < rect.left() + margin {
            state.node_view.pan.x += rect.left() + margin - start.x;
        }
        if end.x > rect.right() - margin {
            state.node_view.pan.x -= end.x - (rect.right() - margin);
        }
    } else {
        if start.x > rect.left() + margin {
            state.node_view.pan.x -= start.x - (rect.left() + margin);
        }
        if end.x < rect.right() - margin {
            state.node_view.pan.x += rect.right() - margin - end.x;
        }
    }
    if span.y <= rect.height() - margin * 2.0 {
        if start.y < rect.top() + margin {
            state.node_view.pan.y += rect.top() + margin - start.y;
        }
        if end.y > rect.bottom() - margin {
            state.node_view.pan.y -= end.y - (rect.bottom() - margin);
        }
    } else {
        if start.y > rect.top() + margin {
            state.node_view.pan.y -= start.y - (rect.top() + margin);
        }
        if end.y < rect.bottom() - margin {
            state.node_view.pan.y += rect.bottom() - margin - end.y;
        }
    }
}

pub(super) fn node_canvas(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    if rect.width() < 4.0 || rect.height() < 4.0 {
        return;
    }
    let theme = state.theme;
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 6.0, theme.palette.bg_sunken);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, theme.palette.border_subtle),
        StrokeKind::Inside,
    );

    let response = ui.interact(
        rect,
        egui::Id::unique("node_canvas"),
        Sense::click_and_drag(),
    );
    if response.hovered() {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll != 0.0 {
            state.node_view.zoom =
                (state.node_view.zoom * (scroll * 0.0015).exp()).clamp(0.45, 1.8);
            state.node_view.auto_fit = false;
        }
    }
    state.graph_edit.canvas = rect;
    // Fit the tiles into the canvas, or keep the pan inside the tile bounds.
    fit_graph_canvas(state, rect);
    let zoom = state.node_view.zoom;
    let origin = rect.min + state.node_view.pan;

    // A dot grid, so panning is visible.
    let step = 24.0 * zoom;
    if step > 6.0 {
        let mut x = origin.x.rem_euclid(step) + rect.left() - step;
        while x < rect.right() {
            let mut y = origin.y.rem_euclid(step) + rect.top() - step;
            while y < rect.bottom() {
                painter.circle_filled(
                    pos2(x, y),
                    1.0,
                    theme::with_alpha(theme.palette.text_primary, 28),
                );
                y += step;
            }
            x += step;
        }
    }

    let tile = vec2(132.0, 46.0) * zoom;
    let column = 168.0 * zoom;
    let row = 62.0 * zoom;
    state
        .graph_edit
        .offsets
        .resize(state.graph_doc.nodes.len(), egui::Vec2::ZERO);
    let rects: Vec<Rect> = (0..state.graph_doc.nodes.len())
        .map(|index| {
            let base = state.graph_doc.default_pos(index);
            let saved = state.graph_doc.nodes[index].pos.unwrap_or([0.0, 0.0]);
            let place = pos2(
                origin.x + base[0] * column + saved[0] * zoom,
                origin.y + base[1] * row + saved[1] * zoom,
            ) + state.graph_edit.offset(index);
            Rect::from_min_size(place, tile)
        })
        .collect();
    state.graph_edit.rects = rects.clone();

    let pointer = ui.input(|input| input.pointer.interact_pos());
    let press = ui.input(|input| input.pointer.press_origin());
    let out_port = |rect: Rect| pos2(rect.right(), rect.center().y);
    let in_port = |rect: Rect| pos2(rect.left(), rect.center().y);

    // A press on an output port starts a link. A press on a tile drags it. A
    // press on empty space pans the canvas.
    // Hit radii follow the zoom once tiles get small: at the 0.12 fit floor
    // a 10 px port radius would cover the whole 16 px tile and swallow drags.
    let reach = zoom.clamp(0.35, 1.0);
    if response.drag_started() {
        let port = press.and_then(|point| {
            rects.iter().enumerate().position(|(index, rect)| {
                state.graph_doc.nodes[index].kind != GraphKind::LeafMesh
                    && out_port(*rect).distance(point) < 10.0 * reach
            })
        });
        if let Some(index) = port {
            state.graph_edit.link_from = Some(index);
            state.graph_edit.link_pos = press;
            state.graph_edit.dragging = None;
        } else {
            let hit = press.and_then(|point| rects.iter().position(|rect| rect.contains(point)));
            state.graph_edit.dragging = hit;
            state.graph_edit.last_pos = press;
            if let Some(index) = hit {
                state.graph_edit.selected = Some(index);
                state.selected_link = None;
                state.begin_edit();
            }
        }
    }
    if let Some(from) = state.graph_edit.link_from {
        state.graph_edit.link_pos = pointer;
        if response.drag_stopped() {
            let target = pointer.and_then(|point| {
                rects.iter().enumerate().position(|(index, rect)| {
                    state.graph_doc.nodes[index].kind != GraphKind::Trunk
                        && in_port(*rect).distance(point) < 14.0 * reach
                })
            });
            state.graph_edit.link_from = None;
            state.graph_edit.link_pos = None;
            if let Some(to) = target {
                state.link_nodes(from, to);
            }
        }
    } else if let Some(index) = state.graph_edit.dragging {
        if let Some(point) = pointer {
            if let Some(last) = state.graph_edit.last_pos {
                let delta = point - last;
                if delta != egui::Vec2::ZERO {
                    if let Some(offset) = state.graph_edit.offsets.get_mut(index) {
                        *offset += delta;
                    }
                }
            }
            state.graph_edit.last_pos = Some(point);
        }
        if response.drag_stopped() || !response.dragged() {
            let total = state.graph_edit.offset(index);
            if total != egui::Vec2::ZERO {
                let saved = state.graph_doc.nodes[index].pos.unwrap_or([0.0, 0.0]);
                state.set_node_pos(index, total + vec2(saved[0] * zoom, saved[1] * zoom));
                if let Some(offset) = state.graph_edit.offsets.get_mut(index) {
                    *offset = egui::Vec2::ZERO;
                }
            }
            state.graph_edit.dragging = None;
            state.graph_edit.last_pos = None;
        }
    } else if response.dragged() {
        state.node_view.pan += response.drag_delta();
    }
    if response.clicked() {
        let link =
            pointer.and_then(|point| {
                state.graph_doc.links.iter().position(|(from, to)| {
                    link_distance(rects[*from], rects[*to], point) < 7.0 * reach
                })
            });
        if let Some(index) = link {
            state.selected_link = Some(index);
            state.graph_edit.selected = None;
        } else {
            state.selected_link = None;
            state.graph_edit.selected =
                pointer.and_then(|point| rects.iter().position(|rect| rect.contains(point)));
        }
    }

    // Keys: undo, redo and delete.
    let (undo, redo, delete) = ui.input(|input| {
        (
            input.modifiers.command && input.key_pressed(egui::Key::Z) && !input.modifiers.shift,
            input.modifiers.command && input.key_pressed(egui::Key::Z) && input.modifiers.shift,
            input.key_pressed(egui::Key::Delete),
        )
    });
    if undo {
        state.undo();
    }
    if redo {
        state.redo();
    }
    if delete {
        if let Some(link) = state.selected_link {
            state.cut_link(link);
        } else {
            state.delete_selected_node();
        }
    }

    // Links first, so the tiles sit on top.
    for (index, (from, to)) in state.graph_doc.links.iter().enumerate() {
        let (Some(a), Some(b)) = (rects.get(*from), rects.get(*to)) else {
            continue;
        };
        let start = out_port(*a);
        let end = in_port(*b);
        let mid = (start.x + end.x) * 0.5;
        let selected = state.selected_link == Some(index);
        let stroke = if selected {
            Stroke::new(2.2, theme.palette.accent_default)
        } else {
            Stroke::new(1.4, theme.palette.border_strong)
        };
        painter.line_segment([start, pos2(mid, start.y)], stroke);
        painter.line_segment([pos2(mid, start.y), pos2(mid, end.y)], stroke);
        painter.line_segment([pos2(mid, end.y), end], stroke);
        painter.add(egui::Shape::convex_polygon(
            vec![
                end,
                end + vec2(-5.0, -3.5) * zoom,
                end + vec2(-5.0, 3.5) * zoom,
            ],
            theme.palette.text_secondary,
            Stroke::NONE,
        ));
    }

    // The link that is being dragged.
    if let (Some(from), Some(point)) = (state.graph_edit.link_from, state.graph_edit.link_pos) {
        if let Some(rect) = rects.get(from) {
            painter.line_segment(
                [out_port(*rect), point],
                Stroke::new(1.5, theme.palette.accent_default),
            );
        }
    }

    let chain = state.graph_doc.chain();
    for (index, node) in state.graph_doc.nodes.iter().enumerate() {
        let tile_rect = rects[index];
        let accent = match node.kind {
            GraphKind::Trunk => theme.palette.status_warning_text,
            GraphKind::Branch => theme.palette.status_up_text,
            GraphKind::Fronds => theme.palette.status_info_text,
            GraphKind::LeafMesh => theme.palette.accent_default,
        };
        let linked = chain.contains(&index);
        painter.rect_filled(
            tile_rect,
            egui::CornerRadius::same(6),
            theme.palette.bg_raised,
        );
        painter.rect_stroke(
            tile_rect,
            egui::CornerRadius::same(6),
            Stroke::new(
                1.0,
                if linked {
                    theme::with_alpha(accent, 180)
                } else {
                    theme.palette.border_strong
                },
            ),
            StrokeKind::Inside,
        );
        painter.rect_filled(
            Rect::from_min_size(tile_rect.min, vec2(3.0 * zoom, tile.y)),
            egui::CornerRadius {
                nw: 6,
                sw: 6,
                ne: 0,
                se: 0,
            },
            accent,
        );
        painter.text(
            tile_rect.min + vec2(11.0, 8.0) * zoom,
            Align2::LEFT_TOP,
            node_title(node),
            FontId::new(12.0 * zoom, theme::semibold()),
            theme.palette.text_primary,
        );
        let detail = match node.kind {
            GraphKind::Trunk => "1 trunk".to_owned(),
            GraphKind::Branch => format!("{} branches", node.count),
            GraphKind::Fronds => format!("{:.2} density", node.density),
            GraphKind::LeafMesh => "Cards".to_owned(),
        };
        painter.text(
            tile_rect.min + vec2(11.0, 26.0) * zoom,
            Align2::LEFT_TOP,
            detail,
            crate::ui::typography::snapped(painter.ctx(), FontId::proportional(11.0 * zoom)),
            theme.palette.text_secondary,
        );
        if state.graph_edit.selected == Some(index) {
            painter.rect_stroke(
                tile_rect.expand(2.0),
                egui::CornerRadius::same(8),
                Stroke::new(2.0, theme.palette.accent_default),
                StrokeKind::Outside,
            );
        }
        // Ports: an input on the left, an output on the right.
        if node.kind != GraphKind::Trunk {
            painter.circle_filled(in_port(tile_rect), 4.0 * zoom, theme.palette.text_muted);
        }
        if node.kind != GraphKind::LeafMesh {
            painter.circle_filled(out_port(tile_rect), 4.0 * zoom, accent);
        }
    }

    // Node count, bottom right of the canvas, on a pill so a tile under it
    // stays readable.
    let count = format!("{} nodes", state.graph_doc.nodes.len());
    let galley = painter.layout_no_wrap(
        count,
        crate::ui::typography::snapped(painter.ctx(), FontId::proportional(11.0)),
        theme.palette.text_secondary,
    );
    let pill = Rect::from_min_size(
        rect.right_bottom() + vec2(-10.0, -8.0) - galley.size() - vec2(12.0, 6.0),
        galley.size() + vec2(12.0, 6.0),
    );
    painter.rect_filled(
        pill,
        egui::CornerRadius::same(6),
        theme::with_alpha(theme.palette.bg_overlay, 240),
    );
    painter.rect_stroke(
        pill,
        egui::CornerRadius::same(6),
        Stroke::new(1.0, theme.palette.border_subtle),
        StrokeKind::Inside,
    );
    painter.galley(
        pill.min + vec2(6.0, 3.0),
        galley,
        theme.palette.text_primary,
    );

    // What the canvas does, bottom left, on a pill so a tile under it stays
    // readable.
    let hint_galley = painter.layout_no_wrap(
        "Drag a port to link. Delete cuts.".to_owned(),
        crate::ui::typography::snapped(painter.ctx(), FontId::proportional(11.0)),
        theme.palette.text_secondary,
    );
    let hint_pill = Rect::from_min_size(
        pos2(
            rect.left() + 10.0,
            rect.bottom() - 8.0 - hint_galley.size().y - 4.0,
        ),
        hint_galley.size() + vec2(12.0, 4.0),
    );
    if hint_pill.right() <= pill.left() - 6.0 && rect.height() > 40.0 {
        painter.rect_filled(
            hint_pill,
            egui::CornerRadius::same(6),
            theme::with_alpha(theme.palette.bg_overlay, 240),
        );
        painter.rect_stroke(
            hint_pill,
            egui::CornerRadius::same(6),
            Stroke::new(1.0, theme.palette.border_subtle),
            StrokeKind::Inside,
        );
        painter.galley(
            hint_pill.min + vec2(6.0, 2.0),
            hint_galley,
            theme.palette.text_secondary,
        );
    }
}

// ---- Properties panel ------------------------------------------------------

/// The few settings of the selected scene object.
fn object_properties(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    egui::ScrollArea::vertical()
        .id_salt("object_scroll")
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(format!("{} settings", state.scene_object.label()))
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
            match state.scene_object {
                SceneObject::Ground => {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Colour").font(theme::caption()));
                        crate::ui::kit::color_field(
                            ui,
                            &mut state.ground_color,
                            "Colour",
                            true,
                            52.0,
                        );
                    });
                    let mut size = state.ground_size as f64;
                    if crate::ui::kit::slider_row(
                        ui,
                        &mut size,
                        4.0..=80.0,
                        "Size",
                        "",
                        1,
                        80.0,
                        46.0,
                    )
                    .changed()
                    {
                        state.ground_size = size as f32;
                    }
                }
                SceneObject::Sun => {
                    let mut angle = state.sun_angle as f64;
                    if crate::ui::kit::slider_row(
                        ui,
                        &mut angle,
                        0.0..=90.0,
                        "Angle",
                        "°",
                        0,
                        78.0,
                        44.0,
                    )
                    .changed()
                    {
                        state.sun_angle = angle as f32;
                    }
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Colour").font(theme::caption()));
                        crate::ui::kit::color_field(ui, &mut state.sun_color, "Colour", true, 52.0);
                    });
                }
                SceneObject::Camera => {
                    let mut fov = state.camera.fov_degrees as f64;
                    if crate::ui::kit::slider_row(
                        ui,
                        &mut fov,
                        10.0..=100.0,
                        "Field of view",
                        "°",
                        0,
                        64.0,
                        44.0,
                    )
                    .changed()
                    {
                        state.camera.fov_degrees = fov as f32;
                    }
                    if crate::ui::kit::button(
                        ui,
                        "Fit the tree",
                        crate::ui::kit::ButtonKind::Subtle,
                    )
                    .clicked()
                    {
                        state.fit_view();
                    }
                }
                SceneObject::Tree => {}
            }
            ui.add_space(4.0);
            if crate::ui::kit::button(ui, "Back to the tree", crate::ui::kit::ButtonKind::Subtle)
                .clicked()
            {
                state.scene_object = SceneObject::Tree;
            }
        });
}

/// What the user did to a curve.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CurveAction {
    Unchanged,
    Changed,
    Reset,
}

/// The default bend curve, used while no curve is stored.
fn straight_bend() -> Vec<[f32; 2]> {
    vec![[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]]
}

/// A curve the user can edit. A click on the graph adds a point, a right-click
/// on a middle point removes it, and the two ends stay at height 0 and 1.
/// Arrow keys nudge the selected point by 0.02, or by 0.1 with Shift.
pub(super) fn curve_widget(
    ui: &mut egui::Ui,
    theme: &Theme,
    curve: &mut Vec<[f32; 2]>,
    label: &'static str,
) -> CurveAction {
    // A curve always has two ends, at height 0 and 1.
    if curve.len() < 2 {
        curve.clear();
        curve.push([0.0, 0.0]);
        curve.push([1.0, 1.0]);
    }
    curve.sort_by(|a, b| a[0].total_cmp(&b[0]));
    if let Some(first) = curve.first_mut() {
        first[0] = 0.0;
    }
    if let Some(last) = curve.last_mut() {
        last[0] = 1.0;
    }

    let width = (ui.available_width() - 20.0).max(40.0);
    let (slot, slot_response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 68.0), Sense::click());
    let rect = Rect::from_min_size(
        pos2(slot.left() + 10.0, slot.top() + 4.0),
        vec2(width, 58.0),
    );
    let painter = ui.painter();
    painter.rect_filled(rect, theme.spacing.radius_sm, theme.palette.bg_sunken);
    painter.rect_stroke(
        rect,
        3.0,
        Stroke::new(1.0, theme.palette.border_strong),
        StrokeKind::Inside,
    );
    painter.line_segment(
        [
            pos2(rect.left(), rect.center().y),
            pos2(rect.right(), rect.center().y),
        ],
        Stroke::new(1.0, theme.palette.border_subtle),
    );
    let to_screen = |point: [f32; 2]| {
        pos2(
            rect.left() + point[0].clamp(0.0, 1.0) * rect.width(),
            rect.bottom() - point[1].clamp(0.0, 1.0) * rect.height(),
        )
    };
    let mut line = Vec::with_capacity(33);
    for step in 0..=32 {
        let t = step as f32 / 32.0;
        line.push(to_screen([t, crate::model::curve_at(curve, t)]));
    }
    painter.add(egui::Shape::line(
        line,
        Stroke::new(1.5, theme.palette.accent_default),
    ));

    let selected_id = egui::Id::unique(("curve_selected", label));
    let mut selected: usize = ui
        .data(|data| data.get_temp(selected_id).unwrap_or(1usize))
        .min(curve.len() - 1);
    let mut action = CurveAction::Unchanged;
    let mut remove: Option<usize> = None;
    let mut over_handle = false;
    for index in 0..curve.len() {
        let handle = to_screen(curve[index]);
        let response = ui.interact(
            Rect::from_center_size(handle, vec2(14.0, 14.0)),
            egui::Id::unique(("curve_point", label, index)),
            Sense::click_and_drag(),
        );
        if response.hovered() || response.dragged() {
            over_handle = true;
        }
        if response.secondary_clicked() {
            remove = Some(index);
        }
        if response.hovered() {
            response.clone().on_hover_text(format!(
                "{} · click the graph to add a point",
                crate::model::point_text(curve[index])
            ));
        }
        if response.clicked() || response.dragged() {
            selected = index;
            ui.data_mut(|data| data.insert_temp(selected_id, index));
        }
        if response.dragged() {
            let delta = response.drag_delta();
            curve[index][1] = (curve[index][1] - delta.y / rect.height()).clamp(0.0, 1.0);
            // The middle points can also slide, but they stay between their
            // neighbours and never cover an end.
            if index > 0 && index + 1 < curve.len() {
                let low = curve[index - 1][0] + 0.05;
                let high = curve[index + 1][0] - 0.05;
                curve[index][0] = (curve[index][0] + delta.x / rect.width()).clamp(low, high);
            }
            action = CurveAction::Changed;
        }
        painter.circle_filled(
            handle,
            if index == selected { 5.0 } else { 4.0 },
            if index == selected {
                theme.palette.accent_default
            } else {
                theme.palette.text_primary
            },
        );
    }

    if let Some(index) = remove {
        if crate::model::remove_point(curve, index) {
            selected = selected.min(curve.len() - 1);
            ui.data_mut(|data| data.insert_temp(selected_id, selected));
            action = CurveAction::Changed;
        }
    } else if slot_response.clicked() && !over_handle {
        if let Some(pointer) = slot_response.interact_pointer_pos() {
            let t = (pointer.x - rect.left()) / rect.width();
            if let Some(index) = crate::model::insert_point(curve, t) {
                selected = index;
                ui.data_mut(|data| data.insert_temp(selected_id, index));
                action = CurveAction::Changed;
            }
        }
    }

    // The arrow keys nudge the selected point while the pointer is over the
    // graph, so they do not fight the text fields.
    if ui.ui_contains_pointer() {
        let (up, down, shift) = ui.input(|input| {
            (
                input.key_pressed(egui::Key::ArrowUp),
                input.key_pressed(egui::Key::ArrowDown),
                input.modifiers.shift,
            )
        });
        let step = if shift { 0.1 } else { 0.02 };
        if up && crate::model::nudge_point(curve, selected, step) {
            action = CurveAction::Changed;
        }
        if down && crate::model::nudge_point(curve, selected, -step) {
            action = CurveAction::Changed;
        }
    }

    ui.horizontal(|ui| {
        ui.add_space(10.0);
        if ui
            .button(egui::RichText::new("Reset curve").font(theme::caption()))
            .on_hover_text("Back to the straight default for this curve.")
            .clicked()
        {
            action = CurveAction::Reset;
        }
        ui.label(
            egui::RichText::new(format!("{} points", curve.len()))
                .font(theme::caption())
                .color(theme.palette.text_disabled),
        );
    });
    action
}

pub(super) fn properties_panel(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    let theme = state.theme;
    panel(ui, rect, &theme, |ui| {
        let (_, close) = header(ui, &theme, "Properties", None, Some(Panel::Properties));
        if close {
            state.layout.set_visible(Panel::Properties, false);
        }
        if state.scene_object != SceneObject::Tree {
            object_properties(ui, &theme, state);
            return;
        }
        let mut area = egui::ScrollArea::vertical()
            .id_salt("properties_scroll")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible);
        // The review images ask for a scrolled Properties panel. The window
        // leaves the offset at 0, so the wheel scrolls as usual.
        if state.properties_scroll > 0.0 {
            area = area.vertical_scroll_offset(state.properties_scroll);
        }
        area.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            let mut changed = false;

            section_title(ui, &theme, "Actions");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                ui.add_space(10.0);
                if ui
                    .button("Species…")
                    .on_hover_text(
                        "Open the Species browser: thumbnails, search and a live preview.",
                    )
                    .clicked()
                {
                    state.species_browser_window = true;
                }
                if ui
                    .button("Variation…")
                    .on_hover_text("Open the variation controls and named presets.")
                    .clicked()
                {
                    state.refresh_variation_presets();
                    state.variation_window = true;
                }
                if ui
                    .button("Global properties…")
                    .on_hover_text("Open the scene window.")
                    .clicked()
                {
                    state.scene_window = true;
                }
                if ui
                    .button("Export…")
                    .on_hover_text("Run every row in the Output panel.")
                    .clicked()
                {
                    state.start_export(crate::export::job::ExportKind::ALL.to_vec());
                }
                if ui.button("New…").clicked() {
                    state.new_scene();
                }
                if ui.button("Open…").clicked() {
                    state.open_scene_dialog();
                }
                if ui.button("Randomize").clicked() {
                    state.randomize();
                }
            });

            if !state.scene_mode().is_forest() {
                state.branch_editor_panel(ui);
            }
            if state.tool == Tool::Sculpt && !state.scene_mode().is_forest() {
                state.sculpt_panel(ui, &mut changed);
            }
            state.species_panel(ui);

            let tree_form = state.params.form.is_tree();
            if tree_form {
                // The zone owns the trunk, the branches and the leaves, and
                // the forces, the pruning and the knots act on the whole tree.
                super::zones_panel::zone_section(ui, &theme, state);
                super::zones_panel::forces_and_pruning(ui, &theme, state);

                section_title(ui, &theme, "Tree");
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.add_sized(
                        [76.0, 20.0],
                        egui::Label::new(
                            egui::RichText::new("Seed")
                                .font(theme::caption())
                                .color(theme.palette.text_secondary),
                        )
                        .halign(egui::Align::LEFT),
                    );
                    let mut seed = state.params.seed as f64;
                    let response = ui.add_sized(
                        [84.0, 24.0],
                        crate::ui::kit::Number::new(&mut seed)
                            .speed(1.0)
                            .range(0.0..=999_999.0),
                    );
                    if response.changed() {
                        state.params.seed = seed.round().max(0.0) as u64;
                        changed = true;
                    }
                    if ui.button("Dice").clicked() {
                        state.params.seed = (state
                            .params
                            .seed
                            .wrapping_mul(1_103_515_245)
                            .wrapping_add(12_345))
                            % 1_000_000;
                        changed = true;
                    }
                    ui.label(
                        egui::RichText::new("0 to 999999")
                            .font(theme::caption())
                            .color(theme.palette.text_disabled),
                    );
                });

                section_title(ui, &theme, "Curve");
                let mut bend = state
                    .params
                    .bend_curve
                    .clone()
                    .unwrap_or_else(straight_bend);
                match curve_widget(ui, &theme, &mut bend, "bend") {
                    CurveAction::Changed => {
                        state.begin_edit();
                        state.params.bend_curve = Some(bend);
                        state.built_params = None;
                        changed = true;
                    }
                    CurveAction::Reset => {
                        state.begin_edit();
                        state.params.bend_curve = None;
                        state.params.curve = 0.0;
                        state.params.lean_degrees = 0.0;
                        state.built_params = None;
                        changed = true;
                    }
                    CurveAction::Unchanged => {}
                }
                changed |= number_row(
                    ui,
                    &theme,
                    state,
                    "Bend",
                    "°",
                    -45.0,
                    45.0,
                    state.params.lean_degrees,
                    |params, value| params.lean_degrees = value,
                );
                changed |= number_row(
                    ui,
                    &theme,
                    state,
                    "Shape",
                    "",
                    -1.0,
                    1.0,
                    state.params.curve,
                    |params, value| params.curve = value,
                );
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    if ui
                        .button(egui::RichText::new("Reset straight").font(theme::caption()))
                        .on_hover_text("Straighten the trunk and clear the curve.")
                        .clicked()
                    {
                        state.begin_edit();
                        state.params.lean_degrees = 0.0;
                        state.params.curve = 0.0;
                        state.params.bend_curve = None;
                        state.built_params = None;
                        changed = true;
                    }
                    if ui
                        .button(egui::RichText::new("Reset taper").font(theme::caption()))
                        .on_hover_text("Back to the taper from the number.")
                        .clicked()
                    {
                        state.begin_edit();
                        state.params.taper_curve = None;
                        state.built_params = None;
                        changed = true;
                    }
                });

                section_title(ui, &theme, "Segments");
                let taper = state.params.taper.clamp(0.0, 1.0);
                let mut taper_curve = state.params.taper_curve.clone().unwrap_or_else(|| {
                    vec![[0.0, 1.0], [0.5, 1.0 - (1.0 - taper) * 0.5], [1.0, taper]]
                });
                match curve_widget(ui, &theme, &mut taper_curve, "taper") {
                    CurveAction::Changed => {
                        state.begin_edit();
                        state.params.taper_curve = Some(taper_curve);
                        state.built_params = None;
                        changed = true;
                    }
                    CurveAction::Reset => {
                        state.begin_edit();
                        state.params.taper_curve = None;
                        state.built_params = None;
                        changed = true;
                    }
                    CurveAction::Unchanged => {}
                }
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("Radial")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    for sides in 3..=12u32 {
                        let selected = state.params.radial_segments == sides;
                        if crate::ui::kit::selectable_label(ui, selected, sides.to_string())
                            .clicked()
                        {
                            state.params.radial_segments = sides;
                            changed = true;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("Cap")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    for style in crate::model::CapStyle::ALL {
                        let selected = state.params.cap == style;
                        if crate::ui::kit::selectable_label(ui, selected, style.label()).clicked() {
                            state.params.cap = style;
                            changed = true;
                        }
                    }
                });
            } else {
                form_properties(ui, &theme, state, &mut changed);
            }
            plant_surface_sections(ui, &theme, state, &mut changed);
            super::zones_panel::quality_section(ui, &theme, state);

            // The LOD count and the last build live in the Resolution
            // section of the zone block above.

            section_title(ui, &theme, "Billboard");
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Planes")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                let mut planes = state.params.billboard_planes;
                let response = ui.add(crate::ui::kit::Number::new(&mut planes).range(1..=3));
                if response.changed() {
                    state.params.billboard_planes = planes.clamp(1, 3);
                    changed = true;
                }
                ui.label(
                    egui::RichText::new("1 to 3")
                        .font(theme::caption())
                        .color(theme.palette.text_disabled),
                );
            });
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                let mut shadow = state.params.cast_shadow;
                if crate::ui::kit::checkbox(ui, &mut shadow, "Casts a shadow").changed() {
                    state.params.cast_shadow = shadow;
                    changed = true;
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                let name = state
                    .selected_preset_name()
                    .unwrap_or_else(|| "no preset".to_owned());
                if ui.button(format!("Reset to preset ({name})")).clicked() {
                    state.reset_to_preset();
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                if ui.button("Wind wizard…").clicked() {
                    state.open_wind_wizard();
                }
            });
            ui.add_space(8.0);

            if changed {
                state.params_changed();
            }
        });
    });
}

/// The Properties rows for a plant form that is not a tree. Only the controls
/// that shape the form are shown; tree zones, branches, pruning and knots are
/// left out rather than shown broken.
fn form_properties(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState, changed: &mut bool) {
    let form = state.params.form;
    section_title(ui, theme, "Form");
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(form.label())
                .font(theme::caption())
                .color(theme.palette.text_primary),
        );
        ui.label(
            egui::RichText::new("built by its own plant builder")
                .font(theme::caption())
                .color(theme.palette.text_disabled),
        );
    });
    ui.horizontal_wrapped(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(form.hint())
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
    });

    section_title(ui, theme, "Shape");
    *changed |= seed_row(ui, theme, state);
    *changed |= number_row(
        ui,
        theme,
        state,
        "Height",
        " m",
        1.0,
        40.0,
        state.params.trunk_height,
        |params, value| params.trunk_height = value,
    );
    if form != crate::model::PlantForm::Grass {
        let label = if form == crate::model::PlantForm::Bush {
            "Stem radius"
        } else if form == crate::model::PlantForm::Fern {
            "Stem radius"
        } else {
            "Trunk radius"
        };
        *changed |= number_row(
            ui,
            theme,
            state,
            label,
            " m",
            0.02,
            2.0,
            state.params.base_radius,
            |params, value| params.base_radius = value,
        );
    }
    if form == crate::model::PlantForm::Palm {
        *changed |= number_row(
            ui,
            theme,
            state,
            "Taper",
            "",
            0.02,
            1.0,
            state.params.taper,
            |params, value| params.taper = value,
        );
    }
    if matches!(
        form,
        crate::model::PlantForm::Grass | crate::model::PlantForm::Palm
    ) {
        *changed |= number_row(
            ui,
            theme,
            state,
            "Bend",
            "°",
            -45.0,
            45.0,
            state.params.lean_degrees,
            |params, value| params.lean_degrees = value,
        );
        *changed |= number_row(
            ui,
            theme,
            state,
            "Shape",
            "",
            -1.0,
            1.0,
            state.params.curve,
            |params, value| params.curve = value,
        );
    }
    *changed |= number_row(
        ui,
        theme,
        state,
        "Spread",
        "",
        0.0,
        1.0,
        state.params.spread,
        |params, value| params.spread = value,
    );
    *changed |= number_row(
        ui,
        theme,
        state,
        "Droop",
        "",
        0.0,
        1.0,
        state.params.branch_droop,
        |params, value| params.branch_droop = value,
    );
    *changed |= number_row(
        ui,
        theme,
        state,
        "Density",
        "",
        0.0,
        1.0,
        state.params.leaf_density,
        |params, value| params.leaf_density = value,
    );
    let (size_label, width_label) = match form {
        crate::model::PlantForm::Grass => ("Blade size", "Blade width"),
        crate::model::PlantForm::Fern => ("Leaflet size", "Leaflet width"),
        crate::model::PlantForm::Bush => ("Leaf size", "Leaf width"),
        _ => ("Leaflet size", "Leaflet width"),
    };
    *changed |= number_row(
        ui,
        theme,
        state,
        size_label,
        " m",
        0.05,
        2.0,
        state.params.leaf_size,
        |params, value| params.leaf_size = value,
    );
    *changed |= number_row(
        ui,
        theme,
        state,
        width_label,
        "",
        0.05,
        1.0,
        state.params.leaf_aspect,
        |params, value| params.leaf_aspect = value,
    );
    if form == crate::model::PlantForm::Bush {
        *changed |= number_row(
            ui,
            theme,
            state,
            "Gnarl",
            "",
            0.0,
            1.0,
            state.params.gnarl,
            |params, value| params.gnarl = value,
        );
    }
}

/// The seed row shared by the tree panel and the plant form panel.
fn seed_row(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.add_sized(
            [76.0, 20.0],
            egui::Label::new(
                egui::RichText::new("Seed")
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            )
            .halign(egui::Align::LEFT),
        );
        let mut seed = state.params.seed as f64;
        let response = ui.add_sized(
            [84.0, 24.0],
            crate::ui::kit::Number::new(&mut seed)
                .speed(1.0)
                .range(0.0..=999_999.0),
        );
        if response.changed() {
            state.params.seed = seed.round().max(0.0) as u64;
            changed = true;
        }
        if ui.button("Dice").clicked() {
            state.params.seed = (state
                .params
                .seed
                .wrapping_mul(1_103_515_245)
                .wrapping_add(12_345))
                % 1_000_000;
            changed = true;
        }
        ui.label(
            egui::RichText::new("0 to 999999")
                .font(theme::caption())
                .color(theme.palette.text_disabled),
        );
    });
    changed
}

pub(super) fn section_title(ui: &mut egui::Ui, theme: &Theme, title: &str) {
    ui.add_space(9.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(title)
                .font(theme::body_strong())
                .color(theme.palette.text_primary),
        );
    });
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(
        Rect::from_min_max(
            pos2(line.left() + 10.0, line.top()),
            pos2(line.right() - 10.0, line.bottom()),
        ),
        0.0,
        theme.palette.border_subtle,
    );
    ui.add_space(3.0);
}

/// A labelled number with its unit and its limit. The value clamps and the
/// clamp is written to the Output log.
#[allow(clippy::too_many_arguments)]
/// Leaf detail, per-species leaf palette and bark controls for every plant.
/// These are the pass 6 surface controls: leaf curl, cup, twist, vein relief,
/// fill and crown variance, the editable species palette (base colour, hue
/// variance, translucency) and bark pattern and depth.
fn plant_surface_sections(
    ui: &mut egui::Ui,
    theme: &Theme,
    state: &mut AppState,
    changed: &mut bool,
) {
    section_title(ui, theme, "Leaf detail");
    *changed |= number_row(
        ui,
        theme,
        state,
        "Leaf size",
        " m",
        0.03,
        0.8,
        state.params.leaf_size,
        |params, value| params.leaf_size = value,
    );
    *changed |= number_row(
        ui,
        theme,
        state,
        "Density",
        "",
        0.0,
        1.0,
        state.params.leaf_density,
        |params, value| params.leaf_density = value,
    );
    *changed |= number_row(
        ui,
        theme,
        state,
        "Curl",
        "",
        0.0,
        1.0,
        state.params.leaf_curl,
        |params, value| params.leaf_curl = value,
    );
    *changed |= number_row(
        ui,
        theme,
        state,
        "Cup",
        "",
        0.0,
        1.0,
        state.params.leaf_cup,
        |params, value| params.leaf_cup = value,
    );
    *changed |= number_row(
        ui,
        theme,
        state,
        "Twist",
        "°",
        0.0,
        90.0,
        state.params.leaf_twist_degrees,
        |params, value| params.leaf_twist_degrees = value,
    );
    *changed |= number_row(
        ui,
        theme,
        state,
        "Size var",
        "",
        0.0,
        0.5,
        state.params.leaf_scale_variation,
        |params, value| params.leaf_scale_variation = value,
    );
    *changed |= number_row(
        ui,
        theme,
        state,
        "Angle var",
        "°",
        0.0,
        60.0,
        state.params.leaf_roll_degrees,
        |params, value| {
            params.leaf_roll_degrees = value;
            params.leaf_pitch_degrees = value * 0.65;
        },
    );
    *changed |= number_row(
        ui,
        theme,
        state,
        "Fill",
        "",
        0.0,
        1.0,
        state.params.leaf_fill,
        |params, value| params.leaf_fill = value,
    );
    *changed |= number_row(
        ui,
        theme,
        state,
        "Crown var",
        "",
        0.0,
        1.0,
        state.params.crown_variance,
        |params, value| params.crown_variance = value,
    );
    *changed |= number_row(
        ui,
        theme,
        state,
        "Vein relief",
        "mm",
        0.0,
        10.0,
        state.params.leaf_vein_relief * 1000.0,
        |params, value| params.leaf_vein_relief = value * 0.001,
    );
    let mut vein_depth = state.materials.leaf_vein_depth.clamp(0.0, 1.0);
    if ground_slider(
        ui,
        theme,
        "Vein depth",
        &mut vein_depth,
        0.0..=1.0,
        2,
        "Relief and tone contrast of the procedural midrib and secondary veins, from 0 to 1. The Vein relief control above is real geometry at LOD 0 and 1.",
    ) {
        state.materials.leaf_vein_depth = vein_depth;
        *changed = true;
    }

    section_title(ui, theme, "Leaf palette");
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(
            egui::RichText::new("Base colour")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        let mut colour = state
            .materials
            .leaf_color
            .map(|channel| channel.clamp(0.0, 1.0));
        if crate::ui::kit::color_field(ui, &mut colour, "Leaf colour", true, 52.0)
            .on_hover_text(
                "Base leaf colour of this plant's species palette. Saved with the project.",
            )
            .changed()
        {
            state.set_leaf_colour(colour);
            *changed = true;
        }
    });
    let mut hue = state.materials.leaf_hue_variance.clamp(0.0, 1.0);
    if ground_slider(
        ui,
        theme,
        "Hue variance",
        &mut hue,
        0.0..=1.0,
        2,
        "How far individual leaves shift in hue around the species base colour, from 0 to 1.",
    ) {
        state.materials.leaf_hue_variance = hue;
        *changed = true;
    }
    let mut translucency = state.materials.leaf_translucency.clamp(0.0, 1.0);
    if ground_slider(
        ui,
        theme,
        "Translucency",
        &mut translucency,
        0.0..=1.0,
        2,
        "How much light passes through this species' leaves; tied to the sun and sky light.",
    ) {
        state.materials.leaf_translucency = translucency;
        *changed = true;
    }

    section_title(ui, theme, "Bark");
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(
            egui::RichText::new("Pattern")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        for kind in crate::model::BarkType::ALL {
            if crate::ui::kit::selectable_label(ui, state.materials.bark_type == kind, kind.label())
                .on_hover_text(
                    "Each bark type has its own plate pattern: vertical fissures, horizontal rings or plates.",
                )
                .clicked()
            {
                state.materials.bark_type = kind;
                *changed = true;
            }
        }
    });
    let mut bark_depth = state.materials.bark_depth.clamp(0.0, 1.0);
    if ground_slider(
        ui,
        theme,
        "Bark depth",
        &mut bark_depth,
        0.0..=1.0,
        2,
        "Depth of the bark relief: crack darkness, plate edges and knot swirl, from 0 to 1.",
    ) {
        state.materials.bark_depth = bark_depth;
        *changed = true;
    }
    *changed |= number_row(
        ui,
        theme,
        state,
        "Relief height",
        "mm",
        0.0,
        80.0,
        state.params.bark_relief_height * 1000.0,
        |params, value| params.bark_relief_height = value * 0.001,
    );
    *changed |= number_row(
        ui,
        theme,
        state,
        "Subdivision",
        "x",
        1.0,
        4.0,
        state.params.bark_relief_subdiv as f32,
        |params, value| params.bark_relief_subdiv = value.round().clamp(1.0, 4.0) as u32,
    );
}

fn number_row(
    ui: &mut egui::Ui,
    theme: &Theme,
    state: &mut AppState,
    label: &str,
    unit: &str,
    min: f32,
    max: f32,
    value: f32,
    set: impl FnOnce(&mut crate::model::TreeParams, f32),
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.add_sized(
            [76.0, 20.0],
            egui::Label::new(
                egui::RichText::new(label)
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            )
            .halign(egui::Align::LEFT),
        );
        let mut current = value;
        let response = ui.add_sized(
            [84.0, 24.0],
            crate::ui::kit::Number::new(&mut current)
                .speed(0.02)
                .range(min..=max)
                .suffix(unit),
        );
        if response.changed() {
            let clamped = state.clamp_logged(label, current, min, max, unit);
            set(&mut state.params, clamped);
            changed = true;
        }
        ui.label(
            egui::RichText::new(format!("{min} to {max}{unit}"))
                .font(theme::caption())
                .color(theme.palette.text_muted),
        );
    });
    changed
}

/// Horizontal inset of every Timeline band, from the shared toolbar pad. The
/// ruler, the clip track and the gust curve all share it, so they line up
/// with the panel edge and the header title.
pub(super) fn timeline_band(outer: Rect, t: &crate::ui::tokens::Theme) -> Rect {
    let inner = outer.shrink(t.core.border.thin);
    let pad = t.components.toolbar.pad;
    Rect::from_min_max(
        pos2(inner.left() + pad, inner.top()),
        pos2(inner.right() - pad, inner.bottom()),
    )
}

/// Minimum Timeline height at the active density: the header, the transport,
/// the ruler, the track, the gust curve and the three control rows, all on the
/// shared gap token.
pub(crate) fn timeline_min_height(t: &crate::ui::tokens::Theme) -> f32 {
    let tb = t.components.toolbar;
    let scale = t.density_scale();
    let track_h = scale.row_h.max(14.0);
    let curve_h = scale.row_h.max(20.0);
    2.0 * t.core.border.thin
        + theme::bar_height(t, HEADER_H)
        + 7.0 * tb.gap
        + scale.control_h
        + tb.row
        + track_h
        + curve_h
        + 3.0 * scale.control_h
}

pub(super) fn timeline_panel(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    let theme = state.theme;
    panel(ui, rect, &theme, |ui| {
        let t = crate::ui::tokens::tokens(ui);
        let tb = t.components.toolbar;
        let scale = t.density_scale();
        let thin = t.core.border.thin;
        let (_, close) = header(ui, &theme, "Timeline", None, Some(Panel::Timeline));
        if close {
            state.layout.set_visible(Panel::Timeline, false);
        }

        // One gap token between bands, one row height for the transport, and
        // one inset on both sides of every band.
        ui.spacing_mut().item_spacing.y = tb.gap;
        let band = timeline_band(rect, &t);
        let end = state.timeline.end.max(0.01);
        let fraction = (state.timeline.time / end).clamp(0.0, 1.0);

        // Transport row: square icon buttons at the density control size with
        // the toolbar gap between them.
        let control = scale.control_h;
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), control), Sense::hover());
        let mut x = band.left();
        let transport: [(&str, Icon, bool, &str); 6] = [
            ("Go to start", Icon::SkipStart, true, ""),
            ("Previous frame", Icon::StepBack, true, ""),
            (
                if state.timeline.playing {
                    "Pause"
                } else {
                    "Play"
                },
                if state.timeline.playing {
                    Icon::Pause
                } else {
                    Icon::Play
                },
                true,
                "",
            ),
            ("Next frame", Icon::StepForward, true, ""),
            ("Go to end", Icon::SkipEnd, true, ""),
            ("Loop", Icon::Loop, true, ""),
        ];
        for (label, icon_kind, enabled, reason) in transport {
            let hit = Rect::from_min_size(pos2(x, row.top()), vec2(control, control));
            let on = label == "Loop" && state.timeline.looping;
            if icon_button(ui, &theme, hit, icon_kind, label, on, enabled, reason) {
                match label {
                    "Go to start" => state.timeline.time = 0.0,
                    "Previous frame" => {
                        state.timeline.time = (state.timeline.time - state.timeline.step()).max(0.0)
                    }
                    "Play" | "Pause" => state.timeline.playing = !state.timeline.playing,
                    "Next frame" => {
                        state.timeline.time =
                            (state.timeline.time + state.timeline.step()).min(state.timeline.end)
                    }
                    "Go to end" => state.timeline.time = state.timeline.end,
                    "Loop" => state.timeline.looping = !state.timeline.looping,
                    _ => {}
                }
            }
            x += control + tb.gap;
        }

        // The ruler: ticks and second labels across the exact width of the
        // clip track below, flush with the panel padding.
        let (ruler_row, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), tb.row), Sense::hover());
        let ruler = Rect::from_min_size(
            pos2(band.left(), ruler_row.top()),
            vec2(band.width().max(20.0), tb.row),
        );
        let px_per_second = ruler.width() / end;
        let stride = [1u32, 2, 5, 10, 15, 30, 60, 120, 300, 600]
            .into_iter()
            .find(|step| *step as f32 * px_per_second >= 34.0)
            .unwrap_or(600);
        let minor_ms = if px_per_second >= 4.0 {
            1000u32
        } else {
            stride * 1000
        };
        ui.painter().line_segment(
            [
                pos2(ruler.left(), ruler.bottom() - thin * 0.5),
                pos2(ruler.right(), ruler.bottom() - thin * 0.5),
            ],
            Stroke::new(thin, theme.palette.border_subtle),
        );
        let end_ms = (end * 1000.0).round().max(1.0) as u32;
        let mut ms = 0u32;
        loop {
            let fx = ruler.left() + ruler.width() * (ms as f32 / end_ms as f32);
            let labelled = ms % (stride * 1000) == 0;
            let h = if labelled { tb.gap * 2.0 } else { tb.gap };
            ui.painter().line_segment(
                [pos2(fx, ruler.bottom() - h), pos2(fx, ruler.bottom())],
                Stroke::new(
                    thin,
                    if labelled {
                        theme.palette.border_strong
                    } else {
                        theme.palette.border_subtle
                    },
                ),
            );
            if labelled {
                let seconds = ms as f32 / 1000.0;
                let text = if (seconds - seconds.round()).abs() < 0.001 {
                    format!("{seconds:.0}")
                } else {
                    format!("{seconds:.1}")
                };
                let align = if ms == 0 {
                    Align2::LEFT_BOTTOM
                } else if fx > ruler.right() - 18.0 {
                    Align2::RIGHT_BOTTOM
                } else {
                    Align2::CENTER_BOTTOM
                };
                ui.painter().text(
                    pos2(fx, ruler.bottom() - tb.gap * 2.0),
                    align,
                    text,
                    theme::micro(),
                    theme.palette.text_muted,
                );
            }
            if ms >= end_ms {
                break;
            }
            ms = (ms + minor_ms).min(end_ms);
        }

        // The clip track: the wind clip runs from 0 to End. Drag to scrub. Its
        // ends sit exactly under the ruler ends.
        let track_h = scale.row_h.max(14.0);
        let (track_row, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), track_h), Sense::hover());
        let track = Rect::from_min_size(
            pos2(band.left(), track_row.top()),
            vec2(band.width().max(20.0), track_h),
        );
        let response = ui.interact(
            track,
            egui::Id::unique("timeline_track"),
            Sense::click_and_drag(),
        );
        let track_radius = crate::ui::kit::corner(t.components.button.radius);
        ui.painter()
            .rect_filled(track, track_radius, theme.palette.bg_sunken);
        ui.painter().rect_filled(
            Rect::from_min_size(
                track.left_top(),
                vec2(track.width() * fraction, track.height()),
            ),
            track_radius,
            theme.palette.accent_faint,
        );
        let head_x = track.left() + track.width() * fraction;
        ui.painter().line_segment(
            [pos2(head_x, track.top()), pos2(head_x, track.bottom())],
            Stroke::new(t.core.border.focus, theme.palette.accent_default),
        );
        if (response.dragged() || response.clicked())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let t = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0) * end;
            state.scrub_to(t);
        }
        response.on_hover_text("Drag to scrub the wind clip.");

        // The gust curve over the loop, so the shape of the wind is visible.
        let curve_h = scale.row_h.max(20.0);
        let (curve_row, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), curve_h), Sense::hover());
        let curve = Rect::from_min_size(
            pos2(band.left(), curve_row.top()),
            vec2(band.width().max(20.0), curve_h),
        );
        ui.painter()
            .rect_filled(curve, track_radius, theme.palette.bg_sunken);
        let steps = 96;
        let mut peak = 1e-4f32;
        let mut values = Vec::with_capacity(steps + 1);
        for index in 0..=steps {
            let t = end * index as f32 / steps as f32;
            let value = crate::wind::bend(&state.wind, t);
            peak = peak.max(value);
            values.push((t, value));
        }
        let points: Vec<egui::Pos2> = values
            .iter()
            .map(|(t, value)| {
                pos2(
                    curve.left() + curve.width() * (t / end),
                    curve.bottom() - tb.gap * 0.5 - (value / peak) * (curve.height() - tb.gap),
                )
            })
            .collect();
        ui.painter().add(egui::Shape::line(
            points,
            Stroke::new(tb.gap * 0.3, theme.palette.accent_default),
        ));
        let curve_head = curve.left() + curve.width() * fraction;
        ui.painter().line_segment(
            [
                pos2(curve_head, curve.top()),
                pos2(curve_head, curve.bottom()),
            ],
            Stroke::new(thin, theme.palette.text_secondary),
        );

        // Current, End and FPS on one row with the shared gap token.
        ui.horizontal(|ui| {
            ui.add_space(tb.pad);
            ui.spacing_mut().item_spacing.x = tb.gap;
            ui.label(
                egui::RichText::new("Current")
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
            ui.add(
                crate::ui::kit::Number::new(&mut state.timeline.time)
                    .speed(0.01)
                    .range(0.0..=state.timeline.end),
            );
            ui.label(
                egui::RichText::new(format!(
                    "{:.2} s · frame {}",
                    state.timeline.time,
                    state.timeline.frame()
                ))
                .font(theme::caption())
                .color(theme.palette.text_secondary),
            );
            ui.label(
                egui::RichText::new("End")
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
            ui.add(
                crate::ui::kit::Number::new(&mut state.timeline.end)
                    .speed(0.1)
                    .range(0.1..=600.0),
            );
            ui.label(
                egui::RichText::new("Playback FPS")
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
            ui.add(
                crate::ui::kit::Number::new(&mut state.timeline.fps)
                    .speed(1.0)
                    .range(1.0..=120.0),
            );
        });

        ui.horizontal(|ui| {
            ui.add_space(tb.pad);
            ui.spacing_mut().item_spacing.x = tb.gap;
            theme::slider_f32(
                ui,
                &mut state.wind.strength,
                0.0..=1.0,
                "Wind strength",
                "",
                2,
            );
        });
        ui.horizontal(|ui| {
            ui.add_space(tb.pad);
            ui.spacing_mut().item_spacing.x = tb.gap;
            theme::slider_f32(
                ui,
                &mut state.timeline.growth_speed,
                0.0..=2.0,
                "Growth speed",
                "",
                2,
            );
            if theme::button(ui, "Wind panel…", 100.0)
                .on_hover_text(
                    "Strength, direction, speed, gusts, trunk sway, leaf flutter and pause.",
                )
                .clicked()
            {
                state.open_wind_panel();
            }
        });
    });
}

// ---- Materials -------------------------------------------------------------

/// The right column's studio pages live in `studio.rs`, so this panel and the
/// window share one entry point.
pub(super) fn materials_panel(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    super::studio::materials_panel(ui, state, rect);
}

pub(super) fn output_panel(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    let theme = state.theme;
    panel(ui, rect, &theme, |ui| {
        let (_, close) = header(ui, &theme, "Output", None, Some(Panel::Output));
        if close {
            state.layout.set_visible(Panel::Output, false);
        }

        // The whole panel scrolls as one block, so nothing is ever cut off.
        let mut scroll_area = egui::ScrollArea::vertical()
            .id_salt("output_scroll")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible);
        if let Some(offset) = state.output_scroll.take() {
            scroll_area = scroll_area.vertical_scroll_offset(offset);
        }
        scroll_area.show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                super::export_panel::game_export_section(ui, state, &theme);

                // Forest atlas: one bark and one leaf atlas for the whole
                // forest, with every tree's UVs moved into its tile.
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("Forest atlas · .glb + 2 png")
                            .font(theme::caption())
                            .color(theme.palette.text_primary),
                    )
                    .on_hover_text(
                        "Bake every bark and leaf texture of the forest into one atlas per type, remap every tree's UVs, and write a forest with one material pair. Padding keeps mipmaps from bleeding between tiles.",
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(10.0);
                        let button = egui::Button::new(
                            egui::RichText::new("Bake atlas")
                                .font(theme::caption())
                                .font(theme::medium(11.0)),
                        )
                        .min_size(vec2(72.0, 24.0));
                        if ui
                            .add_enabled(!state.atlas_running(), button)
                            .on_hover_text("Bake the current forest atlas into the export folder.")
                            .clicked()
                        {
                            state.start_atlas_bake();
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("Padding")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    ui.add(
                        crate::ui::kit::Number::new(&mut state.atlas_padding)
                            .speed(1)
                            .range(0..=32)
                            .suffix(" px"),
                    )
                    .on_hover_text(
                        "Pixels of repeated edge colour kept around every tile, so mipmaps do not bleed.",
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("Max size")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    for size in [1024u32, 2048, 4096] {
                        let selected = state.atlas_size == size;
                        if crate::ui::kit::selectable_label(ui, selected, format!("{size}"))
                            .on_hover_text("Largest atlas side in pixels.")
                            .clicked()
                        {
                            state.atlas_size = size;
                        }
                    }
                });
                if state.atlas_running() {
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new(format!("Working: {}", state.atlas_progress))
                                .font(theme::caption())
                                .color(theme.palette.status_warning_text),
                        );
                    });
                } else if state.atlas_view.is_some() {
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(10.0);
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new("Show atlas").font(theme::caption()))
                                    .min_size(vec2(72.0, 20.0)),
                            )
                            .on_hover_text("Open the Forest atlas window with the atlas images.")
                            .clicked()
                        {
                            state.atlas_window = true;
                        }
                        ui.label(
                            egui::RichText::new(format!(
                                "{}×{} bark · {}×{} leaf",
                                state.atlas_view.as_ref().map_or(0, |view| view.bark_size[0]),
                                state.atlas_view.as_ref().map_or(0, |view| view.bark_size[1]),
                                state.atlas_view.as_ref().map_or(0, |view| view.leaf_size[0]),
                                state.atlas_view.as_ref().map_or(0, |view| view.leaf_size[1]),
                            ))
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                        );
                    });
                }


                // Where the files go. It is plain text, so the user can change it.
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("Folder")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    let width = (ui.available_width() - 26.0).max(80.0);
                    crate::ui::kit::text_field_with(
                        ui,
                        &mut state.export_folder,
                        crate::ui::kit::TextInputOptions::new(width).code(true),
                    )
                    .on_hover_text("Every export writes here. The default is examples/export/.");
                });

                // glTF wind bake: on or off, clip length and frame rate. Off
                // writes the same static .glb as before.
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(10.0);
                    crate::ui::kit::checkbox(ui, &mut state.export_wind_bake, "Wind bake (glTF)")
                    .on_hover_text(
                        "Bake the Grove wind as a looping 'wind' animation on a bone chain in the glTF row. Off writes the static .glb.",
                    );
                    ui.add_space(4.0);
                    ui.add_enabled(
                        state.export_wind_bake,
                        crate::ui::kit::Number::new(&mut state.export_wind_seconds)
                            .speed(0.1)
                            .range(0.5..=10.0)
                            .fixed_decimals(1)
                            .suffix(" s"),
                    )
                    .on_hover_text("Length of the wind clip in seconds.");
                    ui.add_enabled(
                        state.export_wind_bake,
                        crate::ui::kit::Number::new(&mut state.export_wind_fps)
                            .speed(1)
                            .range(5..=60)
                            .suffix(" fps"),
                    )
                    .on_hover_text("Keys per second in the wind clip.");
                });

                // glTF growth bake: seedling to full size over the clip.
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(10.0);
                    crate::ui::kit::checkbox(ui, &mut state.export_growth_bake, "Growth bake (glTF)")
                    .on_hover_text(
                        "Bake the plant's growth as a 'growth' animation on the glTF skeleton: the trunk grows first, then each branch order and its leaves. Can sit beside the wind clip.",
                    );
                    ui.add_space(4.0);
                    ui.add_enabled(
                        state.export_growth_bake,
                        crate::ui::kit::Number::new(&mut state.export_growth_seconds)
                            .speed(0.1)
                            .range(0.5..=10.0)
                            .fixed_decimals(1)
                            .suffix(" s"),
                    )
                    .on_hover_text(
                        "Length of the growth clip in seconds. The clip follows the age curve over the clip.",
                    );
                    ui.add_enabled(
                        state.export_growth_bake,
                        crate::ui::kit::Number::new(&mut state.export_growth_years_per_second)
                            .speed(1.0)
                            .range(0.0..=500.0)
                            .fixed_decimals(0)
                            .suffix(" yr/s"),
                    )
                    .on_hover_text(
                        "Years of life each second of clip time covers. 0 spreads the whole life over the clip length.",
                    );
                    if state.export_growth_bake {
                        // Year readout: the clip starts at birth (0 yr) and ends
                        // at the scene age, or at the lifespan without one.
                        let end = state.age().clamp(1.0, state.age_max());
                        let rate = if state.export_growth_years_per_second > 0.0 {
                            state.export_growth_years_per_second
                        } else {
                            end / state.export_growth_seconds.max(0.1)
                        };
                        let last = (rate * state.export_growth_seconds).min(end);
                        ui.label(
                            egui::RichText::new(format!("Year 0 → {last:.0} yr"))
                                .font(theme::caption())
                                .color(theme.palette.text_secondary),
                        )
                        .on_hover_text(format!(
                            "The growth clip runs from year 0 to year {last:.0}, {rate:.1} years per second."
                        ));
                    }
                });

                // Billboard export format: views around the tree and the total
                // atlas height. The 1-view default keeps the old single image.
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("Billboard views")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    for views in crate::billboard::VIEW_COUNTS {
                        let selected = state.export_billboard_views == views;
                        if crate::ui::kit::selectable_label(ui, selected, views.to_string())
                            .on_hover_text(match views {
                                1 => "One front view, the default.",
                                4 => "Four views, 90 degrees apart, in a 2x2 atlas.",
                                _ => "Eight views, 45 degrees apart, in a 4x2 atlas.",
                            })
                            .clicked()
                        {
                            state.export_billboard_views = views;
                        }
                    }
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("Atlas")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    for size in crate::billboard::ATLAS_SIZES {
                        let selected = state.export_billboard_atlas == size;
                        if crate::ui::kit::selectable_label(ui, selected, format!("{size}"))
                            .on_hover_text("Total atlas height in pixels. The width follows the tree shape.")
                            .clicked()
                        {
                            state.export_billboard_atlas = size;
                        }
                    }
                });

                // The forest rows write every tree at one level, and can share
                // one mesh between the trees. Both choices sit above them.
                if state.scene_mode().is_forest() {
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        ui.label(
                            egui::RichText::new("Forest LOD")
                                .font(theme::caption())
                                .color(theme.palette.text_secondary),
                        );
                        for level in 0..=2u32 {
                            let selected = state.forest_export_lod == level;
                            if crate::ui::kit::selectable_label(ui, selected, format!("{level}"))
                                .on_hover_text("The level every tree of the file is written at.")
                                .clicked()
                            {
                                state.forest_export_lod = level;
                            }
                        }
                        ui.add_space(6.0);
                        crate::ui::kit::checkbox(ui, &mut state.forest_export_shared, "Share one mesh")
                        .on_hover_text(
                            "Write one tree mesh and place it on every tree node. The file is small, but every tree has the same shape. glTF rows only.",
                        );
                    });
                }

                // One row per export, with its format as text and its own button.
                for kind in crate::export::job::ExportKind::ALL {
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        let response = ui.label(
                            egui::RichText::new(format!("{} · {}", kind.label(), kind.format()))
                                .font(theme::caption())
                                .color(theme.palette.text_primary),
                        );
                        response.on_hover_text(format!(
                            "{}: {} in {}",
                            kind.label(),
                            kind.format(),
                            kind.pattern()
                        ));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_space(10.0);
                            let button = egui::Button::new(
                                egui::RichText::new("Run")
                                    .font(theme::caption())
                                    .font(theme::medium(11.0)),
                            )
                            .min_size(vec2(48.0, 24.0));
                            if ui
                                .add_enabled(!state.export_running(), button)
                                .on_hover_text(format!("Write {}", kind.pattern()))
                                .clicked()
                            {
                                state.start_export(vec![kind]);
                            }
                        });
                    });
                }

                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.add_space(10.0);
                    let all = egui::Button::new(
                        egui::RichText::new("Export all")
                            .font(theme::caption())
                            .font(theme::medium(11.0)),
                    )
                    .min_size(vec2(84.0, 24.0));
                    if ui.add_enabled(!state.export_running(), all).clicked() {
                        state.start_export(crate::export::job::ExportKind::ALL.to_vec());
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Clear")
                                    .font(theme::caption())
                                    .font(theme::medium(11.0)),
                            )
                            .min_size(vec2(54.0, 24.0)),
                        )
                        .clicked()
                    {
                        state.clear_log();
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Copy")
                                    .font(theme::caption())
                                    .font(theme::medium(11.0)),
                            )
                            .min_size(vec2(54.0, 24.0)),
                        )
                        .on_hover_text("Copy the whole log to the clipboard.")
                        .clicked()
                    {
                        let text = state
                            .log
                            .iter()
                            .map(|line| line.text.as_str())
                            .collect::<Vec<_>>()
                            .join("\n");
                        ui.ctx().copy_text(text);
                    }
                    if state.export_running() {
                        ui.label(
                            egui::RichText::new("working…")
                                .font(theme::caption())
                                .color(theme.palette.status_warning_text),
                        );
                    }
                });

                ui.add_space(4.0);
                // The log keeps at least three lines of room.
                egui::Frame::new()
                    .fill(theme.palette.bg_sunken)
                    .stroke(Stroke::new(1.0, theme.palette.border_subtle))
                    .corner_radius(egui::CornerRadius::same(theme::SHAPE_M))
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.set_min_height(36.0);
                            for line in &state.log {
                                let color = match line.level {
                                    LogLevel::Info => theme.palette.text_secondary,
                                    LogLevel::Warning => theme.palette.status_warning_text,
                                    LogLevel::Error => theme.palette.status_down_text,
                                };
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        egui::RichText::new(&line.text)
                                            .font(theme::code())
                                            .color(color),
                                    );
                                });
                            }
                        });
                    });
            });
    });
}

#[cfg(test)]
mod timeline_tests {
    use super::*;
    use crate::ui::tokens::{Density, Theme};

    #[test]
    fn timeline_ruler_band_is_flush_with_the_panel_pad() {
        for density in Density::ALL {
            let t = Theme::with(crate::theme::ThemeMode::Dark.to_tokens(), density, false);
            let outer = Rect::from_min_size(pos2(10.0, 20.0), vec2(400.0, 300.0));
            let band = timeline_band(outer, &t);
            let tb = t.components.toolbar;
            let inked = outer.shrink(t.core.border.thin);
            // The ruler, the track and the curve start at the same inset as
            // the header title: the panel border plus the toolbar pad.
            assert_eq!(band.left(), inked.left() + tb.pad);
            assert_eq!(band.right(), inked.right() - tb.pad);
            let scale = t.density_scale();
            let expected = 2.0 * t.core.border.thin
                + theme::bar_height(&t, HEADER_H)
                + 7.0 * tb.gap
                + scale.control_h
                + tb.row
                + scale.row_h.max(14.0)
                + scale.row_h.max(20.0)
                + 3.0 * scale.control_h;
            assert_eq!(timeline_min_height(&t), expected);
        }
    }
}
