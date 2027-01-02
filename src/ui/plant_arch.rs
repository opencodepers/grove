//! Universal plant architecture window: the plant graph, the composable organ
//! library and the data-driven species descriptor. Every tab works on the
//! same live plant and the same saved formats in desktop and browser builds.

use eframe::egui;

use crate::app::AppState;
use crate::theme;
use crate::tree::organs::{OrganKind, builtin_organ_defs, organ_library_summary};
use crate::ui::kit::{ButtonKind, selectable_label};

const TABS: [&str; 4] = [
    "Plant graph",
    "Organ library",
    "Species descriptor",
    "Morphology engines",
];

pub(crate) fn plant_arch_window(ui: &mut egui::Ui, state: &mut AppState) {
    let theme = state.theme;
    ui.label(
        egui::RichText::new(
            "One versioned plant representation for every Grove engine. The graph keeps topology and growth data apart from render meshes; organ modules attach to its axes; species files describe both built-in and custom plants.",
        )
        .font(theme::caption())
        .color(theme.palette.text_secondary),
    );
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        for (index, label) in TABS.iter().enumerate() {
            if selectable_label(ui, state.plant_arch_tab == index, label).clicked() {
                state.plant_arch_tab = index;
                state.plant_arch_status.clear();
                state.plant_arch_status_ok = true;
            }
        }
    });
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(6.0);
    match state.plant_arch_tab {
        0 => graph_tab(ui, state, &theme),
        1 => organs_tab(ui, state, &theme),
        2 => species_tab(ui, state, &theme),
        _ => engines_tab(ui, state, &theme),
    }
    if !state.plant_arch_status.is_empty() {
        ui.add_space(8.0);
        let color = if state.plant_arch_status_ok {
            theme.palette.text_secondary
        } else {
            theme.palette.status_down_text
        };
        ui.label(
            egui::RichText::new(&state.plant_arch_status)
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

fn graph_tab(ui: &mut egui::Ui, state: &mut AppState, theme: &theme::Theme) {
    let graph = state.ensure_plant_arch_graph().clone();
    let report = graph.report_json();
    let mut action: Option<u8> = None;

    ui.horizontal_wrapped(|ui| {
        stat_card(ui, "Axes", &graph.axes.len().to_string(), theme);
        ui.add_space(16.0);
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
        ui.add_space(16.0);
        stat_card(
            ui,
            "Branch links",
            &graph.branch_links.len().to_string(),
            theme,
        );
        ui.add_space(16.0);
        stat_card(ui, "Organs", &graph.organs.len().to_string(), theme);
        ui.add_space(16.0);
        stat_card(ui, "Surfaces", &graph.surfaces.len().to_string(), theme);
        ui.add_space(16.0);
        stat_card(ui, "Growth", graph.growth.stage.label(), theme);
    });
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(format!(
            "v{} · {} · form {} · {:.2} m · growth {:.2} · age {:.1} y · vigour {:.2} · {}",
            graph.version,
            graph.engine.label(),
            graph.form,
            graph
                .axes
                .iter()
                .map(|axis| axis.length)
                .fold(0.0f32, f32::max),
            graph.growth.growth,
            graph.growth.age,
            graph.growth.vigour,
            graph.growth.season,
        ))
        .font(theme::caption())
        .color(theme.palette.text_secondary),
    );
    ui.add_space(6.0);
    section_title(ui, "Stable element IDs", theme);
    egui::Grid::new("plant_graph_id_grid")
        .num_columns(2)
        .spacing([14.0, 4.0])
        .show(ui, |ui| {
            let items = [
                ("Axis", report["sample_ids"]["axis"].as_str().unwrap_or("—")),
                (
                    "Segment",
                    report["sample_ids"]["segment"].as_str().unwrap_or("—"),
                ),
                (
                    "Branch link",
                    report["sample_ids"]["branch"].as_str().unwrap_or("—"),
                ),
                (
                    "Organ",
                    report["sample_ids"]["organ"].as_str().unwrap_or("—"),
                ),
                (
                    "Surface",
                    report["sample_ids"]["surface"].as_str().unwrap_or("—"),
                ),
            ];
            for (label, value) in items {
                ui.label(
                    egui::RichText::new(label)
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                ui.label(egui::RichText::new(value).monospace());
                ui.end_row();
            }
        });
    ui.add_space(10.0);
    ui.columns(2, |columns| {
        columns[0].vertical(|ui| {
            section_title(ui, "Traits", theme);
            let traits: Vec<(&String, &crate::tree::plant_graph::TraitValue)> =
                graph.traits.iter().collect();
            egui::Grid::new("plant_graph_trait_grid")
                .num_columns(4)
                .spacing([8.0, 2.0])
                .show(ui, |ui| {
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
        });
        columns[1].vertical(|ui| {
            section_title(ui, "Organ attachments by kind", theme);
            let counts = graph.organ_counts();
            if counts.is_empty() {
                ui.label(
                    egui::RichText::new("No organs attached yet.")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
            } else {
                egui::Grid::new("plant_graph_organ_grid")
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
                let listed: usize = counts.iter().take(12).map(|(_, count)| *count).sum();
                if listed < graph.organs.len() {
                    ui.label(
                        egui::RichText::new(format!(
                            "…and {} more organs across {} kinds",
                            graph.organs.len() - listed,
                            counts.len()
                        ))
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                    );
                }
            }
        });
    });
    ui.add_space(12.0);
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
    if !state.plant_arch_export_status.is_empty() {
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(&state.plant_arch_export_status)
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
    }
    match action {
        Some(0) => {
            state.refresh_plant_arch_graph();
            let summary = state
                .plant_arch_graph
                .as_ref()
                .map(|graph| graph.summary())
                .unwrap_or_default();
            state.plant_arch_status = format!("Rebuilt graph · {summary}");
            state.plant_arch_status_ok = true;
        }
        Some(1) => match state.validate_plant_arch_graph() {
            Ok(message) => {
                state.plant_arch_status = message;
                state.plant_arch_status_ok = true;
            }
            Err(error) => {
                state.plant_arch_status = format!("Graph error: {error}");
                state.plant_arch_status_ok = false;
            }
        },
        Some(2) => match state.export_plant_arch_graph() {
            Ok(message) => {
                state.plant_arch_status = message.clone();
                state.plant_arch_export_status = message;
                state.plant_arch_status_ok = true;
            }
            Err(error) => {
                state.plant_arch_status = format!("Export error: {error}");
                state.plant_arch_status_ok = false;
            }
        },
        _ => {}
    }
}

fn organs_tab(ui: &mut egui::Ui, state: &mut AppState, theme: &theme::Theme) {
    let mut changed = false;
    let mut attach: Option<String> = None;
    let mut remove: Option<String> = None;

    ui.label(
        egui::RichText::new(organ_library_summary())
            .font(theme::caption())
            .strong()
            .color(theme.palette.text_primary),
    );
    ui.label(
        egui::RichText::new(
            "Each organ has its own parameters, variation, material slot and geometry rule, and attaches only to compatible axis kinds. The same modules drive the branching tree and the form engines.",
        )
        .font(theme::caption())
        .color(theme.palette.text_secondary),
    );
    ui.add_space(8.0);
    section_title(
        ui,
        &format!("Attached organ modules ({})", state.params.organs.len()),
        theme,
    );
    if state.params.organs.is_empty() {
        ui.label(
            egui::RichText::new(
                "No extra organ modules on this plant. Attach one from the library below and it appears on the plant and in the graph.",
            )
            .font(theme::caption())
            .color(theme.palette.text_secondary),
        );
    } else {
        let modules = state.params.organs.clone();
        egui::Grid::new("attached_organ_grid")
            .num_columns(6)
            .spacing([10.0, 6.0])
            .striped(true)
            .show(ui, |ui| {
                ui.label(egui::RichText::new("Module").strong());
                ui.label(egui::RichText::new("Kind").strong());
                ui.label(egui::RichText::new("Slot / colour").strong());
                ui.label(egui::RichText::new("Size (m)").strong());
                ui.label(egui::RichText::new("Count / variation").strong());
                ui.label(egui::RichText::new("").strong());
                ui.end_row();
                for (index, module) in modules.iter().enumerate() {
                    let kind = module.kind().unwrap_or(OrganKind::SimpleLeaf);
                    ui.label(format!("{} · {}", module.name, module.id));
                    ui.label(
                        egui::RichText::new(kind.label())
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "{} · {:.2}/{:.2}/{:.2}",
                            module.material_slot,
                            module.params.color[0],
                            module.params.color[1],
                            module.params.color[2]
                        ))
                        .font(theme::caption()),
                    );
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
                    ui.horizontal(|ui| {
                        let mut enabled = state.params.organs[index].enabled;
                        if ui.checkbox(&mut enabled, "on").changed() {
                            state.params.organs[index].enabled = enabled;
                            changed = true;
                        }
                        if crate::ui::kit::button(ui, "Remove", ButtonKind::Subtle).clicked() {
                            remove = Some(module.id.clone());
                        }
                    });
                    ui.end_row();
                }
            });
    }
    if let Some(id) = remove {
        state.remove_organ_from_plant(&id);
    }
    if changed {
        state.plant_arch_organs_changed();
        if state.plant_arch_status.is_empty() {
            state.plant_arch_status =
                "Updated organ module parameters; the plant and graph rebuilt.".to_owned();
            state.plant_arch_status_ok = true;
        }
    }
    ui.add_space(10.0);
    section_title(ui, "Organ library", theme);
    let defs = builtin_organ_defs();
    egui::Grid::new("organ_library_grid")
        .num_columns(4)
        .spacing([10.0, 3.0])
        .striped(true)
        .show(ui, |ui| {
            ui.label(egui::RichText::new("Organ").strong());
            ui.label(egui::RichText::new("Kind").strong());
            ui.label(egui::RichText::new("Compatible hosts / material").strong());
            ui.label(egui::RichText::new("").strong());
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
        if let Err(error) = state.add_organ_to_plant(&id) {
            state.plant_arch_status = error;
            state.plant_arch_status_ok = false;
        }
    }
}

fn engines_tab(ui: &mut egui::Ui, state: &mut AppState, theme: &theme::Theme) {
    use crate::tree::morphology::{engine_by_id, engines};

    let graph = state.ensure_plant_arch_graph().clone();
    let current_entry = engine_by_id(graph.engine.id()).map(|engine| engine.report_json());
    section_title(ui, "Current plant", theme);
    ui.horizontal_wrapped(|ui| {
        stat_card(ui, "Engine", graph.engine.label(), theme);
        ui.add_space(16.0);
        stat_card(ui, "Engine id", graph.engine.id(), theme);
        ui.add_space(16.0);
        stat_card(ui, "Graph version", &format!("v{}", graph.version), theme);
        ui.add_space(16.0);
        stat_card(ui, "Axes", &graph.axes.len().to_string(), theme);
        ui.add_space(16.0);
        stat_card(
            ui,
            "Sample triangles",
            &current_entry
                .as_ref()
                .and_then(|entry| entry["triangles"].as_u64())
                .unwrap_or(0)
                .to_string(),
            theme,
        );
    });
    ui.add_space(6.0);
    if let Some(engine) = engine_by_id(graph.engine.id()) {
        ui.label(
            egui::RichText::new(format!(
                "Form {} is built by {} · builder {} · {}",
                graph.form,
                engine.label(),
                engine.builder,
                engine.structure
            ))
            .font(theme::caption())
            .color(theme.palette.text_secondary),
        );
    }
    ui.add_space(10.0);
    section_title(ui, "Engine registry", theme);
    ui.label(
        egui::RichText::new(
            "Every engine grows its own structure from the seed and variation, then feeds the same plant graph, persistence, preview and export pipeline. Load a sample species to switch the live plant to that engine.",
        )
        .font(theme::caption())
        .color(theme.palette.text_secondary),
    );
    let mut load_species: Option<String> = None;
    for engine in engines() {
        let entry = engine.report_json();
        let is_current = graph.engine == engine.engine;
        ui.add_space(8.0);
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(engine.label())
                        .font(theme::heading())
                        .color(theme.palette.text_primary),
                );
                ui.label(
                    egui::RichText::new(format!("· {} · {}", engine.id(), engine.builder))
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                if is_current {
                    ui.label(
                        egui::RichText::new("Current engine")
                            .font(theme::caption())
                            .color(theme.palette.accent_text),
                    );
                }
            });
            let forms: Vec<&str> = engine.forms.iter().map(|form| form.label()).collect();
            ui.label(
                egui::RichText::new(format!("Forms: {}", forms.join(", ")))
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
            ui.label(
                egui::RichText::new(engine.structure)
                    .font(theme::caption())
                    .color(theme.palette.text_primary),
            );
            ui.horizontal_wrapped(|ui| {
                stat_card(ui, "Axes", &entry["axes"].to_string(), theme);
                ui.add_space(14.0);
                stat_card(ui, "Segments", &entry["segments"].to_string(), theme);
                ui.add_space(14.0);
                stat_card(
                    ui,
                    "Organ kinds",
                    &entry["organ_kinds"]
                        .as_array()
                        .map(|kinds| kinds.len())
                        .unwrap_or(0)
                        .to_string(),
                    theme,
                );
                ui.add_space(14.0);
                stat_card(
                    ui,
                    "Triangles",
                    &entry["triangles"].as_u64().unwrap_or(0).to_string(),
                    theme,
                );
                ui.add_space(14.0);
                stat_card(
                    ui,
                    "Height m",
                    &format!("{:.2}", entry["height_m"].as_f64().unwrap_or(0.0)),
                    theme,
                );
                ui.add_space(14.0);
                stat_card(
                    ui,
                    "Sample graph",
                    if entry["valid"].as_bool().unwrap_or(false) {
                        "Valid"
                    } else {
                        "Check"
                    },
                    theme,
                );
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if crate::ui::kit::button(
                    ui,
                    &format!("Load sample: {}", engine.sample_species.replace('_', " ")),
                    ButtonKind::Subtle,
                )
                .clicked()
                {
                    load_species = Some(engine.sample_species.to_owned());
                }
            });
        });
    }
    if let Some(id) = load_species {
        if let Some(species) = crate::tree::library::build_species(&id) {
            let engine_label = species.morphology.engine.clone();
            state.apply_plant_arch_species(species);
            state.plant_arch_status =
                format!("Loaded {id} · engine {engine_label} is now live on the plant.");
            state.plant_arch_status_ok = true;
        } else {
            state.plant_arch_status = format!("Sample species \"{id}\" is not in the library.");
            state.plant_arch_status_ok = false;
        }
    }
}

fn species_tab(ui: &mut egui::Ui, state: &mut AppState, theme: &theme::Theme) {
    let mut create = false;
    let mut mixed = false;
    let mut apply_custom = false;
    let mut copy_json = false;
    let mut save_changes = false;
    let mut reopen: Option<usize> = None;
    let mut custom = state.plant_arch_custom_species.clone();
    let mut name = state.plant_arch_species_name.clone();

    ui.label(
        egui::RichText::new(format!(
            "Descriptor format v{} · same validated blocks for built-in and custom species: morphology, organ modules, generator settings, parameter ranges, tolerances, growth, phenology, variation and materials.",
            crate::species::SPECIES_VERSION
        ))
        .font(theme::caption())
        .color(theme.palette.text_secondary),
    );
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label("Custom species name");
        ui.add(
            egui::TextEdit::singleline(&mut name)
                .desired_width(220.0)
                .hint_text("Garden birch"),
        );
        if crate::ui::kit::button_sized(ui, "Create + save", ButtonKind::Primary, 110.0)
            .on_hover_text("Create a custom species descriptor from the live plant and save it in the user library.")
            .clicked()
        {
            create = true;
        }
        if crate::ui::kit::button_sized(ui, "Use in mixed forest", ButtonKind::Secondary, 140.0)
            .on_hover_text("Place the custom species beside Oak in the forest species list and open Forest mode.")
            .clicked()
        {
            mixed = true;
        }
    });
    state.plant_arch_species_name = name;
    if create {
        if let Err(error) = state.create_plant_arch_custom_species() {
            state.plant_arch_status = format!("Custom species error: {error}");
            state.plant_arch_status_ok = false;
        }
        custom = state.plant_arch_custom_species.clone();
    }
    if mixed {
        if let Err(error) = state.use_custom_species_in_mixed_forest() {
            state.plant_arch_status = format!("Mixed forest error: {error}");
            state.plant_arch_status_ok = false;
        }
        custom = state.plant_arch_custom_species.clone();
    }
    ui.add_space(8.0);
    ui.columns(2, |columns| {
        columns[0].vertical(|ui| {
            section_title(ui, "Saved custom species", theme);
            if state.plant_arch_custom_library.is_empty() {
                ui.label(
                    egui::RichText::new(
                        "No saved custom species yet. Create one from the live plant above.",
                    )
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
                );
            } else {
                let library = state.plant_arch_custom_library.clone();
                egui::Grid::new("custom_species_library_grid")
                    .num_columns(3)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        for (index, entry) in library.iter().enumerate() {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} · {} organs",
                                    entry.name,
                                    entry.organs.len()
                                ))
                                .font(theme::caption()),
                            );
                            ui.label(
                                egui::RichText::new(&entry.id)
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
        columns[1].vertical(|ui| {
            section_title(ui, "Current custom descriptor", theme);
            if let Some(species) = &custom {
                ui.label(
                    egui::RichText::new(format!(
                        "{} ({}) · v{} · {} · builder {}",
                        species.name,
                        species.id,
                        species.version,
                        species.morphology.engine,
                        species.morphology.builder
                    ))
                    .font(theme::caption()),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "{} organs · graph: {}",
                        species.organs.len(),
                        species
                            .plant_graph
                            .as_ref()
                            .map(|graph| graph.summary())
                            .unwrap_or_else(|| "not built".to_owned())
                    ))
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
                );
            } else {
                ui.label(
                    egui::RichText::new(
                        "Create a custom species to edit and share its descriptor blocks.",
                    )
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
                );
            }
        });
    });
    if let Some(index) = reopen {
        if let Some(species) = state.plant_arch_custom_library.get(index).cloned() {
            state.apply_plant_arch_species(species);
            custom = state.plant_arch_custom_species.clone();
        }
    }
    if let Some(species) = &mut custom {
        ui.add_space(8.0);
        section_title(ui, "Descriptor blocks", theme);
        ui.columns(2, |columns| {
            columns[0].vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label("Phenology");
                    ui.checkbox(&mut species.phenology.deciduous, "deciduous");
                });
                egui::Grid::new("descriptor_phenology_grid")
                    .num_columns(2)
                    .spacing([8.0, 3.0])
                    .show(ui, |ui| {
                        for (label, month) in [
                            ("Leaf out month", &mut species.phenology.leaf_out_month),
                            ("Leaf drop month", &mut species.phenology.leaf_drop_month),
                            ("Flowering month", &mut species.phenology.flowering_month),
                            ("Fruiting month", &mut species.phenology.fruiting_month),
                        ] {
                            ui.label(egui::RichText::new(label).font(theme::caption()));
                            ui.add(egui::DragValue::new(month).range(1..=12));
                            ui.end_row();
                        }
                    });
                ui.label(
                    egui::RichText::new(species.phenology.summary())
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
            });
            columns[1].vertical(|ui| {
                ui.label(
                    egui::RichText::new("Environmental tolerances")
                        .font(theme::caption())
                        .strong(),
                );
                egui::Grid::new("descriptor_tolerance_grid")
                    .num_columns(3)
                    .spacing([6.0, 3.0])
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("Moisture").font(theme::caption()));
                        ui.add(
                            egui::DragValue::new(&mut species.tolerances.moisture[0])
                                .speed(0.01)
                                .range(0.0..=1.0),
                        );
                        ui.add(
                            egui::DragValue::new(&mut species.tolerances.moisture[1])
                                .speed(0.01)
                                .range(0.0..=1.0),
                        );
                        ui.end_row();
                        ui.label(egui::RichText::new("Light").font(theme::caption()));
                        ui.add(
                            egui::DragValue::new(&mut species.tolerances.light[0])
                                .speed(0.01)
                                .range(0.0..=1.0),
                        );
                        ui.add(
                            egui::DragValue::new(&mut species.tolerances.light[1])
                                .speed(0.01)
                                .range(0.0..=1.0),
                        );
                        ui.end_row();
                    });
                ui.label(
                    egui::RichText::new(species.tolerances.summary())
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Growth").font(theme::caption()));
                    ui.add(
                        egui::DragValue::new(&mut species.growth.vigour)
                            .speed(0.01)
                            .range(0.05..=1.0)
                            .prefix("vigour "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut species.growth.apical_dominance)
                            .speed(0.01)
                            .range(0.0..=1.0)
                            .prefix("apical "),
                    );
                });
                ui.label(
                    egui::RichText::new(format!(
                        "Lifespan {:.0} y · rate {:.2} · parameter ranges {}",
                        species.lifespan,
                        species.growth_rate,
                        species.parameter_ranges.ranges().len()
                    ))
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
                );
            });
        });
        ui.label(
            egui::RichText::new(format!(
                "Variation seed {} · leaf colour range ±{:.2} · material colours bark {:.2}/{:.2}/{:.2} leaf {:.2}/{:.2}/{:.2}",
                species.variation.seed,
                species.parameter_ranges.leaf_color.max,
                species.materials.bark_color[0],
                species.materials.bark_color[1],
                species.materials.bark_color[2],
                species.materials.leaf_color[0],
                species.materials.leaf_color[1],
                species.materials.leaf_color[2],
            ))
            .font(theme::caption())
            .color(theme.palette.text_secondary),
        );
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if crate::ui::kit::button_sized(ui, "Save descriptor changes", ButtonKind::Primary, 146.0)
                .clicked()
            {
                save_changes = true;
            }
            if crate::ui::kit::button_sized(ui, "Apply to plant", ButtonKind::Secondary, 96.0)
                .clicked()
            {
                apply_custom = true;
            }
            if crate::ui::kit::button_sized(ui, "Copy share JSON", ButtonKind::Secondary, 112.0)
                .on_hover_text("Copy the full species descriptor JSON so another machine can reopen or share it.")
                .clicked()
            {
                copy_json = true;
            }
        });
        if save_changes {
            match state.save_plant_arch_species_descriptor(species.clone()) {
                Ok(message) => {
                    state.plant_arch_status = message;
                    state.plant_arch_status_ok = true;
                }
                Err(error) => {
                    state.plant_arch_status = format!("Descriptor error: {error}");
                    state.plant_arch_status_ok = false;
                }
            }
        }
        if apply_custom {
            let species = species.clone();
            state.apply_plant_arch_species(species);
        }
        if copy_json {
            match species.to_json() {
                Ok(json) => {
                    let bytes = json.len();
                    ui.ctx().copy_text(json);
                    state.plant_arch_status =
                        format!("Copied share JSON ({bytes} bytes) to the clipboard.");
                    state.plant_arch_status_ok = true;
                }
                Err(error) => {
                    state.plant_arch_status = format!("Share error: {error}");
                    state.plant_arch_status_ok = false;
                }
            }
        }
    }
}
