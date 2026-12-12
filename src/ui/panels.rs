//! The five panels: Generation, Properties, Timeline, Materials and Output.

use super::widgets::*;
use crate::app::{AppState, LogLevel, Panel, SceneObject};
use crate::generator::GraphKind;
use crate::theme::{self, Theme};
use eframe::egui;
use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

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
            theme.palette.selected_bg,
            theme.palette.accent,
            theme.palette.text,
        )
    } else {
        (
            theme.palette.raised,
            theme.palette.border,
            theme.palette.text,
        )
    };
    ui.painter().rect_filled(rect, 4.0, fill);
    ui.painter()
        .rect_stroke(rect, 4.0, Stroke::new(1.0, border), StrokeKind::Inside);
    icon(
        ui.painter(),
        Rect::from_center_size(pos2(rect.left() + 13.0, rect.center().y), vec2(12.0, 12.0)),
        icon_kind,
        text,
    );
    ui.painter().text(
        pos2(rect.left() + 23.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.0),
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

fn slider_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    started: &mut bool,
    changed: &mut bool,
) {
    let response = ui.add(
        egui::Slider::new(value, range)
            .text(label)
            .fixed_decimals(2),
    );
    *started |= response.drag_started() || response.clicked();
    *changed |= response.changed();
}

fn count_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
    started: &mut bool,
    changed: &mut bool,
) {
    let response = ui.add(egui::Slider::new(value, range).text(label));
    *started |= response.drag_started() || response.clicked();
    *changed |= response.changed();
}

