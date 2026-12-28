//! Overlays: menus, tooltips, toasts, modal dialogs, confirm dialogs, drawers
//! and flying panels. Escape closes every overlay; modal dialogs trap focus
//! and every overlay returns focus to the control that opened it.

use super::{corner, focus_ring, key_activated, take_initial_focus, theme, theme_of};
use crate::theme::TypeRole;
use crate::ui::tokens as tk;
use crate::ui::typography::{self, paint_in};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, Id, InnerResponse, Key, Modifiers, Order, Rect, Response,
    Sense, Stroke, Ui, WidgetInfo, pos2, vec2,
};

/// Which side a drawer slides in from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawerSide {
    Left,
    Right,
}

// ---- menu items and tooltips ----------------------------------------------

/// One row of a dropdown or context menu with hover, focus, disabled and
/// checked states. Enter or Space activates it; arrows are handled by the
/// caller's list of items.
pub fn menu_item(ui: &mut Ui, text: &str, shortcut: &str, enabled: bool) -> Response {
    let t = theme(ui);
    let m = &t.components.menu;
    let enabled = enabled && ui.is_enabled();
    let width = ui.available_width().max(m.min_width - 2.0 * m.pad_x);
    let (rect, _) = ui.allocate_exact_size(vec2(width, m.item_h), Sense::hover());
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
    let hovered = enabled && (response.hovered() || response.has_focus());
    if hovered {
        ui.painter()
            .rect_filled(rect, corner(t.core.radius.sm), m.hover_bg);
    }
    let fg = if !enabled {
        m.fg_disabled
    } else if hovered {
        m.hover_fg
    } else {
        m.fg
    };
    let shortcut_w = if shortcut.is_empty() {
        0.0
    } else {
        typography::measure(ui.ctx(), shortcut, TypeRole::Micro) + m.gap + 8.0
    };
    let text_rect = Rect::from_min_max(
        pos2(rect.left() + 6.0, rect.top()),
        pos2(rect.right() - 6.0 - shortcut_w, rect.bottom()),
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
    if !shortcut.is_empty() {
        let sc_rect = Rect::from_min_max(
            pos2(rect.right() - shortcut_w, rect.top()),
            pos2(rect.right() - 6.0, rect.bottom()),
        );
        paint_in(
            ui.painter(),
            ui.ctx(),
            sc_rect,
            shortcut,
            TypeRole::Micro,
            if enabled {
                m.shortcut_fg
            } else {
                m.fg_disabled
            },
            Align2::RIGHT_CENTER,
            true,
        );
    }
    response.widget_info(|| WidgetInfo::labeled(egui::accesskit::Role::MenuItem, enabled, text));
    if enabled {
        take_initial_focus(ui, &response);
        if response.clicked() {
            response.request_focus();
        }
        if response.has_focus() {
            focus_ring(ui, rect, t.core.radius.sm, &response, &t);
        } else {
            response = response.on_hover_cursor(CursorIcon::PointingHand);
        }
        if key_activated(ui, &response) {
            response.mark_changed();
        }
    }
    response
}

/// A separator line inside a menu.
pub fn menu_separator(ui: &mut Ui) {
    let t = theme(ui);
    let m = &t.components.menu;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
    ui.painter().rect_filled(
        Rect::from_min_max(
            pos2(rect.left(), rect.center().y - 0.5),
            pos2(rect.right(), rect.center().y + 0.5),
        ),
        0.0,
        m.separator,
    );
}

/// A styled tooltip: a bordered plate with the tooltip tokens. Attach it to
/// any response; hovering shows the text for keyboard and pointer users.
pub fn tooltip(response: Response, text: impl Into<String>) -> Response {
    let text = text.into();
    let t = theme_of(&response.ctx);
    let c = &t.components.tooltip;
    response.on_hover_ui(|ui| {
        ui.set_max_width(c.max_width);
        ui.set_min_width(
            (typography::measure(ui.ctx(), &text, TypeRole::Caption) + 2.0).min(c.max_width),
        );
        ui.add(
            egui::Label::new(
                egui::RichText::new(text)
                    .font(TypeRole::Caption.font())
                    .color(c.fg),
            )
            .wrap(),
        );
    })
}

// ---- toasts ----------------------------------------------------------------

/// Toast tone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Danger,
}

