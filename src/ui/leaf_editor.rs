//! Leaf-mesh editor window: draw a leaf outline (point, curve, lasso, edit),
//! pick a leaf texture, build the real leaf mesh and apply it to the current
//! species or save it in the custom leaf library.

use std::sync::Arc;

use eframe::egui;
use egui::{Color32, Pos2, Rect, Stroke, StrokeKind, Vec2};

use crate::app::AppState;
use crate::model::LeafShapeKind;
use crate::theme::{self, Theme};
use crate::tree::leaf_shape::{self, LeafDrawMode, MAX_POINTS, MIN_POINTS, TEXTURE_PRESETS};
use crate::ui::kit::{ButtonKind, selectable_label};

/// Side of the square drawing canvas in points.
const CANVAS: f32 = 316.0;
/// Fraction of the canvas side that spans the normalized leaf space -0.5..0.5.
const LEAF_SPAN: f32 = 0.86;

fn leaf_scale(rect: Rect) -> f32 {
    rect.width().min(rect.height()) * LEAF_SPAN
}

fn leaf_to_screen(rect: Rect, point: [f32; 2]) -> Pos2 {
    let scale = leaf_scale(rect);
    Pos2::new(
        rect.center().x + point[0] * scale,
        rect.center().y - point[1] * scale,
    )
}

fn screen_to_leaf(rect: Rect, pos: Pos2) -> [f32; 2] {
    let scale = leaf_scale(rect).max(1.0);
    [
        ((pos.x - rect.center().x) / scale).clamp(-0.5, 0.5),
        ((rect.center().y - pos.y) / scale).clamp(-0.5, 0.5),
    ]
}

/// Remove the selected point when enough points remain.
fn delete_selected_point(state: &mut AppState) {
    state.delete_selected_leaf_point();
}

/// The main body of the Leaf mesh editor window.
pub(crate) fn leaf_mesh_editor_window(ui: &mut egui::Ui, state: &mut AppState) {
    let theme = state.theme;
    ui.label(
        egui::RichText::new(
            "Draw the leaf outline, pick its texture, then apply it to this species. The leaf keeps the size, fold, thickness and stem from the Leaf page.",
        )
        .font(theme::caption())
        .color(theme.palette.text_secondary),
    );
    ui.add_space(6.0);
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(CANVAS + 4.0);
            draw_controls(ui, state);
            draw_leaf_canvas(ui, state);
        });
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(10.0);
        ui.vertical(|ui| {
            let width = ui.available_width().max(260.0);
            ui.set_width(width);
            draw_shape_atlas(ui, state, &theme);
            ui.add_space(10.0);
            draw_texture_picker(ui, state, &theme);
            ui.add_space(10.0);
            draw_actions(ui, state, &theme);
            ui.add_space(8.0);
            draw_library(ui, state, &theme);
            if !state.leaf_editor_status.is_empty() {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(&state.leaf_editor_status)
                        .font(theme::caption())
                        .color(if state.leaf_editor_status_ok {
                            theme.palette.text_secondary
                        } else {
                            theme.palette.status_down_text
                        }),
                );
            }
        });
    });
}

