//! Form and toolbar controls: buttons, toggles, text and number inputs, the
//! slider with its value box, checkboxes, radios, switches, segmented
//! controls, selects, comboboxes, colour and gradient fields and badges.

use super::{
    NavKey, corner, focus_ring, key_activated, lock_arrows, take_initial_focus, take_nav_key, theme,
};
use crate::theme::TypeRole;
use crate::ui::tokens as tk;
use crate::ui::typography::{self, paint_in};
use eframe::egui::accesskit::{Action, ActionData};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Id, Key, Modifiers, Rect, Response, Sense, Stroke,
    StrokeKind, Ui, Widget, WidgetInfo, pos2, vec2,
};
use std::ops::RangeInclusive;

// ---- buttons ---------------------------------------------------------------

/// The button kinds. Every kind has default, hover, active, focus and
/// disabled states from the button component tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Subtle,
    Ghost,
    Danger,
}

impl ButtonKind {
    fn variant<'a>(self, b: &'a tk::ButtonTokens) -> &'a tk::ButtonVariant {
        match self {
            ButtonKind::Primary => &b.primary,
            ButtonKind::Secondary => &b.secondary,
            ButtonKind::Subtle => &b.subtle,
            ButtonKind::Ghost => &b.ghost,
            ButtonKind::Danger => &b.danger,
        }
    }
}

/// A text button that sizes to its label.
pub fn button(ui: &mut Ui, text: &str, kind: ButtonKind) -> Response {
    let enabled = ui.is_enabled();
    button_with(ui, text, kind, None, enabled, "")
}

/// Natural width of a text button at the active density, so hand-placed top
/// bar buttons use the same size as the kit buttons beside them.
pub fn button_width(ui: &Ui, text: &str) -> f32 {
    let t = theme(ui);
    button_width_for(ui, text, &t.components.button)
}

fn button_width_for(ui: &Ui, text: &str, c: &tk::ButtonTokens) -> f32 {
    let natural = typography::measure(ui.ctx(), text, TypeRole::BodyStrong) + 2.0 * c.pad_x;
    (natural + 6.0).max(40.0)
}

/// A text button with a fixed width.
pub fn button_sized(ui: &mut Ui, text: &str, kind: ButtonKind, width: f32) -> Response {
    let enabled = ui.is_enabled();
    button_with(ui, text, kind, Some(width), enabled, "")
}

/// A text button with an explicit enabled state and hover reason.
pub fn button_with(
    ui: &mut Ui,
    text: &str,
    kind: ButtonKind,
    width: Option<f32>,
    enabled: bool,
    reason: &str,
) -> Response {
    let t = theme(ui);
    let c = &t.components.button;
    let v = kind.variant(c);
    let enabled = enabled && ui.is_enabled();
    let natural = button_width_for(ui, text, c);
    let w = width.map(|w| w.max(24.0)).unwrap_or(natural);
    let (rect, _) = ui.allocate_exact_size(vec2(w, c.height), Sense::hover());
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
    let down = enabled && response.is_pointer_button_down_on();
    let (bg, fg, border) = if !enabled {
        (c.disabled_bg, c.disabled_fg, c.disabled_border)
    } else if down {
        (v.active, v.fg, v.border_hover)
    } else if hovered {
        (v.hover, v.fg, v.border_hover)
    } else {
        (v.bg, v.fg, v.border)
    };
    ui.painter().rect_filled(rect, corner(c.radius), bg);
    if border != Color32::TRANSPARENT {
        ui.painter().rect_stroke(
            rect,
            corner(c.radius),
            Stroke::new(t.core.border.thin, border),
            StrokeKind::Inside,
        );
    }
    let inner = Rect::from_min_max(
        pos2(rect.left() + c.pad_x.min(w * 0.25), rect.top()),
        pos2(rect.right() - c.pad_x.min(w * 0.25), rect.bottom()),
    );
    paint_in(
        ui.painter(),
        ui.ctx(),
        inner,
        text,
        TypeRole::BodyStrong,
        fg,
        Align2::CENTER_CENTER,
        true,
    );
    response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Button, enabled, text));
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
    if !enabled && !reason.is_empty() {
        return response.on_hover_text(reason);
    }
    response
}

/// A text button at a fixed rectangle, for hand-placed chrome such as the
/// menu bar triggers. `selected` shows the active look (pressed or open).
pub fn button_at(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    text: &str,
    kind: ButtonKind,
    enabled: bool,
    selected: bool,
) -> Response {
    let t = theme(ui);
    let c = &t.components.button;
    let v = kind.variant(c);
    let enabled = enabled && ui.is_enabled();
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
    let down = enabled && response.is_pointer_button_down_on();
    let (bg, fg, border) = if !enabled {
        (c.disabled_bg, c.disabled_fg, c.disabled_border)
    } else if down {
        (v.active, v.fg, v.border_hover)
    } else if selected {
        (c.selected_bg, c.selected_fg, c.selected_border)
    } else if hovered {
        (v.hover, v.fg, v.border_hover)
    } else {
        (v.bg, v.fg, v.border)
    };
    ui.painter().rect_filled(rect, corner(c.radius), bg);
    if border != Color32::TRANSPARENT {
        ui.painter().rect_stroke(
            rect,
            corner(c.radius),
            Stroke::new(t.core.border.thin, border),
            StrokeKind::Inside,
        );
    }
    let inner = Rect::from_min_max(
        pos2(rect.left() + c.pad_x.min(rect.width() * 0.25), rect.top()),
        pos2(
            rect.right() - c.pad_x.min(rect.width() * 0.25),
            rect.bottom(),
        ),
    );
    paint_in(
        ui.painter(),
        ui.ctx(),
        inner,
        text,
        TypeRole::BodyStrong,
        fg,
        Align2::CENTER_CENTER,
        true,
    );
    response.widget_info(|| {
        WidgetInfo::selected(egui::accesskit::Role::Button, enabled, selected, text)
    });
    if enabled {
        take_initial_focus(ui, &response);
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

/// A painted toggle button at a fixed rectangle (toolbar and transport use).
/// `draw_icon` paints the icon inside the icon box; `label` is empty for
/// icon-only buttons.
pub fn toggle_at(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    label: &str,
    on: bool,
    enabled: bool,
    draw_icon: impl FnOnce(&egui::Painter, Rect, Color32),
) -> Response {
    let t = theme(ui);
    let c = &t.components.toggle;
    let enabled = enabled && ui.is_enabled();
    let mut response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let (bg, border, fg) = if !enabled {
        (
            Color32::TRANSPARENT,
            t.semantic.border.subtle,
            c.disabled_fg,
        )
    } else if on {
        (c.on_bg, c.on_border, c.on_fg)
    } else if response.hovered() || response.is_pointer_button_down_on() {
        (c.hover_bg, c.hover_border, c.off_fg)
    } else {
        (c.off_bg, c.off_border, c.off_fg)
    };
    let r = corner(c.radius);
    ui.painter().rect_filled(rect, r, bg);
    ui.painter().rect_stroke(
        rect,
        r,
        Stroke::new(t.core.border.thin, border),
        StrokeKind::Inside,
    );
    let icon_rect = if label.is_empty() {
        Rect::from_center_size(rect.center(), vec2(c.icon, c.icon))
    } else {
        Rect::from_center_size(
            pos2(rect.left() + c.pad_x + c.icon * 0.5, rect.center().y),
            vec2(c.icon, c.icon),
        )
    };
    draw_icon(ui.painter(), icon_rect, fg);
    if !label.is_empty() {
        let text_rect = Rect::from_min_max(
            pos2(icon_rect.right() + c.gap, rect.top()),
            pos2(rect.right() - c.pad_x, rect.bottom()),
        );
        paint_in(
            ui.painter(),
            ui.ctx(),
            text_rect,
            label,
            TypeRole::BodyStrong,
            fg,
            Align2::LEFT_CENTER,
            true,
        );
    }
    let accessible = if label.is_empty() { "Button" } else { label };
    response.widget_info(|| {
        WidgetInfo::selected(egui::accesskit::Role::Button, enabled, on, accessible)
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

// ---- text input ------------------------------------------------------------

/// Options for [`text_input`].
#[derive(Clone, Debug)]
pub struct TextInputOptions<'a> {
    pub width: f32,
    pub hint: &'a str,
    pub label: &'a str,
    pub error: bool,
    pub enabled: bool,
    pub code: bool,
    /// Show a leading-ellipsis summary of the value while the field is not
    /// being edited (for long paths), then the editable text while it has
    /// focus. Keeps the shown text inside the field instead of cutting a
    /// glyph at the frame edge.
    pub idle_ellipsis: bool,
}

impl<'a> TextInputOptions<'a> {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            hint: "",
            label: "",
            error: false,
            enabled: true,
            code: false,
            idle_ellipsis: false,
        }
    }
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }
    pub fn label(mut self, label: &'a str) -> Self {
        self.label = label;
        self
    }
    pub fn error(mut self, error: bool) -> Self {
        self.error = error;
        self
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    pub fn code(mut self, code: bool) -> Self {
        self.code = code;
        self
    }
    pub fn idle_ellipsis(mut self, on: bool) -> Self {
        self.idle_ellipsis = on;
        self
    }
}

/// A single-line text input with token-drawn frame, hover, focus, error and
/// disabled states. Returns the inner `TextEdit` response.
pub fn text_input(
    ui: &mut Ui,
    id: Id,
    value: &mut String,
    options: TextInputOptions<'_>,
) -> Response {
    let t = theme(ui);
    let c = &t.components.input;
    let enabled = options.enabled && ui.is_enabled();
    let width = options.width.max(24.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, c.height), Sense::hover());
    let hovered = ui.rect_contains_pointer(rect);
    // The frame is painted first so the text sits on top of it.
    let (bg, border) = if !enabled {
        (c.bg_disabled, c.border_disabled)
    } else if options.error {
        (c.bg_error, c.border_error)
    } else if hovered {
        (c.bg_hover, c.border_hover)
    } else {
        (c.bg, c.border)
    };
    ui.painter().rect_filled(rect, corner(c.radius), bg);
    ui.painter().rect_stroke(
        rect,
        corner(c.radius),
        Stroke::new(t.core.border.thin, border),
        StrokeKind::Inside,
    );
    let inner = Rect::from_min_max(
        pos2(rect.left() + c.pad_x, rect.top() + 1.0),
        pos2(rect.right() - c.pad_x, rect.bottom() - 1.0),
    );
    let base_font = if options.code {
        TypeRole::Code.font()
    } else {
        TypeRole::Body.font()
    };
    // Whole-pixel font size, so the editable text is as crisp as the rest of
    // the interface at 125% and 150% scaling.
    let font = typography::snap_font(ui.ctx().pixels_per_point(), base_font);
    let fg = if enabled { c.fg } else { c.fg_disabled };
    let selection = c.selection;
    let focus_color = c.border_focus;
    let hint = options.hint;
    // Idle summary for long paths: while the field has no focus, draw the
    // value with a leading ellipsis fitted to the field and keep a click
    // target that focuses the real editor. The editable TextEdit is added
    // only on the frame after focus is requested, so both never share the
    // same frame.
    if options.idle_ellipsis && enabled && !ui.memory(|m| m.has_focus(id)) {
        let role = if options.code {
            TypeRole::Code
        } else {
            TypeRole::Body
        };
        let (shown, colour) = if value.is_empty() {
            (hint.to_owned(), c.placeholder)
        } else {
            (
                typography::truncate_start_to_width(ui.ctx(), value, role, inner.width()),
                fg,
            )
        };
        let painter = ui.painter().with_clip_rect(inner);
        let snapped = typography::snap_font(ui.ctx().pixels_per_point(), role.font());
        painter.text(
            inner.left_center(),
            Align2::LEFT_CENTER,
            shown.as_str(),
            snapped,
            colour,
        );
        let mut response = ui.interact(rect, id, Sense::click());
        if response.clicked() {
            ui.memory_mut(|m| m.request_focus(id));
        }
        if response.hovered() {
            response = response.on_hover_cursor(CursorIcon::Text);
        }
        if !options.label.is_empty() {
            let label = options.label.to_owned();
            ui.ctx()
                .accesskit_node_builder(response.id, |builder| builder.set_label(label));
        }
        return response;
    }
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.style_mut().visuals.selection.bg_fill = selection;
    child.style_mut().visuals.selection.stroke = Stroke::new(1.0, focus_color);
    child.style_mut().visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    child.style_mut().visuals.widgets.hovered.bg_stroke = Stroke::NONE;
    child.style_mut().visuals.widgets.active.bg_stroke = Stroke::NONE;
    let mut edit = egui::TextEdit::singleline(value)
        .id(id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::symmetric(0, 3))
        .font(font.clone())
        .text_color(fg)
        .hint_text(
            egui::RichText::new(hint)
                .font(font.clone())
                .color(c.placeholder),
        )
        .desired_width(inner.width());
    if !options.label.is_empty() {
        edit = edit.hint_text(egui::RichText::new(hint).font(font).color(c.placeholder));
    }
    let response = child.add_enabled(enabled, edit);
    if !options.label.is_empty() {
        let label = options.label.to_owned();
        ui.ctx()
            .accesskit_node_builder(response.id, |builder| builder.set_label(label));
    }
    if enabled && response.has_focus() {
        // Focus border and the outer ring.
        ui.painter().rect_stroke(
            rect,
            corner(c.radius),
            Stroke::new(t.core.border.thin + 1.0, c.border_focus),
            StrokeKind::Inside,
        );
        focus_ring(ui, rect, c.radius, &response, &t);
    }
    take_initial_focus(ui, &response);
    response
}

/// A text field with a hint and a fixed width.
pub fn text_field(ui: &mut Ui, value: &mut String, width: f32, hint: &str) -> Response {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    text_input(ui, id, value, TextInputOptions::new(width).hint(hint))
}

/// A text input that picks its own id, for panels and lists of fields.
pub fn text_field_with(ui: &mut Ui, value: &mut String, options: TextInputOptions<'_>) -> Response {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    text_input(ui, id, value, options)
}

// ---- numeric input ---------------------------------------------------------

#[derive(Clone, Default)]
struct NumberEdit {
    buffer: String,
}

/// A numeric input with a token-drawn frame and stepper, drag-to-scrub and
/// click-to-type editing. Replaces `egui::DragValue` with the same builder
/// methods (`speed`, `range`, `prefix`, `suffix`, `fixed_decimals`,
/// `max_decimals`).
pub struct Number<'a, T: egui::emath::Numeric + PartialOrd + Copy> {
    value: &'a mut T,
    speed: f64,
    range: Option<(f64, f64)>,
    prefix: String,
    suffix: String,
    fixed_decimals: Option<usize>,
    max_decimals: Option<usize>,
    width: Option<f32>,
    enabled: bool,
    label: Option<String>,
}

