//! Layout primitives: split panes, tab bars, tables and property grids.

use super::{
    NavKey, corner, focus_ring, key_activated, lock_arrows, take_initial_focus, take_nav_key, theme,
};
use crate::theme::TypeRole;
use crate::ui::typography::{self, paint_in};
use eframe::egui::{
    self, Align2, CursorIcon, Id, Key, Modifiers, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, pos2, vec2,
};
use std::hash::Hasher;

// ---- screen chrome ---------------------------------------------------------

/// A full-width slim screen header bar: the title and an optional subtitle on
/// the left, caller-drawn actions on the right and one hairline under the
/// bar. `reserve_right` is the width the actions need, so the subtitle
/// truncates before it and never overlaps a button. The Settings screen and
/// the Workbench share this bar.
pub fn screen_header(
    ui: &mut Ui,
    rect: Rect,
    title: &str,
    subtitle: Option<&str>,
    reserve_right: f32,
    actions: impl FnOnce(&mut Ui),
) {
    let t = theme(ui);
    let tb = t.components.toolbar;
    let line = t.core.border.thin.max(0.5);
    ui.painter()
        .rect_filled(rect, 0.0, t.semantic.surface.raised);
    ui.painter().rect_filled(
        Rect::from_min_max(pos2(rect.left(), rect.bottom() - line), rect.max),
        0.0,
        t.semantic.border.subtle,
    );
    let inner = rect.shrink2(vec2(tb.pad, tb.gap));
    let mut bar = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    bar.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = tb.gap;
        actions(ui);
    });
    let title_w = typography::measure(ui.ctx(), title, TypeRole::Heading);
    let title_w = title_w.min((inner.width() - reserve_right - tb.gap).max(0.0));
    let title_rect = Rect::from_min_size(inner.min, vec2(title_w, inner.height()));
    paint_in(
        ui.painter(),
        ui.ctx(),
        title_rect,
        title,
        TypeRole::Heading,
        t.semantic.ink.primary,
        Align2::LEFT_CENTER,
        true,
    );
    if let Some(subtitle) = subtitle {
        let start = inner.left() + title_w + tb.gap * 2.0;
        let end = inner.right() - reserve_right - tb.gap * 2.0;
        if end - start > 24.0 {
            let sub_rect = Rect::from_min_max(pos2(start, inner.top()), pos2(end, inner.bottom()));
            paint_in(
                ui.painter(),
                ui.ctx(),
                sub_rect,
                subtitle,
                TypeRole::Caption,
                t.semantic.ink.muted,
                Align2::LEFT_CENTER,
                true,
            );
        }
    }
}

