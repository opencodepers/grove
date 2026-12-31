//! The right column's studio pages, built like SpeedTree's material column.
//!
//! Materials, Material Sets, Meshes, Leaf, Masks, Displacements and Rules sit on
//! the tab strip under the season row. Every value here is saved in the scene: the
//! pages read and write [`crate::tree::studio::Studio`]. A control that cannot
//! act on the tree yet is drawn greyed, with a one-line reason on hover.
//!
//! The Materials page carries a preview, its four sub-tabs (Settings, Cutouts,
//! Meshes, UV Areas), the five Settings groups and the twelve map slots.

use super::widgets::{header, panel};
use crate::app::{AppState, LogLevel, Panel};
use crate::theme::{self, Theme};
use crate::tree::studio::{
    DisplacementSlot, DisplacementTarget, MaskSlot, MaterialTab, RuleChange, RuleCondition,
    StudioPage,
};
use eframe::egui;
use egui::{Align2, Color32, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

/// The map slot picture, in pixels.
const SLOT_PICTURE: f32 = 18.0;

// ---- entry point -----------------------------------------------------------

pub(super) fn materials_panel(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    let theme = state.theme;
    panel(ui, rect, &theme, |ui| {
        let title = if state.studio.page == StudioPage::Leaf {
            "Leaf"
        } else {
            "Materials"
        };
        let (_, close) = header(ui, &theme, title, None, Some(Panel::Materials));
        if close {
            state.layout.set_visible(Panel::Materials, false);
        }
        page_tabs(ui, &theme, state);

        let mut changed = false;
        match state.studio.page {
            StudioPage::Materials => materials_page(ui, &theme, state, &mut changed),
            StudioPage::MaterialSets => sets_page(ui, &theme, state),
            StudioPage::Meshes => meshes_page(ui, &theme, state),
            StudioPage::Leaf => leaf_page(ui, &theme, state),
            StudioPage::Masks => masks_page(ui, &theme, state),
            StudioPage::Displacements => displacements_page(ui, &theme, state),
            StudioPage::Rules => rules_page(ui, &theme, state),
        }
        if changed {
            state.sync_materials_from_studio();
        }
    });
}

// ---- tab strips ------------------------------------------------------------

/// The page tabs across the top of the right column, as a wrapping kit tab
/// bar.
fn page_tabs(ui: &mut egui::Ui, _theme: &Theme, state: &mut AppState) {
    let mut selected = StudioPage::ALL
        .iter()
        .position(|page| *page == state.studio.page)
        .unwrap_or(0);
    let tabs: Vec<crate::ui::kit::Tab<'_>> = StudioPage::ALL
        .iter()
        .map(|page| crate::ui::kit::Tab::new(page.label()))
        .collect();
    if crate::ui::kit::tab_bar(ui, &tabs, &mut selected, true).changed()
        && let Some(page) = StudioPage::ALL.get(selected)
    {
        state.studio.page = *page;
    }
}

/// The sub-tabs of the Materials page, as a wrapping kit tab bar.
fn sub_tabs(ui: &mut egui::Ui, _theme: &Theme, state: &mut AppState) {
    let mut selected = MaterialTab::ALL
        .iter()
        .position(|tab| *tab == state.studio.tab)
        .unwrap_or(0);
    let tabs: Vec<crate::ui::kit::Tab<'_>> = MaterialTab::ALL
        .iter()
        .map(|tab| crate::ui::kit::Tab::new(tab.label()))
        .collect();
    if crate::ui::kit::tab_bar(ui, &tabs, &mut selected, true).changed()
        && let Some(tab) = MaterialTab::ALL.get(selected)
    {
        state.studio.tab = *tab;
    }
}

// ---- Materials page --------------------------------------------------------

fn materials_page(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState, changed: &mut bool) {
    ui.add_space(4.0);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 92.0), Sense::hover());
    let preview = Rect::from_min_size(
        pos2(row.left() + 10.0, row.top() + 4.0),
        vec2((row.width() - 20.0).max(60.0), 84.0),
    );
    draw_preview(ui, theme, state, preview);

    // The material name: the name of the active set, edited in place.
    let mut name = state.studio.active_name();
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new("Name")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        let width = (ui.available_width() - 12.0).max(80.0);
        let response = crate::ui::kit::text_field_with(
            ui,
            &mut name,
            crate::ui::kit::TextInputOptions::new(width).label("Material set name"),
        )
        .on_hover_text("The name of the active material set.");
        if response.changed()
            && let Some(set) = state.studio.material_sets.get_mut(state.studio.active_set)
        {
            set.name = name;
        }
    });

    // The two textures the tree draws with, always in reach.
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add_space(10.0);
        if texture_picker(ui, theme, "Bark", &mut state.materials.bark_texture) {
            state.reload_textures();
        }
        if texture_picker(ui, theme, "Leaf card", &mut state.materials.leaf_texture) {
            state.reload_textures();
        }
    });
    ui.add_space(2.0);

    sub_tabs(ui, theme, state);
    match state.studio.tab {
        MaterialTab::Settings => settings_tab(ui, theme, state, changed),
        MaterialTab::Cutouts => cutouts_tab(ui, theme, state, changed),
        MaterialTab::Meshes => material_meshes_tab(ui, theme, state),
        MaterialTab::UvAreas => uv_areas_tab(ui, theme, state),
        MaterialTab::Shader => shader_tab(ui, theme, state, changed),
    }
}

/// The big preview: the bark colour on the left, the leaf colour on the right,
/// the name on a plate at the bottom and the triangle count of the set.
fn draw_preview(ui: &mut egui::Ui, theme: &Theme, state: &AppState, rect: Rect) {
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 8.0, theme.palette.bg_sunken);
    let bark = state.materials.bark_color;
    let leaves = state.materials.leaf_color;
    let steps = 40;
    for index in 0..steps {
        let t = index as f32 / (steps - 1) as f32;
        let colour = mix3(bark, leaves, t);
        let left = rect.left() + rect.width() * index as f32 / steps as f32;
        let right = rect.left() + rect.width() * (index + 1) as f32 / steps as f32 + 0.5;
        painter.rect_filled(
            Rect::from_min_max(pos2(left, rect.top()), pos2(right, rect.bottom())),
            0.0,
            to_color(colour),
        );
    }
    // A little light from above, so the preview reads as a surface.
    for index in 0..10 {
        let y = rect.top() + rect.height() * index as f32 / 10.0;
        let shade = (index as f32 / 10.0 * 5.0) as u8;
        painter.rect_filled(
            Rect::from_min_max(
                pos2(rect.left(), y),
                pos2(rect.right(), y + rect.height() / 10.0 + 0.5),
            ),
            0.0,
            theme::with_alpha(theme.palette.bg_sunken, shade * 4),
        );
    }
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.0, theme.palette.border_strong),
        StrokeKind::Inside,
    );

    // The leaf card, as a small outline over the preview.
    let card = Rect::from_center_size(
        pos2(
            rect.left() + rect.width() * 0.5,
            rect.top() + rect.height() * 0.42,
        ),
        vec2(26.0, 34.0),
    );
    painter.rect_stroke(
        card,
        theme.spacing.radius_sm,
        Stroke::new(1.0, theme::with_alpha(theme.palette.text_primary, 140)),
        StrokeKind::Inside,
    );

    let caption = state.studio.active_name();
    let plate = Rect::from_min_size(
        pos2(rect.left() + 6.0, rect.bottom() - 26.0),
        vec2(rect.width() - 12.0, 20.0),
    );
    painter.rect_filled(
        plate,
        egui::CornerRadius::same(theme::SHAPE_S),
        theme::with_alpha(theme.palette.bg_sunken, 205),
    );
    painter.with_clip_rect(plate).text(
        pos2(plate.left() + 6.0, plate.center().y),
        Align2::LEFT_CENTER,
        &caption,
        theme::caption_strong(),
        theme.palette.text_primary,
    );
    let count = format!("{} tris", thousands(state.stats.total()));
    let galley = painter.layout_no_wrap(
        count,
        crate::ui::typography::caption(painter.ctx()),
        theme.palette.text_primary,
    );
    let count_pill = Rect::from_min_size(
        pos2(
            rect.right() - 8.0 - galley.size().x - 10.0,
            rect.top() + 7.0,
        ),
        galley.size() + vec2(10.0, 6.0),
    );
    painter.rect_filled(
        count_pill,
        egui::CornerRadius::same(theme::SHAPE_S),
        theme::with_alpha(theme.palette.bg_overlay, 225),
    );
    painter.with_clip_rect(rect).galley(
        count_pill.min + vec2(5.0, 3.0),
        galley,
        theme.palette.text_primary,
    );
}

/// One map or texture chip: its name and the file it uses. A click opens the
/// list of images in `assets/`.
fn texture_picker(ui: &mut egui::Ui, theme: &Theme, label: &str, target: &mut String) -> bool {
    let mut changed = false;
    let caption = match file_name(target) {
        Some(name) if name.chars().count() > 16 => {
            let short: String = name.chars().take(15).collect();
            format!("{short}\u{2026}")
        }
        Some(name) => name,
        None => "No map".to_owned(),
    };
    let response = ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .font(theme::caption())
                .font(theme::caption_strong()),
        )
        .min_size(vec2(0.0, 24.0)),
    );
    ui.label(
        egui::RichText::new(caption)
            .font(theme::caption())
            .color(theme.palette.text_secondary),
    );
    egui::Popup::menu(&response).show(|ui| {
        ui.label(
            egui::RichText::new(format!("The image {label} uses"))
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        if ui.button("None").clicked() {
            target.clear();
            changed = true;
            ui.close();
        }
        for path in asset_textures() {
            let name = file_name(&path).unwrap_or_else(|| path.clone());
            if ui.button(name).clicked() {
                *target = path;
                changed = true;
                ui.close();
            }
        }
    });
    changed
}

// ---- Shader sub-tab --------------------------------------------------------