impl<'a, T: egui::emath::Numeric + PartialOrd + Copy> Number<'a, T> {
    pub fn new(value: &'a mut T) -> Self {
        Self {
            value,
            speed: 1.0,
            range: None,
            prefix: String::new(),
            suffix: String::new(),
            fixed_decimals: None,
            max_decimals: None,
            width: None,
            enabled: true,
            label: None,
        }
    }
    pub fn speed(mut self, speed: impl Into<f64>) -> Self {
        self.speed = speed.into();
        self
    }
    pub fn range(mut self, range: RangeInclusive<T>) -> Self {
        self.range = Some((range.start().to_f64(), range.end().to_f64()));
        self
    }
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = prefix.into();
        self
    }
    pub fn suffix(mut self, suffix: impl Into<String>) -> Self {
        self.suffix = suffix.into();
        self
    }
    pub fn fixed_decimals(mut self, decimals: usize) -> Self {
        self.fixed_decimals = Some(decimals);
        self
    }
    pub fn max_decimals(mut self, decimals: usize) -> Self {
        self.max_decimals = Some(decimals);
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl<T: egui::emath::Numeric + PartialOrd + Copy> Widget for Number<'_, T> {
    fn ui(self, ui: &mut Ui) -> Response {
        number_ui(ui, self)
    }
}

fn trim_zeros(text: String) -> String {
    if text.contains('.') {
        let trimmed = text.trim_end_matches('0').trim_end_matches('.');
        trimmed.to_owned()
    } else {
        text
    }
}

fn format_number(
    value: f64,
    integral: bool,
    fixed: Option<usize>,
    max: Option<usize>,
    prefix: &str,
    suffix: &str,
) -> String {
    let body = if integral {
        format!("{}", value.round() as i64)
    } else if let Some(n) = fixed {
        format!("{value:.n$}")
    } else if let Some(n) = max {
        trim_zeros(format!("{value:.n$}"))
    } else {
        trim_zeros(format!("{value:.2}"))
    };
    format!("{prefix}{body}{suffix}")
}