/// A collapsible section header in the Settings category style: a disclosure
/// arrow (pointing right when closed, down when open), the title and one thin
/// divider line under the bar, with no box around it. The bar only fills on
/// hover or focus. Returns true when clicked or activated with Enter or Space.
pub fn section_header(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    title: &str,
    open: bool,
    heading: bool,
) -> bool {
    let t = theme(ui);
    let tb = t.components.toolbar;
    let d = t.density_scale();
    let role = if heading {
        TypeRole::Heading
    } else {
        TypeRole::BodyStrong
    };
    let height = (role.line_height() + 2.0 * d.pad_y).max(d.section_h);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let id = ui.make_persistent_id(("section_header", id_salt));
    let enabled = ui.is_enabled();
    let mut response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let focused = enabled && response.has_focus();
    if enabled && (response.hovered() || focused) {
        ui.painter()
            .rect_filled(rect, corner(t.core.radius.xs), t.semantic.surface.hover);
    }
    let line = t.core.border.thin.max(0.5);
    ui.painter().rect_filled(
        Rect::from_min_max(pos2(rect.left(), rect.bottom() - line), rect.max),
        0.0,
        t.semantic.border.subtle,
    );
    let arrow_box = d.icon + tb.gap;
    let cx = rect.left() + tb.pad + arrow_box * 0.5;
    let cy = rect.center().y;
    let a = d.icon * 0.55;
    let arrow = if open {
        vec![
            pos2(cx - a, cy - a * 0.5),
            pos2(cx + a, cy - a * 0.5),
            pos2(cx, cy + a * 0.6),
        ]
    } else {
        vec![
            pos2(cx - a * 0.5, cy - a),
            pos2(cx - a * 0.5, cy + a),
            pos2(cx + a * 0.6, cy),
        ]
    };
    ui.painter().add(egui::Shape::convex_polygon(
        arrow,
        t.semantic.ink.secondary,
        Stroke::NONE,
    ));
    let text_x = rect.left() + tb.pad + arrow_box + tb.gap;
    let text_rect = Rect::from_min_max(
        pos2(text_x, rect.top()),
        pos2(rect.right() - tb.pad, rect.bottom()),
    );
    paint_in(
        ui.painter(),
        ui.ctx(),
        text_rect,
        title,
        role,
        t.semantic.ink.primary,
        Align2::LEFT_CENTER,
        true,
    );
    response
        .widget_info(|| WidgetInfo::selected(egui::accesskit::Role::Button, enabled, open, title));
    let mut toggled = false;
    if enabled {
        take_initial_focus(ui, &response);
        if response.clicked() {
            response.request_focus();
        }
        focus_ring(ui, rect, t.core.radius.xs, &response, &t);
        if response.hovered() {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        if response.clicked() || key_activated(ui, &response) {
            toggled = true;
        }
    }
    toggled
}

// ---- split panes -----------------------------------------------------------

/// A split-pane handle. Drag to resize, double-click to reset to `default`,
/// focus with Tab and resize with the arrow keys (Shift moves 5x), Home and
/// End jump to the limits. `value` is updated in place and clamped to
/// `min..=max`. `invert` flips the drag direction for handles whose pane
/// grows towards the start of the axis (the timeline and the right column).
/// Returns true when `value` changed.
#[allow(clippy::too_many_arguments)]
pub fn split_pane(
    ui: &mut Ui,
    rect: Rect,
    vertical: bool,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    default: f32,
    invert: bool,
) -> bool {
    let t = theme(ui);
    let c = &t.components.split;
    let before = *value;
    let response = ui.interact(rect, Id::unique(label), Sense::click_and_drag());
    let active = response.dragged() || response.is_pointer_button_down_on();
    let hovered = response.hovered();
    let focused = response.has_focus();
    let mut delta = 0.0f32;
    if response.dragged() {
        let d = if vertical {
            response.drag_delta().x
        } else {
            response.drag_delta().y
        };
        delta += if invert { -d } else { d };
    }
    if response.double_clicked() {
        *value = default.clamp(min, max);
    }
    if focused {
        lock_arrows(ui, response.id);
        if let Some((nav, shift, _)) = take_nav_key(ui, false, false) {
            let step = if shift { 20.0 } else { 4.0 };
            match nav {
                NavKey::Left if vertical => delta -= step,
                NavKey::Right if vertical => delta += step,
                NavKey::Up if !vertical => delta -= step,
                NavKey::Down if !vertical => delta += step,
                NavKey::Up | NavKey::Left => delta -= step,
                NavKey::Down | NavKey::Right => delta += step,
                NavKey::Home => *value = min,
                NavKey::End => *value = max,
            }
        }
    }
    if delta != 0.0 {
        *value += delta;
    }
    *value = value.clamp(min, max);
    // Paint the handle.
    let color = if active {
        c.handle_active
    } else if hovered || focused {
        c.handle_hover
    } else {
        c.handle
    };
    let line = if vertical {
        Rect::from_center_size(rect.center(), vec2(c.line, rect.height()))
    } else {
        Rect::from_center_size(rect.center(), vec2(rect.width(), c.line))
    };
    ui.painter().rect_filled(line, 0.0, color);
    let grip = if vertical {
        Rect::from_center_size(rect.center(), vec2(3.0, c.grip_long))
    } else {
        Rect::from_center_size(rect.center(), vec2(c.grip_long, 3.0))
    };
    ui.painter().rect_filled(
        grip,
        corner(c.radius),
        if active { c.grip_active } else { c.grip },
    );
    response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Splitter, true, label));
    if vertical || !vertical {
        if focused {
            focus_ring(ui, grip.expand(4.0), c.radius, &response, &t);
        } else if hovered || active {
            response.on_hover_cursor(if vertical {
                CursorIcon::ResizeHorizontal
            } else {
                CursorIcon::ResizeVertical
            });
        }
    }
    (*value - before).abs() > f32::EPSILON
}

