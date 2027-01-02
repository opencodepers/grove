//! The interface entry point. The window and the offscreen renderer both call
//! [`build`], so they draw the same panels, sections and controls.

use crate::app::AppState;
use eframe::egui;

/// Draw the whole Grove interface into `ui`.
pub fn build(ui: &mut egui::Ui, state: &mut AppState) {
    state.show(ui);
}

pub mod authoring;
pub mod export_panel;
pub mod kit;
pub mod leaf_editor;
pub mod panels;
pub mod plant_arch;

/// Height of the node settings area under the graph. Six rows of 20 px, the
/// title and the scrollbar.
pub const SETTINGS_HEIGHT: f32 = 150.0;
pub mod settings_screen;
pub mod shell;
pub mod studio;
pub mod tokens;
pub mod typography;
pub mod widgets;
pub mod workbench;
mod zones_panel;