fn number_ui<T: egui::emath::Numeric + PartialOrd + Copy>(
    ui: &mut Ui,
    number: Number<'_, T>,
) -> Response {
    let Number {
        value,
        speed,
        range,
        prefix,
        suffix,
        fixed_decimals,
        max_decimals,
        width,
        enabled: option_enabled,
        label,
    } = number;
    let t = theme(ui);
    let c = &t.components.input;
    let d = t.density_scale();
    let enabled = option_enabled && ui.is_enabled();
    let integral = T::INTEGRAL;
    let step = if integral {
        speed.max(1.0).round()
    } else {
        speed.max(1e-9)
    };
    let lo = range.map(|r| r.0).unwrap_or(f64::NEG_INFINITY);
    let hi = range.map(|r| r.1).unwrap_or(f64::INFINITY);
    let clamp = |x: f64| -> f64 {
        let mut x = x.clamp(lo.min(f64::MAX / 2.0).max(-1e18), hi.min(1e18));
        if integral {
            x = x.round();
        } else if let Some(n) = fixed_decimals {
            x = egui::emath::round_to_decimals(x, n);
        }
        x
    };
    let old = value.to_f64();
    let mut v = clamp(old);
    let shown = format_number(v, integral, fixed_decimals, max_decimals, &prefix, &suffix);
    let natural =
        typography::measure(ui.ctx(), &shown, TypeRole::Data) + 2.0 * c.pad_x + c.stepper_w + 4.0;
    let avail = ui.available_width();
    let w = width
        .unwrap_or_else(|| {
            if avail.is_finite() && avail < natural {
                avail
            } else {
                natural
            }
        })
        .max(28.0);
    let h = d.control_h.max(18.0);
    let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let mut response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        },
    );
    // AccessKit actions: SetValue, Increment and Decrement.
    ui.input(|input| {
        for request in input.accesskit_action_requests(id, Action::SetValue) {
            if let Some(ActionData::NumericValue(new_value)) = request.data {
                v = new_value;
            }
        }
        let inc = input.num_accesskit_action_requests(id, Action::Increment);
        let dec = input.num_accesskit_action_requests(id, Action::Decrement);
        v += (inc as f64 - dec as f64) * step;
    });

    // Editing state.
    let edit_id = id.with("edit");
    let mut editing = ui.data(|data| data.get_temp::<NumberEdit>(id));
    let mut started_edit = false;
    let mut committed = false;

    // Keyboard on the field itself (not while typing).
    if enabled && response.has_focus() && editing.is_none() {
        lock_arrows(ui, id);
        let (delta, start, home, end) = ui.input_mut(|i| {
            let mut delta = 0.0;
            if i.consume_key(Modifiers::SHIFT, Key::ArrowUp) {
                delta += 10.0;
            } else if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                delta += 1.0;
            }
            if i.consume_key(Modifiers::SHIFT, Key::ArrowDown) {
                delta -= 10.0;
            } else if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                delta -= 1.0;
            }
            if i.consume_key(Modifiers::NONE, Key::PageUp) {
                delta += 10.0;
            }
            if i.consume_key(Modifiers::NONE, Key::PageDown) {
                delta -= 10.0;
            }
            let start = i.consume_key(Modifiers::NONE, Key::Enter)
                || i.consume_key(Modifiers::NONE, Key::F2);
            let home = i.consume_key(Modifiers::NONE, Key::Home);
            let end = i.consume_key(Modifiers::NONE, Key::End);
            (delta, start, home, end)
        });
        if delta != 0.0 {
            v += delta * step;
        }
        if home && range.is_some() {
            v = lo;
        }
        if end && range.is_some() {
            v = hi;
        }
        if start {
            started_edit = true;
        }
    }

    // Pointer: stepper buttons, dragging and click-to-edit.
    let stepper_w = c.stepper_w;
    let stepper_x = rect.right() - stepper_w;
    let pointer = response.interact_pointer_pos();
    let modifiers = ui.input(|i| i.modifiers);
    if enabled && response.dragged() {
        let delta = response.drag_delta().x as f64;
        let factor = if modifiers.shift {
            10.0
        } else if modifiers.alt {
            0.1
        } else {
            1.0
        };
        if delta != 0.0 {
            v += delta * step * factor;
        }
    }
    if enabled && response.clicked() {
        match pointer {
            Some(p) if p.x >= stepper_x => {
                if p.y < rect.center().y {
                    v += step * if modifiers.shift { 10.0 } else { 1.0 };
                } else {
                    v -= step * if modifiers.shift { 10.0 } else { 1.0 };
                }
                editing = None;
            }
            _ => {
                started_edit = true;
            }
        }
    }
    if started_edit && editing.is_none() {
        let plain = format_number(v, integral, fixed_decimals, max_decimals, "", "");
        let state = NumberEdit { buffer: plain };
        ui.data_mut(|data| data.insert_temp(id, state.clone()));
        editing = Some(state);
        ui.memory_mut(|m| m.request_focus(edit_id));
        // Select the whole number so typing replaces it.
        if let Some(state) = editing.as_ref() {
            let mut text_state = egui::TextEdit::load_state(ui.ctx(), edit_id).unwrap_or_default();
            text_state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::select_all_str(
                    &state.buffer,
                )));
            egui::TextEdit::store_state(ui.ctx(), edit_id, text_state);
        }
    }

    // Apply the new value only when the stored value really changes, so a
    // rounded f32 copy does not report a change every frame.
    let _ = old;
    v = clamp(v);
    let new_value = T::from_f64(v);
    if new_value != *value {
        *value = new_value;
        response.mark_changed();
    }

    // Paint the frame.
    let focused = response.has_focus() || editing.is_some();
    let hovered = enabled && (response.hovered() || response.dragged());
    let (bg, border) = if !enabled {
        (c.bg_disabled, c.border_disabled)
    } else if focused {
        (c.bg_focus, c.border_focus)
    } else if hovered {
        (c.bg_hover, c.border_hover)
    } else {
        (c.bg, c.border)
    };
    ui.painter().rect_filled(rect, corner(c.radius), bg);
    ui.painter().rect_stroke(
        rect,
        corner(c.radius),
        Stroke::new(t.core.border.thin, border),
        StrokeKind::Inside,
    );
    let fg = if enabled { c.fg } else { c.fg_disabled };
    let text_rect = Rect::from_min_max(
        pos2(rect.left() + c.pad_x, rect.top()),
        pos2(stepper_x - 2.0, rect.bottom()),
    );

    // Typing mode: a frameless TextEdit inside the field.
    if let Some(state) = editing.as_mut() {
        let edit_rect = Rect::from_min_max(
            pos2(rect.left() + c.pad_x * 0.5, rect.top() + 1.0),
            pos2(stepper_x - 1.0, rect.bottom() - 1.0),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(edit_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.style_mut().visuals.selection.bg_fill = c.selection;
        let edit = child.add(
            egui::TextEdit::singleline(&mut state.buffer)
                .id(edit_id)
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::symmetric(2, 2))
                .font(TypeRole::Data.font())
                .text_color(fg)
                .desired_width(edit_rect.width() - 4.0),
        );
        let enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let escape = ui.input(|i| i.key_pressed(Key::Escape));
        if escape {
            committed = true;
            ui.data_mut(|data| data.remove::<NumberEdit>(id));
            ui.memory_mut(|m| m.request_focus(id));
        } else if enter || edit.lost_focus() {
            let parsed = state
                .buffer
                .trim()
                .trim_start_matches(&prefix)
                .trim_end_matches(&suffix)
                .trim()
                .replace(',', ".")
                .parse::<f64>();
            if let Ok(parsed) = parsed {
                let new_value = clamp(parsed);
                let new_t = T::from_f64(new_value);
                if new_t != *value {
                    v = new_value;
                    *value = new_t;
                    response.mark_changed();
                }
            }
            committed = true;
            ui.data_mut(|data| data.remove::<NumberEdit>(id));
            ui.memory_mut(|m| m.request_focus(id));
        }
        let _ = committed;
        if !committed {
            // Keep the edited buffer (and the cursor the TextEdit moved).
            ui.data_mut(|data| data.insert_temp(id, state.clone()));
        }
    } else {
        let shown_now = format_number(v, integral, fixed_decimals, max_decimals, &prefix, &suffix);
        paint_in(
            ui.painter(),
            ui.ctx(),
            text_rect,
            &shown_now,
            TypeRole::Data,
            fg,
            Align2::RIGHT_CENTER,
            true,
        );
    }

    // Stepper column: a divider and two arrow halves.
    let divider = if enabled { c.border } else { c.border_disabled };
    ui.painter().line_segment(
        [
            pos2(stepper_x, rect.top() + 3.0),
            pos2(stepper_x, rect.bottom() - 3.0),
        ],
        Stroke::new(t.core.border.thin, divider),
    );
    let mid = pos2(stepper_x + stepper_w * 0.5, rect.center().y);
    let half_w = stepper_w * 0.28;
    let arrow = if enabled { c.fg } else { c.fg_disabled };
    let hover_stepper = enabled
        && response.hovered()
        && pointer
            .or_else(|| ui.ctx().pointer_hover_pos())
            .is_some_and(|p| p.x >= stepper_x);
    if hover_stepper && let Some(p) = pointer.or_else(|| ui.ctx().pointer_hover_pos()) {
        let upper = p.y < rect.center().y;
        let zone = Rect::from_min_max(
            pos2(
                stepper_x + 1.0,
                if upper {
                    rect.top() + 1.0
                } else {
                    rect.center().y
                },
            ),
            pos2(
                rect.right() - 1.0,
                if upper {
                    rect.center().y
                } else {
                    rect.bottom() - 1.0
                },
            ),
        );
        ui.painter()
            .rect_filled(zone, corner(c.radius - 1.0), c.bg_hover);
    }
    let up = vec![
        pos2(mid.x - half_w, mid.y - 1.5),
        pos2(mid.x + half_w, mid.y - 1.5),
        pos2(mid.x, mid.y - 5.0),
    ];
    let down = vec![
        pos2(mid.x - half_w, mid.y + 1.5),
        pos2(mid.x + half_w, mid.y + 1.5),
        pos2(mid.x, mid.y + 5.0),
    ];
    ui.painter()
        .add(egui::Shape::convex_polygon(up, arrow, Stroke::NONE));
    ui.painter()
        .add(egui::Shape::convex_polygon(down, arrow, Stroke::NONE));

    if enabled && focused {
        focus_ring(ui, rect, c.radius, &response, &t);
    }
    response.widget_info(|| WidgetInfo::drag_value(enabled, v));
    let a11y_label = label.clone();
    ui.ctx().accesskit_node_builder(id, |builder| {
        if lo.is_finite() {
            builder.set_min_numeric_value(lo);
        }
        if hi.is_finite() {
            builder.set_max_numeric_value(hi);
        }
        builder.set_numeric_value_step(step);
        builder.add_action(Action::SetValue);
        if v < hi {
            builder.add_action(Action::Increment);
        }
        if v > lo {
            builder.add_action(Action::Decrement);
        }
        builder.clear_label();
        if let Some(label) = a11y_label {
            builder.set_label(label);
        }
    });
    if enabled && !response.has_focus() && editing.is_none() {
        take_initial_focus(ui, &response);
    }
    if enabled && response.hovered() {
        response = response.on_hover_cursor(CursorIcon::ResizeHorizontal);
    }
    response
}

// ---- slider ----------------------------------------------------------------

/// A horizontal slider with a thumb, keyboard stepping and a value box shown
/// beside it (`slider_row`). The plain slider fills `width`.
pub fn slider_core(
    ui: &mut Ui,
    value: &mut f64,
    range: RangeInclusive<f64>,
    step: f64,
    label: &str,
    width: f32,
    enabled: bool,
) -> Response {
    let t = theme(ui);
    let c = &t.components.slider;
    let d = t.density_scale();
    let enabled = enabled && ui.is_enabled();
    let lo = *range.start();
    let hi = *range.end();
    let span = (hi - lo).max(f64::EPSILON);
    let step = if step > 0.0 { step } else { span / 100.0 };
    let width = width.max(24.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, d.control_h), Sense::hover());
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let mut response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click_and_drag()
        } else {
            Sense::hover()
        },
    );
    let old = *value;
    let mut v = old.clamp(lo, hi);
    // AccessKit actions.
    ui.input(|input| {
        for request in input.accesskit_action_requests(id, Action::SetValue) {
            if let Some(ActionData::NumericValue(new_value)) = request.data {
                v = new_value;
            }
        }
        let inc = input.num_accesskit_action_requests(id, Action::Increment);
        let dec = input.num_accesskit_action_requests(id, Action::Decrement);
        v += (inc as f64 - dec as f64) * step;
    });
    // Keyboard.
    if enabled && response.has_focus() {
        lock_arrows(ui, id);
        let (delta, home, end) = ui.input_mut(|i| {
            let mut delta = 0.0;
            if i.consume_key(Modifiers::SHIFT, Key::ArrowRight)
                || i.consume_key(Modifiers::SHIFT, Key::ArrowUp)
            {
                delta += 10.0;
            } else if i.consume_key(Modifiers::NONE, Key::ArrowRight)
                || i.consume_key(Modifiers::NONE, Key::ArrowUp)
            {
                delta += 1.0;
            }
            if i.consume_key(Modifiers::SHIFT, Key::ArrowLeft)
                || i.consume_key(Modifiers::SHIFT, Key::ArrowDown)
            {
                delta -= 10.0;
            } else if i.consume_key(Modifiers::NONE, Key::ArrowLeft)
                || i.consume_key(Modifiers::NONE, Key::ArrowDown)
            {
                delta -= 1.0;
            }
            if i.consume_key(Modifiers::NONE, Key::PageUp) {
                delta += 10.0;
            }
            if i.consume_key(Modifiers::NONE, Key::PageDown) {
                delta -= 10.0;
            }
            let home = i.consume_key(Modifiers::NONE, Key::Home);
            let end = i.consume_key(Modifiers::NONE, Key::End);
            (delta, home, end)
        });
        if delta != 0.0 {
            v = ((v + delta * step).clamp(lo, hi) / step).round() * step;
        }
        if home {
            v = lo;
        }
        if end {
            v = hi;
        }
    }
    // Pointer.
    let track_h = c.track_h;
    let thumb_r = c.thumb * 0.5;
    let x0 = rect.left() + thumb_r;
    let x1 = rect.right() - thumb_r;
    if enabled && (response.dragged() || response.clicked() || response.is_pointer_button_down_on())
    {
        if let Some(p) = response.interact_pointer_pos() {
            let frac = ((p.x - x0) / (x1 - x0).max(1.0)).clamp(0.0, 1.0) as f64;
            let raw = lo + frac * span;
            v = (raw / step).round() * step;
        }
    }
    v = v.clamp(lo, hi);
    if (v - old).abs() > f64::EPSILON {
        *value = v;
        response.mark_changed();
    }
    let frac = ((v - lo) / span).clamp(0.0, 1.0) as f32;
    let hovered = enabled && (response.hovered() || response.dragged());
    let track_rect = Rect::from_min_max(
        pos2(x0, rect.center().y - track_h * 0.5),
        pos2(x1, rect.center().y + track_h * 0.5),
    );
    let track_bg = if enabled {
        c.track_bg
    } else {
        c.track_disabled
    };
    ui.painter()
        .rect_filled(track_rect, track_h * 0.5, track_bg);
    if enabled {
        let fill = Rect::from_min_max(
            track_rect.min,
            pos2(x0 + (x1 - x0) * frac, track_rect.bottom()),
        );
        ui.painter().rect_filled(fill, track_h * 0.5, c.track_fill);
    }
    let thumb_x = x0 + (x1 - x0) * frac;
    let thumb = pos2(thumb_x, rect.center().y);
    let thumb_fill = if enabled {
        c.thumb_fg
    } else {
        c.track_disabled
    };
    ui.painter().circle_filled(thumb, thumb_r, thumb_fill);
    let thumb_border = if !enabled {
        c.thumb_border
    } else if hovered || response.has_focus() {
        c.thumb_hover_border
    } else {
        c.thumb_border
    };
    ui.painter().circle_stroke(
        thumb,
        thumb_r - 0.5,
        Stroke::new(t.core.border.thin, thumb_border),
    );
    if enabled && response.has_focus() {
        focus_ring(ui, rect, t.core.radius.sm, &response, &t);
    }
    response.widget_info(|| WidgetInfo::slider(enabled, v, label));
    ui.ctx().accesskit_node_builder(id, |builder| {
        builder.set_min_numeric_value(lo);
        builder.set_max_numeric_value(hi);
        builder.set_numeric_value_step(step);
        builder.add_action(Action::SetValue);
        if v < hi {
            builder.add_action(Action::Increment);
        }
        if v > lo {
            builder.add_action(Action::Decrement);
        }
    });
    if enabled {
        take_initial_focus(ui, &response);
        if response.hovered() || response.dragged() {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
    }
    response
}