/// The settings of the selected tile, inside the Generation panel.
fn node_settings_panel(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    let theme = state.theme;
    ui.painter().rect_filled(rect, 0.0, theme.palette.raised);
    ui.painter().rect_stroke(
        rect,
        0.0,
        Stroke::new(1.0, theme.palette.divider),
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
        .show(&mut child, |mut child| {
            let Some(index) = state.selected_node() else {
                child.label(
                    egui::RichText::new("Select a tile to edit it.")
                        .size(11.0)
                        .color(theme.palette.text_secondary),
                );
                return;
            };
            let Some(node) = state.graph_doc.nodes.get(index).cloned() else {
                return;
            };
            child.label(
                egui::RichText::new(format!("{} settings", node_title(&node)))
                    .size(11.0)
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
                    slider_row(
                        &mut child,
                        "Height",
                        &mut height,
                        1.0..=20.0,
                        &mut started,
                        &mut changed,
                    );
                    slider_row(
                        &mut child,
                        "Radius",
                        &mut radius,
                        0.05..=1.0,
                        &mut started,
                        &mut changed,
                    );
                    slider_row(
                        &mut child,
                        "Taper",
                        &mut taper,
                        0.02..=1.0,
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
                    let toggle = child
                        .checkbox(&mut custom, egui::RichText::new("Own numbers").size(11.0))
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
                        &mut child,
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
                        &mut child,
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
                        &mut child,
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
                        &mut child,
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
                            .size(9.0)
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
                            .size(9.0)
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
                    slider_row(
                        &mut child,
                        "Density",
                        &mut edited.density,
                        0.0..=1.0,
                        &mut started,
                        &mut changed,
                    );
                    slider_row(
                        &mut child,
                        "Size",
                        &mut edited.size,
                        0.05..=1.0,
                        &mut started,
                        &mut changed,
                    );
                    if started {
                        state.begin_edit();
                    }
                    if changed {
                        state.graph_doc.nodes[index] = edited;
                        state.apply_graph();
                    }
                }
                GraphKind::LeafMesh => {
                    child.label(
                        egui::RichText::new("The leaf mesh is on while this tile is linked.")
                            .size(11.0)
                            .color(theme.palette.text_secondary),
                    );
                    if child.button("Turn off").clicked() {
                        state.delete_selected_node();
                    }
                }
            }
        });
}

pub(super) fn generation_panel(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    let theme = state.theme;
    panel(ui, rect, &theme, |ui| {
        let (gear, close) = header(
            ui,
            &theme,
            "Generation",
            Some("Per-node settings for the selected tile."),
            Some(Panel::Generation),
        );
        if close {
            state.layout.set_visible(Panel::Generation, false);
        }
        if gear {
            state.toggle_node_settings();
        }

        // Control row.
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
        let mut x = row.left() + 8.0;
        let add = Rect::from_min_size(
            pos2(x, row.center().y - 12.0),
            vec2(text_width(ui, "+ Add", 12.0) + 30.0, 24.0),
        );
        x += add.width() + 6.0;
        let actions = Rect::from_min_size(
            pos2(x, row.center().y - 12.0),
            vec2(text_width(ui, "Actions", 12.0) + 30.0, 24.0),
        );
        x += actions.width() + 6.0;
        let randomize = Rect::from_min_size(
            pos2(x, row.center().y - 12.0),
            vec2(text_width(ui, "Randomize", 12.0) + 30.0, 24.0),
        );
        x += randomize.width() + 6.0;
        let settings = Rect::from_min_size(pos2(x, row.center().y - 12.0), vec2(28.0, 24.0));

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
                pos2(ui.max_rect().left() + 1.0, canvas_top),
                pos2(
                    ui.max_rect().right() - 1.0,
                    canvas_top + crate::ui::SETTINGS_HEIGHT,
                ),
            );
            node_settings_panel(ui, state, settings_rect);
            canvas_top += crate::ui::SETTINGS_HEIGHT + 2.0;
        }

        // The canvas fills the rest of the panel.
        let canvas = Rect::from_min_max(pos2(ui.max_rect().left(), canvas_top), ui.max_rect().max);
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
    let margin = 14.0;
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
            .clamp(0.22, 1.2);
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
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, CANVAS_BG);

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
                painter.circle_filled(pos2(x, y), 1.0, Color32::from_white_alpha(28));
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
    if response.drag_started() {
        let port = press.and_then(|point| {
            rects.iter().enumerate().position(|(index, rect)| {
                state.graph_doc.nodes[index].kind != GraphKind::LeafMesh
                    && out_port(*rect).distance(point) < 10.0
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
                        && in_port(*rect).distance(point) < 14.0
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
        let link = pointer.and_then(|point| {
            state
                .graph_doc
                .links
                .iter()
                .position(|(from, to)| link_distance(rects[*from], rects[*to], point) < 7.0)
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
            Stroke::new(2.0, Color32::from_rgb(120, 190, 240))
        } else {
            Stroke::new(1.2, Color32::from_white_alpha(90))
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
            Color32::from_white_alpha(120),
            Stroke::NONE,
        ));
    }

    // The link that is being dragged.
    if let (Some(from), Some(point)) = (state.graph_edit.link_from, state.graph_edit.link_pos) {
        if let Some(rect) = rects.get(from) {
            painter.line_segment(
                [out_port(*rect), point],
                Stroke::new(1.5, Color32::from_rgb(120, 190, 240)),
            );
        }
    }

    let chain = state.graph_doc.chain();
    for (index, node) in state.graph_doc.nodes.iter().enumerate() {
        let tile_rect = rects[index];
        let (fill, accent) = match node.kind {
            GraphKind::Trunk => (
                Color32::from_rgb(58, 46, 34),
                Color32::from_rgb(196, 150, 96),
            ),
            GraphKind::Branch => (
                Color32::from_rgb(40, 52, 44),
                Color32::from_rgb(120, 190, 140),
            ),
            GraphKind::Fronds => (
                Color32::from_rgb(36, 50, 58),
                Color32::from_rgb(110, 180, 220),
            ),
            GraphKind::LeafMesh => (
                Color32::from_rgb(48, 42, 58),
                Color32::from_rgb(170, 150, 220),
            ),
        };
        let linked = chain.contains(&index);
        painter.rect_filled(tile_rect, 4.0, fill);
        painter.rect_stroke(
            tile_rect,
            4.0,
            Stroke::new(if linked { 1.0 } else { 1.5 }, accent),
            StrokeKind::Inside,
        );
        painter.rect_filled(
            Rect::from_min_size(tile_rect.min, vec2(3.0 * zoom, tile.y)),
            0.0,
            accent,
        );
        painter.text(
            tile_rect.min + vec2(10.0, 8.0) * zoom,
            Align2::LEFT_TOP,
            node_title(node),
            FontId::proportional(12.0 * zoom),
            Color32::from_rgb(236, 238, 240),
        );
        let detail = match node.kind {
            GraphKind::Trunk => "1 trunk".to_owned(),
            GraphKind::Branch => format!("{} branches", node.count),
            GraphKind::Fronds => format!("{:.2} density", node.density),
            GraphKind::LeafMesh => "Cards".to_owned(),
        };
        painter.text(
            tile_rect.min + vec2(10.0, 26.0) * zoom,
            Align2::LEFT_TOP,
            detail,
            FontId::proportional(11.0 * zoom),
            Color32::from_rgb(168, 174, 180),
        );
        if state.graph_edit.selected == Some(index) {
            painter.rect_stroke(
                tile_rect.expand(2.0),
                6.0,
                Stroke::new(2.0, Color32::WHITE),
                StrokeKind::Outside,
            );
        }
        // Ports: an input on the left, an output on the right.
        if node.kind != GraphKind::Trunk {
            painter.circle_filled(
                in_port(tile_rect),
                4.0 * zoom,
                Color32::from_rgb(200, 205, 210),
            );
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
        FontId::proportional(11.0),
        Color32::from_rgb(170, 176, 182),
    );
    let pill = Rect::from_min_size(
        rect.right_bottom() + vec2(-10.0, -8.0) - galley.size() - vec2(12.0, 6.0),
        galley.size() + vec2(12.0, 6.0),
    );
    painter.rect_filled(pill, 3.0, Color32::from_rgba_unmultiplied(18, 20, 22, 220));
    painter.galley(pill.min + vec2(6.0, 3.0), galley, Color32::WHITE);

    // What the canvas does, bottom left, clipped so it never runs under the pill.
    let hint = Rect::from_min_max(
        pos2(rect.left(), rect.bottom() - 20.0),
        pos2(pill.left() - 6.0, rect.bottom()),
    );
    if hint.width() > 60.0 {
        painter.with_clip_rect(hint).text(
            pos2(hint.left() + 10.0, hint.bottom() - 8.0),
            Align2::LEFT_BOTTOM,
            "Drag a port to link. Delete cuts.",
            FontId::proportional(10.0),
            Color32::from_white_alpha(130),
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
                    .size(11.0)
                    .color(theme.palette.text_secondary),
            );
            match state.scene_object {
                SceneObject::Ground => {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Colour").size(11.0));
                        ui.color_edit_button_rgb(&mut state.ground_color);
                    });
                    ui.add(
                        egui::Slider::new(&mut state.ground_size, 4.0..=80.0)
                            .text("Size")
                            .fixed_decimals(1),
                    );
                }
                SceneObject::Sun => {
                    ui.add(
                        egui::Slider::new(&mut state.sun_angle, 0.0..=90.0)
                            .text("Angle")
                            .suffix("°"),
                    );
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Colour").size(11.0));
                        ui.color_edit_button_rgb(&mut state.sun_color);
                    });
                }
                SceneObject::Camera => {
                    ui.add(
                        egui::Slider::new(&mut state.camera.fov_degrees, 10.0..=100.0)
                            .text("Field of view")
                            .suffix("°"),
                    );
                    if ui.button("Fit the tree").clicked() {
                        state.fit_view();
                    }
                }
                SceneObject::Tree => {}
            }
            ui.add_space(4.0);
            if ui.button("Back to the tree").clicked() {
                state.scene_object = SceneObject::Tree;
            }
        });
}

