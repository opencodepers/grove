//! Unified plant-authoring workspace window. Five connected workspaces —
//! Species Studio, Plant Designer, Procedural Graph, Custom Organ Builder and
//! Ecosystem Designer — all edit the same live plant, the same plant graph,
//! the same species descriptor and the same ecosystem instances.

use eframe::egui;

use crate::app::AppState;
use crate::theme;
use crate::tree::authoring::AuthoringParam;
use crate::tree::authoring::WORKSPACES;
use crate::tree::organs::{OrganKind, builtin_organ_defs, organ_library_summary};
use crate::ui::kit::{ButtonKind, selectable_label};

pub(crate) fn authoring_window(ui: &mut egui::Ui, state: &mut AppState) {
    state.ensure_authoring_project();
    let theme = state.theme;
    ui.label(
        egui::RichText::new(
            "Five connected workspaces on one project, one plant and one species. Species Studio, Plant Designer, Procedural Graph, Custom Organ Builder and Ecosystem Designer edit the same plant data, the same graph and the same species files: no separate apps and no separate formats.",
        )
        .font(theme::caption())
        .color(theme.palette.text_secondary),
    );
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        for (index, label) in WORKSPACES.iter().enumerate() {
            if selectable_label(ui, state.authoring_tab == index, label).clicked() {
                state.authoring_tab = index;
                state.authoring_status.clear();
                state.authoring_status_ok = true;
            }
        }
    });
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
    project_strip(ui, state, &theme);
    ui.add_space(8.0);
    match state.authoring_tab {
        0 => species_studio(ui, state, &theme),
        1 => plant_designer(ui, state, &theme),
        2 => procedural_graph(ui, state, &theme),
        3 => organ_builder(ui, state, &theme),
        _ => ecosystem_designer(ui, state, &theme),
    }
    if !state.authoring_status.is_empty() {
        ui.add_space(8.0);
        let color = if state.authoring_status_ok {
            theme.palette.text_secondary
        } else {
            theme.palette.status_down_text
        };
        ui.label(
            egui::RichText::new(&state.authoring_status)
                .font(theme::caption())
                .color(color),
        );
    }
}

fn section_title(ui: &mut egui::Ui, text: &str, theme: &theme::Theme) {
    ui.label(
        egui::RichText::new(text)
            .font(theme::heading())
            .color(theme.palette.text_primary),
    );
}

fn caption(ui: &mut egui::Ui, text: &str, theme: &theme::Theme) {
    ui.label(
        egui::RichText::new(text)
            .font(theme::caption())
            .color(theme.palette.text_secondary),
    );
}

fn stat_card(ui: &mut egui::Ui, label: &str, value: &str, theme: &theme::Theme) {
    ui.vertical(|ui| {
        ui.label(
            egui::RichText::new(value)
                .font(theme::heading())
                .color(theme.palette.text_primary),
        );
        ui.label(
            egui::RichText::new(label)
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
    });
}

/// Fingerprint of the live plant parameters and materials. The software
/// preview is drawn again only when this changes.
fn preview_fingerprint(state: &AppState) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    match serde_json::to_vec(&(&state.params, &state.materials)) {
        Ok(bytes) => bytes.hash(&mut hasher),
        Err(_) => 0u8.hash(&mut hasher),
    }
    hasher.finish()
}

/// Shared strip shown above every workspace: the real software preview of the
/// live plant, the species and graph identity, the linked instance count and
/// the Undo / Redo controls.
fn project_strip(ui: &mut egui::Ui, state: &mut AppState, theme: &theme::Theme) {
    let fingerprint = preview_fingerprint(state);
    if state.authoring_preview.as_ref().map(|(key, _)| *key) != Some(fingerprint) {
        let params = state.params.clamped();
        let mesh = crate::generator::generate_level(&params, 0, 1.0);
        let image =
            crate::preview::render_tree_materials(&mesh, &state.materials, 200, 120, mesh.bounds);
        let color = egui::ColorImage::from_rgb([200, 120], image.as_raw());
        let texture = ui.ctx().load_texture(
            format!("authoring_preview_{fingerprint}"),
            color,
            egui::TextureOptions::LINEAR,
        );
        state.authoring_preview_triangles = mesh.triangle_count();
        state.authoring_preview = Some((fingerprint, texture));
    }
    let project = state
        .authoring_project
        .as_ref()
        .expect("authoring project was just created");
    let project_name = project.name.clone();
    let species_name = project.species.name.clone();
    let species_id = project.species.id.clone();
    let engine = project.species.morphology.engine.clone();
    let builder = project.species.morphology.builder.clone();
    let linked = project.linked_instances();
    let organs = project.species.organs.len();
    let graph = state.ensure_plant_arch_graph().clone();
    let axes = graph.axes.len();
    let segments: usize = graph.axes.iter().map(|axis| axis.segments.len()).sum();
    let branch_links = graph.branch_links.len();
    let texture = state
        .authoring_preview
        .as_ref()
        .map(|(_, texture)| texture.clone());
    let triangles = state.authoring_preview_triangles;

    let available = ui.available_width();
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width((available - 4.0).max(320.0));
        ui.horizontal(|ui| {
            if let Some(texture) = &texture {
                ui.add(
                    egui::Image::new((texture.id(), egui::vec2(200.0, 120.0)))
                        .corner_radius(egui::CornerRadius::same(theme::SHAPE_M)),
                )
                .on_hover_text("Software preview of the live plant: every workspace edits this one plant.");
            }
            ui.add_space(8.0);
            let info_width = (ui.available_width() - 4.0).max(160.0);
            ui.allocate_ui_with_layout(
                egui::vec2(info_width, 120.0),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            egui::RichText::new(format!("Project · {project_name}"))
                                .font(theme::heading())
                                .color(theme.palette.text_primary),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "Species {species_name} ({species_id}) · engine {engine} · builder {builder}"
                            ))
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                        );
                    });
                    ui.add_space(2.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 18.0;
                        for (label, value) in [
                            ("Axes", axes.to_string()),
                            ("Segments", segments.to_string()),
                            ("Branch links", branch_links.to_string()),
                            ("Organs", organs.to_string()),
                            ("Triangles", triangles.to_string()),
                            ("Linked instances", linked.to_string()),
                        ] {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(value)
                                        .font(theme::heading())
                                        .color(theme.palette.text_primary),
                                );
                                ui.label(
                                    egui::RichText::new(label)
                                        .font(theme::caption())
                                        .color(theme.palette.text_secondary),
                                );
                            });
                        }
                    });
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        let mut undo = false;
                        let mut redo = false;
                        ui.add_enabled_ui(state.can_undo(), |ui| {
                            if crate::ui::kit::button(ui, "Undo", ButtonKind::Secondary)
                                .on_hover_text(
                                    "Undo the last plant, organ, graph or ecosystem edit.",
                                )
                                .clicked()
                            {
                                undo = true;
                            }
                        });
                        ui.add_enabled_ui(state.can_redo(), |ui| {
                            if crate::ui::kit::button(ui, "Redo", ButtonKind::Secondary)
                                .on_hover_text("Redo the last undone edit.")
                                .clicked()
                            {
                                redo = true;
                            }
                        });
                        caption(
                            ui,
                            "One undo history covers the plant, organ modules, graph and ecosystem edits.",
                            theme,
                        );
                        if undo {
                            state.undo();
                            state.authoring_preview = None;
                            state.authoring_sync_from_live_plant();
                            state.authoring_status =
                                "Undid the last edit across the workspaces.".to_owned();
                            state.authoring_status_ok = true;
                        }
                        if redo {
                            state.redo();
                            state.authoring_preview = None;
                            state.authoring_sync_from_live_plant();
                            state.authoring_status =
                                "Redid the last edit across the workspaces.".to_owned();
                            state.authoring_status_ok = true;
                        }
                    });
                },
            );
        });
    });
}