/// A horizontal slider for an f32 value with a fixed width, no label and no
/// value box, for panels that draw their own label and value around it.
pub fn slider_inline(
    ui: &mut Ui,
    value: &mut f32,
    range: RangeInclusive<f32>,
    width: f32,
) -> Response {
    let lo = *range.start() as f64;
    let hi = *range.end() as f64;
    let step = ((hi - lo) / 100.0).max(f64::EPSILON);
    let mut v = (*value).clamp(*range.start(), *range.end()) as f64;
    let response = slider_core(ui, &mut v, lo..=hi, step, "", width, true);
    if response.changed() {
        *value = (v as f32).clamp(*range.start(), *range.end());
    }
    response
}

/// Slider and value box on one row, with the label beside them. The value
/// box accepts typed numbers and its steppers step the same value.
pub fn slider_row(
    ui: &mut Ui,
    value: &mut f64,
    range: RangeInclusive<f64>,
    label: &str,
    suffix: &str,
    decimals: usize,
    width: f32,
    value_width: f32,
) -> Response {
    let t = theme(ui);
    let c = &t.components.slider;
    let lo = *range.start();
    let hi = *range.end();
    let step = 10f64.powi(-(decimals as i32));
    let mut v = (*value).clamp(lo, hi);
    // The row's label node names the control for assistive tech; the slider
    // itself stays unnamed so the label is not announced twice. The three
    // parts always sit on one line, whatever the caller's layout is.
    // The value box must fit the widest formatted value (with its suffix),
    // not only the width the caller asked for, or the digits are truncated.
    let inp = &t.components.input;
    let sample = format!("{:.prec$}{suffix}", hi, prec = decimals);
    let need = typography::measure(ui.ctx(), &sample, TypeRole::Data)
        + 2.0 * inp.pad_x
        + inp.stepper_w
        + 4.0;
    let value_width = value_width.max(need);
    let mut picked: Option<Response> = None;
    let mut changed = false;
    let text_color = t.semantic.ink.primary;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let slider = slider_core(ui, &mut v, lo..=hi, step, "", width, true);
        changed = slider.changed();
        picked = Some(slider);
        let box_response = ui.add(
            Number::new(&mut v)
                .range(lo..=hi)
                .speed(step)
                .fixed_decimals(decimals)
                .suffix(suffix)
                .width(value_width),
        );
        changed |= box_response.changed();
        ui.add(
            egui::Label::new(
                egui::RichText::new(label)
                    .font(TypeRole::Body.font())
                    .color(text_color),
            )
            .truncate(),
        );
    });
    *value = v;
    let _ = c;
    let mut slider_response = picked.expect("the slider row always draws");
    if changed && !slider_response.changed() {
        slider_response.mark_changed();
    }
    slider_response
}

// ---- checkbox, radio, switch -----------------------------------------------

/// Natural width for a control with a label: the full width, except in a
/// single-line layout that has less room left, where it shrinks to fit.
/// Wrapping layouts always get the full width so egui can move the control
/// to the next row instead of truncating its label.
fn labelled_width(ui: &Ui, want: f32, min: f32) -> f32 {
    let avail = ui.available_width();
    if !ui.layout().main_wrap() && avail.is_finite() && avail < want {
        avail.max(min)
    } else {
        want
    }
}

/// A checkbox with a token-drawn box and a label. Click, Enter or Space
/// toggles it; the box shows hover, focus and disabled states.
pub fn checkbox(ui: &mut Ui, checked: &mut bool, label: &str) -> Response {
    let enabled = ui.is_enabled();
    checkbox_with(ui, enabled, checked, label, "")
}