/// What the user did to a curve.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CurveAction {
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
fn curve_widget(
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
    painter.rect_filled(rect, 3.0, theme.palette.field_bg);
    painter.rect_stroke(
        rect,
        3.0,
        Stroke::new(1.0, theme.palette.border),
        StrokeKind::Inside,
    );
    painter.line_segment(
        [
            pos2(rect.left(), rect.center().y),
            pos2(rect.right(), rect.center().y),
        ],
        Stroke::new(1.0, theme.palette.divider),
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
        Stroke::new(1.5, theme.palette.accent),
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
                theme.palette.accent
            } else {
                theme.palette.text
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
            .button(egui::RichText::new("Reset curve").size(9.0))
            .on_hover_text("Back to the straight default for this curve.")
            .clicked()
        {
            action = CurveAction::Reset;
        }
        ui.label(
            egui::RichText::new(format!("{} points", curve.len()))
                .size(9.0)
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
        egui::ScrollArea::vertical()
            .id_salt("properties_scroll")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                let mut changed = false;

                section_title(ui, &theme, "Actions");
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(10.0);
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

                section_title(ui, &theme, "Size");
                changed |= number_row(
                    ui,
                    &theme,
                    state,
                    "Height",
                    " m",
                    0.5,
                    40.0,
                    state.params.trunk_height,
                    |params, value| params.trunk_height = value,
                );
                changed |= number_row(
                    ui,
                    &theme,
                    state,
                    "Radius",
                    " m",
                    0.02,
                    3.0,
                    state.params.base_radius,
                    |params, value| params.base_radius = value,
                );
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("Seed")
                            .size(11.0)
                            .color(theme.palette.text_secondary),
                    );
                    let mut seed = state.params.seed as f64;
                    let response = ui.add(
                        egui::DragValue::new(&mut seed)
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
                            .size(9.0)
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
                        .button(egui::RichText::new("Reset straight").size(10.0))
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
                        .button(egui::RichText::new("Reset taper").size(10.0))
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
                            .size(11.0)
                            .color(theme.palette.text_secondary),
                    );
                    for sides in 3..=12u32 {
                        let selected = state.params.radial_segments == sides;
                        if ui
                            .selectable_label(
                                selected,
                                egui::RichText::new(sides.to_string()).size(10.0),
                            )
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
                            .size(11.0)
                            .color(theme.palette.text_secondary),
                    );
                    for style in crate::model::CapStyle::ALL {
                        let selected = state.params.cap == style;
                        if ui.selectable_label(selected, style.label()).clicked() {
                            state.params.cap = style;
                            changed = true;
                        }
                    }
                });

                section_title(ui, &theme, "Resolution");
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("LOD count")
                            .size(11.0)
                            .color(theme.palette.text_secondary),
                    );
                    let mut count = state.lod_count;
                    let response = ui.add(egui::DragValue::new(&mut count).range(1..=4));
                    if response.changed() {
                        state.lod_count = count.clamp(1, 4);
                        changed = true;
                    }
                    ui.label(
                        egui::RichText::new("1 to 4")
                            .size(9.0)
                            .color(theme.palette.text_disabled),
                    );
                });
                for (index, name) in ["LOD 1 at", "LOD 2 at", "LOD 3 at"].iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new(*name)
                                .size(11.0)
                                .color(theme.palette.text_secondary),
                        );
                        let mut value = state.params.lod_switch[index];
                        let response = ui.add(
                            egui::DragValue::new(&mut value)
                                .speed(0.01)
                                .range(0.0..=1.0)
                                .fixed_decimals(2),
                        );
                        if response.changed() {
                            state.params.lod_switch[index] = value.clamp(0.0, 1.0);
                            changed = true;
                        }
                        ui.label(
                            egui::RichText::new("screen height, 0 to 1")
                                .size(9.0)
                                .color(theme.palette.text_disabled),
                        );
                    });
                }

                section_title(ui, &theme, "Billboard");
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new("Planes")
                            .size(11.0)
                            .color(theme.palette.text_secondary),
                    );
                    let mut planes = state.params.billboard_planes;
                    let response = ui.add(egui::DragValue::new(&mut planes).range(1..=3));
                    if response.changed() {
                        state.params.billboard_planes = planes.clamp(1, 3);
                        changed = true;
                    }
                    ui.label(
                        egui::RichText::new("1 to 3")
                            .size(9.0)
                            .color(theme.palette.text_disabled),
                    );
                });
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    let mut shadow = state.params.cast_shadow;
                    if ui.checkbox(&mut shadow, "Casts a shadow").changed() {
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

fn section_title(ui: &mut egui::Ui, theme: &Theme, title: &str) {
    ui.add_space(5.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(title)
                .font(FontId::new(12.0, theme::semibold()))
                .color(theme.palette.text),
        );
    });
}