/// Mode chips and the point tools above the canvas.
fn draw_controls(ui: &mut egui::Ui, state: &mut AppState) {
    let theme = state.theme;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for mode in LeafDrawMode::ALL {
            let selected = state.leaf_draw_mode == mode;
            if selectable_label(ui, selected, mode.label())
                .on_hover_text(mode.hint())
                .clicked()
                && !selected
            {
                state.leaf_draw_mode = mode;
                state.leaf_lasso.clear();
                state.leaf_dragging_point = None;
                state.leaf_editor_status_ok = true;
                state.leaf_editor_status = match mode {
                    LeafDrawMode::Point => {
                        "Point mode: click around the leaf to add corner points.".to_owned()
                    }
                    LeafDrawMode::Curve => {
                        "Curve mode: click around the leaf; the outline is smoothed into a curve."
                            .to_owned()
                    }
                    LeafDrawMode::Lasso => {
                        "Lasso mode: drag one freehand loop around the leaf.".to_owned()
                    }
                    LeafDrawMode::Edit => {
                        "Edit mode: drag points to move them; Delete removes the selected point."
                            .to_owned()
                    }
                };
                match mode {
                    LeafDrawMode::Point => state.leaf_draft.smooth = false,
                    LeafDrawMode::Curve | LeafDrawMode::Lasso => state.leaf_draft.smooth = true,
                    LeafDrawMode::Edit => {}
                }
            }
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let has_selection = state.leaf_selected_point.is_some();
        let can_delete = has_selection && state.leaf_draft.points.len() > MIN_POINTS;
        if crate::ui::kit::button_sized(ui, "Delete point", ButtonKind::Secondary, 88.0)
            .on_hover_text("Remove the selected point (Delete key).")
            .clicked()
        {
            if can_delete {
                delete_selected_point(state);
            } else if !has_selection {
                state.leaf_editor_status =
                    "Select a point on the canvas first, then Delete point removes it.".to_owned();
                state.leaf_editor_status_ok = false;
            }
        }
        if ui
            .add_enabled(
                !state.leaf_draft.points.is_empty(),
                egui::Button::new(egui::RichText::new("Clear canvas").font(theme::caption()))
                    .small(),
            )
            .on_hover_text("Remove every point and draw the outline from scratch.")
            .clicked()
        {
            state.leaf_draft.points.clear();
            state.leaf_selected_point = None;
            state.leaf_dragging_point = None;
            state.leaf_editor_status =
                "Canvas cleared. Add points around a new leaf outline.".to_owned();
            state.leaf_editor_status_ok = true;
        }
        let hint = match state.leaf_draw_mode {
            LeafDrawMode::Point => "Click to add points.",
            LeafDrawMode::Curve => "Click to add curve points.",
            LeafDrawMode::Lasso => "Drag one loop.",
            LeafDrawMode::Edit => "Drag points to move.",
        };
        ui.label(
            egui::RichText::new(hint)
                .font(theme::caption())
                .color(theme.palette.text_muted),
        );
    });
    ui.add_space(4.0);
}