/// A checkbox with an explicit enabled state and hover reason.
pub fn checkbox_with(
    ui: &mut Ui,
    enabled: bool,
    checked: &mut bool,
    label: &str,
    reason: &str,
) -> Response {
    let t = theme(ui);
    if t.components.toggle_style == crate::ui::tokens::ToggleStyle::Switch {
        return switch_with(ui, enabled, checked, label, reason);
    }
    let c = &t.components.checkbox;
    let d = t.density_scale();
    let enabled = enabled && ui.is_enabled();
    let text_w = if label.is_empty() {
        0.0
    } else {
        typography::measure(ui.ctx(), label, TypeRole::Body) + c.gap
    };
    let want = c.box_size + text_w;
    let w = labelled_width(ui, want, c.box_size);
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
    let mut toggled = false;
    if enabled {
        if response.clicked() || key_activated(ui, &response) {
            *checked = !*checked;
            toggled = true;
            response.mark_changed();
        }
    }
    let hovered = enabled && response.hovered();
    let box_rect = Rect::from_center_size(
        pos2(rect.left() + c.box_size * 0.5, rect.center().y),
        vec2(c.box_size, c.box_size),
    );
    let (bg, border) = if !enabled {
        (c.bg, t.semantic.border.subtle)
    } else if *checked {
        (
            if hovered {
                c.checked_hover
            } else {
                c.checked_bg
            },
            if hovered {
                c.checked_hover
            } else {
                c.checked_bg
            },
        )
    } else if hovered {
        (c.bg_hover, c.border_hover)
    } else {
        (c.bg, c.border)
    };
    ui.painter().rect_filled(box_rect, corner(c.radius), bg);
    ui.painter().rect_stroke(
        box_rect,
        corner(c.radius),
        Stroke::new(t.core.border.thin, border),
        StrokeKind::Inside,
    );
    if *checked {
        let p = |x: f32, y: f32| {
            pos2(
                box_rect.left() + c.box_size * x,
                box_rect.top() + c.box_size * y,
            )
        };
        let stroke = Stroke::new(
            1.6,
            if enabled {
                c.checked_fg
            } else {
                t.semantic.ink.disabled
            },
        );
        ui.painter()
            .line_segment([p(0.24, 0.52), p(0.44, 0.72)], stroke);
        ui.painter()
            .line_segment([p(0.44, 0.72), p(0.78, 0.30)], stroke);
    }
    if !label.is_empty() {
        let label_rect = Rect::from_min_max(
            pos2(box_rect.right() + c.gap, rect.top()),
            pos2(rect.right(), rect.bottom()),
        );
        paint_in(
            ui.painter(),
            ui.ctx(),
            label_rect,
            label,
            TypeRole::Body,
            if enabled { c.fg } else { c.fg_disabled },
            Align2::LEFT_CENTER,
            true,
        );
    }
    response.widget_info(|| {
        WidgetInfo::selected(
            egui::accesskit::Role::CheckBox,
            enabled,
            *checked,
            if label.is_empty() { "Checkbox" } else { label },
        )
    });
    if enabled {
        take_initial_focus(ui, &response);
        focus_ring(ui, box_rect, c.radius, &response, &t);
        if response.hovered() {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
    }
    if toggled && !enabled {
        response.mark_changed();
    }
    if !enabled && !reason.is_empty() {
        return response.on_hover_text(reason);
    }
    response
}

/// One radio button. Standalone; for a group with arrow-key navigation use
/// [`radio_group`].
pub fn radio(ui: &mut Ui, selected: &mut bool, label: &str) -> Response {
    let enabled = ui.is_enabled();
    let mut response = radio_at(ui, enabled, selected, label, None);
    if enabled && (response.clicked() || key_activated(ui, &response)) && !*selected {
        *selected = true;
        response.mark_changed();
    }
    response
}

fn radio_at(
    ui: &mut Ui,
    enabled: bool,
    selected: &mut bool,
    label: &str,
    id_override: Option<Id>,
) -> Response {
    let t = theme(ui);
    let c = &t.components.radio;
    let d = t.density_scale();
    let enabled = enabled && ui.is_enabled();
    let text_w = typography::measure(ui.ctx(), label, TypeRole::Body) + c.gap;
    let want = c.size + text_w;
    let w = labelled_width(ui, want, c.size);
    let (rect, _) = ui.allocate_exact_size(vec2(w, d.control_h), Sense::hover());
    let id = id_override.unwrap_or_else(|| {
        let id = ui.next_auto_id();
        ui.skip_ahead_auto_ids(1);
        id
    });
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
    let circle = pos2(rect.left() + c.size * 0.5, rect.center().y);
    let r = c.size * 0.5;
    let (bg, border) = if !enabled {
        (c.bg, t.semantic.border.subtle)
    } else if *selected {
        (c.bg, c.selected_border)
    } else if hovered {
        (c.bg, c.border_hover)
    } else {
        (c.bg, c.border)
    };
    ui.painter().circle_filled(circle, r, bg);
    ui.painter()
        .circle_stroke(circle, r - 0.5, Stroke::new(t.core.border.thin, border));
    if *selected {
        ui.painter().circle_filled(
            circle,
            r * 0.46,
            if enabled {
                c.dot
            } else {
                t.semantic.ink.disabled
            },
        );
    }
    let label_rect = Rect::from_min_max(
        pos2(circle.x + r + c.gap, rect.top()),
        pos2(rect.right(), rect.bottom()),
    );
    paint_in(
        ui.painter(),
        ui.ctx(),
        label_rect,
        label,
        TypeRole::Body,
        if enabled {
            c.fg
        } else {
            t.semantic.ink.disabled
        },
        Align2::LEFT_CENTER,
        true,
    );
    response.widget_info(|| {
        WidgetInfo::selected(
            egui::accesskit::Role::RadioButton,
            enabled,
            *selected,
            label,
        )
    });
    if enabled {
        take_initial_focus(ui, &response);
        focus_ring(ui, rect, t.core.radius.sm, &response, &t);
        if response.hovered() {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
    }
    response
}

/// A radio group with arrow-key navigation: arrows move focus and select the
/// next enabled option, Home/End jump to the ends, Space/Enter selects the
/// focused option. Returns true when the selection changed.
pub fn radio_group(ui: &mut Ui, selected: &mut usize, options: &[&str], horizontal: bool) -> bool {
    let t = theme(ui);
    let ids: Vec<Id> = (0..options.len())
        .map(|_| {
            let id = ui.next_auto_id();
            ui.skip_ahead_auto_ids(1);
            id
        })
        .collect();
    let mut responses: Vec<(usize, Response)> = Vec::new();
    let mut changed = false;
    // Lay out the options.
    let layout = if horizontal {
        egui::Layout::left_to_right(egui::Align::Center)
    } else {
        egui::Layout::top_down(egui::Align::Min)
    };
    let group_w = if horizontal {
        let c = &t.components.radio;
        let gap = t.semantic.density.dense.gap + 4.0;
        let items: f32 = options
            .iter()
            .map(|label| c.size + typography::measure(ui.ctx(), label, TypeRole::Body) + c.gap)
            .sum();
        items + gap * options.len().saturating_sub(1) as f32 + 1.0
    } else {
        ui.available_width()
    };
    ui.allocate_ui_with_layout(vec2(group_w, 0.0), layout, |ui| {
        if horizontal {
            ui.spacing_mut().item_spacing.x = t.semantic.density.dense.gap + 4.0;
        }
        for (index, label) in options.iter().enumerate() {
            let mut is_selected = *selected == index;
            let response = radio_at(ui, true, &mut is_selected, label, Some(ids[index]));
            let chosen = response.clicked() || key_activated(ui, &response);
            if chosen && *selected != index {
                *selected = index;
                changed = true;
            }
            responses.push((index, response));
        }
    });
    // Arrow keys on the focused radio move the selection.
    if let Some((index, _)) = responses.iter().find(|(_, r)| r.has_focus()) {
        let current = *index;
        lock_arrows(ui, ids[current]);
        if let Some((nav, _, _)) = take_nav_key(ui, horizontal, false) {
            let next = match nav {
                NavKey::Left | NavKey::Up => current.checked_sub(1),
                NavKey::Right | NavKey::Down => {
                    Some((current + 1).min(options.len().saturating_sub(1)))
                }
                NavKey::Home => Some(0),
                NavKey::End => options.len().checked_sub(1),
            };
            if let Some(next) = next
                && next != current
            {
                *selected = next;
                changed = true;
                ui.memory_mut(|m| m.request_focus(ids[next]));
            }
        }
    }
    changed
}

/// A switch with a sliding thumb. Click, Enter or Space toggles it.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let enabled = ui.is_enabled();
    switch_with(ui, enabled, on, label, "")
}

/// A switch with an explicit enabled state and hover reason. A checkbox
/// draws this same control when the toggle style setting is `Switch`.
pub fn switch_with(
    ui: &mut Ui,
    enabled: bool,
    on: &mut bool,
    label: &str,
    reason: &str,
) -> Response {
    let t = theme(ui);
    let c = &t.components.switch;
    let d = t.density_scale();
    let enabled = enabled && ui.is_enabled();
    let text_w = if label.is_empty() {
        0.0
    } else {
        typography::measure(ui.ctx(), label, TypeRole::Body) + c.gap
    };
    let want = c.track_w + text_w;
    let w = labelled_width(ui, want, c.track_w);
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
    if enabled && (response.clicked() || key_activated(ui, &response)) {
        *on = !*on;
        response.mark_changed();
    }
    let hovered = enabled && response.hovered();
    let track = Rect::from_center_size(
        pos2(rect.left() + c.track_w * 0.5, rect.center().y),
        vec2(c.track_w, c.track_h),
    );
    let track_bg = if !enabled {
        c.off_bg
    } else if *on {
        if hovered { c.on_hover } else { c.on_bg }
    } else if hovered {
        c.off_hover
    } else {
        c.off_bg
    };
    ui.painter()
        .rect_filled(track, track.height() * 0.5, track_bg);
    if !*on {
        ui.painter().rect_stroke(
            track,
            corner(track.height() * 0.5),
            Stroke::new(t.core.border.thin, c.off_border),
            StrokeKind::Inside,
        );
    }
    let thumb_x = if *on {
        track.right() - c.thumb * 0.5 - 2.0
    } else {
        track.left() + c.thumb * 0.5 + 2.0
    };
    let thumb_fg = if enabled {
        c.thumb_fg
    } else {
        t.semantic.ink.disabled
    };
    ui.painter()
        .circle_filled(pos2(thumb_x, track.center().y), c.thumb * 0.5, thumb_fg);
    if !label.is_empty() {
        let label_rect = Rect::from_min_max(
            pos2(track.right() + c.gap, rect.top()),
            pos2(rect.right(), rect.bottom()),
        );
        paint_in(
            ui.painter(),
            ui.ctx(),
            label_rect,
            label,
            TypeRole::Body,
            if enabled {
                c.fg
            } else {
                t.semantic.ink.disabled
            },
            Align2::LEFT_CENTER,
            true,
        );
    }
    response.widget_info(|| {
        WidgetInfo::selected(
            egui::accesskit::Role::Switch,
            enabled,
            *on,
            if label.is_empty() { "Switch" } else { label },
        )
    });
    if enabled {
        take_initial_focus(ui, &response);
        focus_ring(ui, rect, t.core.radius.sm, &response, &t);
        if response.hovered() {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
    }
    if !enabled && !reason.is_empty() {
        return response.on_hover_text(reason);
    }
    response
}

// ---- segmented control -----------------------------------------------------

/// One option of a segmented control.
#[derive(Clone, Copy, Debug)]
pub struct Segment<'a> {
    /// Short text painted in the segment.
    pub text: &'a str,
    /// Accessible name (defaults to `text` when empty).
    pub label: &'a str,
    pub enabled: bool,
}

impl<'a> Segment<'a> {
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
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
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

/// Natural width of a segmented bar at the active density, so top bar
/// switches line up with the kit segmented bars beside them.
pub fn segmented_width(ui: &Ui, segments: &[Segment<'_>]) -> f32 {
    let t = theme(ui);
    let c = &t.components.segmented;
    let n = segments.len().max(1);
    // Equal cells, so every cell is as wide as the widest label.
    let cell = segments
        .iter()
        .map(|s| typography::measure(ui.ctx(), s.accessible(), TypeRole::Caption) + 14.0)
        .fold(0.0f32, f32::max);
    cell * n as f32 + 2.0 * c.pad + c.gap * (n.saturating_sub(1)) as f32
}

/// A segmented control: one option selected, arrows move between options,
/// Enter or Space selects the focused one. Returns true when the selection
/// changed.
pub fn segmented(
    ui: &mut Ui,
    selected: &mut usize,
    segments: &[Segment<'_>],
    width: Option<f32>,
) -> Response {
    let t = theme(ui);
    let c = &t.components.segmented;
    let d = t.density_scale();
    let n = segments.len().max(1);
    let want = segmented_width(ui, segments);
    let avail = ui.available_width();
    let w = width.unwrap_or_else(|| {
        if avail.is_finite() && avail < want {
            avail
        } else {
            want
        }
    });
    let (rect, _) = ui.allocate_exact_size(vec2(w.max(24.0), d.control_h), Sense::hover());
    let group_id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let ids: Vec<Id> = (0..n)
        .map(|_| {
            let id = ui.next_auto_id();
            ui.skip_ahead_auto_ids(1);
            id
        })
        .collect();
    let inner = rect.shrink(c.pad);
    let cell_w = ((inner.width() - c.gap * (n - 1) as f32) / n as f32).max(1.0);
    ui.painter()
        .rect_filled(rect, corner(c.radius), c.container_bg);
    ui.painter().rect_stroke(
        rect,
        corner(c.radius),
        Stroke::new(t.core.border.thin, c.container_border),
        StrokeKind::Inside,
    );
    let mut any_focus = None;
    let mut changed = false;
    for (index, segment) in segments.iter().enumerate() {
        let cell = Rect::from_min_size(
            pos2(inner.left() + index as f32 * (cell_w + c.gap), inner.top()),
            vec2(cell_w, inner.height()),
        );
        let enabled = segment.enabled && ui.is_enabled();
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
        let hovered = enabled && response.hovered();
        if is_selected {
            ui.painter()
                .rect_filled(cell, corner(c.radius - c.pad), c.selected_bg);
            ui.painter().rect_stroke(
                cell,
                corner(c.radius - c.pad),
                Stroke::new(t.core.border.thin, c.selected_border),
                StrokeKind::Inside,
            );
        } else if hovered {
            ui.painter()
                .rect_filled(cell, corner(c.radius - c.pad), c.item_hover_bg);
        }
        let fg = if !enabled {
            t.semantic.ink.disabled
        } else if is_selected {
            c.selected_fg
        } else {
            c.item_fg
        };
        let text_rect = cell.shrink2(vec2(4.0, 0.0));
        paint_in(
            ui.painter(),
            ui.ctx(),
            text_rect,
            segment.text,
            TypeRole::Caption,
            fg,
            Align2::CENTER_CENTER,
            true,
        );
        let accessible = segment.accessible();
        response.widget_info(|| {
            WidgetInfo::selected(
                egui::accesskit::Role::RadioButton,
                enabled,
                is_selected,
                accessible,
            )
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
    // Keyboard: arrows move focus and select, Enter/Space select the focus.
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
                && segments.get(next).is_some_and(|s| s.enabled)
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
    let mut container = ui.interact(rect, group_id, Sense::hover());
    if changed {
        container.mark_changed();
    }
    container
}

// ---- select and combobox ---------------------------------------------------

fn popup_frame(t: &tk::Theme) -> egui::Frame {
    let m = &t.components.menu;
    egui::Frame::new()
        .fill(m.bg)
        .stroke(Stroke::new(t.core.border.thin, m.border))
        .corner_radius(corner(m.radius))
        .inner_margin(egui::Margin::symmetric(m.pad_x as i8, m.pad_y as i8))
        .shadow(m.shadow)
}

/// Row background and text inside a menu-like popup list.
pub(crate) fn paint_option_row(
    ui: &mut Ui,
    t: &tk::Theme,
    text: &str,
    selected: bool,
    highlighted: bool,
    enabled: bool,
    role: egui::accesskit::Role,
) -> Response {
    let s = &t.components.select;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, s.option_h), Sense::hover());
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
    let bg = if selected {
        s.option_selected_bg
    } else if hovered || highlighted {
        s.option_hover_bg
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, corner(t.core.radius.sm), bg);
    }
    let fg = if !enabled {
        t.components.menu.fg_disabled
    } else if selected {
        s.option_selected_fg
    } else {
        s.option_fg
    };
    let text_rect = Rect::from_min_max(
        pos2(rect.left() + 6.0, rect.top()),
        pos2(rect.right() - 6.0, rect.bottom()),
    );
    paint_in(
        ui.painter(),
        ui.ctx(),
        text_rect,
        text,
        TypeRole::Body,
        fg,
        Align2::LEFT_CENTER,
        true,
    );
    if selected {
        // A small check mark on the selected row.
        let x = rect.left() + 5.0;
        let y = rect.center().y;
        let _ = (x, y);
    }
    response.widget_info(|| WidgetInfo::selected(role, enabled, selected, text));
    if hovered {
        response = response.on_hover_cursor(CursorIcon::PointingHand);
    }
    response
}

fn select_draw_field(
    ui: &Ui,
    t: &tk::Theme,
    rect: Rect,
    text: &str,
    enabled: bool,
    hovered: bool,
    open: bool,
    focused: bool,
) -> (f32, Color32) {
    let c = &t.components.input;
    let s = &t.components.select;
    let (bg, border) = if !enabled {
        (c.bg_disabled, c.border_disabled)
    } else if focused || open {
        (c.bg_focus, c.border_focus)
    } else if hovered {
        (c.bg_hover, c.border_hover)
    } else {
        (s.bg, s.border)
    };
    ui.painter().rect_filled(rect, corner(s.radius), bg);
    ui.painter().rect_stroke(
        rect,
        corner(s.radius),
        Stroke::new(t.core.border.thin, border),
        StrokeKind::Inside,
    );
    // Chevron.
    let cx = rect.right() - 10.0;
    let cy = rect.center().y;
    let chevron = s.chevron;
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            pos2(cx - 3.5, cy - 1.8),
            pos2(cx + 3.5, cy - 1.8),
            pos2(cx, cy + 2.4),
        ],
        chevron,
        Stroke::NONE,
    ));
    let fg = if !enabled { c.fg_disabled } else { s.fg };
    let text_rect = Rect::from_min_max(
        pos2(rect.left() + c.pad_x, rect.top()),
        pos2(cx - 7.0, rect.bottom()),
    );
    paint_in(
        ui.painter(),
        ui.ctx(),
        text_rect,
        text,
        TypeRole::Body,
        fg,
        Align2::LEFT_CENTER,
        true,
    );
    (text_rect.width(), fg)
}

/// A select (dropdown) with keyboard navigation: click, Enter, Space or
/// ArrowDown opens the list; arrows move the highlight; Enter or Space picks
/// it; Escape closes and focus stays on the field.
pub fn select<T: Copy + PartialEq>(
    ui: &mut Ui,
    selected: &mut T,
    options: &[(T, &str)],
    width: f32,
    enabled: bool,
    label: &str,
) -> Response {
    let t = theme(ui);
    let c = &t.components.input;
    let s = &t.components.select;
    let enabled = enabled && ui.is_enabled();
    let width = width.max(40.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, c.height), Sense::hover());
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let popup_id = id.with("popup");
    let hl_key = id.with("highlight");
    let mut response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let selected_index = options
        .iter()
        .position(|(value, _)| *value == *selected)
        .unwrap_or(0);
    let selected_text = options
        .get(selected_index)
        .map(|(_, text)| *text)
        .unwrap_or("—");
    let mut changed = false;
    if enabled && response.has_focus() {
        lock_arrows(ui, id);
    }
    // Keyboard while open (the field keeps focus; the list never takes it).
    let mut key_handled = false;
    if enabled && open && response.has_focus() {
        let mut hl = ui
            .data(|d| d.get_temp::<usize>(hl_key))
            .unwrap_or(selected_index)
            .min(options.len().saturating_sub(1));
        if let Some((nav, _, _)) = take_nav_key(ui, false, false) {
            hl = match nav {
                NavKey::Up | NavKey::Left => hl.saturating_sub(1),
                NavKey::Down | NavKey::Right => (hl + 1).min(options.len().saturating_sub(1)),
                NavKey::Home => 0,
                NavKey::End => options.len().saturating_sub(1),
            };
            ui.data_mut(|d| d.insert_temp(hl_key, hl));
            response.mark_changed();
        }
        let space_enter = ui.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::Space)
        });
        if space_enter {
            if let Some((value, _)) = options.get(hl) {
                if *value != *selected {
                    *selected = *value;
                    changed = true;
                }
            }
            egui::Popup::close_id(ui.ctx(), popup_id);
            response.request_focus();
            response.mark_changed();
            key_handled = true;
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            egui::Popup::close_id(ui.ctx(), popup_id);
            key_handled = true;
        }
    }
    // Opening and toggling: pointer click, Enter/Space on a closed field, or
    // arrows on a closed field. While open, Enter/Space pick an option above.
    let open_after_keys = egui::Popup::is_id_open(ui.ctx(), popup_id);
    if enabled && !key_handled {
        let arrow_open = !open_after_keys
            && response.has_focus()
            && ui.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::ArrowDown)
                    || i.consume_key(Modifiers::NONE, Key::ArrowUp)
            });
        let key_open = !open_after_keys && key_activated(ui, &response);
        if response.clicked() || key_open || arrow_open {
            if open_after_keys {
                egui::Popup::close_id(ui.ctx(), popup_id);
            } else {
                egui::Popup::open_id(ui.ctx(), popup_id);
                ui.data_mut(|d| d.insert_temp(hl_key, selected_index));
            }
            response.request_focus();
            response.mark_changed();
        }
    }
    let open_now = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let (_, _) = select_draw_field(
        ui,
        &t,
        rect,
        selected_text,
        enabled,
        enabled && response.hovered(),
        open_now,
        response.has_focus(),
    );
    response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::ComboBox, enabled, label));
    if enabled {
        take_initial_focus(ui, &response);
        if response.has_focus() {
            focus_ring(ui, rect, s.radius, &response, &t);
        }
        if response.hovered() {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
    }
    // The list.
    let hl = ui
        .data(|d| d.get_temp::<usize>(hl_key))
        .unwrap_or(selected_index);
    let list = egui::Popup::from_response(&response)
        .id(popup_id)
        .open_memory(None)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .gap(2.0)
        .width(width.max(120.0))
        .frame(popup_frame(&t));
    list.show(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.set_min_width(width.max(120.0) - 2.0 * t.components.menu.pad_x);
        for (index, (value, text)) in options.iter().enumerate() {
            let is_selected = *value == *selected;
            let option = paint_option_row(
                ui,
                &t,
                text,
                is_selected,
                index == hl && open_now,
                true,
                egui::accesskit::Role::Button,
            );
            if option.clicked() {
                if *value != *selected {
                    *selected = *value;
                    changed = true;
                }
                egui::Popup::close_id(ui.ctx(), popup_id);
                ui.memory_mut(|m| m.request_focus(id));
            }
        }
    });
    // Close when focus leaves the field (Tab) or a click lands elsewhere.
    if egui::Popup::is_id_open(ui.ctx(), popup_id) && enabled && !response.has_focus() {
        egui::Popup::close_id(ui.ctx(), popup_id);
    }
    if changed {
        response.mark_changed();
    }
    response
}