// ---- tab bars --------------------------------------------------------------

/// One tab of a tab bar.
#[derive(Clone, Copy, Debug)]
pub struct Tab<'a> {
    /// Text painted on the tab.
    pub text: &'a str,
    /// Accessible name; defaults to `text` when empty.
    pub label: &'a str,
    pub enabled: bool,
}

impl<'a> Tab<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            label: "",
            enabled: true,
        }
    }
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }
    fn accessible(&self) -> &'a str {
        if self.label.is_empty() {
            self.text
        } else {
            self.label
        }
    }
}

/// A tab bar. Click a tab or focus one with Tab and use the arrows to move
/// (selection follows focus), Home/End to jump, Enter/Space to select. With
/// `wrap` the tabs flow onto more rows when the width runs out. Returns the
/// bar's response; `changed()` is true when the selection changed.
pub fn tab_bar(ui: &mut Ui, tabs: &[Tab<'_>], selected: &mut usize, wrap: bool) -> Response {
    let t = theme(ui);
    let c = &t.components.tabs;
    let d = t.density_scale();
    let width = ui.available_width().max(40.0);
    let height = c.height.max(d.tab_h);
    let n = tabs.len().max(1);
    // Measure.
    let widths: Vec<f32> = tabs
        .iter()
        .map(|tab| {
            let font = if tab.enabled {
                TypeRole::BodyStrong.font()
            } else {
                TypeRole::Caption.font()
            };
            let role = if tab.enabled {
                TypeRole::BodyStrong
            } else {
                TypeRole::Caption
            };
            let _ = font;
            (typography::measure(ui.ctx(), tab.accessible(), role) + 2.0 * c.pad_x).max(28.0)
        })
        .collect();
    let mut places: Vec<(f32, f32)> = Vec::with_capacity(n);
    let mut x = 0.0;
    let mut y = 0.0;
    for w in &widths {
        if wrap && x > 0.0 && x + *w > width {
            x = 0.0;
            y += height + 2.0;
        }
        places.push((x, y));
        x += *w + c.gap;
    }
    let total_h = y + height;
    let bar_id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let (strip, _) = ui.allocate_exact_size(vec2(width, total_h), Sense::hover());
    ui.painter().rect_filled(strip, 0.0, c.strip_bg);
    ui.painter().rect_filled(
        Rect::from_min_size(
            pos2(strip.left(), strip.bottom() - 1.0),
            vec2(strip.width(), 1.0),
        ),
        0.0,
        c.strip_border,
    );
    let ids: Vec<Id> = (0..n)
        .map(|_| {
            let id = ui.next_auto_id();
            ui.skip_ahead_auto_ids(1);
            id
        })
        .collect();
    let mut changed = false;
    let mut any_focus = None;
    for (index, tab) in tabs.iter().enumerate() {
        let (px, py) = places[index];
        let cell = Rect::from_min_size(
            pos2(strip.left() + px, strip.top() + py),
            vec2(widths[index], height),
        );
        let enabled = tab.enabled && ui.is_enabled();
        let mut response = ui.interact(
            cell,
            ids[index],
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let is_selected = *selected == index;
        let radius = corner(c.radius);
        if is_selected {
            ui.painter().rect_filled(cell, radius, c.selected_bg);
            let indicator = Rect::from_min_max(
                pos2(cell.left() + 4.0, cell.bottom() - 2.0),
                pos2(cell.right() - 4.0, cell.bottom()),
            );
            ui.painter()
                .rect_filled(indicator, corner(1.0), c.indicator);
        } else if enabled && response.hovered() {
            ui.painter().rect_filled(cell, radius, c.hover_bg);
        }
        let fg = if !enabled {
            c.fg_disabled
        } else if is_selected {
            c.fg_selected
        } else if response.hovered() {
            c.fg_hover
        } else {
            c.fg
        };
        let text_rect = cell.shrink2(vec2(c.pad_x, 0.0));
        paint_in(
            ui.painter(),
            ui.ctx(),
            text_rect,
            tab.text,
            if is_selected {
                TypeRole::BodyStrong
            } else {
                TypeRole::Caption
            },
            fg,
            Align2::CENTER_CENTER,
            true,
        );
        let accessible = tab.accessible();
        response.widget_info(|| {
            WidgetInfo::selected(egui::accesskit::Role::Tab, enabled, is_selected, accessible)
        });
        if enabled {
            if response.has_focus() {
                any_focus = Some(index);
            }
            if response.hovered() {
                response = response.on_hover_cursor(CursorIcon::PointingHand);
            }
            if response.clicked() && !is_selected {
                *selected = index;
                changed = true;
            }
        }
        if response.has_focus() && enabled {
            focus_ring(ui, cell, c.radius, &response, &t);
        }
    }
    if let Some(current) = any_focus {
        lock_arrows(ui, ids[current]);
        if let Some((nav, _, _)) = take_nav_key(ui, true, false) {
            let next = match nav {
                NavKey::Left | NavKey::Up => current.checked_sub(1),
                NavKey::Right | NavKey::Down => Some((current + 1).min(n - 1)),
                NavKey::Home => Some(0),
                NavKey::End => Some(n - 1),
            };
            if let Some(next) = next
                && tabs.get(next).is_some_and(|tab| tab.enabled)
            {
                if *selected != next {
                    *selected = next;
                    changed = true;
                }
                ui.memory_mut(|m| m.request_focus(ids[next]));
            }
        } else if ui.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::Space)
        }) && *selected != current
        {
            *selected = current;
            changed = true;
        }
    }
    let mut bar = ui.interact(strip, bar_id, Sense::hover());
    if changed {
        bar.mark_changed();
    }
    bar
}