impl ToastKind {
    fn tone(self, c: &tk::ToastTokens) -> Color32 {
        match self {
            ToastKind::Info => c.info,
            ToastKind::Success => c.success,
            ToastKind::Warning => c.warning,
            ToastKind::Danger => c.danger,
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            ToastKind::Info => "i",
            ToastKind::Success => "✓",
            ToastKind::Warning => "!",
            ToastKind::Danger => "×",
        }
    }
}

/// One toast in the stack.
#[derive(Clone, Debug)]
pub struct Toast {
    pub id: u64,
    pub kind: ToastKind,
    pub title: String,
    pub body: String,
    /// Time of creation in egui's input clock (seconds).
    pub created: f64,
    /// Seconds before the toast dismisses itself.
    pub duration: f64,
}

/// The toast stack. Lives in `AppState`; panels call `success`, `info`,
/// `warning` or `danger` and `show` draws the stack in the corner of the
/// screen.
#[derive(Clone, Debug, Default)]
pub struct ToastHost {
    pub toasts: Vec<Toast>,
    next_id: u64,
}

impl ToastHost {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a toast. The newest toast sits on top of the stack.
    pub fn push(
        &mut self,
        kind: ToastKind,
        title: impl Into<String>,
        body: impl Into<String>,
        now: f64,
    ) {
        self.next_id += 1;
        let toast = Toast {
            id: self.next_id,
            kind,
            title: title.into(),
            body: body.into(),
            created: now,
            duration: 6.0,
        };
        self.toasts.push(toast);
        // Keep the stack short: at most four toasts are visible at once.
        while self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn info(&mut self, title: impl Into<String>, body: impl Into<String>, now: f64) {
        self.push(ToastKind::Info, title, body, now);
    }
    pub fn success(&mut self, title: impl Into<String>, body: impl Into<String>, now: f64) {
        self.push(ToastKind::Success, title, body, now);
    }
    pub fn warning(&mut self, title: impl Into<String>, body: impl Into<String>, now: f64) {
        self.push(ToastKind::Warning, title, body, now);
    }
    pub fn danger(&mut self, title: impl Into<String>, body: impl Into<String>, now: f64) {
        self.push(ToastKind::Danger, title, body, now);
    }

    pub fn dismiss(&mut self, id: u64) {
        self.toasts.retain(|toast| toast.id != id);
    }

    /// Drop the toasts whose time has run out. Returns true while any toast
    /// is still shown.
    pub fn tick(&mut self, now: f64) -> bool {
        self.toasts
            .retain(|toast| now - toast.created < toast.duration);
        !self.toasts.is_empty()
    }

    /// Draw the stack. Returns the number of toasts drawn.
    pub fn show(&mut self, ctx: &egui::Context, now: f64) -> usize {
        self.tick(now);
        if self.toasts.is_empty() {
            return 0;
        }
        let t = theme_of(ctx);
        let c = &t.components.toast;
        let mut dismissed: Vec<u64> = Vec::new();
        let area = egui::Area::new(Id::unique("grove_toast_stack"))
            .order(Order::Tooltip)
            .anchor(Align2::RIGHT_BOTTOM, vec2(-10.0, -10.0))
            .interactable(true);
        let shown = area.show(ctx, |ui| {
            ui.set_width(c.width);
            ui.spacing_mut().item_spacing.y = c.gap;
            // Newest on top.
            let toasts: Vec<Toast> = self.toasts.iter().rev().cloned().collect();
            for toast in &toasts {
                let frame = egui::Frame::new()
                    .fill(c.bg)
                    .stroke(Stroke::new(t.core.border.thin, c.border))
                    .corner_radius(corner(c.radius))
                    .inner_margin(egui::Margin::symmetric(c.pad_x as i8, c.pad_y as i8))
                    .shadow(c.shadow);
                let response = frame.show(ui, |ui| {
                    ui.set_width(c.width - 2.0 * c.pad_x);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = c.gap;
                        let tone = toast.kind.tone(c);
                        // Tone mark.
                        let (mark, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                        ui.painter().circle_filled(mark.center(), 8.0, tone);
                        ui.painter().text(
                            mark.center(),
                            Align2::CENTER_CENTER,
                            toast.kind.glyph(),
                            TypeRole::Micro.font(),
                            c.bg,
                        );
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(&toast.title)
                                        .font(TypeRole::BodyStrong.font())
                                        .color(c.title_fg),
                                )
                                .truncate(),
                            );
                            if !toast.body.is_empty() {
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&toast.body)
                                            .font(TypeRole::Caption.font())
                                            .color(c.fg),
                                    )
                                    .wrap(),
                                );
                            }
                        });
                        // Close button: token-drawn, keyboard reachable.
                        let close_id = Id::unique(("grove_toast_close", toast.id));
                        let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                        let mut close = ui.interact(rect, close_id, Sense::click());
                        let hovered = close.hovered();
                        if hovered {
                            ui.painter()
                                .rect_filled(rect, corner(4.0), c.close_bg_hover);
                        }
                        let x = rect.center();
                        let stroke = Stroke::new(1.4, c.title_fg);
                        ui.painter()
                            .line_segment([x + vec2(-3.5, -3.5), x + vec2(3.5, 3.5)], stroke);
                        ui.painter()
                            .line_segment([x + vec2(-3.5, 3.5), x + vec2(3.5, -3.5)], stroke);
                        close.widget_info(|| {
                            WidgetInfo::labeled(
                                egui::accesskit::Role::Button,
                                true,
                                "Dismiss notification",
                            )
                        });
                        focus_ring(ui, rect, 4.0, &close, &t);
                        if hovered {
                            close = close.on_hover_cursor(CursorIcon::PointingHand);
                        }
                        if close.clicked() || key_activated(ui, &close) {
                            dismissed.push(toast.id);
                        }
                    });
                });
                let _ = response;
            }
        });
        let _ = shown;
        for id in dismissed {
            self.dismiss(id);
        }
        let count = self.toasts.len();
        if count > 0 {
            // Repaint so expired toasts leave on time.
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        count
    }
}