/// The Shader sub-tab: pick the bark, leaf or snow graph, open the node
/// editor, load a preset, and read the glTF export report of the graph.
fn shader_tab(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState, changed: &mut bool) {
    use crate::tree::shader::{ShaderGraph, ShaderTarget};
    egui::ScrollArea::vertical()
        .id_salt("studio_shader_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.add_space(4.0);
            group(ui, theme, "Target");
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                for target in ShaderTarget::ALL {
                    crate::ui::kit::selectable_value(ui, &mut state.shader_target, target, target.label())
                        .on_hover_text("The material the node shader graph shapes.");
                }
            });
            let target = state.shader_target;
            let has = state.materials.shaders.get(target).is_some();
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                if ui
                    .button("New graph")
                    .on_hover_text("Create a colour and roughness graph for this material.")
                    .clicked()
                {
                    let graph = ShaderGraph::from_values(target, None, None, None);
                    state.materials.shaders.set(target, graph);
                    state.shader_selected = None;
                    state.shader_selected_link = None;
                    state.shader_window = true;
                    state.shader_status = format!("Created a {} graph.", target.label());
                    *changed = true;
                }
                if ui
                    .button("Open editor")
                    .on_hover_text("Open the node canvas window.")
                    .clicked()
                {
                    state.shader_window = true;
                }
                if ui
                    .button("Use preset")
                    .on_hover_text("Load the built-in graph for this material.")
                    .clicked()
                {
                    let graph = ShaderGraph::preset(target);
                    state.materials.shaders.set(target, graph);
                    state.shader_selected = None;
                    state.shader_selected_link = None;
                    state.shader_status = format!("Loaded the {} preset graph.", target.label());
                    *changed = true;
                }
                if has && ui.button("Remove").clicked() {
                    state.materials.shaders.clear(target);
                    state.shader_selected = None;
                    state.shader_selected_link = None;
                    state.shader_status = format!(
                        "Removed the {} graph. The plain material settings are used.",
                        target.label()
                    );
                    *changed = true;
                }
            });
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.add_space(10.0);
                let text = if has {
                    format!(
                        "{} graph: connected nodes drive the viewport, previews, billboards and exports.",
                        target.label()
                    )
                } else {
                    format!(
                        "No {} graph. The plain material settings are used.",
                        target.label()
                    )
                };
                ui.label(
                    egui::RichText::new(text)
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
            });
            if let Some(graph) = state.materials.shaders.get(target) {
                let reachable = graph.reachable_nodes().len();
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "{} nodes ({} connected), {} wires.",
                            graph.nodes.len(),
                            reachable,
                            graph.links.len()
                        ))
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                    );
                });
            }
            if let Some(report) = state.materials.shader_report(target) {
                group(ui, theme, "glTF export report");
                for line in report.lines() {
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new(line).font(theme::micro()).color(if report.exportable {
                                theme.palette.text_secondary
                            } else {
                                theme.palette.status_warning_text
                            }),
                        );
                    });
                }
            }
            if !state.shader_status.is_empty() {
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(state.shader_status.clone())
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                });
            }
        });
}

// ---- Settings sub-tab ------------------------------------------------------

/// One surface response row: a label and a 0 to 1 drag value.
fn surface_row(ui: &mut egui::Ui, theme: &Theme, label: &str, value: &mut f32, tip: &str) -> bool {
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(label)
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        ui.add(
            crate::ui::kit::Number::new(value)
                .range(0.0..=1.0)
                .speed(0.01)
                .fixed_decimals(2),
        )
        .on_hover_text(tip)
        .changed()
    })
    .inner
}