/// The square drawing canvas: leaf outline, handles and pointer drawing in all
/// four modes.
fn draw_leaf_canvas(ui: &mut egui::Ui, state: &mut AppState) {
    let theme = state.theme;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::splat(CANVAS), egui::Sense::click_and_drag());
    let painter = ui.painter().clone();
    let mode = state.leaf_draw_mode;

    let near_point = |state: &AppState, pos: Pos2| -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (index, point) in state.leaf_draft.points.iter().enumerate() {
            let screen = leaf_to_screen(rect, *point);
            let distance = screen.distance(pos);
            if distance <= 11.0 && best.is_none_or(|(_, d)| distance < d) {
                best = Some((index, distance));
            }
        }
        best.map(|(index, _)| index)
    };

    let primary_pressed = ui.input(|i| i.pointer.primary_pressed());
    let primary_down = ui.input(|i| i.pointer.primary_down());
    let primary_released = ui.input(|i| i.pointer.primary_released());

    match mode {
        LeafDrawMode::Point | LeafDrawMode::Curve => {
            if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                if let Some(index) = near_point(state, pos) {
                    state.leaf_selected_point = Some(index);
                } else if state.leaf_draft.points.len() >= MAX_POINTS {
                    state.leaf_editor_status = format!(
                        "The outline has the maximum of {MAX_POINTS} points. Delete or move points in Edit."
                    );
                    state.leaf_editor_status_ok = false;
                } else {
                    let point = screen_to_leaf(rect, pos);
                    let too_close =
                        state.leaf_draft.points.last().is_some_and(|last| {
                            (last[0] - point[0]).hypot(last[1] - point[1]) < 0.02
                        });
                    if !too_close {
                        state.leaf_draft.points.push(point);
                        state.leaf_selected_point = Some(state.leaf_draft.points.len() - 1);
                        state.leaf_draft.smooth = mode == LeafDrawMode::Curve;
                        state.leaf_editor_status.clear();
                    }
                }
            }
        }
        LeafDrawMode::Lasso => {
            if primary_pressed && response.hovered() {
                state.leaf_lasso.clear();
                state.leaf_dragging_point = None;
                state.leaf_selected_point = None;
                if let Some(pos) = response.interact_pointer_pos() {
                    state.leaf_lasso.push(screen_to_leaf(rect, pos));
                }
            }
            if primary_down
                && !state.leaf_lasso.is_empty()
                && let Some(pos) = response.interact_pointer_pos()
            {
                let point = screen_to_leaf(rect, pos);
                let far_enough = state
                    .leaf_lasso
                    .last()
                    .is_none_or(|last| (last[0] - point[0]).hypot(last[1] - point[1]) > 0.012);
                if far_enough && state.leaf_lasso.len() < 512 {
                    state.leaf_lasso.push(point);
                }
            }
            if primary_released && !state.leaf_lasso.is_empty() {
                let points = leaf_shape::simplify_lasso(&state.leaf_lasso, 0.055);
                state.leaf_lasso.clear();
                if points.len() >= MIN_POINTS {
                    state.leaf_draft.points = points;
                    state.leaf_draft.smooth = true;
                    state.leaf_selected_point = None;
                    state.leaf_editor_status =
                        "Lasso outline ready. Refine points in Edit, then Apply to species."
                            .to_owned();
                    state.leaf_editor_status_ok = true;
                } else {
                    state.leaf_editor_status =
                        "The lasso loop is too small. Drag a wider loop around the leaf."
                            .to_owned();
                    state.leaf_editor_status_ok = false;
                }
            }
        }
        LeafDrawMode::Edit => {
            if primary_pressed && response.hovered() {
                let pos = response.interact_pointer_pos();
                if let Some(pos) = pos
                    && let Some(index) = near_point(state, pos)
                {
                    state.leaf_dragging_point = Some(index);
                    state.leaf_selected_point = Some(index);
                } else if pos.is_some_and(|pos| rect.contains(pos)) {
                    state.leaf_selected_point = None;
                }
            }
            if primary_down
                && let (Some(index), Some(pos)) =
                    (state.leaf_dragging_point, response.interact_pointer_pos())
            {
                let point = screen_to_leaf(rect, pos);
                if let Some(target) = state.leaf_draft.points.get_mut(index) {
                    *target = point;
                }
            }
            if primary_released {
                state.leaf_dragging_point = None;
            }
        }
    }

    // Delete key removes the selected point while the text fields are idle.
    let delete_key =
        ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace));
    if delete_key
        && !ui.ctx().egui_wants_keyboard_input()
        && state.leaf_selected_point.is_some()
        && state.leaf_draft.points.len() > MIN_POINTS
    {
        delete_selected_point(state);
    }

    if !ui.is_rect_visible(rect) {
        return;
    }
    painter.rect_filled(rect, 6.0, theme.palette.bg_sunken);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, theme.palette.border_subtle),
        StrokeKind::Inside,
    );

    // Leaf space -0.5..0.5 and its axes, so the drawing has a clear frame.
    let origin = leaf_to_screen(rect, [-0.5, -0.5]);
    let corner = leaf_to_screen(rect, [0.5, 0.5]);
    let space = Rect::from_min_max(corner, origin);
    let guide = Stroke::new(1.0, theme.palette.border_subtle);
    painter.line_segment(
        [
            Pos2::new(space.center().x, space.top()),
            Pos2::new(space.center().x, space.bottom()),
        ],
        Stroke::new(1.0, theme.palette.border_subtle.gamma_multiply(0.6)),
    );
    painter.line_segment(
        [
            Pos2::new(space.left(), space.center().y),
            Pos2::new(space.right(), space.center().y),
        ],
        Stroke::new(1.0, theme.palette.border_subtle.gamma_multiply(0.6)),
    );
    painter.rect_stroke(space, 2.0, guide, StrokeKind::Inside);

    // The built outline (smoothed when the curve setting is on).
    let outline = state.leaf_draft.outline();
    if outline.len() >= MIN_POINTS {
        let screen: Vec<Pos2> = outline
            .iter()
            .map(|point| leaf_to_screen(rect, *point))
            .collect();
        // Fan the fill from the leaf centre: the outline may be concave, and
        // a convex hull would fill the gaps between lobes.
        let center = leaf_to_screen(rect, [0.0, 0.0]);
        let fill = theme.palette.accent_default.gamma_multiply(0.18);
        for index in 0..screen.len() {
            let next = (index + 1) % screen.len();
            painter.add(egui::Shape::convex_polygon(
                vec![center, screen[index], screen[next]],
                fill,
                Stroke::NONE,
            ));
        }
        painter.add(egui::Shape::closed_line(
            screen,
            Stroke::new(2.0, theme.palette.accent_default),
        ));
    }

    // The live lasso loop while dragging.
    if mode == LeafDrawMode::Lasso && state.leaf_lasso.len() >= 2 {
        let line: Vec<Pos2> = state
            .leaf_lasso
            .iter()
            .map(|point| leaf_to_screen(rect, *point))
            .collect();
        painter.add(egui::Shape::line(
            line,
            Stroke::new(1.5, theme.palette.accent_text),
        ));
    }

    // Stored points are the editable handles.
    let radius = if mode == LeafDrawMode::Edit { 4.5 } else { 3.5 };
    for (index, point) in state.leaf_draft.points.iter().enumerate() {
        let center = leaf_to_screen(rect, *point);
        let selected = state.leaf_selected_point == Some(index);
        if selected {
            painter.circle_filled(center, radius + 2.5, theme.palette.accent_faint);
            painter.circle_filled(center, radius, theme.palette.accent_default);
            painter.circle_stroke(center, radius, Stroke::new(1.0, theme.palette.bg_raised));
        } else {
            painter.circle_filled(center, radius, theme.palette.bg_raised);
            painter.circle_stroke(
                center,
                radius,
                Stroke::new(1.4, theme.palette.accent_default),
            );
        }
    }

    let _ = response;
}