/// A labelled number with its unit and its limit. The value clamps and the
/// clamp is written to the Output log.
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
        ui.label(
            egui::RichText::new(label)
                .size(11.0)
                .color(theme.palette.text_secondary),
        );
        let mut current = value;
        let response = ui.add(
            egui::DragValue::new(&mut current)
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
                .size(9.0)
                .color(theme.palette.text_disabled),
        );
    });
    changed
}

pub(super) fn timeline_panel(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    let theme = state.theme;
    panel(ui, rect, &theme, |ui| {
        let (_, close) = header(ui, &theme, "Timeline", None, Some(Panel::Timeline));
        if close {
            state.layout.set_visible(Panel::Timeline, false);
        }

        ui.spacing_mut().item_spacing.y = 1.0;
        // Transport row.
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        let mut x = row.left() + 10.0;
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
            let hit = Rect::from_min_size(pos2(x, row.center().y - 11.0), vec2(24.0, 22.0));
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
            x += 28.0;
        }

        // The clip track: the wind clip runs from 0 to End. Drag to scrub.
        ui.add_space(2.0);
        let (track_row, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
        let track = Rect::from_min_size(
            pos2(track_row.left() + 10.0, track_row.top() + 2.0),
            vec2((track_row.width() - 20.0).max(20.0), 14.0),
        );
        let response = ui.interact(
            track,
            egui::Id::unique("timeline_track"),
            Sense::click_and_drag(),
        );
        let end = state.timeline.end.max(0.01);
        let fraction = (state.timeline.time / end).clamp(0.0, 1.0);
        ui.painter().rect_filled(track, 3.0, theme.palette.field_bg);
        ui.painter().rect_filled(
            Rect::from_min_size(
                track.left_top(),
                vec2(track.width() * fraction, track.height()),
            ),
            3.0,
            theme.palette.selected_bg,
        );
        let mut second = 0.0;
        while second <= end {
            let x = track.left() + track.width() * (second / end);
            ui.painter().line_segment(
                [pos2(x, track.top() + 2.0), pos2(x, track.bottom() - 2.0)],
                Stroke::new(1.0, theme.palette.divider),
            );
            second += 1.0;
        }
        let head_x = track.left() + track.width() * fraction;
        ui.painter().line_segment(
            [
                pos2(head_x, track.top() - 2.0),
                pos2(head_x, track.bottom() + 2.0),
            ],
            Stroke::new(2.0, theme.palette.accent),
        );
        if (response.dragged() || response.clicked())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let t = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0) * end;
            state.scrub_to(t);
        }
        response.on_hover_text("Drag to scrub the wind clip.");

        // The gust curve over the loop, so the shape of the wind is visible.
        let (curve_row, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
        let curve = Rect::from_min_size(
            pos2(curve_row.left() + 10.0, curve_row.top()),
            vec2((curve_row.width() - 20.0).max(20.0), 20.0),
        );
        ui.painter().rect_filled(curve, 3.0, theme.palette.field_bg);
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
                    curve.bottom() - 2.0 - (value / peak) * (curve.height() - 4.0),
                )
            })
            .collect();
        ui.painter().add(egui::Shape::line(
            points,
            Stroke::new(1.2, theme.palette.accent),
        ));
        let curve_head = curve.left() + curve.width() * fraction;
        ui.painter().line_segment(
            [
                pos2(curve_head, curve.top()),
                pos2(curve_head, curve.bottom()),
            ],
            Stroke::new(1.0, theme.palette.text_secondary),
        );

        // Current, End and FPS.
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("Current")
                    .size(11.0)
                    .color(theme.palette.text_secondary),
            );
            ui.add(
                egui::DragValue::new(&mut state.timeline.time)
                    .speed(0.01)
                    .range(0.0..=state.timeline.end),
            );
            ui.label(
                egui::RichText::new(format!(
                    "{:.2} s · frame {}",
                    state.timeline.time,
                    state.timeline.frame()
                ))
                .size(10.0)
                .color(theme.palette.text_secondary),
            );
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("End")
                    .size(11.0)
                    .color(theme.palette.text_secondary),
            );
            ui.add(
                egui::DragValue::new(&mut state.timeline.end)
                    .speed(0.1)
                    .range(0.1..=600.0),
            );
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("Playback FPS")
                    .size(11.0)
                    .color(theme.palette.text_secondary),
            );
            ui.add(
                egui::DragValue::new(&mut state.timeline.fps)
                    .speed(1.0)
                    .range(1.0..=120.0),
            );
        });

        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.add_space(10.0);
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
            ui.add_space(10.0);
            theme::slider_f32(
                ui,
                &mut state.timeline.growth_speed,
                0.0..=2.0,
                "Growth speed",
                "",
                2,
            );
            ui.add_space(8.0);
            let width = 96.0;
            let (hit, _) = ui.allocate_exact_size(vec2(width, 24.0), Sense::hover());
            toggle(
                ui,
                &theme,
                hit,
                Icon::Star,
                "Wizard…",
                false,
                false,
                "The wind wizard needs the editable node graph from the next phase.",
            );
        });
    });
}