fn settings_tab(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState, changed: &mut bool) {
    egui::ScrollArea::vertical()
        .id_salt("studio_settings_scroll")
        .vertical_scroll_offset(state.studio_scroll)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.add_space(4.0);

            // Main.
            group(ui, theme, "Main");
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                let mut two_sided = state.studio.two_sided;
                if crate::ui::kit::checkbox(ui, &mut two_sided, "Two-sided")
                    .on_hover_text("The leaf card is lit the same on both faces.")
                    .changed()
                {
                    state.studio.two_sided = two_sided;
                    *changed = true;
                }
            });

            // Surface response: advanced leaf and bark look, and the
            // per-plant colour shift driven by its seed.
            group(ui, theme, "Surface");
            let mut surface_changed = false;
            if surface_row(
                ui,
                theme,
                "Leaf translucency",
                &mut state.materials.leaf_translucency,
                "How much light passes through the leaves, from 0 to 1.",
            ) {
                surface_changed = true;
            }
            let mut subsurface = state.materials.subsurface.clamp(0.0, 1.0);
            if surface_row(
                ui,
                theme,
                "Subsurface",
                &mut subsurface,
                "The subsurface look of the leaves, from 0 to 1.",
            ) {
                state.materials.subsurface = subsurface;
                if let Some(map) = state
                    .studio
                    .maps
                    .iter_mut()
                    .find(|map| map.name == "Subsurface")
                {
                    map.value = subsurface;
                    map.on = true;
                }
                surface_changed = true;
            }
            if surface_row(
                ui,
                theme,
                "Bark bump",
                &mut state.materials.bark_bump,
                "Bark ridge relief strength, from 0 to 1.",
            ) {
                surface_changed = true;
            }
            if surface_row(
                ui,
                theme,
                "Bark wetness",
                &mut state.materials.bark_wetness,
                "Wet sheen and darker bark, from 0 to 1.",
            ) {
                surface_changed = true;
            }
            if surface_row(
                ui,
                theme,
                "Plant variation",
                &mut state.materials.material_variation,
                "Small per-plant colour shift, from 0 to 1.",
            ) {
                surface_changed = true;
            }
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Variation seed")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                if ui
                    .add(
                        crate::ui::kit::Number::new(&mut state.materials.material_seed)
                            .range(0..=999_999)
                            .speed(1.0),
                    )
                    .on_hover_text("Seed of the per-plant colour shift.")
                    .changed()
                {
                    surface_changed = true;
                }
            });
            if surface_changed {
                *changed = true;
            }

            // Bakes: per-vertex AO and tangent-space normal maps.
            group(ui, theme, "Bakes");
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                let mut ao = state.materials.bakes.ao;
                if crate::ui::kit::checkbox(ui, &mut ao, "Ambient occlusion")
                    .on_hover_text("Bake per-vertex AO so cavities and dense crown areas go darker in the viewport, preview, billboards and exports.")
                    .changed()
                {
                    state.materials.bakes.ao = ao;
                    *changed = true;
                }
                let mut normal_map = state.materials.bakes.normal_map;
                if crate::ui::kit::checkbox(ui, &mut normal_map, "Normal map")
                    .on_hover_text("Bake bark ridge and leaf card tangent-space normal maps, written beside each export and referenced by the materials.")
                    .changed()
                {
                    state.materials.bakes.normal_map = normal_map;
                    *changed = true;
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Resolution")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                let mut resolution = state.materials.bakes.resolution as f32;
                if ui
                    .add(
                        crate::ui::kit::Number::new(&mut resolution)
                            .range(64.0..=1024.0)
                            .speed(16.0)
                            .fixed_decimals(0)
                            .suffix(" px"),
                    )
                    .on_hover_text("Side of each baked normal map, in pixels.")
                    .changed()
                {
                    state.materials.bakes.resolution =
                        (resolution.round() as u32).clamp(64, 1024);
                    *changed = true;
                }
            });
            if surface_row(
                ui,
                theme,
                "Strength",
                &mut state.materials.bakes.strength,
                "Strength of both bakes, from 0 to 1.",
            ) {
                *changed = true;
            }
            let settings = state.materials.bakes.clamped();
            let nothing_to_bake = !settings.any_enabled();
            let can_bake = !state.lods.is_empty();
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                if ui
                    .add_enabled(
                        can_bake,
                        egui::Button::new(egui::RichText::new("Bake").font(theme::body())),
                    )
                    .on_hover_text("Bake the checked bakes into the current tree now.")
                    .clicked()
                {
                    state.bake_materials_now();
                    *changed = true;
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(if nothing_to_bake {
                        "Nothing to bake: turn on Ambient occlusion or Normal map first."
                    } else if can_bake {
                        "Bake writes AO into the geometry and prepares the normal maps."
                    } else {
                        "Nothing to bake: no tree mesh is loaded."
                    })
                    .font(theme::caption())
                    .color(theme.palette.text_disabled),
                );
            });
            for line in &state.bake_status {
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(10.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(line)
                                .font(theme::caption())
                                .color(theme.palette.text_secondary),
                        )
                        .wrap(),
                    );
                });
            }

            // Per-LOD materials: each LOD level can carry its own bark and
            // leaf colour, roughness, leaf cards, billboard tint and bake source.
            group(ui, theme, "LOD materials");
            let mut level = state.lod_material_level.min(
                crate::tree::lod_materials::LOD_MATERIAL_COUNT - 1,
            );
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new("Level")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                for option in 0..crate::tree::lod_materials::LOD_MATERIAL_COUNT {
                    if crate::ui::kit::selectable_label(ui, level == option, format!("LOD {option}"))
                        .on_hover_text("Pick the LOD level whose material overrides to edit.")
                        .clicked()
                    {
                        level = option;
                    }
                }
            });
            state.lod_material_level = level;
            let resolved = state.materials.material_for_lod(level);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                let mut own = resolved.customised;
                if crate::ui::kit::checkbox(ui, &mut own, "Own material for this LOD")
                    .on_hover_text("Give this LOD level its own material values instead of the base materials.")
                    .changed()
                {
                    if own {
                        let default_cards = state.params.leaf_cards.clamp(1, 4);
                        let entry = state.materials.lod_material_mut(level);
                        entry.bark_color = Some(resolved.bark_color);
                        entry.leaf_color = Some(resolved.leaf_color);
                        entry.roughness = Some(resolved.roughness);
                        entry.leaf_cards = Some(default_cards);
                    } else if let Some(entry) = state.materials.lod_materials.get_mut(level) {
                        *entry = crate::tree::lod_materials::LodMaterial::default();
                        state.materials.clamp_lod_materials();
                    }
                    *changed = true;
                }
            });
            if resolved.customised {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    let mut bark = resolved.bark_color;
                    if crate::ui::kit::color_field(ui, &mut bark, "Bark", true, 52.0)
                        .on_hover_text("Bark base colour on this LOD.")
                        .changed()
                    {
                        state.materials.lod_material_mut(level).bark_color = Some(bark);
                        *changed = true;
                    }
                    let mut leaf = resolved.leaf_color;
                    if crate::ui::kit::color_field(ui, &mut leaf, "Leaf", true, 52.0)
                        .on_hover_text("Leaf base colour on this LOD.")
                        .changed()
                    {
                        state.materials.lod_material_mut(level).leaf_color = Some(leaf);
                        *changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Roughness")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    let mut roughness = resolved.roughness;
                    if ui
                        .add(
                            crate::ui::kit::Number::new(&mut roughness)
                                .range(0.02..=1.0)
                                .speed(0.01)
                                .fixed_decimals(2),
                        )
                        .on_hover_text("Roughness on this LOD, 0.02 to 1.")
                        .changed()
                    {
                        state.materials.lod_material_mut(level).roughness = Some(roughness);
                        *changed = true;
                    }
                    let mut cards = resolved
                        .leaf_cards
                        .unwrap_or(state.params.leaf_cards.clamp(1, 4)) as f32;
                    ui.label(
                        egui::RichText::new("Cards")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    if ui
                        .add(
                            crate::ui::kit::Number::new(&mut cards)
                                .range(1.0..=4.0)
                                .speed(0.1)
                                .fixed_decimals(0),
                        )
                        .on_hover_text("Leaf cards per leaf on this LOD, 1 to 4.")
                        .changed()
                    {
                        state.materials.lod_material_mut(level).leaf_cards =
                            Some((cards.round() as u32).clamp(1, 4));
                        *changed = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    let mut tint = resolved.billboard_tint;
                    if crate::ui::kit::color_field(ui, &mut tint, "Tint", true, 52.0)
                        .on_hover_text("Colour multiplier of the billboard baked from this level.")
                        .changed()
                    {
                        state.materials.lod_material_mut(level).billboard_tint = Some(tint);
                        *changed = true;
                    }
                    ui.label(
                        egui::RichText::new("AO / normals")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    for source in [
                        crate::tree::lod_materials::LodBakeSource::Own,
                        crate::tree::lod_materials::LodBakeSource::Lod0,
                    ] {
                        if crate::ui::kit::selectable_label(
                            ui,
                            resolved.bake_source == source,
                            source.label(),
                        )
                        .on_hover_text("Use this LOD's own AO and normal bake, or reuse LOD 0's.")
                        .clicked()
                            && resolved.bake_source != source
                        {
                            state.materials.lod_material_mut(level).bake_source = source;
                            *changed = true;
                        }
                    }
                });
            }

            // Variations.
            group(ui, theme, "Variations");
            let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
            let bar_rect = Rect::from_min_size(
                pos2(bar.left() + 8.0, bar.top() + 2.0),
                vec2((bar.width() - 16.0).max(40.0), 18.0),
            );
            let from = state.studio.variation_from;
            let to = state.studio.variation_to;
            for index in 0..32 {
                let t = index as f32 / 31.0;
                let colour = mix3(from, to, t);
                let left = bar_rect.left() + bar_rect.width() * index as f32 / 32.0;
                let right = bar_rect.left() + bar_rect.width() * (index + 1) as f32 / 32.0 + 0.5;
                ui.painter().rect_filled(
                    Rect::from_min_max(pos2(left, bar_rect.top()), pos2(right, bar_rect.bottom())),
                    0.0,
                    to_color(colour),
                );
            }
            ui.painter().rect_stroke(
                bar_rect,
                2.0,
                Stroke::new(1.0, theme.palette.border_strong),
                StrokeKind::Inside,
            );
            let amount = state.studio.variations_amount;
            let amount_rect = Rect::from_min_size(
                pos2(
                    bar_rect.left() + bar_rect.width() * amount.clamp(0.0, 1.0) - 1.0,
                    bar_rect.top() - 2.0,
                ),
                vec2(2.0, bar_rect.height() + 4.0),
            );
            ui.painter().rect_filled(amount_rect, 1.0, theme.palette.accent_default);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                if crate::ui::kit::color_field(ui, &mut state.studio.variation_from, "Colour", true, 52.0)
                    .changed()
                {
                    state.apply_variations();
                    *changed = true;
                }
                ui.label(
                    egui::RichText::new("start")
                        .font(theme::caption())
                        .color(theme.palette.text_disabled),
                );
                if crate::ui::kit::color_field(ui, &mut state.studio.variation_to, "Colour", true, 52.0)
                    .changed()
                {
                    state.apply_variations();
                    *changed = true;
                }
                ui.label(
                    egui::RichText::new("end")
                        .font(theme::caption())
                        .color(theme.palette.text_disabled),
                );
            });
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Amount")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                if ui
                    .add(
                        crate::ui::kit::Number::new(&mut state.studio.variations_amount)
                            .range(0.0..=1.0)
                            .speed(0.01)
                            .fixed_decimals(2),
                    )
                    .on_hover_text("How far the leaf colour moves toward the end of the gradient.")
                    .changed()
                {
                    state.apply_variations();
                    *changed = true;
                }
            });

            // Back.
            group(ui, theme, "Back");
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Material")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                ui.spacing_mut().item_spacing.x = 2.0;
                for option in ["Same as front", "Own colour"] {
                    let selected = state.studio.back_material == option;
                    if crate::ui::kit::selectable_label(ui, selected, option)
                        .on_hover_text(
                            "The material the leaf shader draws on the back face of a card.",
                        )
                        .clicked()
                        && !selected
                    {
                        state.studio.back_material = option.to_owned();
                        state.sync_materials_from_studio();
                    }
                }
            });
            if state.studio.back_material == "Own colour" {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Colour")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    if crate::ui::kit::color_field(ui, &mut state.studio.back_color, "Colour", true, 52.0)
                        .on_hover_text("The colour of the back face.")
                        .changed()
                    {
                        state.sync_materials_from_studio();
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Spacing")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                let response = ui
                    .add(
                        crate::ui::kit::Number::new(&mut state.studio.back_spacing)
                            .range(0.0..=0.05)
                            .speed(0.001)
                            .fixed_decimals(3)
                            .suffix(" m"),
                    )
                    .on_hover_text(
                        "The gap between the front and the back face, in metres. 0 writes one face; more lets a leaf lit from behind show its back.",
                    );
                if response.changed() {
                    state.sync_materials_from_studio();
                }
            });

            // Atlas.
            group(ui, theme, "Atlas");
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Scale")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                if ui
                    .add(
                        crate::ui::kit::Number::new(&mut state.studio.atlas_scale)
                            .range(0.1..=4.0)
                            .speed(0.01)
                            .fixed_decimals(2),
                    )
                    .changed()
                {
                    *changed = true;
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Handling")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                ui.spacing_mut().item_spacing.x = 2.0;
                for handling in ["Fit", "Stretch", "Crop", "Whole"] {
                    let selected = state.studio.atlas_handling == handling;
                    if crate::ui::kit::selectable_label(ui, selected, handling)
                        .clicked()
                        && !selected
                    {
                        state.studio.atlas_handling = handling.to_owned();
                        *changed = true;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Name")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                let width = (ui.available_width() - 16.0).max(60.0);
                if crate::ui::kit::text_field_with(
                    ui,
                    &mut state.studio.atlas_name,
                    crate::ui::kit::TextInputOptions::new(width).label("Atlas name"),
                )
                .changed()
                {
                    *changed = true;
                }
            });

            // Other.
            group(ui, theme, "Other");
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Max resolution")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                ui.spacing_mut().item_spacing.x = 2.0;
                for resolution in [512u32, 1024, 2048, 4096] {
                    let selected = state.studio.max_resolution == resolution;
                    if crate::ui::kit::selectable_label(ui, selected, resolution.to_string())
                        .clicked()
                        && !selected
                    {
                        state.studio.max_resolution = resolution;
                        *changed = true;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("User data")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                let width = (ui.available_width() - 16.0).max(60.0);
                if crate::ui::kit::text_field_with(
                    ui,
                    &mut state.studio.user_data,
                    crate::ui::kit::TextInputOptions::new(width)
                        .hint("free text")
                        .label("User data"),
                )
                .changed()
                {
                    *changed = true;
                }
            });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                if ui
                    .button(egui::RichText::new("Make New Set").font(theme::caption()))
                    .on_hover_text("Copy the current materials into a new set and make it active.")
                    .clicked()
                {
                    let name = format!("Material {}", state.studio.material_sets.len() + 1);
                    let materials = state.materials.clone();
                    state.studio.new_set(&name, &materials);
                    state.log(LogLevel::Info, format!("New material set “{name}”."));
                }
                if ui
                    .button(egui::RichText::new("Rebuild Maps").font(theme::caption()))
                    .on_hover_text("Read the map slots again and push them into the shaders.")
                    .clicked()
                {
                    state.sync_materials_from_studio();
                    state.reload_textures();
                    let on = state.studio.maps.iter().filter(|map| map.on).count();
                    state.log(
                        LogLevel::Info,
                        format!("Rebuilt {} of 12 map slots.", on),
                    );
                }
            });

            // The twelve map slots, two columns.
            group(ui, theme, "Maps");
            map_grid(ui, theme, state, changed);
            ui.add_space(6.0);
        });
}

/// Two columns of map slots: the picture, the name, the value and the tick.
fn map_grid(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState, changed: &mut bool) {
    let gap = 6.0;
    let width = ((ui.available_width() - 16.0 - gap) * 0.5).max(80.0);
    for row in 0..6 {
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            for column in 0..2 {
                let index = row + column * 6;
                map_cell(ui, theme, state, index, width, changed);
                if column == 0 {
                    ui.add_space(gap);
                }
            }
        });
    }
}