// ---- dialogs ---------------------------------------------------------------

/// What happened to a dialog or drawer this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct OverlayOutcome<R> {
    /// Still open after this frame.
    pub open: bool,
    /// The content's return value while open.
    pub inner: Option<R>,
    /// The user dismissed it (Escape, backdrop, close button or close request).
    pub dismissed: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct OverlayMemory {
    was_open: bool,
    previous_focus: Option<Id>,
}

fn overlay_memory(ctx: &egui::Context, id: Id) -> OverlayMemory {
    ctx.data(|d| d.get_temp::<OverlayMemory>(id.with("grove_overlay_memory")))
        .unwrap_or_default()
}

fn set_overlay_memory(ctx: &egui::Context, id: Id, memory: OverlayMemory) {
    ctx.data_mut(|d| d.insert_temp(id.with("grove_overlay_memory"), memory));
}

/// Restore focus when an overlay closes. Returns true when focus was
/// restored on this frame.
fn close_overlay(ctx: &egui::Context, id: Id) -> bool {
    let memory = overlay_memory(ctx, id);
    if memory.was_open {
        if let Some(previous) = memory.previous_focus {
            crate::ui::kit::request_focus_when_drawn(ctx, previous);
        }
        set_overlay_memory(
            ctx,
            id,
            OverlayMemory {
                was_open: false,
                previous_focus: None,
            },
        );
        // Repaint so the restored focus is visible on the very next frame.
        ctx.request_repaint();
        true
    } else {
        false
    }
}

/// Remember the focused control and arm the initial focus of a newly opened
/// overlay.
fn open_overlay(ctx: &egui::Context, id: Id) {
    let memory = overlay_memory(ctx, id);
    if !memory.was_open {
        set_overlay_memory(
            ctx,
            id,
            OverlayMemory {
                was_open: true,
                previous_focus: ctx.memory(|m| m.focused()),
            },
        );
        crate::ui::kit::arm_initial_focus(ctx);
    }
}

fn dialog_frame(t: &tk::Theme) -> egui::Frame {
    let d = &t.components.dialog;
    egui::Frame::new()
        .fill(d.bg)
        .stroke(Stroke::new(t.core.border.thin, d.border))
        .corner_radius(corner(d.radius))
        .inner_margin(egui::Margin::same(d.pad as i8))
        .shadow(d.shadow)
}