/// A combobox with type-ahead: a text field plus a filtered option list.
/// Typing filters the list; ArrowDown/ArrowUp move the highlight, Enter picks
/// the highlighted option, Escape closes the list and keeps the typed text.
pub fn combobox(
    ui: &mut Ui,
    text: &mut String,
    options: &[String],
    width: f32,
    hint: &str,
    label: &str,
) -> Response {
    let t = theme(ui);
    let c = &t.components.input;
    let s = &t.components.select;
    let enabled = ui.is_enabled();
    let width = width.max(60.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, c.height), Sense::hover());
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let popup_id = id.with("popup");
    let hl_key = id.with("highlight");
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let hovered = enabled && ui.rect_contains_pointer(rect);
    let (bg, border) = if !enabled {
        (c.bg_disabled, c.border_disabled)
    } else if open {
        (c.bg_focus, c.border_focus)
    } else if hovered {
        (c.bg_hover, c.border_hover)
    } else {
        (c.bg, c.border)
    };
    ui.painter().rect_filled(rect, corner(s.radius), bg);
    ui.painter().rect_stroke(
        rect,
        corner(s.radius),
        Stroke::new(t.core.border.thin, border),
        StrokeKind::Inside,
    );
    // Chevron.
    let cx = rect.right() - 10.0;
    let cy = rect.center().y;
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            pos2(cx - 3.5, cy - 1.8),
            pos2(cx + 3.5, cy - 1.8),
            pos2(cx, cy + 2.4),
        ],
        s.chevron,
        Stroke::NONE,
    ));
    let inner = Rect::from_min_max(
        pos2(rect.left() + c.pad_x, rect.top() + 1.0),
        pos2(cx - 7.0, rect.bottom() - 1.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.style_mut().visuals.selection.bg_fill = c.selection;
    let edit = child.add_enabled(
        enabled,
        egui::TextEdit::singleline(text)
            .id(id)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(0, 3))
            .font(TypeRole::Body.font())
            .text_color(if enabled { c.fg } else { c.fg_disabled })
            .hint_text(
                egui::RichText::new(hint)
                    .font(TypeRole::Body.font())
                    .color(c.placeholder),
            )
            .desired_width(inner.width()),
    );
    let mut response = edit;
    if !label.is_empty() {
        let label_owned = label.to_owned();
        ui.ctx()
            .accesskit_node_builder(response.id, |builder| builder.set_label(label_owned));
    }
    let query = text.trim().to_lowercase();
    let filtered: Vec<&String> = options
        .iter()
        .filter(|o| query.is_empty() || o.to_lowercase().contains(&query))
        .collect();
    // Keyboard on the field.
    let mut changed = false;
    if enabled && response.has_focus() {
        lock_arrows(ui, id);
        let down = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown));
        let up = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp));
        if down && !open && !filtered.is_empty() {
            egui::Popup::open_id(ui.ctx(), popup_id);
            ui.data_mut(|d| d.insert_temp(hl_key, 0usize));
        } else if down || up {
            let hl = ui.data(|d| d.get_temp::<usize>(hl_key)).unwrap_or(0);
            let next = if down {
                (hl + 1).min(filtered.len().saturating_sub(1))
            } else {
                hl.saturating_sub(1)
            };
            ui.data_mut(|d| d.insert_temp(hl_key, next));
        }
        let enter = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        if enter && !filtered.is_empty() {
            let hl = ui
                .data(|d| d.get_temp::<usize>(hl_key))
                .unwrap_or(0)
                .min(filtered.len() - 1);
            let pick = filtered[hl].clone();
            if *text != pick {
                *text = pick;
                changed = true;
                response.mark_changed();
            }
            ui.data_mut(|d| d.insert_temp(hl_key, 0usize));
            egui::Popup::close_id(ui.ctx(), popup_id);
            response.request_focus();
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            egui::Popup::close_id(ui.ctx(), popup_id);
        }
    }
    if enabled && response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            corner(s.radius),
            Stroke::new(t.core.border.thin + 1.0, c.border_focus),
            StrokeKind::Inside,
        );
        focus_ring(ui, rect, s.radius, &response, &t);
    }
    take_initial_focus(ui, &response);
    let open_now = egui::Popup::is_id_open(ui.ctx(), popup_id);
    if enabled && response.changed() {
        // Typing opens the list of matches.
        if !open_now && !filtered.is_empty() {
            egui::Popup::open_id(ui.ctx(), popup_id);
        }
        ui.data_mut(|d| d.insert_temp(hl_key, 0usize));
    }
    // Close when focus leaves the field by keyboard (Tab). Pointer clicks
    // are left to the popup's own click-outside handling, so a press on an
    // option does not close the list before the release can pick it.
    let pointer_click = ui
        .ctx()
        .input(|i| i.pointer.any_down() || i.pointer.any_released() || i.pointer.any_click());
    if (!enabled || (response.lost_focus() && !pointer_click)) && open_now {
        egui::Popup::close_id(ui.ctx(), popup_id);
    }
    let open_now = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let hl = ui.data(|d| d.get_temp::<usize>(hl_key)).unwrap_or(0);
    let list = egui::Popup::from_response(&response)
        .id(popup_id)
        .open_memory(None)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .gap(2.0)
        .width(width)
        .frame(popup_frame(&t));
    list.show(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.set_min_width(width - 2.0 * t.components.menu.pad_x);
        if filtered.is_empty() {
            let msg = "No matches";
            let (r, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), s.option_h), Sense::hover());
            paint_in(
                ui.painter(),
                ui.ctx(),
                r.shrink2(vec2(6.0, 0.0)),
                msg,
                TypeRole::Body,
                t.semantic.ink.muted,
                Align2::LEFT_CENTER,
                true,
            );
            return;
        }
        for (index, option) in filtered.iter().enumerate() {
            let is_selected = *option == text;
            let row = paint_option_row(
                ui,
                &t,
                option,
                is_selected,
                index == hl && open_now,
                true,
                egui::accesskit::Role::Button,
            );
            if row.clicked() {
                *text = (*option).clone();
                changed = true;
                egui::Popup::close_id(ui.ctx(), popup_id);
                ui.memory_mut(|m| m.request_focus(id));
            }
        }
    });
    if changed {
        response.mark_changed();
    }
    response
}