// 0 · Species Studio ---------------------------------------------------------

fn species_studio(ui: &mut egui::Ui, state: &mut AppState, theme: &theme::Theme) {
    let project = state
        .authoring_project
        .as_ref()
        .expect("authoring project exists");
    let species = project.species.clone();
    let mut name = species.name.clone();
    let saved_library = state.plant_arch_custom_library.clone();
    let mut save_species = false;
    let mut load_library: Option<String> = None;
    let mut reopen: Option<usize> = None;
    let mut go_ecosystem = false;

    section_title(ui, "Species Studio", theme);
    caption(
        ui,
        "Name the plant, start from any library species and save it as a species in the shared descriptor format. The saved file is the same one the Species browser, Plant Architecture window and export pipeline read.",
        theme,
    );
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label("Species name");
        ui.add(
            egui::TextEdit::singleline(&mut name)
                .desired_width(200.0)
                .hint_text("Garden sage"),
        );
        if crate::ui::kit::button_sized(ui, "Save species", ButtonKind::Primary, 108.0)
            .on_hover_text(
                "Validate the species, write it to the custom species library and read it back.",
            )
            .clicked()
        {
            save_species = true;
        }
        if crate::ui::kit::button_sized(
            ui,
            "Go to Ecosystem Designer",
            ButtonKind::Secondary,
            170.0,
        )
        .on_hover_text("Place this species in the ecosystem and edit it there.")
        .clicked()
        {
            go_ecosystem = true;
        }
        let mut picked: Option<String> = None;
        egui::ComboBox::from_id_salt("authoring_library_picker")
            .selected_text("Start from a library species…")
            .width(210.0)
            .show_ui(ui, |ui| {
                for group in crate::tree::library::SpeciesGroup::ALL {
                    ui.label(
                        egui::RichText::new(group.label())
                            .font(theme::caption())
                            .strong()
                            .color(theme.palette.text_secondary),
                    );
                    for entry in crate::tree::library::group(group) {
                        if ui
                            .selectable_label(entry.name == species.name, entry.name)
                            .clicked()
                        {
                            picked = Some(entry.id.to_owned());
                        }
                    }
                }
            });
        if picked.is_some() {
            load_library = picked;
        }
    });
    if save_species {
        let edit_name = name.trim().to_owned();
        if let Some(project) = state.authoring_project.as_mut()
            && !edit_name.is_empty()
        {
            project.species.name = edit_name.clone();
            project.name = edit_name;
        }
        match state.authoring_save_species() {
            Ok(saved) => {
                state.authoring_status = format!(
                    "Saved species “{}” ({}) · v{} descriptor · {} organ modules · engine {}. It is in the custom species library and survives a JSON round trip.",
                    saved.name,
                    saved.id,
                    saved.version,
                    saved.organs.len(),
                    saved.morphology.engine
                );
                state.authoring_status_ok = true;
            }
            Err(error) => {
                state.authoring_status = format!("Species save error: {error}");
                state.authoring_status_ok = false;
            }
        }
    } else if let Some(project) = state.authoring_project.as_mut()
        && !name.trim().is_empty()
        && name.trim() != project.species.name
    {
        project.species.name = name.trim().to_owned();
        project.name = name.trim().to_owned();
    }
    if let Some(id) = load_library {
        match state.authoring_load_species(&id) {
            Ok(()) => {
                state.authoring_status = format!(
                    "Loaded “{}” from the species library into the project; the plant, graph and preview rebuilt.",
                    state
                        .authoring_project
                        .as_ref()
                        .map(|project| project.species.name.clone())
                        .unwrap_or_default()
                );
                state.authoring_status_ok = true;
            }
            Err(error) => {
                state.authoring_status = error;
                state.authoring_status_ok = false;
            }
        }
    }
    if go_ecosystem {
        state.authoring_tab = 4;
    }
    // Reusable species traits: compatible presets, one-line summary,
    // compatibility state and the explicit advanced override.
    let mut apply_preset: Option<String> = None;
    let mut toggle_override: Option<bool> = None;
    {
        let project = state.authoring_project.as_ref().expect("project exists");
        let effective = project.species.effective_traits();
        let override_on = project.species.advanced_override;
        let issues = project.trait_compatibility_issues();
        let current_preset = crate::tree::traits::presets()
            .into_iter()
            .find(|preset| preset.traits == effective)
            .map(|preset| preset.label);
        let presets = project.trait_presets();
        let engine = project.engine_id().to_owned();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Traits").strong());
            egui::ComboBox::from_id_salt("authoring_trait_preset")
                .selected_text(current_preset.unwrap_or_else(|| "Custom traits".to_owned()))
                .width(180.0)
                .show_ui(ui, |ui| {
                    for preset in &presets {
                        if ui
                            .selectable_label(false, &preset.label)
                            .on_hover_text(&preset.summary)
                            .clicked()
                        {
                            apply_preset = Some(preset.id.clone());
                        }
                    }
                });
            let mut checked = override_on;
            if ui
                .checkbox(&mut checked, "Advanced override")
                .on_hover_text(
                    "Accept incompatible trait, organ and engine combinations as an explicit expert choice.",
                )
                .changed()
            {
                toggle_override = Some(checked);
            }
        });
        ui.label(
            egui::RichText::new(effective.summary())
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        let (note, color) = if issues.is_empty() {
            (
                format!(
                    "Compatible with the {engine} engine · {} preset(s) available",
                    presets.len()
                ),
                theme.palette.text_secondary,
            )
        } else if override_on {
            (
                format!(
                    "Advanced override on · {} incompatible combination(s) accepted",
                    issues.len()
                ),
                theme.palette.text_secondary,
            )
        } else {
            (
                format!("Incompatible: {}", issues[0].message),
                theme.palette.status_down_text,
            )
        };
        ui.label(
            egui::RichText::new(note)
                .font(theme::caption())
                .color(color),
        );
    }
    if let Some(id) = apply_preset {
        match state.authoring_apply_trait_preset(&id) {
            Ok(()) => {
                let label = crate::tree::traits::preset(&id)
                    .map(|preset| preset.label)
                    .unwrap_or(id);
                state.authoring_status = format!(
                    "Applied trait preset “{label}”; the plant, graph, preview and species now use it."
                );
                state.authoring_status_ok = true;
            }
            Err(error) => {
                state.authoring_status = error;
                state.authoring_status_ok = false;
            }
        }
    }
    if let Some(allow) = toggle_override {
        match state.authoring_set_advanced_override(allow) {
            Ok(()) => {
                state.authoring_status = format!(
                    "Advanced compatibility override {}.",
                    if allow { "on" } else { "off" }
                );
                state.authoring_status_ok = true;
            }
            Err(error) => {
                state.authoring_status = error;
                state.authoring_status_ok = false;
            }
        }
    }
    ui.add_space(8.0);
    let project = state.authoring_project.as_ref().expect("project exists");
    let species = project.species.clone();
    ui.columns(2, |columns| {
        columns[0].vertical(|ui| {
            section_title(ui, "Species descriptor", theme);
            egui::Grid::new("authoring_descriptor_grid")
                .num_columns(2)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    let graph_summary = species
                        .plant_graph
                        .as_ref()
                        .map(|graph| graph.summary())
                        .unwrap_or_else(|| "not built".to_owned());
                    let rows = [
                        ("Descriptor version", format!("v{}", species.version)),
                        ("Species id", species.id.clone()),
                        ("Form", species.form.label().to_owned()),
                        ("Engine", species.morphology.engine.clone()),
                        ("Builder", species.morphology.builder.clone()),
                        ("Organ modules", species.organs.len().to_string()),
                        ("Plant graph", graph_summary),
                        (
                            "Variation",
                            format!(
                                "seed {:?} · amount {:.2}",
                                species.seed.mode, species.variation.amount
                            ),
                        ),
                        ("Season", species.season.label().to_owned()),
                        ("Phenology", species.phenology.summary()),
                    ];
                    for (label, value) in rows {
                        ui.label(
                            egui::RichText::new(label)
                                .font(theme::caption())
                                .color(theme.palette.text_secondary),
                        );
                        ui.label(egui::RichText::new(value).font(theme::caption()));
                        ui.end_row();
                    }
                });
        });
        columns[1].vertical(|ui| {
            section_title(ui, "Saved custom species", theme);
            if saved_library.is_empty() {
                caption(
                    ui,
                    "No saved custom species yet. Save species writes the first one to the custom library.",
                    theme,
                );
            } else {
                egui::Grid::new("authoring_saved_species_grid")
                    .num_columns(4)
                    .spacing([10.0, 4.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for (index, entry) in saved_library.iter().enumerate() {
                            ui.label(
                                egui::RichText::new(&entry.name)
                                    .font(theme::caption())
                                    .color(theme.palette.text_primary),
                            );
                            ui.label(
                                egui::RichText::new(&entry.id)
                                    .font(theme::caption())
                                    .color(theme.palette.text_secondary),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} · {} organs",
                                    entry.morphology.engine, entry.organs.len()
                                ))
                                .font(theme::caption())
                                .color(theme.palette.text_secondary),
                            );
                            if crate::ui::kit::button(ui, "Reopen", ButtonKind::Subtle).clicked() {
                                reopen = Some(index);
                            }
                            ui.end_row();
                        }
                    });
            }
        });
    });
    if let Some(index) = reopen
        && let Some(entry) = state.plant_arch_custom_library.get(index).cloned()
    {
        state.apply_plant_arch_species(entry.clone());
        if let Some(project) = state.authoring_project.as_mut() {
            let old_id = project.species.id.clone();
            project.species = entry.clone();
            project.name = entry.name.clone();
            if old_id != entry.id {
                for instance in &mut project.instances {
                    if instance.species_id == old_id {
                        instance.species_id = entry.id.clone();
                    }
                }
            }
            project.record(format!("Reopened species {}", entry.id));
        }
        state.authoring_preview = None;
        state.authoring_status = format!(
            "Reopened “{}” from the custom species library into the same project.",
            entry.name
        );
        state.authoring_status_ok = true;
    }
}