// ---- Materials -------------------------------------------------------------

pub(super) fn materials_panel(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    let theme = state.theme;
    panel(ui, rect, &theme, |ui| {
        let (_, close) = header(ui, &theme, "Materials", None, Some(Panel::Materials));
        if close {
            state.layout.set_visible(Panel::Materials, false);
        }

        // Atlas: the leaf texture is a 4x4 grid of cells.
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Atlas")
                    .font(FontId::new(12.0, theme::semibold()))
                    .color(theme.palette.text),
            );
            ui.label(
                egui::RichText::new("leaf cells")
                    .size(10.0)
                    .color(theme.palette.text_secondary),
            );
        });
        let (grid, _) = ui.allocate_exact_size(vec2(ui.available_width(), 92.0), Sense::hover());
        let origin = pos2(grid.left() + 8.0, grid.top());
        for index in 0..16u32 {
            let column = (index % 4) as f32;
            let row = (index / 4) as f32;
            let cell = Rect::from_min_size(
                pos2(origin.x + column * 23.0, origin.y + row * 23.0),
                vec2(20.0, 20.0),
            );
            let response = ui.interact(
                cell,
                egui::Id::unique(("atlas_cell", index)),
                Sense::click(),
            );
            let selected = state.materials.atlas_cell == Some(index);
            let fill = if selected {
                theme.palette.accent
            } else {
                theme.palette.field_bg
            };
            ui.painter().rect_filled(cell, 2.0, fill);
            ui.painter().rect_stroke(
                cell,
                2.0,
                Stroke::new(1.0, theme.palette.border),
                StrokeKind::Inside,
            );
            ui.painter().text(
                cell.center(),
                Align2::CENTER_CENTER,
                index.to_string(),
                FontId::proportional(9.0),
                if selected {
                    theme.palette.text
                } else {
                    theme.palette.text_secondary
                },
            );
            if response.clicked() {
                state.materials.atlas_cell = if selected { None } else { Some(index) };
            }
            response.on_hover_text("Use this cell of the leaf atlas.");
        }
        let whole = Rect::from_min_size(
            pos2(origin.x + 4.0 * 23.0 + 10.0, origin.y),
            vec2(74.0, 20.0),
        );
        let response = ui.interact(whole, egui::Id::unique("atlas_whole"), Sense::click());
        let selected = state.materials.atlas_cell.is_none();
        ui.painter().rect_filled(
            whole,
            3.0,
            if selected {
                theme.palette.accent
            } else {
                theme.palette.field_bg
            },
        );
        ui.painter().rect_stroke(
            whole,
            3.0,
            Stroke::new(1.0, theme.palette.border),
            StrokeKind::Inside,
        );
        ui.painter().text(
            whole.center(),
            Align2::CENTER_CENTER,
            "Whole",
            FontId::proportional(10.0),
            theme.palette.text,
        );
        if response.clicked() {
            state.materials.atlas_cell = None;
        }
        response.on_hover_text("Use the whole leaf image, not one cell.");

        // One row for each material the tree uses.
        let mut texture_changed = false;
        texture_changed |= material_row(
            ui,
            &theme,
            "Bark",
            Some(&mut state.materials.bark_color),
            Some(&mut state.materials.bark_tiling),
            Some(&mut state.materials.bark_texture),
        );
        texture_changed |= material_row(
            ui,
            &theme,
            "Frond",
            Some(&mut state.materials.leaf_color),
            Some(&mut state.materials.leaf_tiling),
            None,
        );
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            if ui
                .button(egui::RichText::new("Leaf mesh").size(10.0))
                .on_hover_text("How each leaf is built. The export follows the choice.")
                .clicked()
            {
                let after = match state.params.leaf_kind {
                    crate::model::LeafKind::Cards => crate::model::LeafKind::Crossed,
                    crate::model::LeafKind::Crossed => crate::model::LeafKind::Mesh,
                    crate::model::LeafKind::Mesh => crate::model::LeafKind::Cards,
                };
                state.set_leaf_kind(after);
            }
            ui.label(
                egui::RichText::new(format!("{} leaves", state.params.leaf_kind.label()))
                    .size(10.0)
                    .color(theme.palette.text),
            );
        });
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(format!(
                    "density {:.2} · {} {:.0} % → {:.2}",
                    state.season_density(),
                    state.season.label().to_lowercase(),
                    state.season_factor() * 100.0,
                    state.params.leaf_density
                ))
                .size(10.0)
                .color(theme.palette.text_secondary),
            );
        });
        texture_changed |= material_row(
            ui,
            &theme,
            "Leaf card",
            None,
            None,
            Some(&mut state.materials.leaf_texture),
        );
        if texture_changed {
            state.reload_textures();
        }

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(
                    "Colour and tiling change the tree at once and are saved in the scene.",
                )
                .size(10.0)
                .color(theme.palette.text_secondary),
            );
        });
    });
}