// ---- colour and gradient fields --------------------------------------------

/// A colour swatch that opens a popup with three channel sliders and a hex
/// field. `color` is linear-ish `[r, g, b]` in 0..=1 like egui's pickers.
pub fn color_field(
    ui: &mut Ui,
    color: &mut [f32; 3],
    label: &str,
    enabled: bool,
    width: f32,
) -> Response {
    let t = theme(ui);
    let c = &t.components.color;
    let enabled = enabled && ui.is_enabled();
    let (rect, _) =
        ui.allocate_exact_size(vec2(width.max(28.0), c.swatch_h.max(22.0)), Sense::hover());
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let popup_id = id.with("popup");
    let mut response = ui.interact(
        rect,
        id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    if enabled && (response.clicked() || key_activated(ui, &response)) {
        if open {
            egui::Popup::close_id(ui.ctx(), popup_id);
        } else {
            egui::Popup::open_id(ui.ctx(), popup_id);
        }
        response.request_focus();
        response.mark_changed();
    }
    let swatch = Rect::from_center_size(
        pos2(rect.left() + c.swatch_w * 0.5, rect.center().y),
        vec2(c.swatch_w, c.swatch_h),
    );
    let rgb = tk::rgb_unit([
        color[0].clamp(0.0, 1.0),
        color[1].clamp(0.0, 1.0),
        color[2].clamp(0.0, 1.0),
    ]);
    // Checkerboard under a semi-transparent look would go here; colours are
    // opaque, so a two-tone checker shows only at the rounded corners.
    ui.painter()
        .rect_filled(swatch, corner(c.swatch_radius), c.checker_a);
    ui.painter()
        .rect_filled(swatch.shrink(1.0), corner(c.swatch_radius - 1.0), rgb);
    let border = if !enabled {
        t.semantic.border.subtle
    } else if response.hovered() || open {
        c.swatch_border_hover
    } else {
        c.swatch_border
    };
    ui.painter().rect_stroke(
        swatch,
        corner(c.swatch_radius),
        Stroke::new(t.core.border.thin, border),
        StrokeKind::Inside,
    );
    response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Button, enabled, label));
    if enabled {
        take_initial_focus(ui, &response);
        focus_ring(ui, rect, c.swatch_radius, &response, &t);
        if response.hovered() {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
    }
    let open_now = egui::Popup::is_id_open(ui.ctx(), popup_id);
    if enabled
        && response.has_focus()
        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        && open_now
    {
        egui::Popup::close_id(ui.ctx(), popup_id);
    }
    let mut changed = false;
    let frame = egui::Frame::new()
        .fill(c.popup_bg)
        .stroke(Stroke::new(t.core.border.thin, c.popup_border))
        .corner_radius(corner(c.popup_radius))
        .inner_margin(egui::Margin::same(t.components.menu.pad_x as i8))
        .shadow(c.popup_shadow);
    egui::Popup::from_response(&response)
        .id(popup_id)
        .open_memory(None)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .gap(2.0)
        .width(c.popup_w)
        .frame(frame)
        .show(|ui| {
            ui.set_min_width(c.popup_w - 2.0 * t.components.menu.pad_x);
            ui.spacing_mut().item_spacing.y = 3.0;
            for (index, channel) in ["R", "G", "B"].iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let mut v = color[index] as f64;
                    let slider = slider_core(ui, &mut v, 0.0..=1.0, 0.01, channel, 96.0, true);
                    let number = ui.add(
                        Number::new(&mut v)
                            .speed(0.01)
                            .range(0.0..=1.0)
                            .fixed_decimals(2)
                            .width(52.0),
                    );
                    if slider.changed() || number.changed() {
                        color[index] = v as f32;
                        changed = true;
                    }
                    let (lr, _) = ui.allocate_exact_size(vec2(12.0, 14.0), Sense::hover());
                    paint_in(
                        ui.painter(),
                        ui.ctx(),
                        lr,
                        channel,
                        TypeRole::Micro,
                        t.semantic.ink.secondary,
                        Align2::LEFT_CENTER,
                        true,
                    );
                });
            }
            // Hex field.
            let mut hex_text = format!(
                "#{:02X}{:02X}{:02X}",
                (color[0].clamp(0.0, 1.0) * 255.0).round() as u8,
                (color[1].clamp(0.0, 1.0) * 255.0).round() as u8,
                (color[2].clamp(0.0, 1.0) * 255.0).round() as u8,
            );
            let hex_id = popup_id.with("hex");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let hex_changed = text_input(
                    ui,
                    hex_id,
                    &mut hex_text,
                    TextInputOptions::new(c.hex_w)
                        .label("Hex colour")
                        .code(false),
                );
                if hex_changed.changed()
                    && let Some(parsed) = parse_hex(&hex_text)
                {
                    *color = parsed;
                    changed = true;
                }
                ui.label(
                    egui::RichText::new("Hex")
                        .font(TypeRole::Micro.font())
                        .color(t.semantic.ink.secondary),
                );
            });
            let swatch_color = tk::rgb_unit(color.map(|x| x.clamp(0.0, 1.0)));
            let preview = ui
                .allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover())
                .0;
            ui.painter().rect_filled(preview, corner(3.0), swatch_color);
            ui.painter().rect_stroke(
                preview,
                corner(3.0),
                Stroke::new(t.core.border.thin, c.popup_border),
                StrokeKind::Inside,
            );
        });
    // Close when the field loses focus by keyboard, or when disabled. A
    // pointer press inside the popup (sliders, the hex field) must not close
    // it; clicks outside are handled by the popup itself.
    let pointer_click = ui
        .ctx()
        .input(|i| i.pointer.any_down() || i.pointer.any_released() || i.pointer.any_click());
    if (!enabled || (response.lost_focus() && !pointer_click))
        && egui::Popup::is_id_open(ui.ctx(), popup_id)
    {
        egui::Popup::close_id(ui.ctx(), popup_id);
    }
    if changed {
        response.mark_changed();
    }
    response
}

fn parse_hex(text: &str) -> Option<[f32; 3]> {
    let hex = text.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0])
}

/// One stop of a gradient: a position 0..=1 and an RGB colour in 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    pub position: f32,
    pub color: [f32; 3],
}