/// A modal dialog: a scrim blocks the rest of the window, focus stays inside
/// until the dialog closes, Escape or a backdrop click dismisses it, and
/// focus returns to the control that opened it. Titling and body layout come
/// from the dialog tokens.
pub fn dialog<R>(
    ctx: &egui::Context,
    id: Id,
    open: bool,
    title: &str,
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> OverlayOutcome<R> {
    if !open {
        close_overlay(ctx, id);
        return OverlayOutcome {
            open: false,
            inner: None,
            dismissed: false,
        };
    }
    let t = theme_of(ctx);
    let d = &t.components.dialog;
    open_overlay(ctx, id);
    let width = width.clamp(d.min_width, d.max_width);
    let mut inner = None;
    let mut dismissed = false;
    let modal = egui::Modal::new(id)
        .backdrop_color(d.scrim)
        .frame(dialog_frame(&t))
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.set_min_width(width);
            ui.set_max_width(width);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = d.gap;
                let title_color = d.title_fg;
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(title)
                            .font(TypeRole::Heading.font())
                            .color(title_color),
                    )
                    .truncate(),
                );
                let body = add(ui);
                inner = Some(body);
            });
        });
    if modal.should_close() {
        dismissed = true;
        close_overlay(ctx, id);
    }
    OverlayOutcome {
        open: !dismissed,
        inner,
        dismissed,
    }
}

/// The result of a confirm dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmOutcome {
    /// Still waiting for an answer.
    Open,
    /// The confirm button was chosen.
    Confirmed,
    /// Cancel, Escape or a backdrop click dismissed the dialog.
    Cancelled,
}

/// A confirm dialog: a title, a message, a Cancel button and a confirm
/// button. Cancel takes focus first so Enter never confirms by accident; Esc
/// cancels; Tab stays inside; focus returns on close.
pub fn confirm_dialog(
    ctx: &egui::Context,
    id: Id,
    open: bool,
    title: &str,
    message: &str,
    confirm_label: &str,
    danger: bool,
) -> ConfirmOutcome {
    if !open {
        close_overlay(ctx, id);
        return ConfirmOutcome::Open;
    }
    let t = theme_of(ctx);
    let d = &t.components.dialog;
    let mut confirmed = false;
    let stopped = std::cell::Cell::new(false);
    let outcome = dialog(ctx, id, true, title, 360.0, |ui| {
        ui.add(
            egui::Label::new(
                egui::RichText::new(message)
                    .font(TypeRole::Body.font())
                    .color(d.fg),
            )
            .wrap(),
        );
        ui.add_space(4.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let kind = if danger {
                super::ButtonKind::Danger
            } else {
                super::ButtonKind::Primary
            };
            // Cancel must take the initial focus, so the confirm button is
            // drawn without consuming it.
            let armed = super::take_pending_initial_focus(ui.ctx());
            if super::button_sized(ui, confirm_label, kind, 104.0).clicked() {
                confirmed = true;
                stopped.set(true);
            }
            if armed {
                super::arm_initial_focus(ui.ctx());
            }
            if super::button_sized(ui, "Cancel", super::ButtonKind::Secondary, 84.0).clicked() {
                stopped.set(true);
            }
        });
    });
    if confirmed {
        CloseMarker::close(ctx, id);
        ConfirmOutcome::Confirmed
    } else if stopped.get() || outcome.dismissed || !outcome.open {
        CloseMarker::close(ctx, id);
        // `stopped` with no confirm means Cancel was chosen.
        ConfirmOutcome::Cancelled
    } else {
        ConfirmOutcome::Open
    }
}

/// Small helper so confirm/drawer closers share the focus-restore path.
struct CloseMarker;

impl CloseMarker {
    fn close(ctx: &egui::Context, id: Id) {
        close_overlay(ctx, id);
    }
}