// 1 · Plant Designer ---------------------------------------------------------

fn plant_designer(ui: &mut egui::Ui, state: &mut AppState, theme: &theme::Theme) {
    section_title(ui, "Plant Designer", theme);
    caption(
        ui,
        "High-level controls for the same plant: height, leaf size, leaf density and spread drive the generator and the morphology engine; seed, variation, season and colours set the look. Every change rebuilds the preview and the plant graph at once.",
        theme,
    );
    ui.add_space(8.0);
    let params = state.params.clamped();
    let mut values = [0.0f32; 4];
    for (index, param) in AuthoringParam::ALL.iter().enumerate() {
        values[index] = param.value(&params);
    }
    ui.columns(2, |columns| {
        columns[0].vertical(|ui| {
            section_title(ui, "Form and foliage", theme);
            for (index, param) in AuthoringParam::ALL.iter().enumerate() {
                let mut value = values[index];
                if crate::theme::slider_f32(
                    ui,
                    &mut value,
                    param.range(),
                    param.label(),
                    param.unit(),
                    2,
                )
                .changed()
                    && (value - values[index]).abs() > 0.0005
                {
                    state.begin_edit();
                    param.set(&mut state.params, value);
                    state.authoring_live_changed();
                }
            }
            ui.add_space(4.0);
            let mut amount = state.variation.amount;
            if crate::theme::slider_f32(
                ui,
                &mut amount,
                0.0..=1.0,
                "Variation amount",
                "",
                2,
            )
            .changed()
                && (amount - state.variation.amount).abs() > 0.0005
            {
                state.begin_edit();
                state.variation.amount = amount;
                state.variation = state.variation.clamped();
                state.authoring_live_changed();
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Seed");
                let mut seed = state.params.seed;
                if ui
                    .add(egui::DragValue::new(&mut seed).speed(1.0))
                    .changed()
                {
                    state.begin_edit();
                    state.params.seed = seed;
                    state.authoring_live_changed();
                }
                if crate::ui::kit::button(ui, "New seed", ButtonKind::Subtle)
                    .on_hover_text("Derive a new deterministic seed from the current one.")
                    .clicked()
                {
                    state.begin_edit();
                    state.params.seed = state
                        .params
                        .seed
                        .wrapping_mul(6364136223846793005)
                        .wrapping_add(1442695040888963407)
                        | 1;
                    state.authoring_live_changed();
                }
            });
        });
        columns[1].vertical(|ui| {
            section_title(ui, "Season and colour", theme);
            ui.horizontal(|ui| {
                for season in crate::tree::season::Season::ALL {
                    if selectable_label(ui, state.season == season, season.label()).clicked()
                        && state.season != season
                    {
                        state.set_season(season);
                        state.authoring_sync_from_live_plant();
                        state.authoring_status = format!(
                            "Season set to {}: leaf density, tints and snow follow on the same plant and in the preview.",
                            season.label()
                        );
                        state.authoring_status_ok = true;
                    }
                }
            });
            ui.add_space(6.0);
            let mut bark = state.materials.bark_color;
            ui.horizontal(|ui| {
                ui.label("Bark colour");
                if ui.color_edit_button_rgb(&mut bark).changed() {
                    state.begin_edit();
                    state.materials.bark_color = bark;
                    state.authoring_live_changed();
                }
            });
            let mut leaf = state.materials.leaf_color;
            ui.horizontal(|ui| {
                ui.label("Leaf colour");
                if ui.color_edit_button_rgb(&mut leaf).changed() {
                    state.begin_edit();
                    state.materials.leaf_color = leaf;
                    state.authoring_live_changed();
                }
            });
            ui.add_space(8.0);
            if crate::ui::kit::button_sized(
                ui,
                "Reset from saved species",
                ButtonKind::Secondary,
                180.0,
            )
            .on_hover_text("Discard unsaved plant edits and reload the project species.")
            .clicked()
            {
                let species = state
                    .authoring_project
                    .as_ref()
                    .map(|project| project.species.clone());
                if let Some(species) = species {
                    state.apply_plant_arch_species(species);
                    state.authoring_preview = None;
                    state.authoring_status =
                        "Reloaded the live plant from the project species.".to_owned();
                    state.authoring_status_ok = true;
                }
            }
            caption(
                ui,
                "Height and leaf fields are read by the branching tree and by the form engines; the slider range is the authoring range.",
                theme,
            );
        });
    });
}