fn map_cell(
    ui: &mut egui::Ui,
    theme: &Theme,
    state: &mut AppState,
    index: usize,
    width: f32,
    changed: &mut bool,
) {
    let Some(mut slot) = state.studio.maps.get(index).cloned() else {
        return;
    };
    let mut touched = false;
    let (cell, _) = ui.allocate_exact_size(vec2(width, 42.0), Sense::hover());

    // The tick, drawn as a small box so the cell stays on the 4 px grid.
    let tick = Rect::from_min_size(pos2(cell.left() + 2.0, cell.top() + 3.0), vec2(14.0, 14.0));
    let tick_response = ui.interact(tick, egui::Id::unique(("map_tick", index)), Sense::click());
    ui.painter().rect_filled(
        tick,
        2.0,
        if slot.on {
            theme.palette.accent_default
        } else {
            theme.palette.bg_sunken
        },
    );
    ui.painter().rect_stroke(
        tick,
        2.0,
        Stroke::new(1.0, theme.palette.border_strong),
        StrokeKind::Inside,
    );
    if slot.on {
        ui.painter().line_segment(
            [
                pos2(tick.left() + 3.0, tick.center().y),
                pos2(tick.center().x, tick.bottom() - 3.5),
            ],
            Stroke::new(1.5, theme.palette.accent_text),
        );
        ui.painter().line_segment(
            [
                pos2(tick.center().x, tick.bottom() - 3.5),
                pos2(tick.right() - 3.0, tick.top() + 4.0),
            ],
            Stroke::new(1.5, theme.palette.accent_text),
        );
    }
    let tick_response =
        tick_response.on_hover_text("On, this slot reaches the shader or the export.");
    if tick_response.clicked() {
        slot.on = !slot.on;
        touched = true;
    }

    // The picture.
    let picture = Rect::from_min_size(
        pos2(cell.left() + 20.0, cell.top() + 2.0),
        vec2(SLOT_PICTURE, SLOT_PICTURE),
    );
    let picture_response = ui.interact(
        picture,
        egui::Id::unique(("map_picture", index)),
        Sense::click(),
    );
    draw_picture(ui, theme, &slot.texture, picture);
    egui::Popup::menu(&picture_response).show(|ui| {
        ui.label(
            egui::RichText::new(format!("The image of the {} slot", slot.name))
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        if ui.button("None").clicked() {
            slot.texture.clear();
            slot.on = false;
            touched = true;
            ui.close();
        }
        for path in asset_textures() {
            let name = file_name(&path).unwrap_or_else(|| path.clone());
            if ui.button(name).clicked() {
                slot.texture = path;
                slot.on = true;
                touched = true;
                ui.close();
            }
        }
    });
    picture_response.on_hover_text("Choose the image for this slot. An empty box means no image.");

    // The name, clipped to the cell.
    let name_rect = Rect::from_min_max(
        pos2(cell.left() + 42.0, cell.top() + 1.0),
        pos2(cell.right() - 2.0, cell.top() + 19.0),
    );
    ui.painter().with_clip_rect(name_rect).text(
        pos2(name_rect.left(), name_rect.center().y),
        Align2::LEFT_CENTER,
        &slot.name,
        crate::ui::typography::caption(ui.painter().ctx()),
        if slot.on {
            theme.palette.text_primary
        } else {
            theme.palette.text_disabled
        },
    );

    // Its own value box.
    let value_rect = Rect::from_min_size(
        pos2(cell.left() + 42.0, cell.top() + 21.0),
        vec2(46.0, 18.0),
    );
    let response = ui.put(
        value_rect,
        crate::ui::kit::Number::new(&mut slot.value)
            .range(0.0..=1.0)
            .speed(0.01)
            .fixed_decimals(2)
            .max_decimals(2),
    );
    if response.on_hover_text(value_hint(&slot.name)).changed() {
        touched = true;
    }

    if touched {
        state.studio.maps[index] = slot;
        *changed = true;
    }
}

/// What a slot's number means to the shader, or that it is kept only.
fn value_hint(name: &str) -> &'static str {
    match name {
        "Opacity" => "The leaf cutout threshold. The leaf shader reads it.",
        "Gloss" => "The bark gloss lift. The bark shader reads it.",
        "Subsurface" => "How much light a leaf lets through. The leaf shader reads it.",
        "Height" => "How much the Height slot lifts the shading. Both shaders read it.",
        _ => "Kept with the material and saved in the scene.",
    }
}

// ---- Cutouts sub-tab -------------------------------------------------------

fn cutouts_tab(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState, changed: &mut bool) {
    egui::ScrollArea::vertical()
        .id_salt("studio_cutouts_scroll")
        .vertical_scroll_offset(state.studio_scroll)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add_space(2.0);
            group(ui, theme, "Cutout");
            let mut opacity = state
                .studio
                .maps
                .iter()
                .find(|map| map.name == "Opacity")
                .map(|map| map.value)
                .unwrap_or(0.6);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Threshold")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                if ui
                    .add(
                        crate::ui::kit::Number::new(&mut opacity)
                            .range(0.0..=1.0)
                            .speed(0.01)
                            .fixed_decimals(2),
                    )
                    .on_hover_text("The Opacity map slot. The leaf shader cuts below it.")
                    .changed()
                    && let Some(map) = state
                        .studio
                        .maps
                        .iter_mut()
                        .find(|map| map.name == "Opacity")
                {
                    map.value = opacity;
                    map.on = true;
                    *changed = true;
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!(
                        "The leaf shader cuts at {:.2} (Opacity × leaf mask).",
                        state.studio.leaf_cutout()
                    ))
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
                );
            });

            group(ui, theme, "Atlas cell");
            atlas_cells(ui, theme, state);

            group(ui, theme, "Masks in the cutout");
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("The Masks page holds the mask slots and their ticks.")
                        .font(theme::caption())
                        .color(theme.palette.text_disabled),
                );
            });
        });
}

/// The 4x4 leaf atlas. A click picks the cell the leaf cards use.
fn atlas_cells(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    let (grid, _) = ui.allocate_exact_size(vec2(ui.available_width(), 100.0), Sense::hover());
    let cell_size = 20.0;
    let origin = pos2(grid.left() + 8.0, grid.top() + 2.0);
    for index in 0..16u32 {
        let column = (index % 4) as f32;
        let row = (index / 4) as f32;
        let cell = Rect::from_min_size(
            pos2(
                origin.x + column * (cell_size + 2.0),
                origin.y + row * (cell_size + 2.0),
            ),
            vec2(cell_size, cell_size),
        );
        let response = ui.interact(
            cell,
            egui::Id::unique(("studio_atlas", index)),
            Sense::click(),
        );
        let selected = state.materials.atlas_cell == Some(index);
        ui.painter().rect_filled(
            cell,
            2.0,
            if selected {
                theme.palette.accent_default
            } else {
                theme.palette.bg_sunken
            },
        );
        ui.painter().rect_stroke(
            cell,
            2.0,
            Stroke::new(1.0, theme.palette.border_strong),
            StrokeKind::Inside,
        );
        ui.painter().text(
            cell.center(),
            Align2::CENTER_CENTER,
            index.to_string(),
            crate::ui::typography::caption(ui.painter().ctx()),
            if selected {
                theme.palette.text_primary
            } else {
                theme.palette.text_secondary
            },
        );
        let response =
            response.on_hover_text("Use this cell of the leaf atlas for every leaf card.");
        if response.clicked() {
            state.materials.atlas_cell = if selected { None } else { Some(index) };
            // The free UV rectangle and the atlas cell cannot both be on.
            state.materials.uv_rect = None;
        }
    }
    let whole = Rect::from_min_size(
        pos2(origin.x + 4.0 * (cell_size + 2.0) + 8.0, origin.y),
        vec2(66.0, cell_size),
    );
    let response = ui.interact(
        whole,
        egui::Id::unique("studio_atlas_whole"),
        Sense::click(),
    );
    let selected = state.materials.atlas_cell.is_none();
    ui.painter().rect_filled(
        whole,
        2.0,
        if selected {
            theme.palette.accent_default
        } else {
            theme.palette.bg_sunken
        },
    );
    ui.painter().rect_stroke(
        whole,
        2.0,
        Stroke::new(1.0, theme.palette.border_strong),
        StrokeKind::Inside,
    );
    ui.painter().text(
        whole.center(),
        Align2::CENTER_CENTER,
        "Whole",
        crate::ui::typography::caption(ui.painter().ctx()),
        theme.palette.text_primary,
    );
    let response = response.on_hover_text("Use the whole leaf image, not one cell.");
    if response.clicked() {
        state.materials.atlas_cell = None;
        state.materials.uv_rect = None;
    }
}

// ---- Meshes sub-tab of the Materials page ----------------------------------

fn material_meshes_tab(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    egui::ScrollArea::vertical()
        .id_salt("studio_material_meshes")
        .vertical_scroll_offset(state.studio_scroll)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add_space(2.0);
            group(ui, theme, "Leaf mesh");
            let shape = state.params.leaf_shape();
            let per_mesh = shape.triangles();
            let leaves = state.stats.leaf_tris.checked_div(per_mesh).unwrap_or(0);
            for kind in crate::model::LeafKind::ALL {
                let selected = state.params.leaf_kind == kind;
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    if crate::ui::kit::selectable_label(ui, selected, kind.label())
                        .on_hover_text("Build every leaf with this mesh.")
                        .clicked()
                        && !selected
                    {
                        state.set_leaf_kind(kind);
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "{} tris per mesh · {} in the tree",
                            crate::mesh::LeafShape { kind, ..shape }.triangles(),
                            crate::mesh::LeafShape { kind, ..shape }.triangles() * leaves
                        ))
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                    );
                });
            }
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{} leaf meshes · {} leaf triangles",
                        leaves, state.stats.leaf_tris
                    ))
                    .font(theme::caption())
                    .color(theme.palette.text_disabled),
                );
            });
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("The Meshes page holds the card settings.")
                        .font(theme::caption())
                        .color(theme.palette.text_disabled),
                );
            });
        });
}

// ---- UV Areas sub-tab ------------------------------------------------------