/// Mini outline of one built-in leaf shape, drawn from its real outline.
fn draw_shape_swatch(
    ui: &mut egui::Ui,
    kind: LeafShapeKind,
    selected: bool,
    theme: &Theme,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(40.0), egui::Sense::click());
    let painter = ui.painter();
    let fill = if selected {
        theme.palette.accent_faint
    } else if response.hovered() {
        theme.palette.bg_hover
    } else {
        theme.palette.bg_sunken
    };
    painter.rect_filled(rect, 5.0, fill);
    let border = if selected {
        Stroke::new(1.5, theme.palette.accent_default)
    } else {
        Stroke::new(1.0, theme.palette.border_subtle)
    };
    painter.rect_stroke(rect, 5.0, border, StrokeKind::Inside);
    let outline = crate::tree::leaf::outline(kind);
    let scale = 27.0f32;
    let points: Vec<Pos2> = outline
        .iter()
        .map(|point| {
            Pos2::new(
                rect.center().x + point[0] * scale,
                rect.center().y - point[1] * scale,
            )
        })
        .collect();
    let ink = if selected {
        theme.palette.accent_text
    } else {
        theme.palette.text_secondary
    };
    painter.add(egui::Shape::closed_line(points, Stroke::new(1.5, ink)));
    let clicked = response.clicked();
    let _ = response.on_hover_text(format!(
        "{} leaf: start the drawing from this built-in outline.",
        kind.label()
    ));
    clicked
}

/// Atlas of the eight built-in leaf shapes to start a drawing from.
fn draw_shape_atlas(ui: &mut egui::Ui, state: &mut AppState, theme: &Theme) {
    theme::section_header(ui, "Built-in shapes");
    let mut picked: Option<LeafShapeKind> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        for kind in LeafShapeKind::ALL {
            let selected = !state.leaf_draft.smooth
                && state.leaf_draft.points == crate::tree::leaf::outline(kind);
            if draw_shape_swatch(ui, kind, selected, theme) {
                picked = Some(kind);
            }
        }
    });
    if let Some(kind) = picked {
        state.load_leaf_builtin(kind);
        state.leaf_draft.smooth = false;
    }
    ui.label(
        egui::RichText::new("Pick one to start from, then add, move or delete points.")
            .font(theme::caption())
            .color(theme.palette.text_muted),
    );
}