/// One material row: a name, a colour, a tiling number and a map slot.
/// Returns true when the map changed, so the caller reloads the textures.
fn material_row(
    ui: &mut egui::Ui,
    theme: &Theme,
    name: &str,
    color: Option<&mut [f32; 3]>,
    tiling: Option<&mut f32>,
    texture: Option<&mut String>,
) -> bool {
    let mut changed = false;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(name)
                .font(FontId::new(12.0, theme::semibold()))
                .color(theme.palette.text),
        );
        if let Some(color) = color {
            ui.add_space(6.0);
            ui.color_edit_button_rgb(color);
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        if let Some(tiling) = tiling {
            ui.label(
                egui::RichText::new("Tiling")
                    .size(11.0)
                    .color(theme.palette.text_secondary),
            );
            ui.add(
                egui::DragValue::new(tiling)
                    .range(0.1..=16.0)
                    .speed(0.05)
                    .fixed_decimals(2),
            );
        }
        if let Some(texture) = texture {
            let caption = if texture.trim().is_empty() {
                "No map".to_owned()
            } else {
                std::path::Path::new(texture.as_str())
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("map")
                    .to_owned()
            };
            let response = ui.add(
                egui::Button::new(egui::RichText::new(caption).size(11.0))
                    .min_size(vec2(110.0, 20.0)),
            );
            egui::Popup::menu(&response).show(|ui| {
                if ui.button("None").clicked() {
                    texture.clear();
                    changed = true;
                    ui.close();
                }
                for path in asset_textures() {
                    let label = std::path::Path::new(&path)
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or(&path)
                        .to_owned();
                    if ui.button(label).clicked() {
                        *texture = path;
                        changed = true;
                        ui.close();
                    }
                }
            });
        }
    });
    changed
}