// 2 · Procedural Graph -------------------------------------------------------

fn procedural_graph(ui: &mut egui::Ui, state: &mut AppState, theme: &theme::Theme) {
    let graph = state.ensure_plant_arch_graph().clone();
    let report = graph.report_json();
    let fingerprint = state
        .authoring_project
        .as_ref()
        .map(|project| project.graph_fingerprint())
        .unwrap_or(0);
    let builder = state
        .authoring_project
        .as_ref()
        .map(|project| project.species.morphology.builder.clone())
        .unwrap_or_else(|| "—".to_owned());
    let mut action: Option<u8> = None;

    section_title(ui, "Procedural Graph", theme);
    caption(
        ui,
        "Low-level view of the same plant. The versioned plant graph keeps every axis, segment, branch link, organ attachment and trait; edits from the Plant Designer and Custom Organ Builder appear here at once.",
        theme,
    );
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        stat_card(ui, "Engine", graph.engine.label(), theme);
        ui.add_space(14.0);
        stat_card(ui, "Graph version", &format!("v{}", graph.version), theme);
        ui.add_space(14.0);
        stat_card(ui, "Form", &graph.form, theme);
        ui.add_space(14.0);
        stat_card(ui, "Axes", &graph.axes.len().to_string(), theme);
        ui.add_space(14.0);
        stat_card(
            ui,
            "Segments",
            &graph
                .axes
                .iter()
                .map(|axis| axis.segments.len())
                .sum::<usize>()
                .to_string(),
            theme,
        );
        ui.add_space(14.0);
        stat_card(
            ui,
            "Branch links",
            &graph.branch_links.len().to_string(),
            theme,
        );
        ui.add_space(14.0);
        stat_card(ui, "Organs", &graph.organs.len().to_string(), theme);
        ui.add_space(14.0);
        stat_card(ui, "Surfaces", &graph.surfaces.len().to_string(), theme);
    });
    ui.add_space(4.0);
    caption(
        ui,
        &format!(
            "Graph fingerprint {:016x} · builder {} · {:.2} m · growth {:.2} · {}",
            fingerprint,
            builder,
            graph
                .axes
                .iter()
                .map(|axis| axis.length)
                .fold(0.0f32, f32::max),
            graph.growth.growth,
            graph.growth.stage.label(),
        ),
        theme,
    );
    ui.add_space(8.0);
    ui.columns(2, |columns| {
        columns[0].vertical(|ui| {
            section_title(ui, "Traits", theme);
            egui::Grid::new("authoring_graph_traits")
                .num_columns(4)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
                    let traits: Vec<(&String, &crate::tree::plant_graph::TraitValue)> =
                        graph.traits.iter().collect();
                    for pair in traits.chunks(2) {
                        for (name, value) in pair {
                            ui.label(
                                egui::RichText::new(*name)
                                    .font(theme::caption())
                                    .color(theme.palette.text_secondary),
                            );
                            ui.label(egui::RichText::new(value.display()).font(theme::caption()));
                        }
                        if pair.len() == 1 {
                            ui.label("");
                            ui.label("");
                        }
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
            section_title(ui, "Stable element IDs", theme);
            egui::Grid::new("authoring_graph_ids")
                .num_columns(2)
                .spacing([12.0, 3.0])
                .show(ui, |ui| {
                    for (label, key) in [
                        ("Axis", "axis"),
                        ("Segment", "segment"),
                        ("Branch link", "branch"),
                        ("Organ", "organ"),
                        ("Surface", "surface"),
                    ] {
                        ui.label(
                            egui::RichText::new(label)
                                .font(theme::caption())
                                .color(theme.palette.text_secondary),
                        );
                        ui.label(
                            egui::RichText::new(report["sample_ids"][key].as_str().unwrap_or("—"))
                                .monospace(),
                        );
                        ui.end_row();
                    }
                });
        });
        columns[1].vertical(|ui| {
            section_title(ui, "Organ attachments by kind", theme);
            let counts = graph.organ_counts();
            if counts.is_empty() {
                caption(ui, "No organs attached yet.", theme);
            } else {
                egui::Grid::new("authoring_graph_organs")
                    .num_columns(2)
                    .spacing([12.0, 3.0])
                    .show(ui, |ui| {
                        for (kind, count) in counts.iter().take(12) {
                            ui.label(
                                egui::RichText::new(kind.label())
                                    .font(theme::caption())
                                    .color(theme.palette.text_secondary),
                            );
                            ui.label(egui::RichText::new(count.to_string()).font(theme::caption()));
                            ui.end_row();
                        }
                    });
            }
            ui.add_space(8.0);
            section_title(ui, "Axis sample", theme);
            egui::Grid::new("authoring_graph_axes")
                .num_columns(4)
                .spacing([12.0, 3.0])
                .striped(true)
                .show(ui, |ui| {
                    for heading in ["Axis id", "Kind", "Length m", "Segments"] {
                        ui.label(egui::RichText::new(heading).strong());
                    }
                    ui.end_row();
                    for axis in graph.axes.iter().take(8) {
                        ui.label(egui::RichText::new(&axis.id).monospace());
                        ui.label(
                            egui::RichText::new(axis.kind.label())
                                .font(theme::caption())
                                .color(theme.palette.text_secondary),
                        );
                        ui.label(
                            egui::RichText::new(format!("{:.2}", axis.length))
                                .font(theme::caption()),
                        );
                        ui.label(
                            egui::RichText::new(axis.segments.len().to_string())
                                .font(theme::caption()),
                        );
                        ui.end_row();
                    }
                });
        });
    });
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if crate::ui::kit::button_sized(ui, "Rebuild graph", ButtonKind::Secondary, 110.0)
            .on_hover_text("Rebuild the graph from the live plant parameters.")
            .clicked()
        {
            action = Some(0);
        }
        if crate::ui::kit::button_sized(ui, "Validate graph", ButtonKind::Primary, 110.0)
            .on_hover_text("Check ids, references, values and version.")
            .clicked()
        {
            action = Some(1);
        }
        if crate::ui::kit::button_sized(ui, "Export graph JSON", ButtonKind::Secondary, 126.0)
            .on_hover_text("Write grove_plant_graph.json, or browser storage in the web build.")
            .clicked()
        {
            action = Some(2);
        }
    });
    match action {
        Some(0) => {
            state.refresh_plant_arch_graph();
            state.authoring_sync_from_live_plant();
            let summary = state
                .plant_arch_graph
                .as_ref()
                .map(|graph| graph.summary())
                .unwrap_or_default();
            state.authoring_status = format!("Rebuilt graph from the live plant · {summary}");
            state.authoring_status_ok = true;
        }
        Some(1) => match state.validate_plant_arch_graph() {
            Ok(message) => {
                state.authoring_status = message;
                state.authoring_status_ok = true;
            }
            Err(error) => {
                state.authoring_status = format!("Graph error: {error}");
                state.authoring_status_ok = false;
            }
        },
        Some(2) => match state.export_plant_arch_graph() {
            Ok(message) => {
                state.authoring_status = message;
                state.authoring_status_ok = true;
            }
            Err(error) => {
                state.authoring_status = format!("Export error: {error}");
                state.authoring_status_ok = false;
            }
        },
        _ => {}
    }
}