// ---- tables ----------------------------------------------------------------

/// One column of a [`table`].
#[derive(Clone, Debug)]
pub struct Column<'a> {
    pub title: &'a str,
    pub width: f32,
    pub min_width: f32,
    /// Numeric columns right-align their cells and set them in Inter with
    /// tabular numerals.
    pub numeric: bool,
    pub sortable: bool,
}

impl<'a> Column<'a> {
    pub fn new(title: &'a str, width: f32) -> Self {
        Self {
            title,
            width,
            min_width: 36.0,
            numeric: false,
            sortable: true,
        }
    }
    pub fn numeric(mut self) -> Self {
        self.numeric = true;
        self
    }
    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }
    pub fn min_width(mut self, min_width: f32) -> Self {
        self.min_width = min_width;
        self
    }
}

/// The live state of a table: sort column and direction, selected row,
/// column widths and vertical scroll offset.
#[derive(Clone, Debug, Default)]
pub struct TableState {
    /// `Some((column, ascending))`.
    pub sort: Option<(usize, bool)>,
    pub selected: Option<usize>,
    pub widths: Vec<f32>,
    pub scroll: f32,
}

/// What happened in a table this frame.
#[derive(Clone, Debug, Default)]
pub struct TableResponse {
    /// A header cell was clicked (its column index).
    pub clicked_header: Option<usize>,
    /// The sort order changed this frame.
    pub sort_changed: bool,
    /// The selected row changed this frame.
    pub selection_changed: bool,
    /// The table's own response.
    pub response: Option<Response>,
}