fn uv_areas_tab(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    let mut apply_rect: Option<([f32; 4], String)> = None;
    let mut apply = false;
    let mut remove: Option<usize> = None;
    let mut add = false;
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        if ui
            .button(egui::RichText::new("Add area").font(theme::caption()))
            .on_hover_text("Add a rectangle over the leaf card.")
            .clicked()
        {
            add = true;
        }
        if ui
            .button(egui::RichText::new("Apply the area to the cards").font(theme::caption()))
            .on_hover_text(
                "Sample the highlighted rectangle of the leaf atlas on the cards. Click a card to highlight its area.",
            )
            .clicked()
        {
            apply = true;
        }
    });
    egui::ScrollArea::vertical()
        .id_salt("studio_uv_scroll")
        .vertical_scroll_offset(state.studio_scroll)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_space(2.0);
            let count = state.studio.uv_areas.len();
            for index in 0..count {
                let mut area = state.studio.uv_areas[index].clone();
                let mut touched = false;
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    let (card, picture) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
                    draw_uv_card(ui, theme, &area.rect, card);
                    let selected = state.studio.uv_active == index;
                    if selected {
                        ui.painter().rect_stroke(
                            card,
                            2.0,
                            Stroke::new(1.5, theme.palette.accent_default),
                            StrokeKind::Outside,
                        );
                    }
                    if picture
                        .on_hover_text("Highlight this area. Apply the area to the cards uses it.")
                        .clicked()
                    {
                        state.studio.uv_active = index;
                    }
                    ui.add_space(6.0);
                    let side = (ui.available_width() - 8.0).max(120.0);
                    ui.allocate_ui_with_layout(
                        vec2(side, 44.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                let name_width = (side - 84.0).max(50.0);
                                if crate::ui::kit::text_field_with(
                                    ui,
                                    &mut area.name,
                                    crate::ui::kit::TextInputOptions::new(name_width)
                                        .label("UV area name"),
                                )
                                .changed()
                                {
                                    touched = true;
                                }
                                if ui
                                    .add_sized(
                                        [32.0, 18.0],
                                        egui::Button::new(
                                            egui::RichText::new("Use").font(theme::caption()),
                                        ),
                                    )
                                    .on_hover_text(
                                        "Sample this rectangle of the leaf atlas on the cards.",
                                    )
                                    .clicked()
                                {
                                    apply_rect = Some((area.rect, area.name.clone()));
                                }
                                if ui
                                    .add_sized(
                                        [20.0, 18.0],
                                        egui::Button::new(
                                            egui::RichText::new("\u{00d7}").font(theme::caption()),
                                        ),
                                    )
                                    .on_hover_text("Remove this area.")
                                    .clicked()
                                {
                                    remove = Some(index);
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                for value in area.rect.iter_mut() {
                                    if ui
                                        .add_sized(
                                            [40.0, 18.0],
                                            crate::ui::kit::Number::new(value)
                                                .range(0.0..=1.0)
                                                .speed(0.005)
                                                .fixed_decimals(2)
                                                .max_decimals(2),
                                        )
                                        .changed()
                                    {
                                        touched = true;
                                    }
                                }
                                let label = if area.rect == [0.0, 0.0, 1.0, 1.0] {
                                    "whole image".to_owned()
                                } else {
                                    format!("Atlas cell {}", area.atlas_cell())
                                };
                                ui.label(
                                    egui::RichText::new(label)
                                        .font(theme::caption())
                                        .color(theme.palette.text_disabled),
                                );
                            });
                        },
                    );
                });
                if touched {
                    state.studio.uv_areas[index] = area;
                }
                ui.add_space(2.0);
            }
            ui.add_space(4.0);
        });
    if apply {
        let index = state
            .studio
            .uv_active
            .min(state.studio.uv_areas.len().saturating_sub(1));
        if let Some(area) = state.studio.uv_areas.get(index).cloned() {
            state.apply_uv_area(area.rect, &area.name);
        }
    }
    if let Some((rect, name)) = apply_rect {
        state.apply_uv_area(rect, &name);
    }
    if let Some(index) = remove {
        state.studio.uv_areas.remove(index);
    }
    if add {
        state.studio.uv_areas.push(crate::tree::studio::UvArea {
            name: format!("Area {}", state.studio.uv_areas.len() + 1),
            rect: [0.0, 0.0, 1.0, 1.0],
        });
    }
}
/// One leaf card with its UV area drawn over it.
fn draw_uv_card(ui: &mut egui::Ui, theme: &Theme, rect: &[f32; 4], area: Rect) {
    ui.painter().rect_filled(area, 2.0, theme.palette.bg_sunken);
    ui.painter().rect_stroke(
        area,
        2.0,
        Stroke::new(1.0, theme.palette.border_strong),
        StrokeKind::Inside,
    );
    let highlight = Rect::from_min_max(
        pos2(
            area.left() + area.width() * rect[0],
            area.top() + area.height() * rect[1],
        ),
        pos2(
            area.left() + area.width() * rect[2],
            area.top() + area.height() * rect[3],
        ),
    );
    ui.painter()
        .rect_filled(highlight, 1.0, theme.palette.accent_faint);
    ui.painter().rect_stroke(
        highlight,
        1.0,
        Stroke::new(1.0, theme.palette.accent_default),
        StrokeKind::Inside,
    );
}

// ---- Material Sets page ----------------------------------------------------

fn sets_page(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    let mut activate: Option<usize> = None;
    let mut delete: Option<usize> = None;
    let can_delete = state.studio.material_sets.len() > 1;

    ui.horizontal(|ui| {
        ui.add_space(8.0);
        if ui
            .button(egui::RichText::new("New").font(theme::caption()))
            .on_hover_text("Add a set that holds the current materials.")
            .clicked()
        {
            let name = format!("Material {}", state.studio.material_sets.len() + 1);
            let materials = state.materials.clone();
            state.studio.new_set(&name, &materials);
            state.log(LogLevel::Info, format!("New material set “{name}”."));
        }
        if ui
            .button(egui::RichText::new("Duplicate").font(theme::caption()))
            .on_hover_text("Copy the active set.")
            .clicked()
            && let Some(index) = state.studio.duplicate_active()
        {
            state.log(
                LogLevel::Info,
                format!(
                    "Copied the set to “{}”.",
                    state.studio.material_sets[index].name
                ),
            );
        }
        let remove = ui.add_enabled(
            can_delete,
            egui::Button::new(egui::RichText::new("Delete").font(theme::caption())),
        );
        let remove = if can_delete {
            remove.on_hover_text("Remove the active set.")
        } else {
            remove.on_hover_text("The tree needs one material set, so the last set stays.")
        };
        if remove.clicked() {
            delete = Some(state.studio.active_set);
        }
    });

    egui::ScrollArea::vertical()
        .id_salt("studio_sets_scroll")
        .vertical_scroll_offset(state.studio_scroll)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add_space(2.0);
            for index in 0..state.studio.material_sets.len() {
                let active = index == state.studio.active_set;
                let (row, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
                let fill = if active {
                    theme.palette.accent_faint
                } else if response.hovered() {
                    theme.palette.border_subtle
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(row, 3.0, fill);
                ui.painter().rect_stroke(
                    row,
                    3.0,
                    Stroke::new(
                        1.0,
                        if active {
                            theme.palette.accent_default
                        } else {
                            theme.palette.border_subtle
                        },
                    ),
                    StrokeKind::Inside,
                );
                let set = &state.studio.material_sets[index];
                let name_rect = Rect::from_min_max(
                    pos2(row.left() + 8.0, row.top() + 4.0),
                    pos2(row.right() - 62.0, row.top() + 22.0),
                );
                ui.painter().with_clip_rect(name_rect).text(
                    pos2(name_rect.left(), name_rect.center().y),
                    Align2::LEFT_CENTER,
                    &set.name,
                    theme::body_strong(),
                    theme.palette.text_primary,
                );
                // The material it holds: the two colours and the leaf map.
                let bark =
                    Rect::from_min_size(pos2(row.left() + 8.0, row.top() + 26.0), vec2(12.0, 12.0));
                let leaf = Rect::from_min_size(
                    pos2(row.left() + 24.0, row.top() + 26.0),
                    vec2(12.0, 12.0),
                );
                ui.painter()
                    .rect_filled(bark, 2.0, to_color(set.materials.bark_color));
                ui.painter().rect_stroke(
                    bark,
                    2.0,
                    Stroke::new(1.0, theme.palette.border_strong),
                    StrokeKind::Inside,
                );
                ui.painter()
                    .rect_filled(leaf, 2.0, to_color(set.materials.leaf_color));
                ui.painter().rect_stroke(
                    leaf,
                    2.0,
                    Stroke::new(1.0, theme.palette.border_strong),
                    StrokeKind::Inside,
                );
                let card = file_name(&set.materials.leaf_texture)
                    .unwrap_or_else(|| "no leaf map".to_owned());
                ui.painter()
                    .with_clip_rect(Rect::from_min_max(
                        pos2(leaf.right() + 6.0, row.top() + 24.0),
                        pos2(row.right() - 62.0, row.bottom()),
                    ))
                    .text(
                        pos2(leaf.right() + 6.0, row.center().y + 6.0),
                        Align2::LEFT_CENTER,
                        format!("bark · leaf · {card}"),
                        crate::ui::typography::caption(ui.painter().ctx()),
                        theme.palette.text_secondary,
                    );
                if active {
                    let tag = Rect::from_min_size(
                        pos2(row.right() - 58.0, row.top() + 6.0),
                        vec2(52.0, 16.0),
                    );
                    ui.painter()
                        .rect_filled(tag, 2.0, theme.palette.accent_default);
                    ui.painter().text(
                        tag.center(),
                        Align2::CENTER_CENTER,
                        "Active",
                        crate::ui::typography::caption(ui.painter().ctx()),
                        theme.palette.accent_text,
                    );
                } else if response.hovered() {
                    ui.painter().text(
                        pos2(row.right() - 32.0, row.top() + 14.0),
                        Align2::CENTER_CENTER,
                        "Use",
                        crate::ui::typography::caption(ui.painter().ctx()),
                        theme.palette.accent_default,
                    );
                }
                if response.clicked() && !active {
                    activate = Some(index);
                }
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("A click makes a set active. The Materials page edits it.")
                        .font(theme::caption())
                        .color(theme.palette.text_disabled),
                );
            });
        });

    if let Some(index) = activate {
        let base = state.season_base_materials();
        state.studio.store_active(&base);
        let materials = state.studio.material_sets[index].materials.clone();
        state.studio.active_set = index;
        state.adopt_materials(materials);
        state.sync_materials_from_studio();
        state.reload_textures();
        state.log(
            LogLevel::Info,
            format!("Active set: {}.", state.studio.material_sets[index].name),
        );
    }
    if let Some(index) = delete {
        match state.studio.remove_set(index) {
            Ok(()) => {
                let materials = state
                    .studio
                    .active()
                    .map(|set| set.materials.clone())
                    .unwrap_or_default();
                state.adopt_materials(materials);
                state.sync_materials_from_studio();
                state.reload_textures();
                state.log(LogLevel::Info, "Deleted the material set.");
            }
            Err(reason) => state.log(LogLevel::Warning, reason),
        }
    }
}

// ---- Meshes page -----------------------------------------------------------