/// The images in `assets/` that a map slot can use.
fn asset_textures() -> Vec<String> {
    fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else if matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some("png" | "jpg" | "jpeg")
            ) {
                out.push(path.to_string_lossy().into_owned());
            }
        }
    }
    let mut out = Vec::new();
    walk(std::path::Path::new("assets"), &mut out);
    out.sort();
    out
}

pub(super) fn output_panel(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    let theme = state.theme;
    panel(ui, rect, &theme, |ui| {
        let (_, close) = header(ui, &theme, "Output", None, Some(Panel::Output));
        if close {
            state.layout.set_visible(Panel::Output, false);
        }

        // The whole panel scrolls as one block, so nothing is ever cut off.
        egui::ScrollArea::vertical()
            .id_salt("output_scroll")
            .auto_shrink([false, false])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;

                // Where the files go. It is plain text, so the user can change it.
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Folder")
                            .size(10.0)
                            .color(theme.palette.text_secondary),
                    );
                    let width = (ui.available_width() - 24.0).max(80.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut state.export_folder)
                            .desired_width(width)
                            .font(FontId::monospace(10.0)),
                    )
                    .on_hover_text("Every export writes here. The default is examples/export/.");
                });

                // One row per export, with its format as text and its own button.
                for kind in crate::export::job::ExportKind::ALL {
                    ui.horizontal(|ui| {
                        ui.add_space(8.0);
                        let response = ui.label(
                            egui::RichText::new(format!("{} · {}", kind.label(), kind.format()))
                                .size(9.0)
                                .color(theme.palette.text),
                        );
                        response.on_hover_text(format!(
                            "{}: {} in {}",
                            kind.label(),
                            kind.format(),
                            kind.pattern()
                        ));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_space(8.0);
                            let button = egui::Button::new(egui::RichText::new("Run").size(9.0));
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

                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    let all = egui::Button::new(egui::RichText::new("Export all").size(9.0));
                    if ui.add_enabled(!state.export_running(), all).clicked() {
                        state.start_export(crate::export::job::ExportKind::ALL.to_vec());
                    }
                    if ui
                        .add(egui::Button::new(egui::RichText::new("Clear").size(9.0)))
                        .clicked()
                    {
                        state.clear_log();
                    }
                    if ui
                        .add(egui::Button::new(egui::RichText::new("Copy").size(9.0)))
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
                                .size(9.0)
                                .color(theme.palette.notice),
                        );
                    }
                });

                ui.add_space(2.0);
                // The log keeps at least three lines of room.
                ui.vertical(|ui| {
                    ui.set_min_height(36.0);
                    for line in &state.log {
                        let color = match line.level {
                            LogLevel::Info => theme.palette.text_secondary,
                            LogLevel::Warning => theme.palette.notice,
                            LogLevel::Error => theme.palette.error,
                        };
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(&line.text)
                                    .font(FontId::monospace(10.0))
                                    .color(color),
                            );
                        });
                    }
                });
            });
    });
}