/// A non-modal drawer that slides in from the left or right edge. Escape or
/// the close button dismisses it; focus moves into the drawer when it opens
/// and returns to the opener when it closes.
pub fn drawer<R>(
    ctx: &egui::Context,
    id: Id,
    side: DrawerSide,
    open: bool,
    title: &str,
    add: impl FnOnce(&mut Ui) -> R,
) -> OverlayOutcome<R> {
    if !open {
        close_overlay(ctx, id);
        return OverlayOutcome {
            open: false,
            inner: None,
            dismissed: false,
        };
    }
    let t = theme_of(ctx);
    let c = &t.components.drawer;
    open_overlay(ctx, id);
    let screen = ctx.content_rect();
    let anchor = match side {
        DrawerSide::Left => Align2::LEFT_TOP,
        DrawerSide::Right => Align2::RIGHT_TOP,
    };
    let area = egui::Area::new(id.with("grove_drawer"))
        .order(Order::Foreground)
        .anchor(anchor, vec2(0.0, 0.0))
        .interactable(true);
    let frame = egui::Frame::new()
        .fill(c.bg)
        .stroke(Stroke::new(t.core.border.thin, c.border))
        .corner_radius(corner(c.radius))
        .inner_margin(egui::Margin::same(c.pad as i8))
        .shadow(c.shadow);
    let mut inner = None;
    let mut dismissed = false;
    let shown = area.show(ctx, |ui| {
        frame.show(ui, |ui| {
            ui.set_width(c.width - 2.0 * c.pad);
            ui.set_min_height((screen.height() - 16.0).max(120.0));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.horizontal(|ui| {
                    let title_color = c.title_fg;
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(title)
                                .font(TypeRole::Heading.font())
                                .color(title_color),
                        )
                        .truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let close_id = id.with("grove_drawer_close");
                        let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                        let mut close = ui.interact(rect, close_id, Sense::click());
                        if close.hovered() {
                            ui.painter()
                                .rect_filled(rect, corner(4.0), t.semantic.surface.hover);
                        }
                        let x = rect.center();
                        let stroke = Stroke::new(1.5, c.title_fg);
                        ui.painter()
                            .line_segment([x + vec2(-4.0, -4.0), x + vec2(4.0, 4.0)], stroke);
                        ui.painter()
                            .line_segment([x + vec2(-4.0, 4.0), x + vec2(4.0, -4.0)], stroke);
                        close.widget_info(|| {
                            WidgetInfo::labeled(egui::accesskit::Role::Button, true, "Close drawer")
                        });
                        focus_ring(ui, rect, 4.0, &close, &t);
                        if close.hovered() {
                            close = close.on_hover_cursor(CursorIcon::PointingHand);
                        }
                        if close.clicked() || key_activated(ui, &close) {
                            dismissed = true;
                        }
                    });
                });
                let (line, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().rect_filled(line, 0.0, c.border);
                // The first focusable in the body takes the initial focus.
                crate::ui::kit::arm_initial_focus(ctx);
                inner = Some(add(ui));
            });
        });
    });
    let _ = shown;
    if !dismissed
        && !egui::Popup::is_any_open(ctx)
        && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
    {
        dismissed = true;
    }
    if dismissed {
        close_overlay(ctx, id);
    }
    OverlayOutcome {
        open: !dismissed,
        inner,
        dismissed,
    }
}

// ---- flying panels ---------------------------------------------------------

/// A movable, floating panel (egui window) with the flying-panel token frame:
/// title bar, border, radius and shadow. Use it for the Season, Growth,
/// Shader, Wind, About and other floating windows.
pub struct FlyingPanel<'a> {
    id: Id,
    title: &'a str,
    open: &'a mut bool,
    resizable: bool,
    width: f32,
    height: Option<f32>,
    fixed: Option<[f32; 2]>,
    pos: Option<egui::Pos2>,
}