fn meshes_page(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    let shape = state.params.leaf_shape();
    let per_mesh = shape.triangles();
    let leaves = state.stats.leaf_tris.checked_div(per_mesh).unwrap_or(0);
    egui::ScrollArea::vertical()
        .id_salt("studio_meshes_scroll")
        .vertical_scroll_offset(state.studio_scroll)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.add_space(2.0);
            group(ui, theme, "Leaf mesh kinds");
            for kind in crate::model::LeafKind::ALL {
                let selected = state.params.leaf_kind == kind;
                let (row, response) = ui.allocate_exact_size(
                    vec2((ui.available_width() - 12.0).max(120.0), 42.0),
                    Sense::click(),
                );
                ui.painter().rect_filled(
                    row,
                    3.0,
                    if selected {
                        theme.palette.accent_faint
                    } else if response.hovered() {
                        theme.palette.border_subtle
                    } else {
                        Color32::TRANSPARENT
                    },
                );
                ui.painter().rect_stroke(
                    row,
                    3.0,
                    Stroke::new(
                        1.0,
                        if selected {
                            theme.palette.accent_default
                        } else {
                            theme.palette.border_subtle
                        },
                    ),
                    StrokeKind::Inside,
                );
                ui.painter().text(
                    pos2(row.left() + 8.0, row.top() + 4.0),
                    Align2::LEFT_TOP,
                    kind.label(),
                    theme::caption_strong(),
                    theme.palette.text_primary,
                );
                ui.painter().text(
                    pos2(row.left() + 8.0, row.top() + 22.0),
                    Align2::LEFT_TOP,
                    format!(
                        "{} tris per mesh · {} leaf triangles in this tree",
                        crate::mesh::LeafShape { kind, ..shape }.triangles(),
                        crate::mesh::LeafShape { kind, ..shape }.triangles() * leaves
                    ),
                    crate::ui::typography::caption(ui.painter().ctx()),
                    theme.palette.text_secondary,
                );
                if selected {
                    ui.painter().text(
                        pos2(row.right() - 8.0, row.center().y),
                        Align2::RIGHT_CENTER,
                        "In use",
                        crate::ui::typography::caption(ui.painter().ctx()),
                        theme.palette.text_primary,
                    );
                }
                let response = response.on_hover_text(format!(
                    "{}: {}. The tree rebuilds with this mesh.",
                    kind.label(),
                    kind.hint()
                ));
                if response.clicked() && !selected {
                    state.set_leaf_kind(kind);
                }
            }

            ui.add_space(4.0);
            group(ui, theme, "Settings");
            let mut touched = false;
            let mut cards = state.params.leaf_cards;
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Cards per leaf")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                if ui
                    .add(crate::ui::kit::Number::new(&mut cards).range(1..=4))
                    .on_hover_text(
                        "How many cards one leaf mesh holds. The Cards kind fans them around the leaf.",
                    )
                    .changed()
                {
                    touched = true;
                }
            });
            let mut fold = state.params.leaf_fold_degrees;
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Fold")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                if ui
                    .add(
                        crate::ui::kit::Number::new(&mut fold)
                            .range(-90.0..=90.0)
                            .speed(0.5)
                            .suffix("°"),
                    )
                    .on_hover_text(
                        "Bends each card along its middle. 0 keeps it flat; a folded card writes twice the triangles.",
                    )
                    .changed()
                {
                    touched = true;
                }
            });
            let mut width = state.params.leaf_card_width;
            let mut height = state.params.leaf_card_height;
            for (label, value, hint) in [
                (
                    "Width",
                    &mut width,
                    "Card width as a fraction of the leaf size.",
                ),
                (
                    "Height",
                    &mut height,
                    "Card height as a fraction of the leaf size.",
                ),
            ] {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(label)
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    if ui
                        .add(
                            crate::ui::kit::Number::new(value)
                                .range(0.1..=4.0)
                                .speed(0.01)
                                .fixed_decimals(2),
                        )
                        .on_hover_text(hint)
                        .changed()
                    {
                        touched = true;
                    }
                });
            }
            if touched {
                state.params.leaf_cards = cards;
                state.params.leaf_fold_degrees = fold;
                state.params.leaf_card_width = width;
                state.params.leaf_card_height = height;
                state.params_changed();
            }
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!("{} leaf meshes in this tree", leaves))
                        .font(theme::caption())
                        .color(theme.palette.text_disabled),
                );
            });
            ui.add_space(4.0);
        });
}

// ---- Leaf page -------------------------------------------------------------

fn leaf_page(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    use crate::model::{LeafForm, LeafPlacement, LeafShapeKind};
    let atlas = crate::tree::leaf_atlas::LeafAtlas::report_for(&state.materials);
    egui::ScrollArea::vertical()
        .id_salt("studio_leaf_scroll")
        .vertical_scroll_offset(state.studio_scroll)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.5;
            ui.add_space(1.0);
            let mut changed = false;

            let custom_tag = state.params.custom_leaf.as_ref().map(|custom| {
                format!("Custom: {} · {} pts", custom.name, custom.outline_points())
            });
            if group_with_action(ui, theme, "Shape", custom_tag, "Leaf mesh editor…") {
                state.open_leaf_editor();
            }
            ui.horizontal_wrapped(|ui| {
                ui.add_space(8.0);
                for kind in LeafShapeKind::ALL {
                    let selected = state.params.leaf_shape_kind == kind;
                    if crate::ui::kit::selectable_label(ui, selected, kind.label())
                        .on_hover_text(kind.hint())
                        .clicked()
                        && !selected
                        && state.set_builtin_leaf_shape(kind)
                    {
                        changed = true;
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add_space(8.0);
                for form in LeafForm::ALL {
                    let selected = state.params.leaf_form == form;
                    if crate::ui::kit::selectable_label(ui, selected, form.label())
                        .on_hover_text(match form {
                            LeafForm::Flat => "One flat surface along the midrib.",
                            LeafForm::Folded => "The two halves lift along the midrib.",
                        })
                        .clicked()
                        && !selected
                    {
                        state.params.leaf_form = form;
                        changed = true;
                    }
                }
            });

            group(ui, theme, "Size");
            let mut length = state.params.leaf_size;
            let mut width = state.params.leaf_aspect;
            let mut fold = state.params.leaf_fold_degrees;
            let mut spread = state.params.leaf_spread;
            let mut thickness = state.params.leaf_thickness;
            let mut stem = state.params.leaf_stem;
            // Two fields per row, so the whole Leaf page fits without scrolling.
            ui.columns(2, |columns| {
                if leaf_field(
                    &mut columns[0],
                    theme,
                    "Length",
                    &mut length,
                    0.05..=2.0,
                    0.005,
                    3,
                    "",
                    "Tip-to-base length of one leaf, in metres.",
                ) {
                    changed = true;
                }
                if leaf_field(
                    &mut columns[1],
                    theme,
                    "Width",
                    &mut width,
                    0.05..=1.0,
                    0.005,
                    3,
                    "",
                    "Width as a fraction of the length. 1 is as wide as it is long.",
                ) {
                    changed = true;
                }
            });
            ui.columns(2, |columns| {
                if leaf_field(
                    &mut columns[0],
                    theme,
                    "Fold",
                    &mut fold,
                    -80.0..=80.0,
                    0.5,
                    1,
                    "°",
                    "Lifts the two halves along the midrib. Changing it switches the form to Folded.",
                ) {
                    state.params.leaf_form = LeafForm::Folded;
                    changed = true;
                }
                if leaf_field(
                    &mut columns[1],
                    theme,
                    "Spread",
                    &mut spread,
                    0.0..=1.0,
                    0.01,
                    2,
                    "",
                    "How far the leaves spread from the branch and open to the sky. 0 keeps them close.",
                ) {
                    changed = true;
                }
            });
            ui.columns(2, |columns| {
                if leaf_field(
                    &mut columns[0],
                    theme,
                    "Thickness",
                    &mut thickness,
                    0.0..=0.02,
                    0.0005,
                    4,
                    " m",
                    "0 is a flat surface. A small value makes a closed solid leaf.",
                ) {
                    changed = true;
                }
                if leaf_field(
                    &mut columns[1],
                    theme,
                    "Stem",
                    &mut stem,
                    0.0..=1.0,
                    0.01,
                    2,
                    "",
                    "Stem length as a fraction of the leaf length. 0 writes no stem.",
                ) {
                    changed = true;
                }
            });

            group(ui, theme, "Variation");
            let mut roll = state.params.leaf_roll_degrees;
            let mut pitch = state.params.leaf_pitch_degrees;
            let mut scale = state.params.leaf_scale_variation;
            let mut tint = state.params.leaf_tint_amount;
            ui.columns(2, |columns| {
                if leaf_field(
                    &mut columns[0],
                    theme,
                    "Roll",
                    &mut roll,
                    0.0..=90.0,
                    0.01,
                    2,
                    "",
                    "Half-range of the seeded roll around the leaf's long axis.",
                ) {
                    changed = true;
                }
                if leaf_field(
                    &mut columns[1],
                    theme,
                    "Pitch",
                    &mut pitch,
                    0.0..=90.0,
                    0.01,
                    2,
                    "",
                    "Half-range of the seeded pitch around the leaf's short axis.",
                ) {
                    changed = true;
                }
            });
            ui.columns(2, |columns| {
                if leaf_field(
                    &mut columns[0],
                    theme,
                    "Scale",
                    &mut scale,
                    0.0..=0.8,
                    0.01,
                    2,
                    "",
                    "Half-range of the seeded leaf scale. 0.2 gives 0.8..1.2.",
                ) {
                    changed = true;
                }
                if leaf_field(
                    &mut columns[1],
                    theme,
                    "Tint",
                    &mut tint,
                    0.0..=0.6,
                    0.01,
                    2,
                    "",
                    "Half-range of the seeded colour tint.",
                ) {
                    changed = true;
                }
            });

            group(ui, theme, "Placement");
            ui.horizontal_wrapped(|ui| {
                ui.add_space(8.0);
                for placement in LeafPlacement::ALL {
                    let selected = state.params.leaf_placement == placement;
                    if crate::ui::kit::selectable_label(ui, selected, placement.label())
                        .on_hover_text(match placement {
                            LeafPlacement::Card => "Use the card mesh on every leaf.",
                            LeafPlacement::Mesh => "Use the real leaf mesh on every leaf.",
                            LeafPlacement::Mixed => "Mix cards and real meshes in the crown.",
                        })
                        .clicked()
                        && !selected
                    {
                        state.params.leaf_placement = placement;
                        changed = true;
                    }
                }
            });
            let mut count = state.params.leaf_count_per_meter;
            let mut offset = state.params.leaf_offset;
            ui.columns(2, |columns| {
                if leaf_field(
                    &mut columns[0],
                    theme,
                    "Per metre",
                    &mut count,
                    0.0..=72.0,
                    0.1,
                    2,
                    "",
                    "Leaves per metre of the last branch segments.",
                ) {
                    changed = true;
                }
                if leaf_field(
                    &mut columns[1],
                    theme,
                    "Offset",
                    &mut offset,
                    0.0..=0.5,
                    0.1,
                    2,
                    "",
                    "Extra distance from the branch axis, in metres.",
                ) {
                    changed = true;
                }
            });

            if changed {
                state.params.leaf_size = length;
                state.params.leaf_aspect = width;
                state.params.leaf_spread = spread;
                state.params.leaf_fold_degrees = fold;
                state.params.leaf_thickness = thickness;
                state.params.leaf_stem = stem;
                state.params.leaf_roll_degrees = roll;
                state.params.leaf_pitch_degrees = pitch;
                state.params.leaf_scale_variation = scale;
                state.params.leaf_tint_amount = tint;
                state.params.leaf_count_per_meter = count;
                state.params.leaf_offset = offset;
                state.params_changed();
            }

            ui.add_space(4.0);
            group(ui, theme, "Atlas maps");
            ui.horizontal_wrapped(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Colour")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                let mut leaf = state.season_base_leaf;
                if crate::ui::kit::color_field(ui, &mut leaf, "Colour", true, 52.0)
                    .on_hover_text("The leaf colour, multiplied with the leaf atlas.")
                    .changed()
                {
                    state.set_leaf_colour(leaf);
                }
                for (label, colour) in [
                    ("Fresh", [0.42, 0.68, 0.24]),
                    ("Summer", [0.31, 0.55, 0.22]),
                    ("Autumn", [0.78, 0.52, 0.14]),
                    ("Deep", [0.16, 0.36, 0.18]),
                ] {
                    if crate::ui::kit::selectable_label(ui, false, label)
                        .on_hover_text(format!("Set the leaf colour to {label}."))
                        .clicked()
                    {
                        state.set_leaf_colour(colour);
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Tiling")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                let mut tiling = state.materials.leaf_tiling;
                if ui
                    .add(
                        crate::ui::kit::Number::new(&mut tiling)
                            .range(0.25..=8.0)
                            .speed(0.05)
                            .fixed_decimals(2),
                    )
                    .on_hover_text("How many times the leaf image repeats inside its cell.")
                    .changed()
                {
                    state.materials.leaf_tiling = tiling;
                }
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("Cell pick")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                let auto = state.materials.atlas_cell.is_none() && state.materials.uv_rect.is_none();
                if crate::ui::kit::selectable_label(ui, auto, "Auto")
                    .on_hover_text("Every leaf card keeps its own cell of the 2x2 atlas.")
                    .clicked()
                    && !auto
                {
                    state.materials.atlas_cell = None;
                    state.materials.uv_rect = None;
                }
                for cell in 0..crate::tree::leaf_atlas::ATLAS_CELLS {
                    let selected = state.materials.atlas_cell == Some(cell)
                        && state.materials.uv_rect.is_none();
                    if crate::ui::kit::selectable_label(ui, selected, format!("Cell {cell}"))
                        .on_hover_text("Use this cell of the 2x2 leaf atlas for every leaf card.")
                        .clicked()
                        && !selected
                    {
                        state.materials.atlas_cell = Some(cell);
                        state.materials.uv_rect = None;
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!(
                        "{} · {} leaf tris · {} tree tris",
                        atlas.label(),
                        state.stats.leaf_tris,
                        state.stats.total()
                    ))
                    .font(theme::caption())
                    .color(theme.palette.text_disabled),
                )
                .on_hover_text("The leaf textures packed into one 2x2 atlas, with its normal and roughness maps. The Output panel reports the same size.");
            });
            ui.add_space(4.0);
        });
}

// ---- Masks page ------------------------------------------------------------

fn masks_page(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    let mut add = false;
    let mut remove: Option<usize> = None;
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        if ui
            .button(egui::RichText::new("Add mask").font(theme::caption()))
            .on_hover_text("Add a mask slot with its picture, its tick and its value.")
            .clicked()
        {
            add = true;
        }
    });
    egui::ScrollArea::vertical()
        .id_salt("studio_masks_scroll")
        .vertical_scroll_offset(state.studio_scroll)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_space(2.0);
            for index in 0..state.studio.masks.len() {
                let mut mask = state.studio.masks[index].clone();
                let mut touched = false;
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    let (picture, response) =
                        ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
                    draw_picture(ui, theme, &mask.texture, picture);
                    egui::Popup::menu(&response).show(|ui| {
                        ui.label(
                            egui::RichText::new(format!("The picture of {}", mask.name))
                                .font(theme::caption())
                                .color(theme.palette.text_secondary),
                        );
                        if ui.button("None").clicked() {
                            mask.texture.clear();
                            touched = true;
                            ui.close();
                        }
                        for path in asset_textures() {
                            let name = file_name(&path).unwrap_or_else(|| path.clone());
                            if ui.button(name).clicked() {
                                mask.texture = path;
                                touched = true;
                                ui.close();
                            }
                        }
                    });
                    response
                        .on_hover_text("Choose the picture of this mask. An empty box means none.");
                    ui.add_space(6.0);
                    let side = (ui.available_width() - 8.0).max(120.0);
                    ui.allocate_ui_with_layout(
                        vec2(side, 40.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let name_width = (side - 56.0).max(50.0);
                                if crate::ui::kit::text_field_with(
                                    ui,
                                    &mut mask.name,
                                    crate::ui::kit::TextInputOptions::new(name_width)
                                        .label("Mask name"),
                                )
                                .changed()
                                {
                                    touched = true;
                                }
                                if crate::ui::kit::checkbox(ui, &mut mask.on, "").changed() {
                                    touched = true;
                                }
                                if ui
                                    .add_sized(
                                        [18.0, 18.0],
                                        egui::Button::new(
                                            egui::RichText::new("\u{00d7}").font(theme::caption()),
                                        ),
                                    )
                                    .on_hover_text("Remove this mask.")
                                    .clicked()
                                {
                                    remove = Some(index);
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if ui
                                    .add_sized(
                                        [44.0, 18.0],
                                        crate::ui::kit::Number::new(&mut mask.value)
                                            .range(0.0..=1.0)
                                            .speed(0.01)
                                            .fixed_decimals(2)
                                            .max_decimals(2),
                                    )
                                    .on_hover_text(
                                        "The strength of the mask. On, it reaches the cutout.",
                                    )
                                    .changed()
                                {
                                    touched = true;
                                }
                                ui.label(
                                    egui::RichText::new(&mask.acts_on)
                                        .font(theme::caption())
                                        .color(theme.palette.text_disabled),
                                );
                            });
                        },
                    );
                });
                if touched {
                    state.studio.masks[index] = mask;
                    state.sync_materials_from_studio();
                }
                ui.add_space(2.0);
            }
            ui.add_space(4.0);
        });
    if let Some(index) = remove {
        state.studio.masks.remove(index);
    }
    if add {
        state.studio.masks.push(MaskSlot {
            name: format!("Mask {}", state.studio.masks.len() + 1),
            texture: String::new(),
            on: true,
            value: 0.5,
            acts_on: "the leaf cutout".to_owned(),
        });
    }
}
// ---- Displacements page ----------------------------------------------------

