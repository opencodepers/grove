//! Grove's primitive library: controls, overlays and layout pieces painted
//! from Tier 3 component tokens only.
//!
//! Every primitive supports default, hover, active, focus, disabled, error,
//! empty, loading, dense and comfortable states through the density and
//! component tokens. Keyboard rules are shared:
//!
//! * every control is reachable with Tab and shows a visible focus ring;
//! * Enter or Space activates buttons, toggles, checkboxes, switches and
//!   segments; arrows navigate menus, lists, tab bars, sliders and numbers;
//! * Escape closes overlays and dialogs, and focus returns to the control
//!   that opened them;
//! * modal dialogs trap focus until they close.

use crate::ui::tokens as tk;
use eframe::egui::{self, Id, Key, Modifiers, Order, Response, Stroke, StrokeKind, Ui};

pub mod controls;
pub mod layout;
pub mod overlays;

pub use controls::*;
pub use layout::*;
pub use overlays::*;

/// The active token theme.
pub fn theme(ui: &Ui) -> tk::Theme {
    tk::tokens(ui)
}

/// The active token theme from a context.
pub fn theme_of(ctx: &egui::Context) -> tk::Theme {
    tk::of(ctx)
}

/// Round corner radius helper.
pub fn corner(radius: f32) -> egui::CornerRadius {
    egui::CornerRadius::same(radius.max(0.0).round() as u8)
}

/// The temporary key for the dialog initial-focus handshake.
fn dialog_focus_key() -> Id {
    Id::unique("grove/kit/dialog_first_focus")
}

/// Mark that the next focusable primitive inside a foreground overlay takes
/// focus. Dialogs and drawers call this right before building their content.
pub(crate) fn arm_initial_focus(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(dialog_focus_key(), true));
}

fn pending_focus_key() -> Id {
    Id::unique("grove/kit/pending_focus")
}

/// Ask the widget with `id` to take focus the next time it is drawn. Used
/// when an overlay closes so focus returns to the control that opened it.
pub fn request_focus_when_drawn(ctx: &egui::Context, id: Id) {
    ctx.data_mut(|d| d.insert_temp(pending_focus_key(), Some(id)));
    ctx.request_repaint();
}

/// Called by every focusable primitive. A widget named as the pending
/// focus target takes focus when drawn; otherwise, when the initial-focus
/// flag is armed and the primitive is drawn in a foreground overlay, it
/// takes focus once.
pub fn take_initial_focus(ui: &Ui, response: &Response) {
    let pending = ui
        .ctx()
        .data(|d| d.get_temp::<Option<Id>>(pending_focus_key()))
        .flatten();
    if pending == Some(response.id) {
        ui.ctx()
            .data_mut(|d| d.insert_temp(pending_focus_key(), Option::<Id>::None));
        response.request_focus();
        return;
    }
    if ui.layer_id().order != Order::Foreground {
        return;
    }
    let pending = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(dialog_focus_key()).unwrap_or(false));
    if pending {
        ui.ctx()
            .data_mut(|d| d.insert_temp(dialog_focus_key(), false));
        response.request_focus();
    }
}

/// Locks the arrow keys to `id` while it has focus, so arrow presses act
/// on the widget instead of moving focus to a neighbour.
pub fn lock_arrows(ui: &Ui, id: Id) {
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            id,
            egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            },
        );
    });
}

/// Read and clear the pending initial-focus flag. Used by a container that
/// wants to skip its first focusable widget.
pub fn take_pending_initial_focus(ctx: &egui::Context) -> bool {
    let pending = ctx.data(|d| d.get_temp::<bool>(dialog_focus_key()).unwrap_or(false));
    if pending {
        ctx.data_mut(|d| d.insert_temp(dialog_focus_key(), false));
    }
    pending
}

/// Draw a 2 px focus ring outside `rect` when `response` has keyboard focus.
/// Returns true when the ring was drawn.
pub fn focus_ring(
    ui: &Ui,
    rect: egui::Rect,
    radius: f32,
    response: &Response,
    t: &tk::Theme,
) -> bool {
    if !response.has_focus() {
        return false;
    }
    let f = &t.semantic.focus;
    let rr = corner(radius + f.offset);
    // A 1 px gap in the panel colour separates the ring from the control and
    // from any neighbour, so the ring stays crisp at every DPI.
    let gap = rect.expand(f.offset * 0.5 + 0.5);
    if f.gap != egui::Color32::TRANSPARENT {
        ui.painter().rect_stroke(
            gap,
            corner(radius + f.offset * 0.5),
            Stroke::new(f.offset.max(1.0), f.gap),
            StrokeKind::Outside,
        );
    }
    ui.painter().rect_stroke(
        rect.expand(f.offset),
        rr,
        Stroke::new(f.width, f.color),
        StrokeKind::Outside,
    );
    true
}

/// Enter or Space on a focused control.
pub fn key_activated(ui: &Ui, response: &Response) -> bool {
    if !response.has_focus() {
        return false;
    }
    ui.input_mut(|i| {
        i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::Space)
    })
}

/// Consume one of the arrow keys, plus Home and End, for list navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavKey {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
}

/// Read and consume a navigation key if it was pressed this frame.
pub fn take_nav_key(ui: &Ui, horizontal: bool, wrap: bool) -> Option<(NavKey, bool, bool)> {
    // Returns the key, whether Shift was held, and whether Ctrl was held.
    let keys: &[(NavKey, Key)] = if horizontal {
        &[
            (NavKey::Left, Key::ArrowLeft),
            (NavKey::Right, Key::ArrowRight),
            (NavKey::Up, Key::ArrowUp),
            (NavKey::Down, Key::ArrowDown),
            (NavKey::Home, Key::Home),
            (NavKey::End, Key::End),
        ]
    } else {
        &[
            (NavKey::Up, Key::ArrowUp),
            (NavKey::Down, Key::ArrowDown),
            (NavKey::Left, Key::ArrowLeft),
            (NavKey::Right, Key::ArrowRight),
            (NavKey::Home, Key::Home),
            (NavKey::End, Key::End),
        ]
    };
    let _ = wrap;
    ui.input_mut(|i| {
        // Most specific modifiers first: `consume_key` ignores extra Shift
        // and Alt on a plainer match.
        for (nav, key) in keys {
            if i.consume_key(Modifiers::SHIFT, *key) {
                return Some((*nav, true, false));
            }
            if i.consume_key(Modifiers::COMMAND, *key) {
                return Some((*nav, false, true));
            }
            if i.consume_key(Modifiers::NONE, *key) {
                return Some((*nav, false, false));
            }
        }
        None
    })
}

/// Deferred focus: request focus for `id` at the start of the next frame.
/// Used when an overlay closes so focus lands back on its trigger.
pub fn request_focus_next(ctx: &egui::Context, id: Id) {
    ctx.memory_mut(|m| m.request_focus(id));
}