impl<'a> FlyingPanel<'a> {
    pub fn new(id: Id, title: &'a str, open: &'a mut bool) -> Self {
        Self {
            id,
            title,
            open,
            resizable: false,
            width: 340.0,
            height: None,
            fixed: None,
            pos: None,
        }
    }
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }
    pub fn fixed_size(mut self, size: [f32; 2]) -> Self {
        self.fixed = Some(size);
        self
    }
    pub fn pos(mut self, pos: egui::Pos2) -> Self {
        self.pos = Some(pos);
        self
    }
    pub fn show<R>(
        self,
        ctx: &egui::Context,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> Option<InnerResponse<Option<R>>> {
        let t = theme_of(ctx);
        let c = &t.components.flying;
        let frame = egui::Frame::new()
            .fill(c.bg)
            .stroke(Stroke::new(t.core.border.thin, c.border))
            .corner_radius(corner(c.radius))
            .inner_margin(egui::Margin::same(c.pad as i8))
            .shadow(c.shadow);
        let mut window = egui::Window::new(self.title)
            .id(self.id)
            .open(&mut *self.open)
            .collapsible(false)
            .resizable(self.resizable)
            .frame(frame)
            .default_width(self.width);
        if let Some(height) = self.height {
            window = window.default_height(height);
        }
        if let Some(size) = self.fixed {
            window = window.fixed_size(size);
        }
        if let Some(pos) = self.pos {
            window = window.default_pos(pos);
        }
        window.show(ctx, add)
    }
}

/// A one-line empty state: an optional action button under the message.
/// Returns true when the action was clicked.
pub fn empty_state(ui: &mut Ui, title: &str, message: &str, action: Option<&str>) -> bool {
    let t = theme(ui);
    let c = &t.components.empty;
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        ui.add_space(c.pad);
        // A simple ring-and-dot glyph drawn with the tokens.
        let (mark, _) = ui.allocate_exact_size(vec2(c.icon_size, c.icon_size), Sense::hover());
        let center = mark.center();
        let r = c.icon_size * 0.5;
        ui.painter()
            .circle_stroke(center, r - 1.0, Stroke::new(1.5, c.icon));
        ui.painter().line_segment(
            [
                pos2(center.x - r * 0.4, center.y),
                pos2(center.x + r * 0.4, center.y),
            ],
            Stroke::new(1.5, c.icon),
        );
        ui.add_space(c.gap);
        ui.add(
            egui::Label::new(
                egui::RichText::new(title)
                    .font(TypeRole::BodyStrong.font())
                    .color(c.title_fg),
            )
            .truncate(),
        );
        if !message.is_empty() {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(message)
                        .font(TypeRole::Caption.font())
                        .color(c.fg),
                )
                .wrap(),
            );
        }
        if let Some(action) = action {
            ui.add_space(c.gap);
            if super::button(ui, action, super::ButtonKind::Secondary).clicked() {
                clicked = true;
            }
        }
        ui.add_space(c.pad);
    });
    clicked
}

/// A loading state: a spinner and a short label inside a padded plate.
pub fn loading_state(ui: &mut Ui, label: &str) -> Response {
    let t = theme(ui);
    let c = &t.components.loading;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, c.size + 16.0), Sense::hover());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(
        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
    ));
    super::spinner(&mut child, label)
}

/// A scroll hint divider with a grab handle used between overlay sections.
pub fn overlay_divider(ui: &mut Ui) {
    let t = theme(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
    ui.painter().rect_filled(
        Rect::from_min_max(
            pos2(rect.left(), rect.center().y - 0.5),
            pos2(rect.right(), rect.center().y + 0.5),
        ),
        0.0,
        t.semantic.border.subtle,
    );
}

/// The handshake used by tests: whether a dialog was open in this context
/// (reads the same memory the dialog uses).
pub fn overlay_is_open(ctx: &egui::Context, id: Id) -> bool {
    overlay_memory(ctx, id).was_open
}

/// A small centred status plate for loading overlays (export in progress).
pub fn busy_plate(ctx: &egui::Context, id: Id, label: &str) {
    let t = theme_of(ctx);
    let area = egui::Area::new(id.with("grove_busy"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .interactable(false);
    area.show(ctx, |ui| {
        egui::Frame::new()
            .fill(t.components.dialog.bg)
            .stroke(Stroke::new(t.core.border.thin, t.components.dialog.border))
            .corner_radius(corner(t.components.dialog.radius))
            .inner_margin(egui::Margin::same(14))
            .shadow(t.components.dialog.shadow)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    super::spinner(ui, "");
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(label)
                                .font(TypeRole::Body.font())
                                .color(t.components.dialog.fg),
                        )
                        .truncate(),
                    );
                });
            });
    });
}