/// A sortable, resizable, selectable data table. Header clicks sort, column
/// borders drag to resize (double-click resets, arrow keys resize when the
/// handle is focused), rows select on click and move with the arrow keys
/// when the table has focus, numeric columns are right-aligned in Inter with
/// tabular numerals, and rows are striped or rule-separated. The caller
/// sorts `rows` by `state.sort` (the table reports clicks and the toggled
/// order).
#[allow(clippy::too_many_arguments)]
pub fn table(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    columns: &[Column<'_>],
    rows: &[Vec<String>],
    state: &mut TableState,
    striped: bool,
    max_height: f32,
) -> TableResponse {
    let t = theme(ui);
    let c = &t.components.table;
    let d = t.density_scale();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&id_salt, &mut hasher);
    let id = Id::unique(("grove_table", hasher.finish()));
    let mut outcome = TableResponse::default();
    if columns.is_empty() {
        return outcome;
    }
    // Column widths live in the state so callers can persist them.
    if state.widths.len() != columns.len() {
        state.widths = columns.iter().map(|col| col.width).collect();
    }
    for (index, col) in columns.iter().enumerate() {
        state.widths[index] = state.widths[index].clamp(col.min_width, 640.0);
    }
    let total_w: f32 =
        state.widths.iter().sum::<f32>() + (columns.len() as f32 - 1.0) * c.resize_hit.max(2.0);
    let avail = ui.available_width();
    let table_w = total_w.max(avail).max(120.0);
    let header_h = c.header_h.max(d.table_row_h);
    let row_h = c.row_h.max(d.table_row_h);
    let rows_h = rows.len() as f32 * row_h;
    let body_h = rows_h.min(max_height.max(row_h)).max(if rows.is_empty() {
        row_h
    } else {
        row_h.min(rows_h)
    });
    let (outer, _) = ui.allocate_exact_size(vec2(table_w, header_h + body_h), Sense::hover());
    // Background.
    ui.painter()
        .rect_filled(outer, corner(t.core.radius.sm), c.bg);
    let header = Rect::from_min_size(outer.min, vec2(table_w, header_h));
    ui.painter()
        .rect_filled(header, corner(t.core.radius.sm), c.header_bg);
    // Columns x positions.
    let mut xs: Vec<f32> = Vec::with_capacity(columns.len());
    let mut x = outer.left();
    for w in &state.widths {
        xs.push(x);
        x += *w + c.resize_hit.max(2.0);
    }
    // Header cells.
    for (index, col) in columns.iter().enumerate() {
        let cell = Rect::from_min_max(
            pos2(xs[index], header.top()),
            pos2(xs[index] + state.widths[index], header.bottom()),
        );
        let sortable = col.sortable && ui.is_enabled();
        let cell_id = id.with(("head", index));
        let mut response = ui.interact(
            cell,
            cell_id,
            if sortable {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let sorted = state.sort.map(|(col, _)| col) == Some(index);
        // The resize handle sits on the right edge of the cell.
        let handle_rect = Rect::from_center_size(
            pos2(cell.right() + c.resize_hit.max(2.0) * 0.5, cell.center().y),
            vec2(c.resize_hit.max(4.0), cell.height()),
        );
        let handle_id = id.with(("resize", index));
        let handle_resp = ui.interact(handle_rect, handle_id, Sense::click_and_drag());
        let mut width_changed = false;
        if handle_resp.dragged() {
            state.widths[index] =
                (state.widths[index] + handle_resp.drag_delta().x).clamp(col.min_width, 640.0);
            width_changed = true;
        }
        if handle_resp.double_clicked() {
            state.widths[index] = col.width.clamp(col.min_width, 640.0);
            width_changed = true;
        }
        if handle_resp.has_focus() {
            lock_arrows(ui, handle_resp.id);
            if let Some((nav, shift, _)) = take_nav_key(ui, true, false) {
                let step = if shift { 20.0 } else { 6.0 };
                match nav {
                    NavKey::Left => {
                        state.widths[index] =
                            (state.widths[index] - step).clamp(col.min_width, 640.0);
                        width_changed = true;
                    }
                    NavKey::Right => {
                        state.widths[index] =
                            (state.widths[index] + step).clamp(col.min_width, 640.0);
                        width_changed = true;
                    }
                    NavKey::Home => {
                        state.widths[index] = col.min_width;
                        width_changed = true;
                    }
                    NavKey::End => {
                        state.widths[index] = col.width.clamp(col.min_width, 640.0);
                        width_changed = true;
                    }
                    _ => {}
                }
            }
        }
        let fg = if sorted {
            c.header_fg_sorted
        } else {
            c.header_fg
        };
        let arrow_w = if sorted { 12.0 } else { 0.0 };
        let text_rect = Rect::from_min_max(
            pos2(cell.left() + c.cell_pad_x, cell.top()),
            pos2(cell.right() - c.cell_pad_x - arrow_w, cell.bottom()),
        );
        let role = if col.numeric {
            TypeRole::DataStrong
        } else {
            TypeRole::BodyStrong
        };
        let align = if col.numeric {
            Align2::RIGHT_CENTER
        } else {
            Align2::LEFT_CENTER
        };
        paint_in(
            ui.painter(),
            ui.ctx(),
            text_rect,
            col.title,
            role,
            fg,
            align,
            true,
        );
        if sorted {
            let ascending = state.sort.map(|(_, a)| a).unwrap_or(true);
            let cx = cell.right() - c.cell_pad_x - 5.0;
            let cy = cell.center().y;
            let tri = if ascending {
                vec![
                    pos2(cx - 4.0, cy + 2.5),
                    pos2(cx + 4.0, cy + 2.5),
                    pos2(cx, cy - 2.5),
                ]
            } else {
                vec![
                    pos2(cx - 4.0, cy - 2.5),
                    pos2(cx + 4.0, cy - 2.5),
                    pos2(cx, cy + 2.5),
                ]
            };
            ui.painter().add(egui::Shape::convex_polygon(
                tri,
                c.header_fg_sorted,
                Stroke::NONE,
            ));
        }
        response.widget_info(|| {
            WidgetInfo::labeled(egui::accesskit::Role::ColumnHeader, sortable, col.title)
        });
        if sortable {
            if response.clicked() {
                outcome.clicked_header = Some(index);
                state.sort = match state.sort {
                    Some((col, true)) if col == index => Some((index, false)),
                    _ => Some((index, true)),
                };
                outcome.sort_changed = true;
                response.mark_changed();
            }
            if response.has_focus() {
                focus_ring(ui, cell.shrink(1.0), t.core.radius.sm, &response, &t);
            }
        }
        // Paint the resize handle when hovered, focused or dragged.
        let grip_color = if handle_resp.dragged() || handle_resp.has_focus() {
            c.resize_handle_hover
        } else if handle_resp.hovered() {
            c.resize_handle_hover
        } else {
            c.resize_handle
        };
        if index + 1 < columns.len()
            || handle_resp.hovered()
            || handle_resp.dragged()
            || handle_resp.has_focus()
        {
            let gl = if handle_resp.hovered() || handle_resp.dragged() || handle_resp.has_focus() {
                cell.height() - 6.0
            } else {
                10.0
            };
            let grip = Rect::from_center_size(
                pos2(cell.right() + c.resize_hit.max(2.0) * 0.5, cell.center().y),
                vec2(1.0, gl),
            );
            ui.painter().rect_filled(grip, 0.0, grip_color);
        }
        handle_resp.widget_info(|| {
            WidgetInfo::labeled(egui::accesskit::Role::Splitter, true, "Resize column")
        });
        if handle_resp.hovered() || handle_resp.dragged() {
            handle_resp.on_hover_cursor(CursorIcon::ResizeHorizontal);
        }
        let _ = width_changed;
    }
    // Body: rule under the header, then scrollable rows.
    let body = Rect::from_min_max(pos2(outer.left(), header.bottom()), outer.right_bottom());
    ui.painter().rect_filled(
        Rect::from_min_size(body.min, vec2(table_w, 1.0)),
        0.0,
        c.rule_strong,
    );
    // Register the body as a focusable list for arrow-key row selection.
    let body_id = id.with("body");
    let mut body_resp = ui.interact(body, body_id, Sense::click());
    body_resp.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::RowGroup, true, "Rows"));
    if ui.is_enabled() && body_resp.has_focus() && !rows.is_empty() {
        lock_arrows(ui, body_id);
        if let Some((nav, _, _)) = take_nav_key(ui, false, false) {
            let current = state.selected;
            let next = match nav {
                NavKey::Down => Some(current.map(|i| (i + 1).min(rows.len() - 1)).unwrap_or(0)),
                NavKey::Up => Some(current.map(|i| i.saturating_sub(1)).unwrap_or(0)),
                NavKey::Home => Some(0),
                NavKey::End => Some(rows.len() - 1),
                _ => None,
            };
            if let Some(next) = next
                && state.selected != Some(next)
            {
                state.selected = Some(next);
                outcome.selection_changed = true;
                body_resp.mark_changed();
            }
        }
    }
    if body_resp.has_focus() {
        focus_ring(ui, body, t.core.radius.sm, &body_resp, &t);
    }
    outcome.response = Some(body_resp.clone());
    // Scroll area for the rows.
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body.shrink2(vec2(0.0, 1.0)))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    // Keep the row viewport inside the caller's clip: when the table sits in
    // a scrolling pane, rows must not draw over what is above the pane.
    let body_clip = body.intersect(ui.clip_rect());
    child.set_clip_rect(if body_clip.is_positive() {
        body_clip
    } else {
        Rect::NOTHING
    });
    egui::ScrollArea::vertical()
        .id_salt(id.with("scroll"))
        .max_height(body.height() - 1.0)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
        .show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.set_width(table_w);
            if rows.is_empty() {
                let (rect, _) = ui.allocate_exact_size(vec2(table_w, row_h), Sense::hover());
                paint_in(
                    ui.painter(),
                    ui.ctx(),
                    rect.shrink2(vec2(c.cell_pad_x, 0.0)),
                    "No rows",
                    TypeRole::Caption,
                    t.semantic.ink.muted,
                    Align2::CENTER_CENTER,
                    true,
                );
                return;
            }
            let pointer_in_body = ui.rect_contains_pointer(body);
            for (row_index, row) in rows.iter().enumerate() {
                let (rect, _) = ui.allocate_exact_size(vec2(table_w, row_h), Sense::hover());
                let row_id = id.with(("row", row_index));
                let mut row_resp = ui.interact(rect, row_id, Sense::click());
                let selected = state.selected == Some(row_index);
                let hovered = row_resp.hovered() && pointer_in_body;
                let bg = if selected {
                    c.row_selected_bg
                } else if hovered {
                    c.row_hover_bg
                } else if striped && row_index % 2 == 1 {
                    c.row_alt_bg
                } else {
                    c.row_bg
                };
                ui.painter().rect_filled(rect, 0.0, bg);
                if !striped {
                    ui.painter().rect_filled(
                        Rect::from_min_size(
                            pos2(rect.left(), rect.bottom() - 1.0),
                            vec2(rect.width(), 1.0),
                        ),
                        0.0,
                        c.rule,
                    );
                }
                for (col_index, col) in columns.iter().enumerate() {
                    if col_index >= row.len() {
                        break;
                    }
                    let cell = Rect::from_min_max(
                        pos2(xs[col_index], rect.top()),
                        pos2(xs[col_index] + state.widths[col_index], rect.bottom()),
                    );
                    let text_rect = cell.shrink2(vec2(c.cell_pad_x, 0.0));
                    let fg = if selected {
                        c.row_selected_fg
                    } else {
                        c.row_fg
                    };
                    let role = if col.numeric {
                        TypeRole::Data
                    } else {
                        TypeRole::Body
                    };
                    let align = if col.numeric {
                        Align2::RIGHT_CENTER
                    } else {
                        Align2::LEFT_CENTER
                    };
                    paint_in(
                        ui.painter(),
                        ui.ctx(),
                        text_rect,
                        &row[col_index],
                        role,
                        fg,
                        align,
                        true,
                    );
                }
                let row_label = row.first().cloned().unwrap_or_default();
                row_resp.widget_info(|| {
                    WidgetInfo::selected(
                        egui::accesskit::Role::Row,
                        true,
                        selected,
                        row_label.clone(),
                    )
                });
                if row_resp.clicked() && state.selected != Some(row_index) {
                    state.selected = Some(row_index);
                    outcome.selection_changed = true;
                    row_resp.request_focus();
                    row_resp.mark_changed();
                }
                if row_resp.hovered() {
                    row_resp.on_hover_cursor(CursorIcon::PointingHand);
                }
            }
        });
    outcome
}