/// One square texture swatch.
fn draw_texture_swatch(
    ui: &mut egui::Ui,
    texture: &egui::TextureHandle,
    selected: bool,
    theme: &Theme,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(46.0), egui::Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, 5.0, theme.palette.bg_sunken);
    painter.image(
        texture.id(),
        rect.shrink(3.0),
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    let border = if selected {
        Stroke::new(2.0, theme.palette.accent_default)
    } else if response.hovered() {
        Stroke::new(1.0, theme.palette.border_strong)
    } else {
        Stroke::new(1.0, theme.palette.border_subtle)
    };
    painter.rect_stroke(rect, 5.0, border, StrokeKind::Inside);
    response
}

/// Texture choices for the leaf material: the species texture or one of the
/// four built-in presets.
fn draw_texture_picker(ui: &mut egui::Ui, state: &mut AppState, theme: &Theme) {
    theme::section_header(ui, "Leaf texture");
    // Load the four preset thumbnails once.
    let ctx = ui.ctx().clone();
    for preset in TEXTURE_PRESETS {
        if !state.leaf_texture_thumbs.contains_key(preset.id) {
            let image = preset.image();
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [image.width() as usize, image.height() as usize],
                image.as_raw(),
            );
            let handle = ctx.load_texture(
                format!("leaf_texture_{}", preset.id),
                color,
                egui::TextureOptions::LINEAR,
            );
            state.leaf_texture_thumbs.insert(preset.id, handle);
        }
    }
    let current_species =
        leaf_shape::preset_id_for_asset(&state.materials.leaf_texture).unwrap_or("classic");
    let draft_texture = state.leaf_draft.texture.clone();
    let mut picked: Option<&'static str> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);
        // Species texture keeps the plant's material texture and shows what it
        // looks like now.
        let species_selected = leaf_shape::texture_preset_by_id(&draft_texture).is_none();
        ui.vertical(|ui| {
            ui.set_width(54.0);
            if let Some(texture) = state.leaf_texture_thumbs.get(current_species) {
                let response = draw_texture_swatch(ui, texture, species_selected, theme);
                if response
                    .on_hover_text("Keep the texture the plant's leaf material uses now.")
                    .clicked()
                {
                    picked = Some("species");
                }
            }
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new("Species").font(theme::caption()).color(
                    if species_selected {
                        theme.palette.text_primary
                    } else {
                        theme.palette.text_secondary
                    },
                ));
            });
        });
        for preset in TEXTURE_PRESETS {
            let selected = leaf_shape::texture_preset_by_id(&draft_texture)
                .is_some_and(|current| current.id == preset.id);
            ui.vertical(|ui| {
                ui.set_width(54.0);
                if let Some(texture) = state.leaf_texture_thumbs.get(preset.id) {
                    let response = draw_texture_swatch(ui, texture, selected, theme);
                    if response.on_hover_text(preset.hint).clicked() {
                        picked = Some(preset.id);
                    }
                }
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new(preset.label)
                            .font(theme::caption())
                            .color(if selected {
                                theme.palette.text_primary
                            } else {
                                theme.palette.text_secondary
                            }),
                    );
                });
            });
        }
    });
    if let Some(preset) = picked {
        state.set_leaf_texture(preset, true);
    }
    ui.label(
        egui::RichText::new(format!(
            "Material texture: {}",
            leaf_shape::texture_label(
                leaf_shape::preset_id_for_asset(&state.materials.leaf_texture).unwrap_or("species")
            )
        ))
        .font(theme::caption())
        .color(theme.palette.text_muted),
    );
}