fn displacements_page(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    let mut add = false;
    let mut bake = false;
    let mut remove: Option<usize> = None;
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        if ui
            .button(egui::RichText::new("Add slot").font(theme::caption()))
            .on_hover_text("Add a displacement with its strength and direction.")
            .clicked()
        {
            add = true;
        }
        if ui
            .button(egui::RichText::new("Bake into mesh").font(theme::caption()))
            .on_hover_text(
                "Move the mesh by every slot that has a strength, in one second pass. The bake is saved with the scene, and Undo puts the mesh back.",
            )
            .clicked()
        {
            bake = true;
        }
    });
    egui::ScrollArea::vertical()
        .id_salt("studio_displacements_scroll")
        .vertical_scroll_offset(state.studio_scroll)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_space(2.0);
            for index in 0..state.studio.displacements.len() {
                let mut slot = state.studio.displacements[index].clone();
                let side = (ui.available_width() - 16.0).max(140.0);
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.allocate_ui_with_layout(
                        vec2(side, 62.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if crate::ui::kit::text_field_with(
                                    ui,
                                    &mut slot.name,
                                    crate::ui::kit::TextInputOptions::new((side - 24.0).max(60.0))
                                        .label("Displacement name"),
                                )
                                .changed()
                                {
                                    state.studio.displacements[index] = slot.clone();
                                }
                                if ui
                                    .add_sized(
                                        [18.0, 18.0],
                                        egui::Button::new(
                                            egui::RichText::new("\u{00d7}").font(theme::caption()),
                                        ),
                                    )
                                    .on_hover_text("Remove this slot.")
                                    .clicked()
                                {
                                    remove = Some(index);
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                ui.label(
                                    egui::RichText::new("Strength")
                                        .font(theme::caption())
                                        .color(theme.palette.text_secondary),
                                );
                                if ui
                                    .add_sized(
                                        [42.0, 18.0],
                                        crate::ui::kit::Number::new(&mut slot.strength)
                                            .range(0.0..=1.0)
                                            .speed(0.01)
                                            .fixed_decimals(2)
                                            .max_decimals(2),
                                    )
                                    .changed()
                                {
                                    state.studio.displacements[index] = slot.clone();
                                }
                                ui.add_space(4.0);
                                ui.label(
                                    egui::RichText::new("Direction")
                                        .font(theme::caption())
                                        .color(theme.palette.text_secondary),
                                );
                                for (axis, letter) in ["X", "Y", "Z"].iter().enumerate() {
                                    ui.label(
                                        egui::RichText::new(*letter)
                                            .font(theme::caption())
                                            .color(theme.palette.text_disabled),
                                    );
                                    if ui
                                        .add_sized(
                                            [38.0, 18.0],
                                            crate::ui::kit::Number::new(&mut slot.direction[axis])
                                                .range(-1.0..=1.0)
                                                .speed(0.01)
                                                .fixed_decimals(2)
                                                .max_decimals(2),
                                        )
                                        .changed()
                                    {
                                        state.studio.displacements[index] = slot.clone();
                                    }
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                ui.label(
                                    egui::RichText::new("Acts on")
                                        .font(theme::caption())
                                        .color(theme.palette.text_secondary),
                                );
                                for target in DisplacementTarget::ALL {
                                    let selected = slot.target == target;
                                    let response = crate::ui::kit::selectable_label(
                                        ui,
                                        selected,
                                        target.label(),
                                    )
                                    .on_hover_text("What this displacement moves.");
                                    if response.clicked() && !selected {
                                        slot.target = target;
                                        state.studio.displacements[index] = slot.clone();
                                    }
                                }
                            });
                        },
                    );
                });
                let line_y = ui.cursor().top() + 1.0;
                ui.painter().line_segment(
                    [
                        pos2(ui.max_rect().left() + 8.0, line_y),
                        pos2(ui.max_rect().right() - 8.0, line_y),
                    ],
                    Stroke::new(1.0, theme.palette.border_subtle),
                );
                ui.add_space(2.0);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Every slot is saved in the scene.")
                        .font(theme::caption())
                        .color(theme.palette.text_disabled),
                );
            });
        });
    if bake {
        state.bake_displacements();
    }
    if let Some(index) = remove {
        state.studio.displacements.remove(index);
    }
    if add {
        state.studio.displacements.push(DisplacementSlot {
            name: format!("Displacement {}", state.studio.displacements.len() + 1),
            strength: 0.25,
            direction: [1.0, 0.0, 0.0],
            target: DisplacementTarget::Branches,
        });
    }
}
// ---- Rules page ------------------------------------------------------------