// ---- selectable labels -----------------------------------------------------

fn selectable_at(ui: &mut Ui, selected: bool, text: &str) -> Response {
    let t = theme(ui);
    let c = &t.components.button;
    let d = t.density_scale();
    let enabled = ui.is_enabled();
    // The selected state paints in BodyStrong, which is wider: measure both so
    // the label never truncates when it is selected.
    let body = typography::measure(ui.ctx(), text, TypeRole::Body);
    let strong = typography::measure(ui.ctx(), text, TypeRole::BodyStrong);
    let w = (body.max(strong) + 2.0 * c.pad_x).max(24.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, d.control_h), Sense::hover());
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let mut response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hovered = enabled && response.hovered();
    let radius = corner(c.radius);
    if selected {
        ui.painter().rect_filled(rect, radius, c.selected_bg);
        ui.painter().rect_stroke(
            rect,
            radius,
            Stroke::new(t.core.border.thin, c.selected_border),
            StrokeKind::Inside,
        );
    } else if hovered {
        ui.painter().rect_filled(rect, radius, c.subtle.hover);
    }
    let fg = if !enabled {
        c.disabled_fg
    } else if selected {
        c.selected_fg
    } else {
        c.subtle.fg
    };
    paint_in(
        ui.painter(),
        ui.ctx(),
        rect.shrink2(vec2(c.pad_x, 0.0)),
        text,
        if selected {
            TypeRole::BodyStrong
        } else {
            TypeRole::Body
        },
        fg,
        Align2::CENTER_CENTER,
        true,
    );
    response.widget_info(|| {
        WidgetInfo::selected(egui::accesskit::Role::Button, enabled, selected, text)
    });
    if enabled {
        take_initial_focus(ui, &response);
        if response.clicked() {
            response.request_focus();
        }
        focus_ring(ui, rect, c.radius, &response, &t);
        if response.hovered() {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        if key_activated(ui, &response) {
            response.mark_changed();
        }
    }
    response
}

