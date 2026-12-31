//! The game export controls inside the Output panel.

use crate::app::AppState;
use crate::game_export::GameExportFormat;
use crate::theme;
use crate::theme::Theme;
use eframe::egui;

pub(super) fn game_export_section(ui: &mut egui::Ui, state: &mut AppState, theme: &Theme) {
    let atlas = crate::tree::leaf_atlas::LeafAtlas::report_for(&state.materials);
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(atlas.label())
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        )
        .on_hover_text("The leaf textures packed into one atlas, before the export.");
    });
    ui.horizontal_wrapped(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(format!(
                "Tree {} tris · leaves {} tris",
                state.stats.total(),
                state.stats.leaf_tris
            ))
            .font(theme::caption())
            .color(theme.palette.text_muted),
        )
        .on_hover_text("The current tree and leaf triangle counts before the export.");
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new("Game export")
                .font(theme::body())
                .font(theme::body_strong())
                .color(theme.palette.text_primary),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(10.0);
            let mut format = state.export_format;
            let options: Vec<(GameExportFormat, &str)> = GameExportFormat::ALL
                .iter()
                .map(|f| (*f, f.label()))
                .collect();
            let response =
                crate::ui::kit::select(ui, &mut format, &options, 136.0, true, "Export format");
            if format != state.export_format {
                state.export_format = format;
            }
            let _ = response.on_hover_text(
                "Only glTF 2.0 (.glb) is written now. More formats can be added here.",
            );
        });
    });

    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new("Path")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        // Fit the field inside the row: the remaining width after the label,
        // less the item gap and the panel's inner margin. A long path shows a
        // leading-ellipsis summary while idle instead of clipping at the frame
        // edge, and scrolls in the editable text on focus.
        let width = (ui.available_width() - ui.spacing().item_spacing.x - 2.0).max(60.0);
        crate::ui::kit::text_field_with(
            ui,
            &mut state.export_path,
            crate::ui::kit::TextInputOptions::new(width)
                .code(true)
                .idle_ellipsis(true)
                .label("Export path"),
        )
        .on_hover_text("The .glb file to write. The billboard atlas PNG goes beside it.");
    });

    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(
            egui::RichText::new("LODs")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        crate::ui::kit::checkbox(ui, &mut state.export_lod0, "LOD0")
            .on_hover_text("Full tree mesh in the .glb.");
        crate::ui::kit::checkbox(ui, &mut state.export_lod1, "LOD1")
            .on_hover_text("First reduced mesh in the .glb.");
        crate::ui::kit::checkbox(ui, &mut state.export_lod2, "LOD2")
            .on_hover_text("Lightest tree mesh in the .glb.");
        crate::ui::kit::checkbox(ui, &mut state.export_billboard, "Billboard").on_hover_text(
            "Baked 2x2 billboard plane as the last LOD, with the atlas PNG beside the .glb.",
        );
    });

    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new("Drop")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        ui.spacing_mut().slider_width = (ui.available_width() - 48.0).clamp(48.0, 150.0);
        crate::ui::kit::slider_inline(
            ui,
            &mut state.export_drop,
            0.0..=1.0,
            ui.spacing().slider_width,
        )
        .on_hover_text("How much detail the LODs drop. 0% keeps full detail; 100% drops the most.");
        ui.label(
            egui::RichText::new(format!("{:.0}%", state.export_drop * 100.0))
                .font(theme::caption())
                .color(theme.palette.text_muted),
        );
    });

    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        let running = state.game_export_running();
        let label = if running { "Exporting…" } else { "Export" };
        let button = egui::Button::new(
            egui::RichText::new(label)
                .font(theme::caption())
                .font(crate::theme::medium(11.0)),
        )
        .min_size(egui::vec2(84.0, 24.0));
        if ui
            .add_enabled(!running, button)
            .on_hover_text("Write the .glb with the ticked LODs and the billboard atlas.")
            .clicked()
        {
            state.start_game_export();
        }
    });

    let running = state.game_export_running();
    let (text, color) = if running {
        let progress = if state.export_progress.is_empty() {
            "Exporting…".to_owned()
        } else {
            state.export_progress.clone()
        };
        (progress, theme.palette.status_warning_text)
    } else if !state.export_result.is_empty() {
        let color = if state.export_result.starts_with("Export failed") {
            theme.palette.status_down_text
        } else {
            theme.palette.status_up_text
        };
        (state.export_result.clone(), color)
    } else {
        ("Ready to export.".to_owned(), theme.palette.text_muted)
    };
    ui.horizontal_wrapped(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(text)
                .font(theme::caption())
                .color(color),
        );
    });
    ui.add_space(6.0);
}