fn rules_page(ui: &mut egui::Ui, theme: &Theme, state: &mut AppState) {
    let mut add = false;
    let mut apply = false;
    let mut remove: Option<usize> = None;
    let mut move_up: Option<usize> = None;
    let mut move_down: Option<usize> = None;
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        if ui
            .button(egui::RichText::new("Add rule").font(theme::caption()))
            .on_hover_text("Add a rule with a condition and a change.")
            .clicked()
        {
            add = true;
        }
        if ui
            .button(egui::RichText::new("Apply rules").font(theme::caption()))
            .on_hover_text(
                "Run the rules in order over the whole tree. Each rule that passes its condition changes the leaf colour, the density or the size. An empty list leaves the tree as it is.",
            )
            .clicked()
        {
            apply = true;
        }
    });
    egui::ScrollArea::vertical()
        .id_salt("studio_rules_scroll")
        .vertical_scroll_offset(state.studio_scroll)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_space(2.0);
            if state.studio.rules.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("No rules yet. Add rule makes the first one.")
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                });
            }
            for index in 0..state.studio.rules.len() {
                let mut rule = state.studio.rules[index].clone();
                let side = (ui.available_width() - 16.0).max(140.0);
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.allocate_ui_with_layout(
                        vec2(side, 62.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 3.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                if crate::ui::kit::text_field_with(
                                    ui,
                                    &mut rule.name,
                                    crate::ui::kit::TextInputOptions::new((side - 100.0).max(50.0))
                                        .label("Rule name"),
                                )
                                .changed()
                                {
                                    state.studio.rules[index] = rule.clone();
                                }
                                if ui
                                    .add_sized(
                                        [18.0, 18.0],
                                        egui::Button::new(
                                            egui::RichText::new("\u{2191}").font(theme::caption()),
                                        ),
                                    )
                                    .on_hover_text("Move this rule up.")
                                    .clicked()
                                {
                                    move_up = Some(index);
                                }
                                if ui
                                    .add_sized(
                                        [18.0, 18.0],
                                        egui::Button::new(
                                            egui::RichText::new("\u{2193}").font(theme::caption()),
                                        ),
                                    )
                                    .on_hover_text("Move this rule down.")
                                    .clicked()
                                {
                                    move_down = Some(index);
                                }
                                if ui
                                    .add_sized(
                                        [18.0, 18.0],
                                        egui::Button::new(
                                            egui::RichText::new("\u{00d7}").font(theme::caption()),
                                        ),
                                    )
                                    .on_hover_text("Delete this rule.")
                                    .clicked()
                                {
                                    remove = Some(index);
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                ui.label(
                                    egui::RichText::new("If")
                                        .font(theme::caption())
                                        .color(theme.palette.text_secondary),
                                );
                                for condition in RuleCondition::ALL {
                                    let selected = rule.condition == condition;
                                    if crate::ui::kit::selectable_label(ui, selected, condition.label())
                                        .clicked()
                                        && !selected
                                    {
                                        rule.condition = condition;
                                        state.studio.rules[index] = rule.clone();
                                    }
                                }
                                if rule.condition != RuleCondition::Always
                                    && ui
                                        .add_sized(
                                            [42.0, 18.0],
                                            crate::ui::kit::Number::new(&mut rule.threshold)
                                                .range(0.0..=20.0)
                                                .speed(0.05)
                                                .fixed_decimals(2)
                                                .max_decimals(2),
                                        )
                                        .on_hover_text(
                                            "The height or the level the rule tests against.",
                                        )
                                        .changed()
                                {
                                    state.studio.rules[index] = rule.clone();
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                ui.label(
                                    egui::RichText::new("Change")
                                        .font(theme::caption())
                                        .color(theme.palette.text_secondary),
                                );
                                for change in RuleChange::ALL {
                                    let selected = rule.change == change;
                                    if crate::ui::kit::selectable_label(ui, selected, change.label())
                                        .clicked()
                                        && !selected
                                    {
                                        rule.change = change;
                                        state.studio.rules[index] = rule.clone();
                                    }
                                }
                                if ui
                                    .add_sized(
                                        [42.0, 18.0],
                                        crate::ui::kit::Number::new(&mut rule.amount)
                                            .range(0.0..=1.0)
                                            .speed(0.01)
                                            .fixed_decimals(2)
                                            .max_decimals(2),
                                    )
                                    .on_hover_text(
                                        "Colour: how far the leaf colour moves. Density: the density it sets. Size: the card length, 0.06 m to 0.40 m.",
                                    )
                                    .changed()
                                {
                                    state.studio.rules[index] = rule.clone();
                                }
                                if rule.change == RuleChange::LeafColour
                                    && crate::ui::kit::color_field(ui, &mut rule.colour, "Colour", true, 52.0)
                                        .on_hover_text("The colour this rule moves the leaves toward.")
                                        .changed()
                                {
                                    state.studio.rules[index] = rule.clone();
                                }
                            });
                        },
                    );
                });
                let line_y = ui.cursor().top() + 1.0;
                ui.painter().line_segment(
                    [
                        pos2(ui.max_rect().left() + 8.0, line_y),
                        pos2(ui.max_rect().right() - 8.0, line_y),
                    ],
                    Stroke::new(1.0, theme.palette.border_subtle),
                );
                ui.add_space(2.0);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("The order is the order the rules are saved in.")
                        .font(theme::caption())
                        .color(theme.palette.text_disabled),
                );
            });
        });
    if let Some(index) = remove {
        state.studio.rules.remove(index);
    }
    if let Some(index) = move_up {
        if index > 0 {
            state.studio.rules.swap(index, index - 1);
        }
    }
    if let Some(index) = move_down {
        if index + 1 < state.studio.rules.len() {
            state.studio.rules.swap(index, index + 1);
        }
    }
    if apply {
        state.apply_rules();
    }
    if add {
        state
            .studio
            .rules
            .push(crate::tree::studio::Rule::default());
    }
}
// ---- small helpers ---------------------------------------------------------

/// One labelled number field in a two-column row. Returns true when it changed.
#[allow(clippy::too_many_arguments)]
fn leaf_field(
    ui: &mut egui::Ui,
    theme: &Theme,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    speed: f32,
    decimals: usize,
    suffix: &str,
    hint: &str,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(label)
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        if ui
            .add(
                crate::ui::kit::Number::new(value)
                    .range(range)
                    .speed(speed)
                    .fixed_decimals(decimals)
                    .suffix(suffix),
            )
            .on_hover_text(hint)
            .changed()
        {
            changed = true;
        }
    });
    changed
}

/// A group heading inside a page.
/// A group header with a compact action at the right and an optional status
/// tag beside it. Returns true when the action was clicked.
fn group_with_action(
    ui: &mut egui::Ui,
    theme: &Theme,
    title: &str,
    tag: Option<String>,
    action: &str,
) -> bool {
    ui.add_space(9.0);
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(title)
                .font(theme::body_strong())
                .color(theme.palette.text_primary),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(8.0);
            if theme::compact_button(ui, action, false, 116.0)
                .on_hover_text(
                    "Draw a custom leaf outline, pick a leaf texture and apply it to this species.",
                )
                .clicked()
            {
                clicked = true;
            }
            if let Some(tag) = &tag {
                ui.label(
                    egui::RichText::new(tag)
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
            }
        });
    });
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(
        Rect::from_min_max(
            pos2(line.left() + 10.0, line.top()),
            pos2(line.right() - 10.0, line.bottom()),
        ),
        0.0,
        theme.palette.border_subtle,
    );
    ui.add_space(3.0);
    clicked
}

fn group(ui: &mut egui::Ui, theme: &Theme, title: &str) {
    ui.add_space(9.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(title)
                .font(theme::body_strong())
                .color(theme.palette.text_primary),
        );
    });
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(
        Rect::from_min_max(
            pos2(line.left() + 10.0, line.top()),
            pos2(line.right() - 10.0, line.bottom()),
        ),
        0.0,
        theme.palette.border_subtle,
    );
    ui.add_space(3.0);
}

/// A picture of a map slot: the image when it loads, an empty box when the
/// slot has none.
fn draw_picture(ui: &mut egui::Ui, theme: &Theme, path: &str, rect: Rect) {
    ui.painter().rect_filled(rect, 2.0, theme.palette.bg_sunken);
    ui.painter().rect_stroke(
        rect,
        2.0,
        Stroke::new(1.0, theme.palette.border_strong),
        StrokeKind::Inside,
    );
    let name = path.trim();
    if name.is_empty() {
        return;
    }
    let id = ui.make_persistent_id(("grove_map_picture", name));
    if let Some(texture) = ui.data(|data| data.get_temp::<egui::TextureHandle>(id)) {
        ui.painter().image(
            texture.id(),
            rect.shrink(1.0),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            theme::IMAGE_TINT,
        );
        return;
    }
    match crate::assets::read_rgba(name) {
        Ok(rgba) => {
            let size = [rgba.width() as usize, rgba.height() as usize];
            let colour = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            let texture = ui
                .ctx()
                .load_texture(name, colour, egui::TextureOptions::LINEAR);
            ui.data_mut(|data| data.insert_temp(id, texture));
        }
        Err(_) => {
            // The file is gone: a flat fill still shows the slot has an image.
            ui.painter()
                .rect_filled(rect.shrink(1.0), 1.0, theme.palette.accent_faint);
        }
    }
}

/// The images in `assets/` that a map slot can use.
#[cfg(target_arch = "wasm32")]
pub(super) fn asset_textures() -> Vec<String> {
    vec!["assets/textures/leaf.png".to_owned()]
}

/// The images in `assets/` that a map slot can use.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn asset_textures() -> Vec<String> {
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

fn file_name(path: &str) -> Option<String> {
    std::path::Path::new(path.trim())
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .map(|name| name.to_owned())
}

fn mix3(from: [f32; 3], to: [f32; 3], t: f32) -> [f32; 3] {
    [
        from[0] + (to[0] - from[0]) * t,
        from[1] + (to[1] - from[1]) * t,
        from[2] + (to[2] - from[2]) * t,
    ]
}

fn to_color(colour: [f32; 3]) -> Color32 {
    theme::tokens::rgb_unit(colour)
}

fn thousands(value: usize) -> String {
    let text = value.to_string();
    let mut out = String::new();
    for (index, digit) in text.chars().enumerate() {
        if index > 0 && (text.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