/// A gradient field: a gradient bar with draggable stop handles, a colour
/// field for the selected stop, and keyboard control (Left/Right move the
/// stop, Shift moves further, Up/Down pick another stop, Insert/Delete add
/// or remove a stop). Returns the bar's response; `changed()` is true when
/// the stops changed.
pub fn gradient_field(
    ui: &mut Ui,
    stops: &mut Vec<GradientStop>,
    selected: &mut usize,
    label: &str,
    width: f32,
    enabled: bool,
) -> Response {
    let t = theme(ui);
    let c = &t.components.color;
    let enabled = enabled && ui.is_enabled();
    if stops.is_empty() {
        stops.push(GradientStop {
            position: 0.0,
            color: [0.0, 0.0, 0.0],
        });
        stops.push(GradientStop {
            position: 1.0,
            color: [1.0, 1.0, 1.0],
        });
    }
    if stops.len() == 1 {
        let first = stops[0];
        stops.push(GradientStop {
            position: 1.0,
            color: first.color,
        });
    }
    if *selected >= stops.len() {
        *selected = 0;
    }
    let width = width.max(96.0);
    let handle = c.gradient_stop.max(8.0);
    let bar_h = c.gradient_track.max(8.0);
    let total_h = bar_h + handle + 8.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, total_h), Sense::hover());
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let bar = Rect::from_min_max(
        pos2(rect.left() + handle * 0.5, rect.top() + 3.0),
        pos2(rect.right() - handle * 0.5, rect.top() + 3.0 + bar_h),
    );
    let x_of = |position: f32| bar.left() + bar.width() * position.clamp(0.0, 1.0);
    let pos_of = |x: f32| ((x - bar.left()) / bar.width().max(1.0)).clamp(0.0, 1.0);
    let sample = |stops: &[GradientStop], t01: f32| -> Color32 {
        let mut order: Vec<usize> = (0..stops.len()).collect();
        order.sort_by(|a, b| stops[*a].position.total_cmp(&stops[*b].position));
        let mut a = stops[order[0]];
        let mut b = stops[*order.last().unwrap()];
        for pair in order.windows(2) {
            let lo = stops[pair[0]];
            let hi = stops[pair[1]];
            if t01 >= lo.position && t01 <= hi.position {
                a = lo;
                b = hi;
                break;
            }
        }
        let span = (b.position - a.position).max(f32::EPSILON);
        let f = ((t01 - a.position) / span).clamp(0.0, 1.0);
        tk::rgb_unit([
            a.color[0] + (b.color[0] - a.color[0]) * f,
            a.color[1] + (b.color[1] - a.color[1]) * f,
            a.color[2] + (b.color[2] - a.color[2]) * f,
        ])
    };
    // Paint the gradient bar as thin columns.
    ui.painter()
        .rect_filled(bar, corner(bar_h * 0.5), c.checker_a);
    let columns = (bar.width() / 2.0).ceil().max(2.0) as usize;
    for i in 0..columns {
        let x0 = bar.left() + bar.width() * i as f32 / columns as f32;
        let x1 = bar.left() + bar.width() * (i + 1) as f32 / columns as f32;
        let col = sample(stops, (i as f32 + 0.5) / columns as f32);
        ui.painter().rect_filled(
            Rect::from_min_max(
                pos2(x0, bar.top() + 0.5),
                pos2(x1 + 0.5, bar.bottom() - 0.5),
            ),
            0.0,
            col,
        );
    }
    ui.painter().rect_stroke(
        bar,
        corner(bar_h * 0.5),
        Stroke::new(t.core.border.thin, c.swatch_border),
        StrokeKind::Inside,
    );
    let mut changed = false;
    // Stop handles: drag to move, click to select, double-click to remove.
    let mut handle_focus: Option<usize> = None;
    let mut remove_index: Option<usize> = None;
    for index in 0..stops.len() {
        let hx = x_of(stops[index].position);
        let hrect = Rect::from_center_size(
            pos2(hx, bar.bottom() + handle * 0.5 + 2.0),
            vec2(handle + 6.0, handle + 6.0),
        );
        let hid = id.with(("stop", index));
        let hresp = ui.interact(
            hrect,
            hid,
            if enabled {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            },
        );
        if enabled && hresp.double_clicked() && stops.len() > 2 {
            remove_index = Some(index);
            continue;
        }
        if enabled && (hresp.clicked() || hresp.dragged()) {
            *selected = index;
            if hresp.dragged()
                && let Some(p) = hresp.interact_pointer_pos()
            {
                let new_pos = pos_of(p.x);
                if (stops[index].position - new_pos).abs() > 1e-6 {
                    stops[index].position = new_pos;
                    changed = true;
                }
            }
            if hresp.clicked() {
                hresp.request_focus();
            }
        }
        if hresp.has_focus() {
            handle_focus = Some(index);
        }
    }
    if let Some(index) = remove_index {
        stops.remove(index);
        *selected = 0;
        changed = true;
    }
    // The bar itself: click selects the nearest stop, double-click adds one.
    let bar_id = id.with("bar");
    let bar_resp = ui.interact(
        bar.expand2(vec2(handle * 0.5, handle * 0.5 + 3.0)),
        bar_id,
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if enabled
        && bar_resp.clicked()
        && let Some(p) = bar_resp.interact_pointer_pos()
    {
        let pos = pos_of(p.x);
        if bar_resp.double_clicked() && stops.len() < 8 {
            let col = sample(stops, pos);
            stops.push(GradientStop {
                position: pos,
                color: [
                    col.r() as f32 / 255.0,
                    col.g() as f32 / 255.0,
                    col.b() as f32 / 255.0,
                ],
            });
            *selected = stops.len() - 1;
            changed = true;
        } else {
            let mut nearest = 0;
            let mut best = f32::MAX;
            for (index, stop) in stops.iter().enumerate() {
                let d = (stop.position - pos).abs();
                if d < best {
                    best = d;
                    nearest = index;
                }
            }
            *selected = nearest;
        }
        bar_resp.request_focus();
    }
    // Keyboard on the focused handle or on the bar.
    let key_id = handle_focus.map(|i| id.with(("stop", i))).unwrap_or(bar_id);
    let key_focused = handle_focus.is_some() || bar_resp.has_focus();
    if enabled && key_focused {
        lock_arrows(ui, key_id);
        let (dl, del, ins) = ui.input_mut(|i| {
            let mut dl = 0.0f32;
            if i.consume_key(Modifiers::SHIFT, Key::ArrowLeft)
                || i.consume_key(Modifiers::SHIFT, Key::ArrowDown)
            {
                dl -= 0.1;
            } else if i.consume_key(Modifiers::NONE, Key::ArrowLeft)
                || i.consume_key(Modifiers::NONE, Key::ArrowDown)
            {
                dl -= 0.01;
            }
            if i.consume_key(Modifiers::SHIFT, Key::ArrowRight)
                || i.consume_key(Modifiers::SHIFT, Key::ArrowUp)
            {
                dl += 0.1;
            } else if i.consume_key(Modifiers::NONE, Key::ArrowRight)
                || i.consume_key(Modifiers::NONE, Key::ArrowUp)
            {
                dl += 0.01;
            }
            let del = i.key_pressed(Key::Delete);
            let ins = i.key_pressed(Key::Insert);
            (dl, del, ins)
        });
        if dl != 0.0 {
            let idx = (*selected).min(stops.len() - 1);
            let new_pos = (stops[idx].position + dl).clamp(0.0, 1.0);
            if (new_pos - stops[idx].position).abs() > 1e-6 {
                stops[idx].position = new_pos;
                changed = true;
            }
        }
        if del && stops.len() > 2 {
            let idx = (*selected).min(stops.len() - 1);
            stops.remove(idx);
            *selected = 0;
            changed = true;
        }
        if ins && stops.len() < 8 {
            let idx = (*selected).min(stops.len() - 1);
            let position = ((stops[idx].position + 0.1).min(1.0) * 100.0).round() / 100.0;
            let color = stops[idx].color;
            stops.push(GradientStop { position, color });
            *selected = stops.len() - 1;
            changed = true;
        }
    }
    let _ = key_id;
    // Draw the handles on top.
    for (index, stop) in stops.iter().enumerate() {
        let hx = x_of(stop.position);
        let is_selected = index == *selected;
        let center = pos2(hx, bar.bottom() + handle * 0.5 + 2.0);
        let fill = tk::rgb_unit(stop.color.map(|x| x.clamp(0.0, 1.0)));
        let radius = if is_selected {
            handle * 0.5
        } else {
            handle * 0.38
        };
        ui.painter().circle_filled(center, radius + 1.5, c.popup_bg);
        ui.painter().circle_filled(center, radius, fill);
        let border = if is_selected {
            c.gradient_handle_selected
        } else {
            c.gradient_handle_border
        };
        ui.painter().circle_stroke(
            center,
            radius + 0.5,
            Stroke::new(t.core.border.thin, border),
        );
    }
    // The focus ring around the selected handle or the bar.
    if enabled && key_focused {
        if let Some(index) = handle_focus {
            let center = pos2(
                x_of(stops[index].position),
                bar.bottom() + handle * 0.5 + 2.0,
            );
            let ring_rect = Rect::from_center_size(center, vec2(handle + 4.0, handle + 4.0));
            let f = &t.semantic.focus;
            ui.painter().rect_stroke(
                ring_rect,
                corner(t.core.radius.sm),
                Stroke::new(f.width, f.color),
                StrokeKind::Outside,
            );
        } else {
            let f = &t.semantic.focus;
            ui.painter().rect_stroke(
                bar.expand(2.0),
                corner(bar_h * 0.5 + 2.0),
                Stroke::new(f.width, f.color),
                StrokeKind::Outside,
            );
        }
    }
    let mut resp = bar_resp;
    resp.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Slider, enabled, label));
    if changed {
        resp.mark_changed();
    }
    resp
}

// ---- badges and status pills -----------------------------------------------

/// Badge and status pill tones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
    Info,
}

impl Tone {
    fn colors(self, b: &tk::BadgeTokens) -> (Color32, Color32, Color32) {
        match self {
            Tone::Neutral => (b.neutral_bg, b.neutral_fg, b.neutral_border),
            Tone::Accent => (b.accent_bg, b.accent_fg, b.accent_border),
            Tone::Success => (b.success_bg, b.success_fg, b.success_border),
            Tone::Warning => (b.warning_bg, b.warning_fg, b.warning_border),
            Tone::Danger => (b.danger_bg, b.danger_fg, b.danger_border),
            Tone::Info => (b.info_bg, b.info_fg, b.info_border),
        }
    }
}

fn badge_impl(ui: &mut Ui, text: &str, tone: Tone, dot: bool, active: bool) -> Response {
    let t = theme(ui);
    let b = &t.components.badge;
    let (bg, fg, border) = tone.colors(b);
    let role = match tone {
        Tone::Neutral => None,
        Tone::Accent => Some(t.semantic.status.accent),
        Tone::Success => Some(t.semantic.status.success),
        Tone::Warning => Some(t.semantic.status.warning),
        Tone::Danger => Some(t.semantic.status.danger),
        Tone::Info => Some(t.semantic.status.info),
    };
    let (bg, fg, border, radius) = match t.components.tag_style {
        crate::ui::tokens::TagStyle::Soft => (bg, fg, border, corner(b.radius)),
        crate::ui::tokens::TagStyle::Outline => {
            let (fg, border) = match role {
                Some(role) => (role.text, role.border),
                None => (fg, border),
            };
            (Color32::TRANSPARENT, fg, border, corner(t.core.radius.sm))
        }
        crate::ui::tokens::TagStyle::Solid => match role {
            Some(role) => (role.fill, role.on, role.fill, corner(b.radius)),
            None => (
                t.semantic.ink.secondary,
                t.semantic.surface.raised,
                t.semantic.ink.secondary,
                corner(b.radius),
            ),
        },
    };
    let text_w = typography::measure(ui.ctx(), text, TypeRole::Micro);
    let dot_w = if dot { b.dot + b.gap } else { 0.0 };
    let w = (text_w + dot_w + 2.0 * b.pad_x).max(b.height);
    let (rect, _) = ui.allocate_exact_size(vec2(w, b.height), Sense::hover());
    ui.painter().rect_filled(rect, radius, bg);
    ui.painter().rect_stroke(
        rect,
        radius,
        Stroke::new(t.core.border.thin, border),
        StrokeKind::Inside,
    );
    let mut x = rect.left() + b.pad_x;
    if dot {
        let dot_color = if active { fg } else { border };
        ui.painter().circle_filled(
            pos2(x + b.dot * 0.5, rect.center().y),
            b.dot * 0.5,
            dot_color,
        );
        x += b.dot + b.gap;
    }
    let text_rect = Rect::from_min_max(
        pos2(x, rect.top()),
        pos2(rect.right() - b.pad_x, rect.bottom()),
    );
    paint_in(
        ui.painter(),
        ui.ctx(),
        text_rect,
        text,
        TypeRole::Micro,
        fg,
        Align2::LEFT_CENTER,
        true,
    );
    let badge_id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let response = ui.interact(rect, badge_id, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::Label, true, text));
    response
}

/// A small badge (no dot): counts, live tags and state words.
pub fn badge(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    badge_impl(ui, text, tone, false, false)
}

/// A status pill with a leading status dot.
pub fn status_pill(ui: &mut Ui, text: &str, tone: Tone, active: bool) -> Response {
    badge_impl(ui, text, tone, true, active)
}

/// A loading spinner (loading state primitive). Requests repaints so it
/// animates; at rest it draws the track and an accent arc.
pub fn spinner(ui: &mut Ui, label: &str) -> Response {
    let t = theme(ui);
    let c = &t.components.loading;
    let size = c.size;
    let text_w = if label.is_empty() {
        0.0
    } else {
        typography::measure(ui.ctx(), label, TypeRole::Caption) + c.gap
    };
    let (rect, _) = ui.allocate_exact_size(vec2(size + text_w, size.max(20.0)), Sense::hover());
    let center = pos2(rect.left() + size * 0.5, rect.center().y);
    let r = size * 0.5 - c.stroke * 0.5;
    let time = ui.input(|i| i.time) as f32;
    let start = (time * 4.0) % std::f32::consts::TAU;
    ui.painter()
        .circle_stroke(center, r, Stroke::new(c.stroke, c.track));
    let segments = 24;
    let sweep = std::f32::consts::TAU * 0.72;
    for i in 0..segments {
        let a0 = start + sweep * i as f32 / segments as f32;
        let a1 = start + sweep * (i + 1) as f32 / segments as f32;
        let color = c.arc.gamma_multiply(i as f32 / segments as f32);
        ui.painter().line_segment(
            [
                pos2(center.x + r * a0.cos(), center.y + r * a0.sin()),
                pos2(center.x + r * a1.cos(), center.y + r * a1.sin()),
            ],
            Stroke::new(c.stroke, color),
        );
    }
    if !label.is_empty() {
        let text_rect = Rect::from_min_max(
            pos2(center.x + size * 0.5 + c.gap, rect.top()),
            pos2(rect.right(), rect.bottom()),
        );
        paint_in(
            ui.painter(),
            ui.ctx(),
            text_rect,
            label,
            TypeRole::Caption,
            c.fg,
            Align2::LEFT_CENTER,
            true,
        );
    }
    ui.ctx().request_repaint();
    let spinner_id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let response = ui.interact(rect, spinner_id, Sense::hover());
    response
        .widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::ProgressIndicator, true, label));
    response
}