/// A selectable label (like egui's `selectable_label`): a button-like row
/// that shows the selected state. Click, Enter or Space marks it clicked.
pub fn selectable_label(ui: &mut Ui, selected: bool, text: impl AsRef<str>) -> Response {
    selectable_at(ui, selected, text.as_ref())
}

/// A selectable value: picks `value` into `current` when clicked. The
/// returned response reports `changed()` only when the value changed.
pub fn selectable_value<T: PartialEq>(
    ui: &mut Ui,
    current: &mut T,
    value: T,
    text: impl AsRef<str>,
) -> Response {
    let selected = *current == value;
    let mut response = selectable_at(ui, selected, text.as_ref());
    if !selected && (response.clicked() || key_activated(ui, &response)) {
        *current = value;
        response.mark_changed();
    }
    response
}

// ---- property grids --------------------------------------------------------

/// A labelled property row: the label takes `label_col` pixels and truncates
/// with an ellipsis; the control fills the rest of the row on the same
/// centre line. The label is a real label node so screen readers and tests
/// can find the row by name.
pub fn property_row<R>(
    ui: &mut Ui,
    label: &str,
    label_col: f32,
    row_h: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let t = theme(ui);
    let p = &t.components.property;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = p.gutter;
        ui.allocate_ui_with_layout(
            vec2(label_col, row_h),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_size(vec2(label_col, row_h));
                ui.set_max_width(label_col);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(label)
                            .font(TypeRole::Caption.font())
                            .color(p.label_fg),
                    )
                    .truncate(),
                )
                .on_hover_text(label);
            },
        );
        ui.allocate_ui_with_layout(
            vec2(ui.available_width().max(1.0), row_h),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_height(row_h);
                add(ui)
            },
        )
        .inner
    })
    .inner
}

/// The default label column width for a property grid at the active density.
pub fn property_label_col(ui: &Ui) -> f32 {
    theme(ui).components.property.label_col
}

/// A section title inside a panel: a strong caption and a hairline rule.
pub fn section_title(ui: &mut Ui, title: &str) {
    let t = theme(ui);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.add(
            egui::Label::new(
                egui::RichText::new(title)
                    .font(TypeRole::BodyStrong.font())
                    .color(t.semantic.ink.primary),
            )
            .truncate(),
        );
    });
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(
        egui::Rect::from_min_max(
            pos2(line.left() + 8.0, line.top()),
            pos2(line.right() - 8.0, line.bottom()),
        ),
        0.0,
        t.semantic.border.subtle,
    );
    ui.add_space(3.0);
}