/// Name field, readout, Apply and Remove.
fn draw_actions(ui: &mut egui::Ui, state: &mut AppState, theme: &Theme) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Leaf name")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        crate::ui::kit::text_field(
            ui,
            &mut state.leaf_draft.name,
            (ui.available_width() - 4.0).max(120.0),
            "Custom leaf",
        );
    });
    let draft = state.leaf_draft.clone().clamped();
    let triangles = if draft.is_usable() {
        let mut spec = state.params.leaf_spec();
        spec.custom = Some(Arc::new(draft.clone()));
        spec.triangles()
    } else {
        0
    };
    let outline_points = draft.outline_points();
    let area_percent = (draft.area().abs() * 100.0).clamp(0.0, 100.0);
    ui.add_space(2.0);
    ui.label(
        egui::RichText::new(format!(
            "{outline_points} pts   {triangles} tris / leaf   {area_percent:.0}% area"
        ))
        .font(theme::number())
        .color(if draft.is_usable() {
            theme.palette.text_primary
        } else {
            theme.palette.status_warning_text
        }),
    );
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let shape = draft.clone();
        let applied = state.params.custom_leaf.as_ref() == Some(&shape) && shape.is_usable();
        let label = if applied { "Applied" } else { "Apply to species" };
        if crate::ui::kit::button_sized(ui, label, ButtonKind::Primary, 148.0)
            .on_hover_text("Build the leaf mesh from this outline and use it on the current species. Undo reverts it.")
            .clicked()
        {
            state.apply_leaf_draft();
        }
        let has_custom = state.params.custom_leaf.is_some();
        if ui
            .add_enabled(
                has_custom,
                egui::Button::new(
                    egui::RichText::new("Remove custom leaf").font(theme::caption()),
                ),
            )
            .on_hover_text("Go back to the species' built-in leaf shape (undoable).")
            .clicked()
        {
            state.remove_custom_leaf();
        }
    });
    ui.add_space(4.0);
    match &state.params.custom_leaf {
        Some(custom) => {
            ui.label(
                egui::RichText::new(format!(
                    "On this species: “{}” · {}",
                    custom.name,
                    custom.summary()
                ))
                .font(theme::caption())
                .color(theme.palette.status_up_text),
            );
        }
        None => {
            ui.label(
                egui::RichText::new("Not applied: this species uses its built-in leaf shape.")
                    .font(theme::caption())
                    .color(theme.palette.text_muted),
            );
        }
    }
}

/// Save the drawing in the library, load or delete saved shapes.
fn draw_library(ui: &mut egui::Ui, state: &mut AppState, theme: &Theme) {
    theme::section_header(ui, "Shape library");
    ui.horizontal(|ui| {
        if crate::ui::kit::button_sized(ui, "Save to library", ButtonKind::Secondary, 128.0)
            .on_hover_text("Save this outline, name and texture so any species can reuse it.")
            .clicked()
        {
            state.save_leaf_to_library();
        }
        ui.label(
            egui::RichText::new("Reuse a saved outline on any species.")
                .font(theme::caption())
                .color(theme.palette.text_muted),
        );
    });
    let entries: Vec<(String, String)> = state
        .leaf_library
        .iter()
        .map(|shape| (shape.name.clone(), shape.summary()))
        .collect();
    if entries.is_empty() {
        ui.label(
            egui::RichText::new("No saved shapes yet. Save a drawing to reuse it on any species.")
                .font(theme::caption())
                .color(theme.palette.text_muted),
        );
        return;
    }
    let mut load: Option<String> = None;
    let mut delete: Option<String> = None;
    egui::ScrollArea::vertical()
        .id_salt("leaf_library_rows")
        .max_height(98.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for (name, summary) in &entries {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(name)
                                .font(theme::caption_strong())
                                .color(theme.palette.text_primary),
                        );
                        ui.label(
                            egui::RichText::new(summary)
                                .font(theme::caption())
                                .color(theme.palette.text_muted),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Delete").font(theme::caption()),
                                )
                                .small(),
                            )
                            .on_hover_text("Remove this shape from the library.")
                            .clicked()
                        {
                            delete = Some(name.clone());
                        }
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Load").font(theme::caption()),
                                )
                                .small(),
                            )
                            .on_hover_text("Put this shape in the editor drawing.")
                            .clicked()
                        {
                            load = Some(name.clone());
                        }
                    });
                });
            }
        });
    if let Some(name) = load {
        state.load_leaf_from_library(&name);
    }
    if let Some(name) = delete {
        state.delete_leaf_from_library(&name);
    }
}