// 3 · Custom Organ Builder ---------------------------------------------------

fn organ_builder(ui: &mut egui::Ui, state: &mut AppState, theme: &theme::Theme) {
    let mut changed = false;
    let mut attach: Option<String> = None;
    let mut remove: Option<String> = None;
    let mut demo = false;
    let original = state.params.clone();
    let modules = state.params.organs.clone();

    section_title(ui, "Custom Organ Builder", theme);
    caption(
        ui,
        "Low-level organ editing on the same plant. Attach modules from the shared organ library, then set size, count, colour, variation and enabled state; each edit rebuilds the plant, the graph and the preview.",
        theme,
    );
    ui.add_space(4.0);
    caption(ui, &organ_library_summary(), theme);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        section_title(
            ui,
            &format!("Attached organ modules ({})", modules.len()),
            theme,
        );
        if crate::ui::kit::button(ui, "Add demo organs", ButtonKind::Subtle)
            .on_hover_text("Attach a flower, a fruit and a surface detail module.")
            .clicked()
        {
            demo = true;
        }
    });
    if modules.is_empty() {
        caption(
            ui,
            "No extra organ modules on this plant yet. Attach one from the library below and it appears on the plant, in the graph and in the preview.",
            theme,
        );
    } else {
        egui::Grid::new("authoring_attached_organs")
            .num_columns(7)
            .spacing([10.0, 6.0])
            .striped(true)
            .show(ui, |ui| {
                for heading in [
                    "Module",
                    "Kind",
                    "Colour",
                    "Size (m)",
                    "Count / variation",
                    "State",
                    "",
                ] {
                    ui.label(egui::RichText::new(heading).strong());
                }
                ui.end_row();
                for (index, module) in modules.iter().enumerate() {
                    let kind = module.kind().unwrap_or(OrganKind::SimpleLeaf);
                    ui.label(format!("{} · {}", module.name, module.id));
                    ui.label(
                        egui::RichText::new(kind.label())
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    if ui
                        .color_edit_button_rgb(&mut state.params.organs[index].params.color)
                        .changed()
                    {
                        changed = true;
                    }
                    let size = &mut state.params.organs[index].params.size;
                    if ui
                        .add(egui::DragValue::new(size).speed(0.002).range(0.005..=2.0))
                        .changed()
                    {
                        changed = true;
                    }
                    ui.horizontal(|ui| {
                        let count = &mut state.params.organs[index].params.count;
                        if ui
                            .add(egui::DragValue::new(count).speed(1.0).range(1..=60))
                            .changed()
                        {
                            changed = true;
                        }
                        let variation = &mut state.params.organs[index].params.variation;
                        if ui
                            .add(egui::DragValue::new(variation).speed(0.01).range(0.0..=1.0))
                            .changed()
                        {
                            changed = true;
                        }
                    });
                    let mut enabled = state.params.organs[index].enabled;
                    if ui.checkbox(&mut enabled, "on").changed() {
                        state.params.organs[index].enabled = enabled;
                        changed = true;
                    }
                    if crate::ui::kit::button(ui, "Remove", ButtonKind::Subtle).clicked() {
                        remove = Some(module.id.clone());
                    }
                    ui.end_row();
                }
            });
    }
    if changed {
        let edited = std::mem::replace(&mut state.params, original);
        state.begin_edit();
        state.params = edited;
        state.authoring_live_changed();
        state.authoring_status =
            "Updated organ module parameters; the plant, graph and preview rebuilt.".to_owned();
        state.authoring_status_ok = true;
    }
    if let Some(id) = remove {
        if state.remove_organ_from_plant(&id) {
            state.authoring_live_changed();
            state.authoring_status = format!("Removed organ module {id} from the plant.");
            state.authoring_status_ok = true;
        }
    }
    if demo {
        state.add_demo_organs();
        state.authoring_live_changed();
        state.authoring_status =
            "Attached the flower, fruit and surface detail modules to the plant.".to_owned();
        state.authoring_status_ok = true;
    }
    ui.add_space(10.0);
    section_title(ui, "Organ library", theme);
    let defs = builtin_organ_defs();
    egui::Grid::new("authoring_organ_library")
        .num_columns(4)
        .spacing([10.0, 3.0])
        .striped(true)
        .show(ui, |ui| {
            for heading in ["Organ", "Kind", "Compatible hosts / material", ""] {
                ui.label(egui::RichText::new(heading).strong());
            }
            ui.end_row();
            for def in &defs {
                ui.label(&def.name);
                ui.label(
                    egui::RichText::new(def.kind.label())
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                let hosts: Vec<&str> = def
                    .attachment
                    .hosts
                    .iter()
                    .map(|host| host.label())
                    .collect();
                ui.label(
                    egui::RichText::new(format!(
                        "{} · {}",
                        hosts.join(", "),
                        def.material_slots.join("/")
                    ))
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
                );
                if crate::ui::kit::button(ui, "+ Attach", ButtonKind::Subtle).clicked() {
                    attach = Some(def.id.clone());
                }
                ui.end_row();
            }
        });
    if let Some(id) = attach {
        match state.add_organ_to_plant(&id) {
            Ok(()) => {
                state.authoring_live_changed();
                state.authoring_status = format!(
                    "Attached organ {id}; the plant, graph and preview rebuilt on the same species."
                );
                state.authoring_status_ok = true;
            }
            Err(error) => {
                state.authoring_status = error;
                state.authoring_status_ok = false;
            }
        }
    }
}

// 4 · Ecosystem Designer -----------------------------------------------------

fn ecosystem_designer(ui: &mut egui::Ui, state: &mut AppState, theme: &theme::Theme) {
    let project = state
        .authoring_project
        .clone()
        .expect("authoring project exists");
    let species = project.species.clone();
    let mut place = false;
    let mut export = false;
    let mut remove_instance: Option<u32> = None;
    let mut edit_instance: Option<(u32, f32, f32)> = None;
    let mut select_instance: Option<u32> = None;

    section_title(ui, "Ecosystem Designer", theme);
    caption(
        ui,
        "Place the project species in the ecosystem and keep editing it there. Every instance stores the species id it was generated from, so a species edit updates every linked instance, while position, age and scale stay per instance.",
        theme,
    );
    ui.add_space(6.0);
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            stat_card(ui, "Species", &species.name, theme);
            ui.add_space(16.0);
            stat_card(ui, "Species id", &species.id, theme);
            ui.add_space(16.0);
            stat_card(ui, "Engine", &species.morphology.engine, theme);
            ui.add_space(16.0);
            stat_card(
                ui,
                "Linked instances",
                &project.linked_instances().to_string(),
                theme,
            );
            ui.add_space(16.0);
            stat_card(
                ui,
                "Ecosystem species",
                &state.forest.species.len().to_string(),
                theme,
            );
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if crate::ui::kit::button_sized(
                ui,
                "Save species + place 3 instances",
                ButtonKind::Primary,
                210.0,
            )
            .on_hover_text(
                "Save the project species, add it beside Oak in the forest species list and place three linked instances.",
            )
            .clicked()
            {
                place = true;
            }
            if crate::ui::kit::button_sized(
                ui,
                "Export plant + ecosystem",
                ButtonKind::Primary,
                170.0,
            )
            .on_hover_text("Write the GLB, OBJ, ecosystem JSON and project history.")
            .clicked()
            {
                export = true;
            }
        });
        ui.add_space(4.0);
        let steps = [
            (
                "Author",
                project.history.iter().any(|step| {
                    step.starts_with("Loaded")
                        || step.starts_with("Added")
                        || step.starts_with("Authored")
                        || step.starts_with("Saved")
                }),
            ),
            (
                "Save species",
                project
                    .history
                    .iter()
                    .any(|step| step.starts_with("Saved species")),
            ),
            ("Place in ecosystem", !project.instances.is_empty()),
            (
                "Edit in ecosystem",
                project
                    .history
                    .iter()
                    .any(|step| step.starts_with("Edited instance")),
            ),
            (
                "Export",
                project
                    .history
                    .iter()
                    .any(|step| step.starts_with("Exported")),
            ),
        ];
        let workflow: Vec<String> = steps
            .iter()
            .map(|(name, done)| {
                format!("{name}: {}", if *done { "done" } else { "next" })
            })
            .collect();
        ui.label(
            egui::RichText::new(format!("Workflow · {}", workflow.join(" · ")))
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
    });
    if place {
        match state.authoring_place_in_ecosystem() {
            Ok(_) => {}
            Err(error) => {
                state.authoring_status = format!("Ecosystem placement error: {error}");
                state.authoring_status_ok = false;
            }
        }
    }
    if export {
        if let Err(error) = state.authoring_export_all() {
            state.authoring_status = format!("Export error: {error}");
            state.authoring_status_ok = false;
        }
    }
    if let Some(id) = remove_instance {
        if let Some(project) = state.authoring_project.as_mut()
            && project.remove_instance(id)
        {
            state.authoring_status = format!("Removed instance {id} from the ecosystem.");
            state.authoring_status_ok = true;
        }
    }
    if let Some((id, height, scale)) = edit_instance {
        if let Err(error) = state.authoring_edit_instance(id, Some(height), Some(scale)) {
            state.authoring_status = format!("Ecosystem edit error: {error}");
            state.authoring_status_ok = false;
        }
    }
    if let Some(id) = select_instance {
        state.authoring_selected_instance = id;
    }
    ui.add_space(10.0);
    let project = state.authoring_project.as_ref().expect("project exists");
    if project.instances.is_empty() {
        caption(
            ui,
            "No instances placed yet. Save species + place 3 instances fills the ecosystem and opens the species link.",
            theme,
        );
    } else {
        let selected = project
            .instances
            .iter()
            .find(|instance| instance.id == state.authoring_selected_instance)
            .or_else(|| project.instances.first())
            .cloned()
            .expect("instances are not empty");
        ui.columns(2, |columns| {
            columns[0].vertical(|ui| {
                section_title(
                    ui,
                    &format!("Placed instances ({})", project.instances.len()),
                    theme,
                );
                egui::Grid::new("authoring_instances_grid")
                    .num_columns(4)
                    .spacing([8.0, 4.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for heading in ["Instance", "Placement (x, z, age)", "Scale", ""] {
                            ui.label(egui::RichText::new(heading).strong());
                        }
                        ui.end_row();
                        for instance in &project.instances {
                            let active = instance.id == selected.id;
                            let label = format!(
                                "{}{}",
                                instance.label,
                                if active { " · editing" } else { "" }
                            );
                            if selectable_label(ui, active, label).clicked() {
                                select_instance = Some(instance.id);
                            }
                            ui.label(
                                egui::RichText::new(format!(
                                    "x {:.1} · z {:.1} · {:.1} y",
                                    instance.x, instance.z, instance.age
                                ))
                                .font(theme::caption()),
                            );
                            ui.label(
                                egui::RichText::new(format!("{:.2}", instance.scale))
                                    .font(theme::caption()),
                            );
                            if crate::ui::kit::button(ui, "Remove", ButtonKind::Subtle)
                                .on_hover_text("Remove this instance from the authoring ecosystem.")
                                .clicked()
                            {
                                remove_instance = Some(instance.id);
                            }
                            ui.end_row();
                        }
                    });
                ui.add_space(8.0);
                section_title(ui, "Forest species list", theme);
                egui::Grid::new("authoring_forest_species_grid")
                    .num_columns(3)
                    .spacing([10.0, 3.0])
                    .show(ui, |ui| {
                        for heading in ["Species", "Linked id", "Share"] {
                            ui.label(egui::RichText::new(heading).strong());
                        }
                        ui.end_row();
                        for entry in &state.forest.species {
                            ui.label(
                                egui::RichText::new(if entry.name.is_empty() {
                                    "current tree"
                                } else {
                                    entry.name.as_str()
                                })
                                .font(theme::caption()),
                            );
                            ui.label(
                                egui::RichText::new(
                                    entry
                                        .definition
                                        .as_ref()
                                        .map(|definition| definition.id.clone())
                                        .unwrap_or_else(|| "current plant".to_owned()),
                                )
                                .font(theme::caption())
                                .color(theme.palette.text_secondary),
                            );
                            ui.label(
                                egui::RichText::new(format!("{:.2}", entry.share))
                                    .font(theme::caption()),
                            );
                            ui.end_row();
                        }
                    });
            });
            columns[1].vertical(|ui| {
                section_title(
                    ui,
                    &format!("Edit through instance {}", selected.id),
                    theme,
                );
                caption(
                    ui,
                    "Edit the placed plant from its ecosystem instance: the height changes the species for every linked instance, the scale changes only this instance.",
                    theme,
                );
                ui.add_space(6.0);
                let mut height = project.species.generator.trunk_height;
                let mut scale = selected.scale;
                egui::Grid::new("authoring_edit_instance_grid")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Species height (m)");
                        ui.add(
                            egui::DragValue::new(&mut height)
                                .speed(0.01)
                                .range(1.0..=40.0),
                        );
                        ui.end_row();
                        ui.label("Instance scale");
                        ui.add(
                            egui::DragValue::new(&mut scale)
                                .speed(0.01)
                                .range(0.4..=2.5),
                        );
                        ui.end_row();
                    });
                ui.add_space(6.0);
                if crate::ui::kit::button_sized(
                    ui,
                    "Apply edit to species + ecosystem",
                    ButtonKind::Primary,
                    230.0,
                )
                .on_hover_text(
                    "Update the species, the live plant and every linked ecosystem instance.",
                )
                .clicked()
                {
                    edit_instance = Some((selected.id, height, scale));
                }
                ui.add_space(8.0);
                egui::Grid::new("authoring_instance_link_grid")
                    .num_columns(2)
                    .spacing([10.0, 3.0])
                    .show(ui, |ui| {
                        let rows = [
                            ("Instance", selected.label.clone()),
                            ("Linked species", selected.species_id.clone()),
                            ("Instance height", format!("{:.2} m", project.instance_height(&selected))),
                            ("Species height", format!("{:.2} m", project.species.generator.trunk_height)),
                            ("Scene mode", if state.scene_mode.is_forest() { "Forest" } else { "Single tree" }.to_owned()),
                        ];
                        for (label, value) in rows {
                            ui.label(
                                egui::RichText::new(label)
                                    .font(theme::caption())
                                    .color(theme.palette.text_secondary),
                            );
                            ui.label(egui::RichText::new(value).font(theme::caption()));
                            ui.end_row();
                        }
                    });
                ui.add_space(8.0);
                section_title(ui, "Project history", theme);
                let history: Vec<String> = project.history.iter().rev().take(6).cloned().collect();
                if history.is_empty() {
                    caption(ui, "No workflow steps recorded yet.", theme);
                } else {
                    for step in history {
                        caption(ui, &format!("· {step}"), theme);
                    }
                }
            });
        });
    }
}
