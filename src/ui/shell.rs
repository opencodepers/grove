//! The Grove shell: three columns, the tab strip, the toolbar, the viewport
//! overlays and the windows that the Properties buttons open.
//!
//! The layout follows SpeedTree Modeler 10: Generation and Properties on the
//! left, the scene in the middle, Materials and Output on the right. The skin
//! is the Spectrum theme from [`crate::theme`]; this module only places things.
//!
//! Every control here is either wired to real state or drawn disabled with a
//! one-line reason on hover. Nothing pretends.

use super::panels::*;
use super::widgets::*;
use crate::app::{AppState, GrowthStage, Panel, SceneObject, Season, Tool};
use crate::generator::MeshStats;
use crate::renderer::{DisplayMode, MaterialSlot};
use crate::theme::{self, Theme};
use eframe::egui;
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};

// ---- entry point -----------------------------------------------------------

/// Draw the whole shell into `ui`.
pub fn draw(state: &mut AppState, ui: &mut egui::Ui) {
    if state.settings_open {
        super::settings_screen::draw(state, ui);
        return;
    }
    if state.workbench_open {
        super::workbench::draw(state, ui);
        return;
    }
    let theme = state.theme;
    let full = ui.available_rect_before_wrap();
    ui.painter().rect_filled(full, 0.0, theme.palette.bg_canvas);

    let left_open =
        state.layout.visible(Panel::Generation) || state.layout.visible(Panel::Properties);
    let right_open = state.layout.visible(Panel::Materials) || state.layout.visible(Panel::Output);

    let mut left = if left_open {
        state.layout.left_width.clamp(LEFT_MIN, LEFT_MAX)
    } else {
        0.0
    };
    let mut right = if right_open {
        state.layout.right_width.clamp(RIGHT_MIN, RIGHT_MAX)
    } else {
        0.0
    };
    let splits = if left_open { SPLIT } else { 0.0 } + if right_open { SPLIT } else { 0.0 };
    let centre = full.width() - left - right - splits;
    if centre < CENTRE_MIN && left + right > 0.0 {
        let need = CENTRE_MIN - centre;
        let total = left + right;
        left = (left - need * left / total).max(0.0);
        right = (right - need * right / total).max(0.0);
    }

    // Column rectangles.
    let left_rect = Rect::from_min_max(full.min, pos2(full.left() + left, full.bottom()));
    let left_split = Rect::from_min_size(
        pos2(left_rect.right(), full.top()),
        vec2(SPLIT, full.height()),
    );
    let right_rect = Rect::from_min_max(pos2(full.right() - right, full.top()), full.max);
    let right_split = Rect::from_min_size(
        pos2(right_rect.left() - SPLIT, full.top()),
        vec2(SPLIT, full.height()),
    );
    let centre_rect = Rect::from_min_max(
        pos2(
            left_rect.right() + if left_open { SPLIT } else { 0.0 },
            full.top(),
        ),
        pos2(
            right_rect.left() - if right_open { SPLIT } else { 0.0 },
            full.bottom(),
        ),
    );

    // Left column: Generation over Properties.
    if left_open {
        let gen_open = state.layout.visible(Panel::Generation);
        let props_open = state.layout.visible(Panel::Properties);
        let (gen_rect, gen_split, props_rect) = if gen_open && props_open {
            // The node settings sit under the graph row inside the
            // Generation panel: while the gear is on, give the panel its
            // full height and a larger share so the rows stay above
            // Properties (which scrolls, and may be shorter while the gear
            // panel is open).
            let settings_open = state.node_settings_open()
                && !state.scene_mode().is_forest()
                && state.params().form.is_tree();
            let min_props = if settings_open { 96.0 } else { GEN_MIN };
            let max = (left_rect.height() - min_props - SPLIT).max(GEN_MIN);
            let share = if state.scene_mode().is_forest() {
                0.72
            } else if settings_open {
                0.86
            } else {
                // The Season and Growth rows (with the age controls) sit
                // above the graph, so the tree mode keeps enough of the left
                // column for the panel while Properties still has room.
                0.80
            };
            let wanted = if settings_open {
                state.layout.generation_height.max(GEN_MAX)
            } else {
                state.layout.generation_height
            };
            let height = wanted
                .clamp(GEN_MIN, max.min(GEN_MAX))
                .min(left_rect.height() * share);
            (
                Rect::from_min_max(
                    left_rect.min,
                    pos2(left_rect.right(), left_rect.top() + height),
                ),
                Rect::from_min_size(
                    pos2(left_rect.left(), left_rect.top() + height),
                    vec2(left_rect.width(), SPLIT),
                ),
                Rect::from_min_max(
                    pos2(left_rect.left(), left_rect.top() + height + SPLIT),
                    left_rect.max,
                ),
            )
        } else if gen_open {
            (left_rect, Rect::NOTHING, Rect::NOTHING)
        } else {
            (Rect::NOTHING, Rect::NOTHING, left_rect)
        };

        if gen_open {
            generation_panel(ui, state, gen_rect);
        }
        if props_open {
            properties_panel(ui, state, props_rect);
        }
        if gen_open && props_open {
            splitter(
                ui,
                gen_split,
                false,
                "Splitter generation",
                &mut state.layout.generation_height,
                GEN_MIN,
                GEN_MAX,
                535.0,
                false,
            );
        }
    }

    // Centre column. The top bar and the toolbar read the shared toolbar
    // tokens, so their rows grow together with the density.
    let tab_h = theme::bar_height(&theme.tokens, TAB_H);
    let tab_rect = Rect::from_min_size(centre_rect.min, vec2(centre_rect.width(), tab_h));
    let toolbar_h = measure_toolbar(ui, centre_rect);
    let tool_rect = Rect::from_min_size(
        pos2(centre_rect.left(), tab_rect.bottom()),
        vec2(centre_rect.width(), toolbar_h),
    );
    let timeline_open = state.layout.visible(Panel::Timeline);
    let timeline_min = timeline_min_height(&theme.tokens);
    let timeline_h = if timeline_open {
        let max = (centre_rect.height() - tab_h - toolbar_h - 120.0 - SPLIT).max(TL_MIN);
        let cap = (centre_rect.height() * 0.34).max(timeline_min);
        (state.layout.timeline_height.max(timeline_min))
            .clamp(TL_MIN, max.min(TL_MAX).max(timeline_min))
            .min(cap)
    } else {
        0.0
    };
    let view_rect = Rect::from_min_max(
        pos2(centre_rect.left(), tool_rect.bottom()),
        pos2(
            centre_rect.right(),
            centre_rect.bottom() - timeline_h - if timeline_open { SPLIT } else { 0.0 },
        ),
    );
    let timeline_rect = Rect::from_min_max(
        pos2(
            centre_rect.left(),
            view_rect.bottom() + if timeline_open { SPLIT } else { 0.0 },
        ),
        centre_rect.max,
    );

    tab_strip(ui, state, tab_rect);
    toolbar(ui, state, tool_rect);
    viewport(ui, state, view_rect);
    if timeline_open {
        timeline_panel(ui, state, timeline_rect);
        let split_rect = Rect::from_min_size(
            pos2(centre_rect.left(), view_rect.bottom()),
            vec2(centre_rect.width(), SPLIT),
        );
        splitter(
            ui,
            split_rect,
            false,
            "Splitter timeline",
            &mut state.layout.timeline_height,
            TL_MIN,
            TL_MAX,
            210.0,
            true,
        );
    }

    // Right column: Materials over Output.
    if right_open {
        let mat_open = state.layout.visible(Panel::Materials);
        let out_open = state.layout.visible(Panel::Output);
        let (mat_rect, mat_split, out_rect) = if mat_open && out_open {
            let max = (right_rect.height() - 300.0 - SPLIT).max(MAT_MIN);
            let height = state
                .layout
                .materials_height
                .clamp(MAT_MIN, max.min(MAT_MAX))
                .min(right_rect.height() - 300.0);
            (
                Rect::from_min_max(
                    right_rect.min,
                    pos2(right_rect.right(), right_rect.top() + height),
                ),
                Rect::from_min_size(
                    pos2(right_rect.left(), right_rect.top() + height),
                    vec2(right_rect.width(), SPLIT),
                ),
                Rect::from_min_max(
                    pos2(right_rect.left(), right_rect.top() + height + SPLIT),
                    right_rect.max,
                ),
            )
        } else if mat_open {
            (right_rect, Rect::NOTHING, Rect::NOTHING)
        } else {
            (Rect::NOTHING, Rect::NOTHING, right_rect)
        };

        if mat_open {
            materials_panel(ui, state, mat_rect);
        }
        if out_open {
            output_panel(ui, state, out_rect);
        }
        if mat_open && out_open {
            splitter(
                ui,
                mat_split,
                false,
                "Splitter materials",
                &mut state.layout.materials_height,
                MAT_MIN,
                MAT_MAX,
                590.0,
                false,
            );
        }
    }

    // Column splitters.
    if left_open {
        splitter(
            ui,
            left_split,
            true,
            "Splitter left",
            &mut state.layout.left_width,
            LEFT_MIN,
            LEFT_MAX,
            300.0,
            false,
        );
    }
    if right_open {
        splitter(
            ui,
            right_split,
            true,
            "Splitter right",
            &mut state.layout.right_width,
            RIGHT_MIN,
            RIGHT_MAX,
            420.0,
            true,
        );
    }

    windows(state, ui);
    panel_drawer(state, ui);
    let now = ui.input(|input| input.time);
    state.toasts.show(ui.ctx(), now);
}

/// The panel drawer: every panel's visibility, the density tier and the
/// workbench entry, in a right-hand drawer that closes with Escape.
fn panel_drawer(state: &mut AppState, ui: &mut egui::Ui) {
    if !state.panel_drawer_open {
        return;
    }
    let ctx = ui.ctx().clone();
    let outcome = crate::ui::kit::drawer(
        &ctx,
        egui::Id::unique("grove_panel_drawer"),
        crate::ui::kit::DrawerSide::Right,
        true,
        "Panels",
        |ui| {
            ui.set_width(248.0);
            ui.label(
                egui::RichText::new("Panels")
                    .font(theme::caption())
                    .color(state.theme.palette.text_secondary),
            );
            ui.add_space(4.0);
            for panel in Panel::ALL {
                let mut open = state.layout.visible(panel);
                if crate::ui::kit::switch(ui, &mut open, panel.label()).changed() {
                    state.layout.set_visible(panel, open);
                }
            }
            crate::ui::kit::overlay_divider(ui);
            ui.label(
                egui::RichText::new("Density")
                    .font(theme::caption())
                    .color(state.theme.palette.text_secondary),
            );
            ui.add_space(4.0);
            let mut density = match state.density {
                crate::ui::tokens::Density::Dense => 0usize,
                crate::ui::tokens::Density::Comfortable => 1usize,
            };
            if crate::ui::kit::radio_group(ui, &mut density, &["Dense", "Comfortable"], false) {
                let next = if density == 0 {
                    crate::ui::tokens::Density::Dense
                } else {
                    crate::ui::tokens::Density::Comfortable
                };
                state.set_density(next);
                state.commit_settings(ui.ctx());
            }
            crate::ui::kit::overlay_divider(ui);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if crate::ui::kit::button(ui, "Settings", crate::ui::kit::ButtonKind::Primary)
                    .clicked()
                {
                    state.settings_open = true;
                    state.panel_drawer_open = false;
                }
                if crate::ui::kit::button(ui, "Done", crate::ui::kit::ButtonKind::Secondary)
                    .clicked()
                {
                    state.panel_drawer_open = false;
                }
            });
        },
    );
    if outcome.dismissed {
        state.panel_drawer_open = false;
    }
}

// ---- tab strip and toolbar -------------------------------------------------

fn tab_strip(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    let theme = state.theme;
    let t = crate::ui::tokens::tokens(ui);
    let tb = t.components.toolbar;
    let scale = t.density_scale();
    let control = theme::row_height(&t);
    let button = &t.components.button;
    let thin = t.core.border.thin;
    ui.painter()
        .rect_filled(rect, 0.0, theme.palette.bg_surface);
    ui.painter().rect_filled(
        Rect::from_min_size(
            pos2(rect.left(), rect.bottom() - thin),
            vec2(rect.width(), thin),
        ),
        0.0,
        theme.palette.border_subtle,
    );

    // One row height for every control in the top bar: the File button, the
    // scene tab, the Light/Dark switch and the Window menu share the density
    // control height and the same centre line.
    let row_top = rect.top() + ((rect.height() - control) * 0.5).floor();
    let pad = tb.pad;
    let gap = tb.gap;

    // The Window menu sits at the right edge.
    let window_w = crate::ui::kit::button_width(ui, "Window");
    let menu_rect = Rect::from_min_size(
        pos2(rect.right() - pad - window_w, row_top),
        vec2(window_w, control),
    );
    // The light/dark switch sits in the top bar, left of the Window menu.
    let segments = [
        crate::ui::kit::Segment::new("Light").label("Light theme"),
        crate::ui::kit::Segment::new("Dark").label("Dark theme"),
    ];
    let switch_w = crate::ui::kit::segmented_width(ui, &segments);
    let switch_rect = Rect::from_min_size(
        pos2(menu_rect.left() - gap * 2.0 - switch_w, row_top),
        vec2(switch_w, control),
    );
    theme_switch(ui, state, switch_rect, &theme);

    // The File menu sits at the left of the strip, before the scene tab.
    let file_w = crate::ui::kit::button_width(ui, "File");
    let file_rect = Rect::from_min_size(pos2(rect.left() + pad, row_top), vec2(file_w, control));
    let file_response = crate::ui::kit::button_at(
        ui,
        file_rect,
        egui::Id::unique("file_menu"),
        "File",
        crate::ui::kit::ButtonKind::Secondary,
        true,
        state.file_menu_open,
    );
    if file_response.clicked() {
        state.file_menu_open = !state.file_menu_open;
    }
    if state.file_menu_open {
        file_menu(ui, state, file_rect);
    }

    let name = state.scene_name();
    let tab_left = file_rect.right() + gap * 2.0;
    let max_tab = (switch_rect.left() - gap * 2.0 - tab_left).max(96.0);
    let close_size = control.max(20.0);
    let tab_width = (text_width(ui, &name, 12.0) + 2.0 * button.pad_x + gap * 2.0 + close_size)
        .clamp(112.0, 272.0)
        .min(max_tab);
    let tab = Rect::from_min_size(pos2(tab_left, row_top), vec2(tab_width, control));
    let tab_radius = crate::ui::kit::corner(button.radius);
    ui.painter()
        .rect_filled(tab, tab_radius, theme.palette.bg_overlay);
    ui.painter().rect_stroke(
        tab,
        tab_radius,
        Stroke::new(thin, theme.palette.border_strong),
        StrokeKind::Inside,
    );
    ui.painter().rect_filled(
        Rect::from_min_size(
            pos2(
                tab.left() + button.pad_x,
                tab.bottom() - t.core.border.focus.max(2.0),
            ),
            vec2((tab.width() - 2.0 * button.pad_x).max(0.0), 2.0),
        ),
        egui::CornerRadius::same(1),
        theme.palette.accent_default,
    );
    let name_rect = Rect::from_min_max(
        pos2(tab.left() + button.pad_x, tab.top()),
        pos2(
            (tab.right() - button.pad_x - close_size - gap).max(tab.left() + button.pad_x),
            tab.bottom(),
        ),
    );
    crate::ui::typography::paint_in(
        ui.painter(),
        ui.ctx(),
        name_rect,
        &name,
        crate::ui::typography::TypeRole::BodyStrong,
        theme.palette.text_primary,
        Align2::LEFT_CENTER,
        true,
    );
    let close = Rect::from_center_size(
        pos2(
            tab.right() - button.pad_x - close_size * 0.5,
            tab.center().y,
        ),
        vec2(close_size, close_size),
    );
    let response = ui.interact(close, egui::Id::unique("close_scene"), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(close, tab_radius, theme.palette.bg_hover);
    }
    icon(
        ui.painter(),
        Rect::from_center_size(close.center(), vec2(scale.icon, scale.icon)),
        Icon::Close,
        if response.hovered() {
            theme.palette.text_primary
        } else {
            theme.palette.text_secondary
        },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close scene"));
    if response.clicked() {
        state.close_confirm = true;
    }

    // The Window menu restores any hidden panel.
    let window_response = crate::ui::kit::button_at(
        ui,
        menu_rect,
        egui::Id::unique("window_menu"),
        "Window",
        crate::ui::kit::ButtonKind::Secondary,
        true,
        false,
    );
    egui::Popup::menu(&window_response).show(|ui| {
        ui.set_min_width(190.0);
        for panel in Panel::ALL {
            let mut open = state.layout.visible(panel);
            let label = format!("Show {}", panel.label());
            if crate::ui::kit::checkbox(ui, &mut open, &label).changed() {
                state.layout.set_visible(panel, open);
            }
        }
        crate::ui::kit::menu_separator(ui);
        if crate::ui::kit::menu_item(ui, "Panel drawer", "", true).clicked() {
            state.panel_drawer_open = !state.panel_drawer_open;
            ui.close();
        }
        if crate::ui::kit::menu_item(ui, "Species browser", "", true)
            .on_hover_text("Open the searchable species library.")
            .clicked()
        {
            state.species_browser_window = true;
            ui.close();
        }
        if crate::ui::kit::menu_item(ui, "Leaf mesh editor", "", true)
            .on_hover_text(
                "Draw a custom leaf outline, pick its texture and apply it to this species.",
            )
            .clicked()
        {
            state.open_leaf_editor();
            ui.close();
        }
        if crate::ui::kit::menu_item(ui, "Plant architecture", "", true)
            .on_hover_text("Open the plant graph, organ library and species descriptor window.")
            .clicked()
        {
            state.open_plant_arch(0);
            ui.close();
        }
        if crate::ui::kit::menu_item(ui, "Authoring workspace", "", true)
            .on_hover_text(
                "Open Species Studio, Plant Designer, Procedural Graph, Custom Organ Builder and Ecosystem Designer on one project.",
            )
            .clicked()
        {
            state.open_authoring(0);
            ui.close();
        }
        if crate::ui::kit::menu_item(ui, "Individuals", "", true)
            .on_hover_text("Open the captured individuals library.")
            .clicked()
        {
            state.refresh_individuals();
            state.individuals_window = true;
            ui.close();
        }
        if crate::ui::kit::menu_item(ui, "Variation", "", true)
            .on_hover_text("Open the variation controls and named presets.")
            .clicked()
        {
            state.refresh_variation_presets();
            state.variation_window = true;
            ui.close();
        }
        if crate::ui::kit::menu_item(ui, "Settings", "", true).clicked() {
            state.settings_open = true;
            state.workbench_open = false;
            ui.close();
        }
        if crate::ui::kit::menu_item(ui, "Workbench", "Gallery of every primitive", true).clicked()
        {
            state.workbench_open = true;
            state.settings_open = false;
            ui.close();
        }
    });
}

/// The light/dark switch in the top bar: a two-segment control drawn at
/// `rect`. The segments carry the accessible names "Light theme" and "Dark
/// theme".
fn theme_switch(ui: &mut egui::Ui, state: &mut AppState, rect: Rect, _theme: &Theme) {
    let mut selected = match state.theme_mode {
        crate::theme::ThemeMode::Light => 0usize,
        crate::theme::ThemeMode::Dark => 1usize,
    };
    let segments = [
        crate::ui::kit::Segment::new("Light").label("Light theme"),
        crate::ui::kit::Segment::new("Dark").label("Dark theme"),
    ];
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            if crate::ui::kit::segmented(ui, &mut selected, &segments, Some(rect.width())).changed()
            {
                let mode = if selected == 0 {
                    crate::theme::ThemeMode::Light
                } else {
                    crate::theme::ThemeMode::Dark
                };
                state.set_theme_mode(ui.ctx(), mode);
            }
        },
    );
}

/// The File menu. An item is real only when its target is in the build; the
/// rest are greyed with the reason on hover.
fn file_menu(ui: &mut egui::Ui, state: &mut AppState, anchor: Rect) {
    let theme = state.theme;
    let mut action: Option<Result<(), String>> = None;
    let mut close = false;
    egui::Area::new(egui::Id::unique("file_menu_area"))
        .fixed_pos(pos2(anchor.left(), anchor.bottom() + 2.0))
        // The menu is a panel, not a tooltip: no fade, so it is solid at once.
        .fade_in(false)
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(theme.palette.bg_overlay)
                .stroke(Stroke::new(1.0, theme.palette.border_strong))
                .corner_radius(egui::CornerRadius::same(theme::SHAPE_M))
                .inner_margin(egui::Margin::same(4))
                .show(ui, |ui| {
                ui.set_min_width(180.0);
                if crate::ui::kit::menu_item(ui, "Browse samples", "", true)
                    .on_hover_text("Open the examples folder in the file browser.")
                    .clicked()
                {
                    action = Some(crate::app::open_local(std::path::Path::new("examples")));
                    close = true;
                }
                if crate::ui::kit::menu_item(ui, "Documentation", "", true)
                    .on_hover_text("Open the docs folder: CONTROLS.md, PERFORMANCE.md and the images.")
                    .clicked()
                {
                    action = Some(crate::app::open_local(std::path::Path::new("docs")));
                    close = true;
                }
                if crate::ui::kit::menu_item(ui, "About Grove", "", true)
                    .on_hover_text("Show the Grove version, license and local-first note.")
                    .clicked()
                {
                    state.about_window = true;
                    close = true;
                }
                crate::ui::kit::menu_separator(ui);
                for (label, reason) in [
                    (
                        "Video tutorials",
                        "No video file is in this build. The docs folder has the text pages and the images; it has no video to open.",
                    ),
                    (
                        "Forum",
                        "Grove has no forum page in this build, so there is nothing to open.",
                    ),
                    (
                        "Shop for models",
                        "Grove has no model shop in this build, so there is nothing to open.",
                    ),
                ] {
                    let _ = crate::ui::kit::menu_item(ui, label, "", false).on_hover_text(reason);
                }
                crate::ui::kit::menu_separator(ui);
                let _ = ui
                    .label(
                        egui::RichText::new("The greyed rows have no local target.")
                            .font(theme::caption())
                            .color(theme.palette.text_disabled),
                    )
                    .on_hover_text(
                        "A row works when its file or folder is in this build. It is greyed otherwise.",
                    );
            });
        });
    if let Some(result) = action {
        match result {
            Ok(()) => state.log(crate::app::LogLevel::Info, "Opened from the File menu."),
            Err(error) => state.log(crate::app::LogLevel::Warning, error),
        }
    }
    if close {
        state.file_menu_open = false;
    }
    // A click outside the menu and its button closes it.
    let pointer = ui.input(|input| input.pointer.interact_pos());
    if ui.input(|input| input.pointer.any_click())
        && let Some(point) = pointer
    {
        let outside = !anchor.contains(point)
            && !Rect::from_min_size(
                pos2(anchor.left(), anchor.bottom() + 2.0),
                vec2(200.0, 190.0),
            )
            .contains(point);
        if outside && !close {
            state.file_menu_open = false;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ToolAction {
    ModeGenerator,
    ModeNode,
    ModeFreehand,
    ModeSculpt,
    EditAdd,
    EditVisibility,
    EditSeason,
    EditLod,
    SceneObjects,
    Wind,
    Light,
    Render,
    Show,
    Gizmo,
    Zoom,
    Ao,
    Collision,
    Shade,
}

struct ToolItem {
    label: &'static str,
    icon: Icon,
    action: ToolAction,
}

struct ToolCell {
    label: &'static str,
    items: &'static [ToolItem],
}

const TOOL_CELLS: &[ToolCell] = &[
    ToolCell {
        label: "Mode",
        items: &[
            ToolItem {
                label: "Generator",
                icon: Icon::Node,
                action: ToolAction::ModeGenerator,
            },
            ToolItem {
                label: "Node",
                icon: Icon::Grid,
                action: ToolAction::ModeNode,
            },
            ToolItem {
                label: "Freehand",
                icon: Icon::Squiggle,
                action: ToolAction::ModeFreehand,
            },
            ToolItem {
                label: "Sculpt",
                icon: Icon::Circle,
                action: ToolAction::ModeSculpt,
            },
        ],
    },
    ToolCell {
        label: "Edit",
        items: &[
            ToolItem {
                label: "Add",
                icon: Icon::Plus,
                action: ToolAction::EditAdd,
            },
            ToolItem {
                label: "Visibility",
                icon: Icon::Eye,
                action: ToolAction::EditVisibility,
            },
            ToolItem {
                label: "Season",
                icon: Icon::Leaf,
                action: ToolAction::EditSeason,
            },
            ToolItem {
                label: "LOD",
                icon: Icon::Bars,
                action: ToolAction::EditLod,
            },
        ],
    },
    ToolCell {
        label: "Scene",
        items: &[
            ToolItem {
                label: "Scene Objects",
                icon: Icon::Cube,
                action: ToolAction::SceneObjects,
            },
            ToolItem {
                label: "Wind",
                icon: Icon::Wind,
                action: ToolAction::Wind,
            },
            ToolItem {
                label: "Light",
                icon: Icon::Sun,
                action: ToolAction::Light,
            },
        ],
    },
    ToolCell {
        label: "View",
        items: &[
            ToolItem {
                label: "Render",
                icon: Icon::Circle,
                action: ToolAction::Render,
            },
            ToolItem {
                label: "Show",
                icon: Icon::Eye,
                action: ToolAction::Show,
            },
            ToolItem {
                label: "Gizmo",
                icon: Icon::Gizmo,
                action: ToolAction::Gizmo,
            },
            ToolItem {
                label: "Zoom",
                icon: Icon::Zoom,
                action: ToolAction::Zoom,
            },
        ],
    },
    ToolCell {
        label: "Post",
        items: &[
            ToolItem {
                label: "AO",
                icon: Icon::Half,
                action: ToolAction::Ao,
            },
            ToolItem {
                label: "Collision",
                icon: Icon::Dashed,
                action: ToolAction::Collision,
            },
            ToolItem {
                label: "Shade",
                icon: Icon::Half,
                action: ToolAction::Shade,
            },
        ],
    },
];

fn tool_state(state: &AppState, action: ToolAction) -> (bool, bool, &'static str) {
    match action {
        ToolAction::ModeGenerator => (state.tool == Tool::Select, true, ""),
        ToolAction::ModeNode => (state.tool == Tool::Node, true, ""),
        ToolAction::ModeFreehand => (state.tool == Tool::Freehand, true, ""),
        ToolAction::ModeSculpt => (
            state.tool == Tool::Sculpt,
            !state.scene_mode().is_forest(),
            "Sculpt the trunk and branches with Push/Pull, Smooth, Pinch and Inflate brushes. Drag on the bark; the brush ring shows where the stroke lands.",
        ),
        ToolAction::EditAdd => (false, true, ""),
        ToolAction::EditVisibility => (state.tree_visible, true, ""),
        ToolAction::EditSeason => (true, true, ""),
        ToolAction::EditLod => (state.toggles.lod_preview, true, ""),
        ToolAction::SceneObjects => (true, true, ""),
        ToolAction::Wind => (state.toggles.wind_on, true, ""),
        ToolAction::Light => (state.toggles.light_on, true, ""),
        ToolAction::Render => (state.mode != DisplayMode::Wireframe, true, ""),
        ToolAction::Show => (true, true, ""),
        ToolAction::Gizmo => (state.show.axes, true, ""),
        ToolAction::Zoom => (false, true, ""),
        ToolAction::Ao => (
            state.show.ao,
            true,
            "Depth-based ambient occlusion: one extra full-screen pass over the depth buffer. It darkens the crevices and stays inside the 2 ms frame budget on a real card.",
        ),
        ToolAction::Collision => (state.collision, true, ""),
        ToolAction::Shade => (state.mode != DisplayMode::Lit, true, ""),
    }
}

fn run_tool(state: &mut AppState, action: ToolAction) {
    match action {
        ToolAction::ModeGenerator => state.tool = Tool::Select,
        ToolAction::ModeNode => state.tool = Tool::Node,
        ToolAction::ModeFreehand => state.tool = Tool::Freehand,
        ToolAction::ModeSculpt => state.tool = Tool::Sculpt,
        ToolAction::EditAdd => state.add_branch_level(),
        ToolAction::EditVisibility => state.tree_visible = !state.tree_visible,
        ToolAction::EditLod => state.toggles.lod_preview = !state.toggles.lod_preview,
        ToolAction::Wind => state.toggles.wind_on = !state.toggles.wind_on,
        ToolAction::Light => state.toggles.light_on = !state.toggles.light_on,
        ToolAction::Gizmo => state.show.axes = !state.show.axes,
        ToolAction::Ao => state.show.ao = !state.show.ao,
        ToolAction::Collision => state.collision = !state.collision,
        ToolAction::Render => {
            state.mode = if state.mode == DisplayMode::Wireframe {
                DisplayMode::Lit
            } else {
                DisplayMode::Wireframe
            }
        }
        _ => {}
    }
}

/// Width of one icon cell: one 4 px step on each side, the density icon, one
/// 4 px step between the icon and its label, and the label. Every icon cell
/// in the app uses this measure (the toggle tokens derive the same values),
/// so the icon pitch is the same row to row and column to column.
pub(crate) fn icon_cell_width(t: &crate::ui::tokens::Theme, label_w: f32) -> f32 {
    let scale = t.density_scale();
    crate::ui::tokens::space::S2 * 3.0 + scale.icon + label_w
}

/// One toolbar cell grid, from the shared tokens.
#[derive(Clone, Debug)]
struct ToolbarGrid {
    widths: Vec<Vec<f32>>,
    gap: f32,
    caption_h: f32,
    item_h: f32,
    pad: f32,
}

impl ToolbarGrid {
    /// One caption band and one control row, with a token gap above.
    fn row_pitch(&self) -> f32 {
        self.gap + self.caption_h + self.item_h
    }

    fn bar_height(&self, rows: usize) -> f32 {
        rows as f32 * self.row_pitch() + self.gap
    }

    fn block_width(&self, cell: usize) -> f32 {
        let widths = &self.widths[cell];
        widths.iter().sum::<f32>() + widths.len().saturating_sub(1) as f32 * self.gap
    }
}

fn toolbar_grid_for(ui: &egui::Ui) -> ToolbarGrid {
    let t = crate::ui::tokens::tokens(ui);
    let tb = t.components.toolbar;
    let scale = t.density_scale();
    // The toggle paints its label in BodyStrong; measure the same role.
    let widths = TOOL_CELLS
        .iter()
        .map(|cell| {
            cell.items
                .iter()
                .map(|item| {
                    let w = super::typography::measure(
                        ui.ctx(),
                        item.label,
                        super::typography::TypeRole::BodyStrong,
                    );
                    icon_cell_width(&t, w)
                })
                .collect()
        })
        .collect();
    ToolbarGrid {
        widths,
        gap: tb.gap,
        caption_h: tb.row,
        item_h: scale.control_h,
        pad: tb.pad,
    }
}

fn toolbar_rows(grid: &ToolbarGrid, left: f32, right: f32) -> usize {
    let mut rows = 1usize;
    let mut x = left;
    for cell in 0..TOOL_CELLS.len() {
        let w = grid.block_width(cell);
        if x + w > right && x > left {
            rows += 1;
            x = left;
        }
        x += w + grid.gap * 2.0;
    }
    rows
}

fn measure_toolbar(ui: &egui::Ui, centre: Rect) -> f32 {
    let grid = toolbar_grid_for(ui);
    let rows = toolbar_rows(&grid, centre.left() + grid.pad, centre.right() - grid.pad);
    grid.bar_height(rows)
}

fn toolbar(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    let theme = state.theme;
    let t = crate::ui::tokens::tokens(ui);
    let thin = t.core.border.thin;
    let grid = toolbar_grid_for(ui);
    ui.painter()
        .rect_filled(rect, 0.0, theme.palette.bg_surface);
    ui.painter().rect_filled(
        Rect::from_min_size(
            pos2(rect.left(), rect.bottom() - thin),
            vec2(rect.width(), thin),
        ),
        0.0,
        theme.palette.border_subtle,
    );
    let left = rect.left() + grid.pad;
    let right = rect.right() - grid.pad;
    let mut x = left;
    let mut y = rect.top() + grid.gap;
    let mut clicked = None;
    for (cell_index, cell) in TOOL_CELLS.iter().enumerate() {
        let block_w = grid.block_width(cell_index);
        if x + block_w > right && x > left {
            x = left;
            y += grid.row_pitch();
        }
        if x > left {
            let divider = x - grid.gap;
            ui.painter().line_segment(
                [
                    pos2(divider, y),
                    pos2(divider, y + grid.caption_h + grid.item_h),
                ],
                Stroke::new(thin, theme.palette.border_subtle),
            );
        }
        ui.painter().text(
            pos2(x, y + grid.caption_h * 0.5),
            Align2::LEFT_CENTER,
            cell.label,
            theme::caption_strong(),
            theme.palette.text_muted,
        );
        let mut bx = x;
        for (item_index, item) in cell.items.iter().enumerate() {
            let w = grid.widths[cell_index][item_index];
            let hit = Rect::from_min_size(pos2(bx, y + grid.caption_h), vec2(w, grid.item_h));
            let (on, enabled, reason) = tool_state(state, item.action);
            if item.action == ToolAction::Shade {
                // The shading button opens the display modes.
                let label = state.mode.short_label();
                let response =
                    toggle_response(ui, &theme, hit, item.icon, label, on, enabled, reason);
                egui::Popup::menu(&response).show(|ui| {
                    for mode in DisplayMode::ALL {
                        if crate::ui::kit::selectable_label(ui, state.mode == mode, mode.label())
                            .clicked()
                        {
                            state.mode = mode;
                            ui.close();
                        }
                    }
                });
            } else if matches!(
                item.action,
                ToolAction::EditSeason
                    | ToolAction::SceneObjects
                    | ToolAction::Show
                    | ToolAction::Zoom
            ) {
                let response =
                    toggle_response(ui, &theme, hit, item.icon, item.label, on, enabled, reason);
                egui::Popup::menu(&response).show(|ui| match item.action {
                    ToolAction::EditSeason => {
                        for season in Season::ALL {
                            if crate::ui::kit::selectable_label(
                                ui,
                                state.season == season,
                                season.label(),
                            )
                            .clicked()
                            {
                                state.set_season(season);
                                ui.close();
                            }
                        }
                        ui.separator();
                        if ui.button("Season window…").clicked() {
                            state.season_window = true;
                            ui.close();
                        }
                    }
                    ToolAction::SceneObjects => {
                        for object in SceneObject::ALL {
                            if crate::ui::kit::selectable_label(
                                ui,
                                state.scene_object == object,
                                object.label(),
                            )
                            .clicked()
                            {
                                state.scene_object = object;
                                ui.close();
                            }
                        }
                    }
                    ToolAction::Show => {
                        crate::ui::kit::checkbox(ui, &mut state.show.grid, "Grid");
                        crate::ui::kit::checkbox(ui, &mut state.show.axes, "Axes");
                        crate::ui::kit::checkbox(ui, &mut state.show.bounds, "Bounds");
                        crate::ui::kit::checkbox(ui, &mut state.show.stats, "Stats line");
                        crate::ui::kit::checkbox(ui, &mut state.show.ao, "Ambient occlusion");
                    }
                    ToolAction::Zoom => {
                        if ui.button("Fit the tree (F)").clicked() {
                            state.fit_view();
                            ui.close();
                        }
                        if ui.button("1:1 (1)").clicked() {
                            state.reset_view();
                            ui.close();
                        }
                    }
                    _ => {}
                });
            } else if toggle(ui, &theme, hit, item.icon, item.label, on, enabled, reason) {
                clicked = Some(item.action);
            }
            bx += w + grid.gap;
        }
        x += block_w + grid.gap * 2.0;
    }
    if let Some(action) = clicked {
        run_tool(state, action);
    }
}

// ---- viewport --------------------------------------------------------------

fn viewport(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    if rect.width() < 8.0 || rect.height() < 8.0 {
        return;
    }
    let theme = state.theme;
    state.viewport_aspect = rect.width() / rect.height();
    let response = ui.interact(rect, egui::Id::unique("viewport"), Sense::click_and_drag());
    let pointer = ui.input(|input| input.pointer.delta());

    // Escape cancels a freehand stroke, a paint stroke and the node menu.
    if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        state.freehand.clear();
        state.node_menu = None;
        state.paint_points.clear();
        state.sculpt_cursor = None;
        state.selection_rect = None;
    }

    match state.tool {
        // Forest pick: click selects one tree, Shift+click adds or removes
        // one, Shift+drag draws a selection rectangle, plain drag still
        // orbits the camera.
        Tool::Select if state.scene_mode().is_forest() => {
            let size = [rect.width(), rect.height()];
            let local = |point: egui::Pos2| [point.x - rect.left(), point.y - rect.top()];
            let shift = ui.input(|input| input.modifiers.shift);
            if shift {
                if response.drag_started_by(egui::PointerButton::Primary) {
                    if let Some(point) = ui.input(|input| input.pointer.interact_pos()) {
                        let start = local(point);
                        state.selection_rect = Some((start, start));
                    }
                }
                if response.dragged_by(egui::PointerButton::Primary)
                    && let Some(point) = ui.input(|input| input.pointer.interact_pos())
                    && let Some((start, _)) = state.selection_rect
                {
                    state.selection_rect = Some((start, local(point)));
                    ui.ctx().request_repaint();
                }
                if response.drag_stopped_by(egui::PointerButton::Primary) {
                    if let Some((start, end)) = state.selection_rect.take() {
                        let picked = state.select_trees_in_rect(start, end, size, true);
                        if picked > 0 {
                            state.status.ok(format!(
                                "{} trees selected in the rectangle.",
                                state.selected_trees().len()
                            ));
                        }
                    }
                }
                if response.clicked()
                    && let Some(point) = ui.input(|input| input.pointer.interact_pos())
                {
                    if let Some(key) = state.select_tree_at_screen(local(point), size, true) {
                        state
                            .status
                            .ok(format!("Tree {} toggled in the selection.", key));
                    }
                }
            } else {
                if response.clicked()
                    && let Some(point) = ui.input(|input| input.pointer.interact_pos())
                {
                    match state.select_tree_at_screen(local(point), size, false) {
                        Some(key) => state.status.ok(format!(
                            "Tree {} selected. Shift+click adds trees, Shift+drag draws a box.",
                            key
                        )),
                        None => {
                            if state.selected_trees().is_empty() {
                                state.status.ok("No tree under the pointer.");
                            }
                        }
                    }
                }
                if response.dragged_by(egui::PointerButton::Primary) {
                    state.camera.orbit([pointer.x, pointer.y]);
                    ui.ctx().request_repaint();
                }
            }
            if response.dragged_by(egui::PointerButton::Secondary)
                || response.dragged_by(egui::PointerButton::Middle)
            {
                state.camera.pan([pointer.x, pointer.y]);
                ui.ctx().request_repaint();
            }
        }
        Tool::Freehand => {
            if response.drag_started_by(egui::PointerButton::Primary) {
                state.freehand.clear();
            }
            if response.dragged_by(egui::PointerButton::Primary) {
                if let Some(point) = ui.input(|input| input.pointer.interact_pos()) {
                    state
                        .freehand
                        .push([point.x - rect.left(), point.y - rect.top()]);
                }
                ui.ctx().request_repaint();
            }
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                let stroke = std::mem::take(&mut state.freehand);
                state.apply_freehand(&stroke, [rect.width(), rect.height()]);
            }
        }
        Tool::Node => {
            if response.clicked() {
                if let Some(point) = ui.input(|input| input.pointer.interact_pos()) {
                    state.node_menu = Some([point.x, point.y]);
                }
            }
        }
        Tool::Paint if state.scene_mode().is_forest() => {
            let size = [rect.width(), rect.height()];
            let local = |point: egui::Pos2| [point.x - rect.left(), point.y - rect.top()];
            if response.drag_started_by(egui::PointerButton::Primary) {
                state.begin_paint_stroke();
                if let Some(point) = ui.input(|input| input.pointer.interact_pos()) {
                    if let Some(ground) = state.ground_at_screen(local(point), size) {
                        state.paint_cursor = Some(ground);
                        state.add_paint_point(ground);
                    }
                }
                ui.ctx().request_repaint();
            }
            if response.dragged_by(egui::PointerButton::Primary) {
                if let Some(point) = ui.input(|input| input.pointer.interact_pos()) {
                    if let Some(ground) = state.ground_at_screen(local(point), size) {
                        state.paint_cursor = Some(ground);
                        state.add_paint_point(ground);
                    }
                }
                ui.ctx().request_repaint();
            }
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                state.finish_paint_stroke();
            }
            if response.clicked() {
                if let Some(point) = ui.input(|input| input.pointer.interact_pos()) {
                    if let Some(ground) = state.ground_at_screen(local(point), size) {
                        state.paint_cursor = Some(ground);
                        state.paint_at(ground);
                    }
                }
            }
            if response.dragged_by(egui::PointerButton::Secondary)
                || response.dragged_by(egui::PointerButton::Middle)
            {
                state.camera.pan([pointer.x, pointer.y]);
                ui.ctx().request_repaint();
            }
            let hover = ui.input(|input| input.pointer.hover_pos());
            if response.hovered() {
                if let Some(point) = hover {
                    state.paint_cursor = state.ground_at_screen(local(point), size);
                }
            } else if hover.is_some() && !response.dragged_by(egui::PointerButton::Primary) {
                state.paint_cursor = None;
            }
        }
        Tool::Sculpt if !state.scene_mode().is_forest() => {
            let size = [rect.width(), rect.height()];
            let local = |point: egui::Pos2| [point.x - rect.left(), point.y - rect.top()];
            if response.drag_started_by(egui::PointerButton::Primary) {
                state.begin_sculpt_stroke();
                if let Some(point) = ui.input(|input| input.pointer.interact_pos()) {
                    state.sculpt_stroke_point(local(point), size);
                }
                ui.ctx().request_repaint();
            }
            if response.dragged_by(egui::PointerButton::Primary) {
                if let Some(point) = ui.input(|input| input.pointer.interact_pos()) {
                    state.sculpt_stroke_point(local(point), size);
                }
                ui.ctx().request_repaint();
            }
            if response.clicked() {
                if let Some(point) = ui.input(|input| input.pointer.interact_pos()) {
                    state.begin_sculpt_stroke();
                    state.sculpt_stroke_point(local(point), size);
                }
                ui.ctx().request_repaint();
            }
            if response.dragged_by(egui::PointerButton::Secondary)
                || response.dragged_by(egui::PointerButton::Middle)
            {
                state.camera.pan([pointer.x, pointer.y]);
                ui.ctx().request_repaint();
            }
            let hover = ui.input(|input| input.pointer.hover_pos());
            if response.hovered() || response.dragged_by(egui::PointerButton::Primary) {
                state.sculpt_cursor =
                    hover.and_then(|point| state.sculpt_hit_at_screen(local(point), size));
            } else if hover.is_some() {
                state.sculpt_cursor = None;
            }
        }
        Tool::Branch if !state.scene_mode().is_forest() => {
            let size = [rect.width(), rect.height()];
            let local = |point: egui::Pos2| [point.x - rect.left(), point.y - rect.top()];
            if response.clicked() {
                if let Some(point) = ui.input(|input| input.pointer.interact_pos()) {
                    state.pick_branch_at_screen(local(point), size);
                }
            }
            if response.dragged_by(egui::PointerButton::Primary) {
                state.camera.orbit([pointer.x, pointer.y]);
                ui.ctx().request_repaint();
            } else if response.dragged_by(egui::PointerButton::Secondary)
                || response.dragged_by(egui::PointerButton::Middle)
            {
                state.camera.pan([pointer.x, pointer.y]);
                ui.ctx().request_repaint();
            }
        }
        Tool::Select | Tool::Paint | Tool::Sculpt | Tool::Branch => {
            if response.dragged_by(egui::PointerButton::Primary) {
                state.camera.orbit([pointer.x, pointer.y]);
                ui.ctx().request_repaint();
            } else if response.dragged_by(egui::PointerButton::Secondary)
                || response.dragged_by(egui::PointerButton::Middle)
            {
                state.camera.pan([pointer.x, pointer.y]);
                ui.ctx().request_repaint();
            }
        }
    }
    if response.hovered() {
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll != 0.0 {
            state.camera.zoom(scroll);
            ui.ctx().request_repaint();
        }
    }

    // The view keys work when no text field has the keyboard.
    if !ui.ctx().egui_wants_keyboard_input() {
        if ui.input(|input| input.key_pressed(egui::Key::F)) {
            state.fit_view();
        }
        if ui.input(|input| input.key_pressed(egui::Key::Num1)) {
            state.reset_view();
        }
    }

    let pixels = [
        (rect.width() * ui.ctx().pixels_per_point()).round() as u32,
        (rect.height() * ui.ctx().pixels_per_point()).round() as u32,
    ];
    // Keep the ground props (grass, rocks) in step with the tree and their
    // settings before the frame is drawn.
    state.refresh_ground_props();
    let started = crate::time::Instant::now();
    let effective_materials = state.effective_materials();
    // The lighting and look reach the viewport uniform before each frame.
    state.viewport.set_look(&state.look);
    let texture = state.viewport.render(
        &state.render_state,
        pixels,
        &state.camera,
        &effective_materials,
        state.mode,
        state.toggles.light_on,
        state.shadow_footprint(),
        state.tree_visible,
        state.show.grid,
        state.show.ao,
    );
    state.draw_ms = started.elapsed().as_secs_f64() * 1000.0;

    ui.painter().rect_filled(rect, 0.0, theme.palette.bg_sunken);
    if let Some(texture) = texture {
        ui.painter().image(
            texture,
            rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            theme::IMAGE_TINT,
        );
    }

    if state.show.stats {
        polygon_box(ui, state, rect);
    }
    if state.show.axes {
        axis_gizmo(ui, state, rect);
    }
    if state.show.bounds {
        bounds_box(ui, state, rect);
    }
    if state.scene_object != SceneObject::Tree {
        object_outline(ui, state, rect);
    }
    if !state.freehand.is_empty() {
        let points: Vec<egui::Pos2> = state
            .freehand
            .iter()
            .map(|point| pos2(rect.left() + point[0], rect.top() + point[1]))
            .collect();
        ui.painter().add(egui::Shape::line(
            points,
            Stroke::new(2.0, theme.palette.accent_default),
        ));
    }
    if state.paint_active() {
        if let Some(center) = state.paint_cursor {
            paint_ring(ui, state, rect, center);
        }
    }
    if state.tool == Tool::Sculpt
        && !state.scene_mode().is_forest()
        && let Some(hit) = state.sculpt_cursor
    {
        sculpt_ring(ui, state, rect, hit);
    }
    if state.tool == Tool::Branch
        && !state.scene_mode().is_forest()
        && let Some(point) = state.branch_pick_screen([rect.width(), rect.height()])
    {
        branch_pick_marker(ui, state, rect, point);
    }
    if state.scene_mode().is_forest() {
        forest_selection_overlay(ui, state, rect);
    }
    crop_marks(ui, state, rect);
    if state.show.stats {
        status_strip(ui, state, rect);
    }
    ecosystem_scrub_bar(ui, state, rect);
    growth_scrub_bar(ui, state, rect);
    node_menu(ui, state, rect);
}

/// The growth scrub bar over the viewport: a track in years from birth to
/// the lifespan. Drag it to set the age, and the tree follows the age curve.
fn growth_scrub_bar(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    if rect.width() < 300.0 || rect.height() < 150.0 {
        return;
    }
    // Floating preview windows cover the viewport; the bar would sit on top
    // of them, so hide it while one of them is open.
    if state.growth_window
        || state.season_window
        || state.ground_cover_window
        || state.shader_window
        || state.variation_window
        || state.species_browser_window
        || state.atlas_window
        || state.individuals_window
        || state.leaf_editor_open
        || state.plant_arch_open
        || state.authoring_open
    {
        return;
    }
    let theme = state.theme;
    let bar_width = (rect.width() - 40.0).clamp(300.0, 560.0);
    let bottom = if state.show.stats {
        STATUS_H + 12.0
    } else {
        12.0
    };
    let origin = pos2(
        rect.center().x - bar_width * 0.5,
        rect.bottom() - bottom - 34.0,
    );
    let overlay = theme::with_alpha(theme.palette.bg_overlay, 236);
    egui::Area::new(egui::Id::unique("growth_scrub"))
        .order(egui::Order::Foreground)
        .fixed_pos(origin)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(overlay)
                .stroke(Stroke::new(1.0, theme.palette.border_subtle))
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    let inner = bar_width - 22.0;
                    ui.set_width(inner);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let max_age = state.age_max().max(1.0);
                        let age = state.age();
                        let readout = format!("{age:.0} yr · {}", state.stage().label());
                        let playing = state.growth_playing();
                        if theme::compact_button(ui, "Play growth", playing, 88.0)
                            .on_hover_text("Play growth from seed to old age on the timeline.")
                            .clicked()
                        {
                            state.set_growth_playing(true);
                        }
                        if theme::compact_button(
                            ui,
                            "Pause growth",
                            !playing && state.live_edit,
                            92.0,
                        )
                        .on_hover_text("Pause growth playback and settle the current age.")
                            .clicked()
                        {
                            state.set_growth_playing(false);
                        }
                        if theme::compact_button(ui, "Step", false, 40.0)
                            .on_hover_text("Step growth to the next stage (or the next tenth of the lifespan).")
                            .clicked()
                        {
                            state.step_growth_age();
                        }
                        let track_width = (inner - 242.0).max(60.0);
                        let (track, response) = ui.allocate_exact_size(
                            vec2(track_width, 18.0),
                            egui::Sense::click_and_drag(),
                        );
                        let track_rect = Rect::from_min_size(
                            pos2(track.left(), track.center().y - 4.0),
                            vec2(track.width(), 8.0),
                        );
                        let fraction = (age / max_age).clamp(0.0, 1.0);
                        let painter = ui.painter();
                        painter.rect_filled(track_rect, 4.0, theme.palette.bg_sunken);
                        painter.rect_filled(
                            Rect::from_min_size(
                                track_rect.min,
                                vec2(track_rect.width() * fraction, track_rect.height()),
                            ),
                            4.0,
                            theme.palette.accent_faint,
                        );
                        // Stage boundaries along the track, in years.
                        for stage in [
                            crate::tree::growth::GrowthStage::Sapling,
                            crate::tree::growth::GrowthStage::Young,
                            crate::tree::growth::GrowthStage::Mature,
                            crate::tree::growth::GrowthStage::Old,
                        ] {
                            let (start, _) = crate::tree::growth::stage_age_range(
                                stage,
                                state.age_max(),
                                state.growth_rate,
                            );
                            let x = track_rect.left() + track_rect.width() * (start / max_age);
                            painter.line_segment(
                                [
                                    pos2(x, track_rect.top() + 1.0),
                                    pos2(x, track_rect.bottom() - 1.0),
                                ],
                                Stroke::new(1.0, theme.palette.border_subtle),
                            );
                        }
                        let head_x = track_rect.left() + track_rect.width() * fraction;
                        painter.line_segment(
                            [
                                pos2(head_x, track.top() + 2.0),
                                pos2(head_x, track.bottom() - 2.0),
                            ],
                            Stroke::new(2.0, theme.palette.accent_default),
                        );
                        if response.drag_started() || response.clicked() {
                            state.begin_live_edit();
                        }
                        if (response.dragged() || response.clicked())
                            && let Some(pointer) = response.interact_pointer_pos()
                        {
                            let f = ((pointer.x - track_rect.left()) / track_rect.width())
                                .clamp(0.0, 1.0);
                            let target = f * max_age;
                            if (target - age).abs() > 1e-3 || state.live_edit {
                                state.preview_control(crate::app::LiveControl::Age, target);
                            }
                        }
                        if response.drag_stopped() || response.clicked() {
                            state.settle_live_edit();
                        }
                        response.widget_info(|| {
                            egui::WidgetInfo::slider(true, fraction as f64, "Age scrub")
                        });
                        response.on_hover_text(
                            "Drag to scrub the age in years with a live preview. Release settles the rebuild. The tree follows the age curve from Seedling to Old.",
                        );
                        ui.label(
                            egui::RichText::new(readout)
                                .font(theme::micro())
                                .color(theme.palette.text_primary),
                        );
                    });
                });
        });
}

/// The ecosystem scrub bar over the viewport: a track in years from 0 to the
/// timeline span. Drag it to move the whole stand through growth, spread,
/// seed fall and die-off. It sits above the single-tree growth bar and only
/// shows in Forest mode while the ecosystem timeline is on.
fn ecosystem_scrub_bar(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    if !state.scene_mode().is_forest() || !state.forest.timeline.on {
        return;
    }
    if rect.width() < 300.0 || rect.height() < 150.0 {
        return;
    }
    if state.growth_window
        || state.season_window
        || state.ground_cover_window
        || state.shader_window
        || state.variation_window
        || state.species_browser_window
        || state.atlas_window
        || state.individuals_window
        || state.leaf_editor_open
        || state.plant_arch_open
    {
        return;
    }
    let theme = state.theme;
    let timeline = state.forest.timeline.clamped();
    let bar_width = (rect.width() - 40.0).clamp(300.0, 560.0);
    let bottom = if state.show.stats {
        STATUS_H + 12.0
    } else {
        12.0
    };
    let origin = pos2(
        rect.center().x - bar_width * 0.5,
        rect.bottom() - bottom - 34.0 - 40.0,
    );
    let overlay = theme::with_alpha(theme.palette.bg_overlay, 236);
    egui::Area::new(egui::Id::unique("ecosystem_scrub"))
        .order(egui::Order::Foreground)
        .fixed_pos(origin)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(overlay)
                .stroke(Stroke::new(1.0, theme.palette.border_subtle))
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    let inner = bar_width - 22.0;
                    ui.set_width(inner);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        let years = timeline.years.max(1.0);
                        let year = timeline.year.clamp(0.0, years);
                        let playing = state.ecosystem_playing();
                        if theme::compact_button(ui, if playing { "Pause" } else { "Play" }, playing, 56.0)
                            .on_hover_text("Play the ecosystem year by year.")
                            .clicked()
                        {
                            state.set_ecosystem_playing(!playing);
                        }
                        if theme::compact_button(ui, "Step", false, 40.0)
                            .on_hover_text("Step the ecosystem timeline one year forward.")
                            .clicked()
                        {
                            state.step_ecosystem_year();
                        }
                        if theme::compact_button(ui, "Reset", false, 46.0)
                            .on_hover_text("Scrub the ecosystem timeline back to year 0.")
                            .clicked()
                        {
                            state.scrub_timeline(0.0);
                        }
                        let track_width = (inner - 232.0).max(60.0);
                        let (track, response) = ui.allocate_exact_size(
                            vec2(track_width, 18.0),
                            egui::Sense::click_and_drag(),
                        );
                        let track_rect = Rect::from_min_size(
                            pos2(track.left(), track.center().y - 4.0),
                            vec2(track.width(), 8.0),
                        );
                        let fraction = (year / years).clamp(0.0, 1.0);
                        let painter = ui.painter();
                        painter.rect_filled(track_rect, 4.0, theme.palette.bg_sunken);
                        painter.rect_filled(
                            Rect::from_min_size(
                                track_rect.min,
                                vec2(track_rect.width() * fraction, track_rect.height()),
                            ),
                            4.0,
                            theme.palette.accent_faint,
                        );
                        let head_x = track_rect.left() + track_rect.width() * fraction;
                        painter.line_segment(
                            [
                                pos2(head_x, track.top() + 2.0),
                                pos2(head_x, track.bottom() - 2.0),
                            ],
                            Stroke::new(2.0, theme.palette.accent_default),
                        );
                        if (response.dragged() || response.clicked())
                            && let Some(pointer) = response.interact_pointer_pos()
                        {
                            let f = ((pointer.x - track_rect.left()) / track_rect.width())
                                .clamp(0.0, 1.0);
                            let target = (f * years).round();
                            if (target - state.forest.timeline.clamped().year).abs() > 1e-3 {
                                state.scrub_timeline(target);
                            }
                        }
                        response.widget_info(|| {
                            egui::WidgetInfo::slider(true, fraction as f64, "Ecosystem year")
                        });
                        response.on_hover_text(
                            "Drag to scrub the whole stand through the years. The stand follows growth, spread, seed fall and die-off for the seed.",
                        );
                        let standing = state.forest_scene().map_or(0, |scene| scene.len());
                        ui.label(
                            egui::RichText::new(format!(
                                "Year {:.0} of {:.0} · {standing} trees",
                                state.forest.timeline.clamped().year,
                                years
                            ))
                            .font(theme::micro())
                            .color(theme.palette.text_primary),
                        );
                    });
                });
        });
}

/// The sculpt brush ring at the cursor: a circle in the plane of the surface
/// under the brush, with an inner ring where the falloff starts.
fn sculpt_ring(ui: &mut egui::Ui, state: &AppState, rect: Rect, hit: crate::app::SculptHit) {
    let width = rect.width();
    let height = rect.height();
    if width < 8.0 || height < 8.0 {
        return;
    }
    let aspect = width / height;
    let view = state.camera.view_projection(aspect);
    let color = state.theme.tokens.components.viewport.accent;
    let radius = state.sculpt_brush.clamped().radius;
    let normal = hit.normal.normalize_or_zero();
    if normal.length_squared() < 0.5 {
        return;
    }
    let helper = if normal.y.abs() < 0.9 {
        glam::Vec3::Y
    } else {
        glam::Vec3::X
    };
    let tangent = normal.cross(helper).normalize_or_zero();
    let bitangent = normal.cross(tangent);
    let ring = |r: f32| -> Option<Vec<egui::Pos2>> {
        let segments = 48;
        let mut points = Vec::with_capacity(segments);
        for index in 0..segments {
            let angle = index as f32 / segments as f32 * std::f32::consts::TAU;
            let world = hit.point + tangent * (r * angle.cos()) + bitangent * (r * angle.sin());
            let clip = view * glam::Vec4::new(world.x, world.y, world.z, 1.0);
            if clip.w <= 1e-4 {
                return None;
            }
            let ndc = clip.truncate() / clip.w;
            points.push(pos2(
                rect.left() + (ndc.x + 1.0) * 0.5 * width,
                rect.top() + (1.0 - ndc.y) * 0.5 * height,
            ));
        }
        Some(points)
    };
    let painter = ui.painter();
    if let Some(points) = ring(radius) {
        painter.add(egui::Shape::line(points.clone(), Stroke::new(2.0, color)));
    }
    if let Some(points) = ring(radius * 0.5) {
        let soft = theme::with_alpha(color, 130);
        painter.add(egui::Shape::line(points, Stroke::new(1.0, soft)));
    }
    let clip = view * glam::Vec4::new(hit.point.x, hit.point.y, hit.point.z, 1.0);
    if clip.w > 1e-4 {
        let ndc = clip.truncate() / clip.w;
        let center = pos2(
            rect.left() + (ndc.x + 1.0) * 0.5 * width,
            rect.top() + (1.0 - ndc.y) * 0.5 * height,
        );
        painter.circle_filled(center, 2.5, color);
    }
}

/// The brush ring on the ground: the outer rim and a softer inner ring that
/// shows where the edge falloff starts.
/// The marker over the picked branch or leaf cluster: an accent ring round
/// the centre of the pick, with a dark halo so it reads on bark and leaves.
fn branch_pick_marker(ui: &mut egui::Ui, state: &AppState, rect: Rect, point: [f32; 2]) {
    if rect.width() < 8.0 || rect.height() < 8.0 {
        return;
    }
    let center = pos2(rect.left() + point[0], rect.top() + point[1]);
    if !rect.contains(center) {
        return;
    }
    let accent = state.theme.tokens.components.viewport.accent;
    let halo = state.theme.tokens.core.scrim;
    let painter = ui.painter();
    painter.circle_stroke(center, 14.0, Stroke::new(4.0, theme::with_alpha(halo, 150)));
    painter.circle_stroke(center, 14.0, Stroke::new(2.0, accent));
    painter.circle_filled(center, 3.0, theme::with_alpha(halo, 180));
    painter.circle_filled(center, 2.0, accent);
}

fn paint_ring(ui: &mut egui::Ui, state: &AppState, rect: Rect, center: [f32; 2]) {
    let brush = state.paint_brush();
    let forest = state.forest_params();
    let width = rect.width();
    let height = rect.height();
    if width < 8.0 || height < 8.0 {
        return;
    }
    let aspect = width / height;
    let view = state.camera.view_projection(aspect);
    let viewport = state.theme.tokens.components.viewport;
    let color = if brush.mode == crate::tree::paint::PaintMode::Erase {
        state.theme.tokens.semantic.status.danger.text
    } else {
        viewport.accent
    };
    let ring = |radius: f32| -> Option<Vec<egui::Pos2>> {
        let segments = 48;
        let mut points = Vec::with_capacity(segments);
        for index in 0..segments {
            let angle = index as f32 / segments as f32 * std::f32::consts::TAU;
            let x = center[0] + radius * angle.cos();
            let z = center[1] + radius * angle.sin();
            let y = forest.height_at(x, z) + 0.05;
            let clip = view * glam::Vec4::new(x, y, z, 1.0);
            if clip.w <= 1e-4 {
                return None;
            }
            let ndc = clip.truncate() / clip.w;
            points.push(pos2(
                rect.left() + (ndc.x + 1.0) * 0.5 * width,
                rect.top() + (1.0 - ndc.y) * 0.5 * height,
            ));
        }
        Some(points)
    };
    if let Some(points) = ring(brush.radius) {
        ui.painter()
            .add(egui::Shape::closed_line(points, Stroke::new(2.0, color)));
    }
    if let Some(points) = ring(brush.radius * 0.55) {
        ui.painter().add(egui::Shape::closed_line(
            points,
            Stroke::new(1.0, color.gamma_multiply(0.55)),
        ));
    }
    if let Some(point) = ring(0.05) {
        if let Some(center) = point.first() {
            ui.painter()
                .circle_filled(*center, 2.5, color.gamma_multiply(0.85));
        }
    }
}

/// The small menu a Node-tool click opens.
fn node_menu(ui: &mut egui::Ui, state: &mut AppState, rect: Rect) {
    let Some([x, y]) = state.node_menu else {
        return;
    };
    let theme = state.theme;
    let mut chosen = None;
    let mut close = false;
    egui::Area::new(egui::Id::unique("node_menu"))
        .fixed_pos(pos2(x, y))
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Add a tile here")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                for (label, kind) in [
                    ("Branch level", crate::generator::GraphKind::Branch),
                    ("Fronds", crate::generator::GraphKind::Fronds),
                    ("Leaf mesh", crate::generator::GraphKind::LeafMesh),
                ] {
                    if ui.button(label).clicked() {
                        chosen = Some(kind);
                        close = true;
                    }
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
    if let Some(kind) = chosen {
        state.add_node_free(kind);
        state.node_menu = None;
    } else if close || ui.input(|input| input.pointer.any_click()) {
        // A click outside the menu closes it.
        let inside = ui
            .input(|input| input.pointer.interact_pos())
            .is_some_and(|point| {
                Rect::from_min_size(pos2(x, y), vec2(150.0, 96.0)).contains(point)
            });
        if close || !inside {
            state.node_menu = None;
        }
    }
    let _ = rect;
}

/// The tree bounds as a wire box.
fn bounds_box(ui: &mut egui::Ui, state: &AppState, rect: Rect) {
    let theme = state.theme;
    let bounds = state.still_tree.bounds;
    if !bounds.is_valid() {
        return;
    }
    let aspect = rect.width() / rect.height().max(1.0);
    let view_proj = state.camera.view_projection(aspect);
    let corners = [
        glam::Vec3::new(bounds.min.x, bounds.min.y, bounds.min.z),
        glam::Vec3::new(bounds.max.x, bounds.min.y, bounds.min.z),
        glam::Vec3::new(bounds.max.x, bounds.min.y, bounds.max.z),
        glam::Vec3::new(bounds.min.x, bounds.min.y, bounds.max.z),
        glam::Vec3::new(bounds.min.x, bounds.max.y, bounds.min.z),
        glam::Vec3::new(bounds.max.x, bounds.max.y, bounds.min.z),
        glam::Vec3::new(bounds.max.x, bounds.max.y, bounds.max.z),
        glam::Vec3::new(bounds.min.x, bounds.max.y, bounds.max.z),
    ];
    let project = |point: glam::Vec3| -> Option<egui::Pos2> {
        let clip = view_proj * point.extend(1.0);
        if clip.w <= 0.0 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        Some(pos2(
            rect.left() + (ndc.x * 0.5 + 0.5) * rect.width(),
            rect.top() + (0.5 - ndc.y * 0.5) * rect.height(),
        ))
    };
    let points: Vec<Option<egui::Pos2>> = corners.iter().map(|corner| project(*corner)).collect();
    let edges = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    let painter = ui.painter();
    for (a, b) in edges {
        if let (Some(from), Some(to)) = (points[a], points[b]) {
            painter.line_segment(
                [from, to],
                Stroke::new(1.0, theme::with_alpha(viewport_ink(&theme), 160)),
            );
        }
    }
}

/// A labelled outline around the selected scene object.
fn object_outline(ui: &mut egui::Ui, state: &AppState, rect: Rect) {
    let theme = state.theme;
    let (area, label) = match state.scene_object {
        SceneObject::Tree => return,
        SceneObject::Ground => (
            Rect::from_min_max(
                pos2(rect.left() + 8.0, rect.bottom() - 96.0),
                pos2(rect.right() - 8.0, rect.bottom() - 8.0),
            ),
            "Ground",
        ),
        SceneObject::Sun => (
            Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(120.0, 40.0)),
            "Sun",
        ),
        SceneObject::Camera => (rect.shrink(6.0), "Camera"),
    };
    ui.painter().rect_stroke(
        area,
        2.0,
        Stroke::new(1.5, theme.palette.accent_default),
        StrokeKind::Inside,
    );
    ui.painter().text(
        area.min + vec2(6.0, 4.0),
        Align2::LEFT_TOP,
        label,
        crate::ui::typography::caption(ui.painter().ctx()),
        theme.palette.accent_default,
    );
}

/// Ink for marks drawn straight over the dark viewport background.
fn viewport_ink(theme: &Theme) -> Color32 {
    if theme.mode.is_dark() {
        theme.palette.text_primary
    } else {
        theme.palette.bg_overlay
    }
}

/// The polygon box of the viewport, in the SpeedTree shape: the MODEL group
/// with its parts, a barrier line, then the TOTAL. Every number comes from the
/// current tree, so a change to the tree moves the numbers.
fn polygon_box(ui: &mut egui::Ui, state: &AppState, rect: Rect) {
    if let Some(counts) = state.forest_counts() {
        forest_polygon_box(ui, state, rect, counts);
        return;
    }
    let theme = state.theme;
    let stats: MeshStats = state.stats;
    // Caps and fronds are bark, so they sit under the branches row and the
    // two part rows add up to the model total.
    let branches = stats.branch_tris + stats.cap_tris + stats.frond_tris;
    let leaves = stats.leaf_tris;
    let total = stats.total();
    let box_rect = Rect::from_min_size(rect.min + vec2(14.0, 14.0), vec2(236.0, 132.0));
    let painter = ui.painter();
    painter.rect_filled(
        box_rect,
        egui::CornerRadius::same(theme::SHAPE_XL),
        theme::with_alpha(theme.palette.bg_overlay, 244),
    );
    painter.rect_stroke(
        box_rect,
        egui::CornerRadius::same(theme::SHAPE_XL),
        Stroke::new(1.0, theme.palette.border_strong),
        StrokeKind::Inside,
    );
    painter.text(
        pos2(box_rect.left() + 14.0, box_rect.top() + 11.0),
        Align2::LEFT_TOP,
        "MODEL POLYGONS",
        theme::micro(),
        theme.palette.text_muted,
    );
    let mut y = box_rect.top() + 32.0;
    // MODEL: the whole mesh of the level the viewport shows.
    painter.text(
        pos2(box_rect.left() + 14.0, y),
        Align2::LEFT_TOP,
        "Model",
        theme::body_strong(),
        theme.palette.text_primary,
    );
    painter.text(
        pos2(box_rect.right() - 14.0, y),
        Align2::RIGHT_TOP,
        format!("{} tris", thousands(total)),
        theme::body_strong(),
        theme.palette.text_primary,
    );
    y += 22.0;
    for (label, value) in [("Branches", branches), ("Leaf meshes", leaves)] {
        painter.text(
            pos2(box_rect.left() + 22.0, y),
            Align2::LEFT_TOP,
            label,
            crate::ui::typography::caption(painter.ctx()),
            theme.palette.text_secondary,
        );
        painter.text(
            pos2(box_rect.right() - 14.0, y),
            Align2::RIGHT_TOP,
            thousands(value),
            theme::data(12.0),
            theme.palette.text_primary,
        );
        y += 19.0;
    }
    // The barrier line between the model parts and the total.
    painter.line_segment(
        [
            pos2(box_rect.left() + 14.0, y + 4.0),
            pos2(box_rect.right() - 14.0, y + 4.0),
        ],
        Stroke::new(1.0, theme.palette.border_subtle),
    );
    y += 14.0;
    painter.text(
        pos2(box_rect.left() + 14.0, y),
        Align2::LEFT_TOP,
        "Total",
        theme::body_strong(),
        theme.palette.text_primary,
    );
    painter.text(
        pos2(box_rect.right() - 14.0, y),
        Align2::RIGHT_TOP,
        format!("{} tris", thousands(total)),
        theme::body_strong(),
        theme.palette.text_primary,
    );
    let response = ui.interact(box_rect, egui::Id::unique("polygon_box"), Sense::hover());
    let label = format!("Polygons total {}", total);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label.clone()));
    response.on_hover_text(format!(
        "{} branch triangles, {} leaf triangles, {} in total. The numbers follow the tree.",
        branches, leaves, total
    ));
}

/// The polygon box in Forest mode: the tree count at each level and the
/// triangles of the whole forest.
fn forest_polygon_box(
    ui: &mut egui::Ui,
    state: &AppState,
    rect: Rect,
    counts: crate::tree::forest::LodCounts,
) {
    let total = state.forest_triangles();
    let theme = state.theme;
    let box_rect = Rect::from_min_size(rect.min + vec2(14.0, 14.0), vec2(236.0, 182.0));
    let painter = ui.painter();
    painter.rect_filled(
        box_rect,
        egui::CornerRadius::same(theme::SHAPE_XL),
        theme::with_alpha(theme.palette.bg_overlay, 244),
    );
    painter.rect_stroke(
        box_rect,
        egui::CornerRadius::same(theme::SHAPE_XL),
        Stroke::new(1.0, theme.palette.border_strong),
        StrokeKind::Inside,
    );
    painter.text(
        pos2(box_rect.left() + 14.0, box_rect.top() + 11.0),
        Align2::LEFT_TOP,
        "FOREST POLYGONS",
        theme::micro(),
        theme.palette.text_muted,
    );
    let mut y = box_rect.top() + 32.0;
    painter.text(
        pos2(box_rect.left() + 14.0, y),
        Align2::LEFT_TOP,
        "Trees",
        theme::body_strong(),
        theme.palette.text_primary,
    );
    painter.text(
        pos2(box_rect.right() - 14.0, y),
        Align2::RIGHT_TOP,
        thousands(counts.total()),
        theme::body_strong(),
        theme.palette.text_primary,
    );
    y += 22.0;
    for level in 0..4 {
        let count = counts.level(level);
        painter.text(
            pos2(box_rect.left() + 22.0, y),
            Align2::LEFT_TOP,
            format!("LOD {level}"),
            crate::ui::typography::caption(painter.ctx()),
            theme.palette.text_secondary,
        );
        painter.text(
            pos2(box_rect.right() - 14.0, y),
            Align2::RIGHT_TOP,
            thousands(count),
            theme::data(12.0),
            theme.palette.text_primary,
        );
        y += 19.0;
    }
    painter.text(
        pos2(box_rect.left() + 22.0, y),
        Align2::LEFT_TOP,
        "Billboards",
        crate::ui::typography::caption(painter.ctx()),
        theme.palette.text_secondary,
    );
    painter.text(
        pos2(box_rect.right() - 14.0, y),
        Align2::RIGHT_TOP,
        thousands(counts.billboards),
        theme::data(12.0),
        theme.palette.text_primary,
    );
    y += 20.0;
    painter.line_segment(
        [
            pos2(box_rect.left() + 14.0, y + 2.0),
            pos2(box_rect.right() - 14.0, y + 2.0),
        ],
        Stroke::new(1.0, theme.palette.border_subtle),
    );
    y += 12.0;
    painter.text(
        pos2(box_rect.left() + 14.0, y),
        Align2::LEFT_TOP,
        "Total",
        theme::body_strong(),
        theme.palette.text_primary,
    );
    painter.text(
        pos2(box_rect.right() - 14.0, y),
        Align2::RIGHT_TOP,
        format!("{} tris", thousands(total)),
        theme::body_strong(),
        theme.palette.text_primary,
    );
    let response = ui.interact(
        box_rect,
        egui::Id::unique("forest_polygon_box"),
        Sense::hover(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Label,
            true,
            format!("Forest polygons total {total}"),
        )
    });
    response.on_hover_text(format!(
        "{} trees at LOD0, {} at LOD1, {} at LOD2, {} at LOD3 and {} billboards.",
        counts.level(0),
        counts.level(1),
        counts.level(2),
        counts.level(3),
        counts.billboards
    ));
}

fn axis_gizmo(ui: &mut egui::Ui, state: &AppState, rect: Rect) {
    let centre = pos2(rect.right() - 56.0, rect.top() + 56.0);
    let camera = &state.camera;
    let eye = camera.eye();
    let forward = (camera.target - eye).normalize_or_zero();
    let right = forward.cross(glam::Vec3::Y).normalize_or_zero();
    let up = right.cross(forward);
    let project = |v: glam::Vec3| -> Vec2 {
        let x = v.dot(right);
        let y = v.dot(up);
        vec2(x, -y) * 26.0
    };
    let theme = state.theme;
    let painter = ui.painter();
    painter.circle_filled(
        centre,
        36.0,
        theme::with_alpha(theme.palette.bg_overlay, 230),
    );
    painter.circle_stroke(centre, 36.0, Stroke::new(1.0, theme.palette.border_subtle));
    let axes = [
        (glam::Vec3::X, theme.palette.status_down_text, "X"),
        (glam::Vec3::Y, theme.palette.status_up_text, "Y"),
        (glam::Vec3::Z, theme.palette.status_info_text, "Z"),
    ];
    for (axis, color, label) in axes {
        let end = centre + project(axis);
        painter.line_segment([centre, end], Stroke::new(1.6, color));
        painter.text(
            end + project(axis).normalized() * 7.0,
            Align2::CENTER_CENTER,
            label,
            crate::ui::typography::caption(painter.ctx()),
            color,
        );
    }
    painter.circle_filled(centre, 2.0, theme.palette.text_primary);
}

fn crop_marks(ui: &mut egui::Ui, state: &AppState, rect: Rect) {
    // The marks measure one tree. A forest has no single high and low point.
    if state.scene_mode().is_forest() {
        return;
    }
    let bounds = state.shown_tree().bounds;
    let aspect = rect.width() / rect.height().max(1.0);
    let vp = state.camera.view_projection(aspect);
    let project = |point: glam::Vec3| -> Option<f32> {
        let clip = vp * point.extend(1.0);
        if clip.w.abs() < 1e-4 {
            return None;
        }
        let ndc = clip.truncate() / clip.w;
        Some(rect.center().y - ndc.y * rect.height() * 0.5)
    };
    let (Some(high), Some(low)) = (
        project(glam::Vec3::new(
            bounds.center().x,
            bounds.max.y,
            bounds.center().z,
        )),
        project(glam::Vec3::new(
            bounds.center().x,
            bounds.min.y,
            bounds.center().z,
        )),
    ) else {
        return;
    };
    let theme = state.theme;
    let ink = theme::with_alpha(viewport_ink(&theme), 220);
    let painter = ui.painter();
    let x = rect.left() + 264.0;
    for (y, label) in [(high, "High"), (low, "Low")] {
        if y < rect.top() + 4.0 || y > rect.bottom() - 4.0 {
            continue;
        }
        painter.line_segment([pos2(x, y), pos2(x + 12.0, y)], Stroke::new(1.5, ink));
        painter.line_segment(
            [
                pos2(x, y),
                pos2(x, y + if label == "High" { 14.0 } else { -14.0 }),
            ],
            Stroke::new(1.5, ink),
        );
        painter.text(
            pos2(x + 14.0, y),
            Align2::LEFT_CENTER,
            label,
            crate::ui::typography::caption(painter.ctx()),
            ink,
        );
    }
}

fn status_strip(ui: &mut egui::Ui, state: &AppState, rect: Rect) {
    let theme = state.theme;
    let overlay = theme::with_alpha(theme.palette.bg_overlay, 244);
    let strip = Rect::from_min_max(
        pos2(rect.left(), rect.bottom() - STATUS_H),
        rect.right_bottom(),
    );
    ui.painter().rect_filled(strip, 0.0, overlay);
    ui.painter().rect_filled(
        Rect::from_min_size(strip.min, vec2(strip.width(), 1.0)),
        0.0,
        theme.palette.border_subtle,
    );
    // The live viewport stats: the mode, what is drawn, and the frame time.
    let mut stats = state.viewport_stats();
    let selected = state.selected_trees().len();
    if selected > 0 && state.scene_mode().is_forest() {
        stats = format!("{stats} · {selected} selected");
    }
    if !state.last_rebuild_note.is_empty() && state.scene_mode().is_forest() {
        stats = format!("{stats} · {}", state.last_rebuild_note);
    }
    let line_rect = Rect::from_min_max(
        pos2(strip.left() + 14.0, strip.top() + 4.0),
        pos2(strip.right() - 14.0, strip.top() + 22.0),
    );
    crate::ui::typography::paint_in(
        ui.painter(),
        ui.ctx(),
        line_rect,
        &stats,
        crate::ui::typography::TypeRole::BodyStrong,
        theme.palette.text_primary,
        Align2::LEFT_CENTER,
        true,
    );
    let text = format!(
        "[{} cpu threads], Last Compute {:.2} ms (draw time {:.2} ms), distance {:.2}",
        state.threads, state.generation_ms, state.draw_ms, state.camera.distance
    );
    let sub_rect = Rect::from_min_max(
        pos2(strip.left() + 14.0, strip.top() + 22.0),
        pos2(strip.right() - 14.0, strip.bottom() - 2.0),
    );
    crate::ui::typography::paint_in(
        ui.painter(),
        ui.ctx(),
        sub_rect,
        &text,
        crate::ui::typography::TypeRole::Caption,
        theme.palette.text_secondary,
        Align2::LEFT_CENTER,
        true,
    );
}

// ---- windows ---------------------------------------------------------------

fn windows(state: &mut AppState, ui: &mut egui::Ui) {
    let theme = state.theme;
    let ctx = ui.ctx().clone();

    match crate::ui::kit::confirm_dialog(
        &ctx,
        egui::Id::unique("close_scene_dialog"),
        state.close_confirm,
        "Close scene?",
        "The scene closes and a new empty scene opens. Unsaved changes are lost.",
        "Close scene",
        false,
    ) {
        crate::ui::kit::ConfirmOutcome::Confirmed => {
            state.close_scene();
            state.close_confirm = false;
        }
        crate::ui::kit::ConfirmOutcome::Cancelled => state.close_confirm = false,
        crate::ui::kit::ConfirmOutcome::Open => {}
    }

    if state.wind_wizard {
        let mut open = true;
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Wind wizard")),
            "Wind wizard",
            &mut open,
        )
        .resizable(false)
        .width(300.0)
        .show(&ctx, |ui| {
            ui.label(egui::RichText::new("1. Direction").strong());
            let (dial, _) = ui.allocate_exact_size(vec2(140.0, 140.0), Sense::hover());
            let center = dial.center();
            let radius = 52.0;
            ui.painter().circle_stroke(
                center,
                radius,
                Stroke::new(1.0, theme.palette.border_strong),
            );
            for (index, name) in ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]
                .iter()
                .enumerate()
            {
                let angle =
                    index as f32 * std::f32::consts::FRAC_PI_4 - std::f32::consts::FRAC_PI_2;
                let pos = center + egui::vec2(angle.cos(), angle.sin()) * (radius + 12.0);
                let hit = Rect::from_center_size(pos, vec2(24.0, 16.0));
                let response =
                    ui.interact(hit, egui::Id::unique(("compass", index)), Sense::click());
                let selected = (state.wind.direction_degrees - index as f32 * 45.0).abs() < 1.0;
                ui.painter().text(
                    pos,
                    Align2::CENTER_CENTER,
                    *name,
                    crate::ui::typography::caption(ui.painter().ctx()),
                    if selected {
                        theme.palette.accent_default
                    } else {
                        theme.palette.text_secondary
                    },
                );
                if response.clicked() {
                    state.wind.direction_degrees = index as f32 * 45.0;
                }
            }
            let angle = state.wind.direction_degrees.to_radians();
            let tip = center + egui::vec2(angle.sin(), -angle.cos()) * radius;
            ui.painter().line_segment(
                [center, tip],
                Stroke::new(2.0, theme.palette.accent_default),
            );
            theme::slider_f32(
                ui,
                &mut state.wind.direction_degrees,
                0.0..=360.0,
                "Direction",
                "°",
                0,
            );

            ui.add_space(6.0);
            ui.label(egui::RichText::new("2. Strength").strong());
            theme::slider_f32(
                ui,
                &mut state.wind.strength,
                0.0..=1.0,
                "Calm to storm",
                "",
                2,
            );

            ui.add_space(6.0);
            ui.label(egui::RichText::new("3. Gust").strong());
            theme::slider_f32(
                ui,
                &mut state.wind.gust_scale,
                0.2..=4.0,
                "Frequency",
                "",
                2,
            );
            theme::slider_f32(
                ui,
                &mut state.wind.gust_amount,
                0.0..=1.0,
                "Amplitude",
                "",
                2,
            );
            theme::slider_f32(
                ui,
                &mut state.wind.gust_strength,
                0.0..=1.0,
                "Travelling gust strength",
                "",
                2,
            );
            theme::slider_f32(
                ui,
                &mut state.wind.gust_length,
                2.0..=120.0,
                "Gust length",
                " m",
                0,
            );
            theme::slider_f32(
                ui,
                &mut state.wind.gust_speed,
                0.0..=60.0,
                "Gust speed",
                " m/s",
                0,
            );

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Copy to engine samples").clicked() {
                    state.copy_wind_samples();
                }
                if ui.button("Close").clicked() {
                    state.wind_wizard = false;
                }
            });
        });
        if !open {
            state.wind_wizard = false;
        }
    }

    if state.wind_window {
        let mut open = true;
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Wind")),
            "Wind",
            &mut open,
        )
        .resizable(false)
        .width(330.0)
        .pos(egui::pos2(370.0, 150.0))
        .show(&ctx, |ui| {
                // Pause holds the clock; the pose stays where it is. Wind on
                // off puts the tree back straight.
                ui.horizontal(|ui| {
                    let label = if state.timeline.playing {
                        "Pause wind"
                    } else {
                        "Play wind"
                    };
                    if ui.button(label).clicked() {
                        state.timeline.playing = !state.timeline.playing;
                    }
                   crate::ui::kit::checkbox(ui, &mut state.toggles.wind_on, "Wind on");
                    ui.label(
                        egui::RichText::new(if state.timeline.playing {
                            "playing"
                        } else {
                            "paused"
                        })
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                    );
                });
                ui.separator();

                theme::slider_f32(ui, &mut state.wind.strength, 0.0..=1.0, "Strength", "", 2);
                theme::slider_f32(
                    ui,
                    &mut state.wind.direction_degrees,
                    0.0..=360.0,
                    "Direction",
                    "°",
                    0,
                );
                theme::slider_f32(ui, &mut state.wind.speed, 0.05..=3.0, "Speed", "", 2);
                theme::slider_f32(
                    ui,
                    &mut state.wind.gust_scale,
                    0.1..=3.0,
                    "Gust frequency",
                    "",
                    2,
                );
                theme::slider_f32(
                    ui,
                    &mut state.wind.gust_amount,
                    0.0..=1.0,
                    "Gust amount",
                    "",
                    2,
                );
                theme::slider_f32(
                    ui,
                    &mut state.wind.gust_strength,
                    0.0..=1.0,
                    "Gust strength",
                    "",
                    2,
                );
                theme::slider_f32(
                    ui, &mut state.wind.gust_length, 2.0..=120.0, "Gust length", " m", 0,
                );
                theme::slider_f32(
                    ui,
                    &mut state.wind.gust_speed,
                    0.0..=60.0,
                    "Gust speed",
                    " m/s",
                    0,
                );
                theme::slider_f32(ui, &mut state.wind.trunk, 0.0..=2.0, "Trunk sway", "", 2);
                theme::slider_f32(ui, &mut state.wind.flutter, 0.0..=2.0, "Leaf flutter", "", 2);

                ui.add_space(6.0);
                // A real measurement from the last frame, not a guess.
                let cost = if state.toggles.wind_on {
                    format!(
                        "Pose cost {:.2} ms, {} vertices",
                        state.wind_pose_ms,
                        thousands(state.tree.vertex_count())
                    )
                } else {
                    "Wind off: no pose work".to_owned()
                };
                ui.label(
                    egui::RichText::new(cost)
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                )
                .on_hover_text(
                    "Every vertex reads its baked sway, phase, pivot and trunk weight. The pose needs no allocation after the first frame.",
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button("Wind wizard…").clicked() {
                        state.open_wind_wizard();
                    }
                    if ui.button("Close").clicked() {
                        state.wind_window = false;
                    }
                });
            });
        if !open {
            state.wind_window = false;
        }
    }

    if state.about_window {
        let mut open = true;
        let version = env!("CARGO_PKG_VERSION");
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "About Grove")),
            "About Grove",
            &mut open,
        )
        .resizable(false)
        .width(340.0)
        .show(&ctx, |ui| {
            ui.label(
                egui::RichText::new(format!("Grove {version}"))
                    .font(theme::heading())
                    .strong()
                    .color(state.theme.palette.text_primary),
            );
            ui.add_space(4.0);
            ui.label("Procedural tree and plant generator for game foliage.");
            ui.label("MIT license. Local files only: no account and no network call.");
            ui.label("Build, CLI and MCP are in one program.");
            ui.add_space(6.0);
            if ui.button("Close").clicked() {
                state.about_window = false;
            }
        });
        if !open {
            state.about_window = false;
        }
    }

    if state.atlas_window {
        let mut open = true;
        let screen = ctx.viewport_rect();
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Forest atlas")),
            "Forest atlas",
            &mut open,
        )
        .resizable(false)
        .width(640.0)
        .pos(pos2((screen.max.x - 660.0).max(8.0), 86.0))
        .show(&ctx, |ui| atlas_window(ui, state));
        if !open {
            state.atlas_window = false;
        }
    }

    if state.season_window {
        let mut open = true;
        let screen = ctx.viewport_rect();
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Season")),
            "Season",
            &mut open,
        )
        .resizable(false)
        .width(932.0)
        .pos(pos2((screen.max.x - 956.0).max(320.0), 86.0))
        .show(&ctx, |ui| season_window(ui, state));
        if !open {
            state.season_window = false;
        }
    }

    if state.growth_window {
        let mut open = true;
        let screen = ctx.viewport_rect();
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Growth")),
            "Growth",
            &mut open,
        )
        .resizable(false)
        .width(940.0)
        .pos(pos2((screen.max.x - 964.0).max(320.0), 86.0))
        .show(&ctx, |ui| growth_window(ui, state));
        if !open {
            state.growth_window = false;
        }
    }

    if state.live_growth_window {
        let mut open = true;
        let screen = ctx.viewport_rect();
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Live growth")),
            "Live growth",
            &mut open,
        )
        .resizable(false)
        .width(336.0)
        .pos(pos2((screen.max.x - 360.0).max(320.0), 86.0))
        .show(&ctx, |ui| live_growth_window(ui, state));
        if !open {
            state.live_growth_window = false;
        }
    }

    if state.ground_cover_window {
        let mut open = true;
        let screen = ctx.viewport_rect();
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Ground cover")),
            "Ground cover",
            &mut open,
        )
        .resizable(false)
        .width(376.0)
        .pos(pos2((screen.max.x - 400.0).max(60.0), 86.0))
        .show(&ctx, |ui| ground_cover_window(ui, state));
        if !open {
            state.ground_cover_window = false;
        }
    }

    if state.shader_window {
        let mut open = true;
        let screen = ctx.viewport_rect();
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Shader")),
            "Shader",
            &mut open,
        )
        .resizable(true)
        .width(700.0)
        .height(640.0)
        .pos(pos2((screen.max.x - 720.0).max(60.0), 70.0))
        .show(&ctx, |ui| shader_window(ui, state));
        if !open {
            state.shader_window = false;
        }
    }

    if state.species_browser_window {
        let mut open = true;
        let screen = ctx.viewport_rect();
        let width = 880.0f32.min((screen.width() - 40.0).max(420.0));
        let height = 620.0f32.min((screen.height() - 100.0).max(360.0));
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Species")),
            "Species",
            &mut open,
        )
        .resizable(true)
        .width(width)
        .height(height)
        .fixed_size([width, height])
        .pos(pos2(
            (screen.center().x - width * 0.5).max(20.0),
            (screen.center().y - height * 0.5).max(40.0),
        ))
        .show(&ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("species_browser_window")
                .max_height(height - 40.0)
                .auto_shrink([false, false])
                .show(ui, |ui| state.species_browser_window(ui));
        });
        if !open {
            state.species_browser_window = false;
        }
    }

    if state.plant_arch_open {
        let mut open = true;
        let screen = ctx.viewport_rect();
        let width = 940.0f32.min((screen.width() - 40.0).max(520.0));
        let height = 680.0f32.min((screen.height() - 90.0).max(440.0));
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Plant architecture")),
            "Plant architecture",
            &mut open,
        )
        .resizable(true)
        .width(width)
        .height(height)
        .fixed_size([width, height])
        .pos(pos2(
            (screen.center().x - width * 0.5).max(12.0),
            (screen.center().y - height * 0.5).max(36.0),
        ))
        .show(&ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("plant_arch_window")
                .max_height(height - 36.0)
                .auto_shrink([false, false])
                .show(ui, |ui| crate::ui::plant_arch::plant_arch_window(ui, state));
        });
        if !open {
            state.plant_arch_open = false;
        }
    }

    if state.authoring_open {
        let mut open = true;
        let screen = ctx.viewport_rect();
        let width = 980.0f32.min((screen.width() - 40.0).max(560.0));
        let height = 700.0f32.min((screen.height() - 90.0).max(460.0));
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Authoring workspace")),
            "Authoring workspace",
            &mut open,
        )
        .resizable(true)
        .width(width)
        .height(height)
        .fixed_size([width, height])
        .pos(pos2(
            (screen.center().x - width * 0.5).max(12.0),
            (screen.center().y - height * 0.5).max(36.0),
        ))
        .show(&ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("authoring_window")
                .max_height(height - 36.0)
                .auto_shrink([false, false])
                .show(ui, |ui| crate::ui::authoring::authoring_window(ui, state));
        });
        if !open {
            state.authoring_open = false;
        }
    }

    if state.leaf_editor_open {
        let mut open = true;
        let screen = ctx.viewport_rect();
        let width = 900.0f32.min((screen.width() - 40.0).max(460.0));
        let height = 660.0f32.min((screen.height() - 90.0).max(420.0));
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Leaf mesh editor")),
            "Leaf mesh editor",
            &mut open,
        )
        .resizable(true)
        .width(width)
        .height(height)
        .fixed_size([width, height])
        .pos(pos2(
            (screen.center().x - width * 0.5).max(12.0),
            (screen.center().y - height * 0.5).max(36.0),
        ))
        .show(&ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("leaf_editor_window")
                .max_height(height - 36.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    crate::ui::leaf_editor::leaf_mesh_editor_window(ui, state)
                });
        });
        if !open {
            state.leaf_editor_open = false;
        }
    }

    if state.individuals_window {
        let mut open = true;
        let screen = ctx.viewport_rect();
        let width = (screen.width() - 120.0).clamp(520.0, 820.0);
        let height = (screen.height() - 140.0).clamp(380.0, 600.0);
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Individuals")),
            "Individuals",
            &mut open,
        )
        .resizable(false)
        .width(width)
        .height(height)
        .fixed_size([width, height])
        .pos(egui::pos2(
            ((screen.width() - width) * 0.5).max(8.0),
            ((screen.height() - height) * 0.42).max(40.0),
        ))
        .show(&ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("individuals_window")
                .max_height(height - 30.0)
                .auto_shrink([false, false])
                .show(ui, |ui| individuals_window(ui, state));
        });
        if !open {
            state.individuals_window = false;
        }
    }

    if state.variation_window {
        let mut open = true;
        let screen = ctx.viewport_rect();
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Variation")),
            "Variation",
            &mut open,
        )
        .resizable(false)
        .width(372.0)
        .height(640.0)
        .fixed_size([372.0, 640.0])
        .pos(egui::pos2((screen.max.x - 400.0).max(8.0), 60.0))
        .show(&ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("variation_window")
                .max_height(620.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    state.variation_section(ui, false);
                });
        });
        if !open {
            state.variation_window = false;
        }
    }

    if state.scene_window {
        let mut open = true;
        let _ = crate::ui::kit::FlyingPanel::new(
            egui::Id::unique(("grove_window", "Global properties")),
            "Global properties",
            &mut open,
        )
        .resizable(true)
        .width(360.0)
        .height(700.0)
        .show(&ctx, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("global_props")
                .max_height(660.0)
                .show(ui, |ui| {
                    state.species_section(ui);
                    state.variation_section(ui, true);
                    theme::section_header(ui, "Tree");
                    let theme = state.theme;
                    let p = &mut state.params;
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Seed")
                                .font(theme::body())
                                .color(theme.palette.text_primary),
                        );
                        ui.add(crate::ui::kit::Number::new(&mut p.seed).speed(1.0));
                    });
                    egui::CollapsingHeader::new("Trunk")
                        .default_open(true)
                        .show(ui, |ui| {
                            theme::slider_f32(
                                ui,
                                &mut p.trunk_height,
                                2.0..=20.0,
                                "Height",
                                " m",
                                2,
                            );
                            theme::slider_f32(
                                ui,
                                &mut p.base_radius,
                                0.05..=1.0,
                                "Base radius",
                                " m",
                                2,
                            );
                            theme::slider_f32(ui, &mut p.taper, 0.02..=1.0, "Taper", "", 2);
                            theme::slider_f32(ui, &mut p.curve, -1.0..=1.0, "Curve", "", 2);
                            theme::slider_f32(
                                ui,
                                &mut p.lean_degrees,
                                -45.0..=45.0,
                                "Lean",
                                "°",
                                1,
                            );
                            theme::slider_u32(ui, &mut p.stems, 1..=5, "Stems", "");
                        });
                    egui::CollapsingHeader::new("Branches")
                        .default_open(true)
                        .show(ui, |ui| {
                            theme::slider_u32(ui, &mut p.branch_count, 0..=24, "From trunk", "");
                            theme::slider_f32(
                                ui,
                                &mut p.branch_start,
                                0.05..=0.95,
                                "Branch start",
                                "",
                                2,
                            );
                            theme::slider_f32(
                                ui,
                                &mut p.split_angle,
                                5.0..=85.0,
                                "Split angle",
                                "°",
                                1,
                            );
                            theme::slider_f32(ui, &mut p.spread, 0.0..=1.0, "Spread", "", 2);
                            theme::slider_u32(
                                ui,
                                &mut p.children_per_split,
                                0..=3,
                                "Children per split",
                                "",
                            );
                            theme::slider_f32(
                                ui,
                                &mut p.length_ratio,
                                0.3..=0.9,
                                "Length ratio",
                                "",
                                2,
                            );
                            theme::slider_u32(ui, &mut p.levels, 1..=4, "Levels", "");
                            theme::slider_f32(
                                ui,
                                &mut p.crown_taper,
                                0.0..=1.0,
                                "Crown taper",
                                "",
                                2,
                            );
                            theme::slider_f32(ui, &mut p.branch_droop, 0.0..=1.0, "Droop", "", 2);
                            theme::slider_f32(ui, &mut p.gnarl, 0.0..=1.0, "Gnarl", "", 2);
                        });
                    egui::CollapsingHeader::new("Leaves")
                        .default_open(true)
                        .show(ui, |ui| {
                            theme::slider_f32(ui, &mut p.leaf_density, 0.0..=1.0, "Density", "", 2);
                            theme::slider_f32(
                                ui,
                                &mut p.leaf_size,
                                0.05..=2.0,
                                "Card length",
                                " m",
                                2,
                            );
                            theme::slider_f32(
                                ui,
                                &mut p.leaf_aspect,
                                0.05..=1.0,
                                "Card width",
                                "",
                                2,
                            );
                        });
                    egui::CollapsingHeader::new("Mesh quality")
                        .default_open(false)
                        .show(ui, |ui| {
                            theme::slider_u32(ui, &mut p.radial_segments, 3..=12, "Tube sides", "");
                            theme::slider_u32(
                                ui,
                                &mut p.segments_per_branch,
                                2..=8,
                                "Segments per branch",
                                "",
                            );
                        });
                    theme::section_header(ui, "Growth and levels");
                    theme::slider_f32(ui, &mut state.growth, 0.0..=1.0, "Growth", "", 2);
                    theme::slider_u32(
                        ui,
                        &mut state.lod_count,
                        1..=crate::lod::LOD_COUNT,
                        "LOD count",
                        "",
                    );
                    crate::ui::kit::checkbox(
                        ui,
                        &mut state.billboard_enabled,
                        "Billboard (last level)",
                    );
                    theme::section_header(ui, "Materials");
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Bark color")
                                .font(theme::body())
                                .color(theme.palette.text_primary),
                        );
                        let mut bark = state.season_base_bark;
                        if crate::ui::kit::color_field(ui, &mut bark, "Colour", true, 52.0)
                            .on_hover_text(
                                "The authored bark colour; the season tint is applied over it.",
                            )
                            .changed()
                        {
                            state.set_bark_colour(bark);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Leaf color")
                                .font(theme::body())
                                .color(theme.palette.text_primary),
                        );
                        let mut leaf = state.season_base_leaf;
                        if crate::ui::kit::color_field(ui, &mut leaf, "Colour", true, 52.0)
                            .on_hover_text(
                                "The authored leaf colour; the season tint is applied over it.",
                            )
                            .changed()
                        {
                            state.set_leaf_colour(leaf);
                        }
                    });
                    state.texture_row(ui, "Bark texture", MaterialSlot::Bark);
                    state.texture_row(ui, "Leaf texture", MaterialSlot::Leaves);
                    theme::section_header(ui, "File");
                    theme::text_field(
                        ui,
                        &mut state.file_path,
                        ui.available_width(),
                        "grove_tree.json",
                    );
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if theme::button(ui, "Save scene", 120.0).clicked() {
                            state.save_scene_dialog();
                        }
                        if theme::button(ui, "Open scene", 120.0).clicked() {
                            state.open_scene_dialog();
                        }
                    });
                    ui.horizontal(|ui| {
                        if theme::button(ui, "Export OBJ", 120.0).clicked() {
                            state.export_obj();
                        }
                        if theme::button(ui, "Export glTF", 120.0).clicked() {
                            state.export_gltf();
                        }
                    });
                    ui.horizontal(|ui| {
                        if theme::button(ui, "Frame tree", 120.0).clicked() {
                            state.camera.frame(state.params.trunk_height);
                        }
                        if theme::button(ui, "Reset view", 120.0).clicked() {
                            state.camera = crate::camera::OrbitCamera::default();
                            state.camera.frame(state.params.trunk_height);
                        }
                    });
                });
        });
        if !open {
            state.scene_window = false;
        }
    }
}

/// Draw the selected forest trees and the active drag rectangle over the
/// viewport, so the pick is always visible.
fn forest_selection_overlay(ui: &mut egui::Ui, state: &AppState, rect: Rect) {
    let Some(scene) = state.forest_scene() else {
        return;
    };
    let theme = state.theme;
    let viewport = [rect.width(), rect.height()];
    let aspect = viewport[0] / viewport[1].max(1.0);
    let vp = state.camera.view_projection(aspect);
    let accent = theme.palette.accent_default;
    let selected = &state.forest.selected_trees;
    if !selected.is_empty() {
        for tree in &scene.trees {
            if !selected.contains(&tree.instance.index) {
                continue;
            }
            let instance = tree.instance;
            let height = (tree.mesh.bounds.size().y * instance.scale).max(0.3);
            let base = glam::Vec3::new(
                instance.position[0],
                instance.ground_height,
                instance.position[1],
            );
            for (offset, radius) in [(0.45, height * 0.3), (0.0, height * 0.08)] {
                let world = base + glam::Vec3::Y * (height * offset);
                let clip = vp * glam::Vec4::new(world.x, world.y, world.z, 1.0);
                if clip.w <= 1e-4 {
                    continue;
                }
                let ndc = clip.truncate() / clip.w;
                let center = pos2(
                    rect.left() + (ndc.x + 1.0) * 0.5 * viewport[0],
                    rect.top() + (1.0 - ndc.y) * 0.5 * viewport[1],
                );
                let pixels = (radius / clip.w.max(0.2) * viewport[1] * 1.6).clamp(5.0, 46.0);
                ui.painter().circle_stroke(
                    center,
                    pixels,
                    Stroke::new(if offset == 0.0 { 2.5 } else { 1.5 }, accent),
                );
            }
        }
    }
    if let Some((a, b)) = state.selection_rect {
        let min = pos2(rect.left() + a[0].min(b[0]), rect.top() + a[1].min(b[1]));
        let max = pos2(rect.left() + a[0].max(b[0]), rect.top() + a[1].max(b[1]));
        let selection = Rect::from_min_max(min, max);
        ui.painter()
            .rect_filled(selection, 0.0, crate::theme::with_alpha(accent, 28));
        ui.painter().rect_stroke(
            selection,
            0.0,
            Stroke::new(1.5, accent),
            egui::StrokeKind::Inside,
        );
    }
}

/// The Individuals window: capture the current plant or a selected forest
/// tree, then browse, open, rename, delete or place each saved individual.
fn individuals_window(ui: &mut egui::Ui, state: &mut AppState) {
    let theme = state.theme;
    let forest_mode = state.scene_mode().is_forest();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(
            egui::RichText::new("Name")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        ui.add(
            egui::TextEdit::singleline(&mut state.individual_name)
                .hint_text(if forest_mode { "Forest tree" } else { "My plant" })
                .desired_width(170.0),
        );
        let capture = if forest_mode {
            "Capture selected tree"
        } else {
            "Capture current plant"
        };
        if ui
            .button(capture)
            .on_hover_text(if forest_mode {
                "Save the selected forest tree, with its seed, age, sculpt dabs and materials."
            } else {
                "Save the plant on screen, with every generator value, seed, age, sculpt dabs and material."
            })
            .clicked()
        {
            let name = state.individual_name.clone();
            let outcome = if forest_mode {
                state.capture_selected_tree_individual(&name)
            } else {
                state.capture_current_individual(&name)
            };
            match outcome {
                Ok(saved) => {
                    state.status.ok(format!("Captured “{saved}”."));
                    state.individual_name.clear();
                }
                Err(error) => {
                    state.status.error(error.clone());
                    state.individuals_status = error;
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if ui
            .button("Refresh")
            .on_hover_text("Reload grove_individuals/ from disk.")
            .clicked()
        {
            state.refresh_individuals();
        }
        if ui
            .button("Export library")
            .on_hover_text("Save the whole Individuals library as one portable JSON file.")
            .clicked()
        {
            state.export_individuals_library_ui();
        }
        if ui
            .button("Import library")
            .on_hover_text("Merge individuals from an exported library file into this library.")
            .clicked()
        {
            state.import_individuals_library_ui();
        }
    });
    let hint = if forest_mode {
        "In Forest mode, use Select: click a tree, Shift+click to add trees, or Shift+drag a box. Capture saves the named tree."
    } else {
        "Capture saves the plant on screen. Open brings it back as a new plant; Place in forest adds it to the forest mix."
    };
    ui.label(
        egui::RichText::new(hint)
            .font(theme::caption())
            .color(theme.palette.text_secondary),
    );
    ui.label(
        egui::RichText::new(if state.individuals_status.is_empty() {
            "Files are versioned JSON in grove_individuals/ with a PNG thumbnail. The browser stores them in IndexedDB (localStorage fallback), local-first with no account."
        } else {
            state.individuals_status.as_str()
        })
        .font(theme::caption())
        .color(theme.palette.text_muted),
    );
    ui.add_space(4.0);
    ui.separator();
    if state.individuals.is_empty() {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new("No captured individuals yet. Take one with Capture above.")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        return;
    }
    // Make the software-preview thumbnail for any entry that has none yet.
    let entries = state.individuals.clone();
    for (index, saved) in entries.iter().enumerate() {
        let key = format!("{}:{index}", saved.path.display());
        if state
            .individual_thumbnails
            .iter()
            .any(|(name, _)| name == &key)
        {
            continue;
        }
        #[cfg(not(target_arch = "wasm32"))]
        let disk = crate::tree::individual::load_thumbnail(&saved.path, &saved.individual);
        #[cfg(target_arch = "wasm32")]
        let disk: Option<image::RgbImage> = None;
        let image = disk.unwrap_or_else(|| {
            let scene = saved.individual.to_scene();
            let params = scene.effective_params();
            let mesh = crate::tree::generator::generate_level(&params, 0, scene.growth);
            crate::preview::render_tree_materials(
                &mesh,
                &scene.seasonal_materials(),
                176,
                124,
                mesh.bounds,
            )
        });
        let color = egui::ColorImage::from_rgb([176, 124], image.as_raw());
        let texture = ui
            .ctx()
            .load_texture(key.clone(), color, egui::TextureOptions::LINEAR);
        state.individual_thumbnails.push((key, texture));
    }
    let entries = state.individuals.clone();
    let mut opened: Option<usize> = None;
    let mut placed: Option<usize> = None;
    let mut deleted: Option<usize> = None;
    let mut start_rename: Option<(usize, String)> = None;
    let mut finish_rename: Option<(usize, String)> = None;
    let mut cancel_rename = false;
    for (index, saved) in entries.iter().enumerate() {
        let key = format!("{}:{index}", saved.path.display());
        let texture = state
            .individual_thumbnails
            .iter()
            .find(|(name, _)| name == &key)
            .map(|(_, texture)| texture.clone());
        egui::Frame::new()
            .fill(theme.palette.bg_surface)
            .stroke(Stroke::new(1.0, theme.palette.border_subtle))
            .corner_radius(egui::CornerRadius::same(theme::SHAPE_M))
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if let Some(texture) = texture {
                        ui.add(
                            egui::Image::new((texture.id(), vec2(88.0, 62.0)))
                                .corner_radius(egui::CornerRadius::same(3)),
                        );
                    }
                    ui.vertical(|ui| {
                        let renaming = match state.individual_rename.as_mut() {
                            Some((rename_index, text)) if *rename_index == index => {
                                ui.horizontal(|ui| {
                                    ui.add(egui::TextEdit::singleline(text).desired_width(160.0));
                                    if ui.button("Save name").clicked() {
                                        finish_rename = Some((index, text.clone()));
                                    }
                                    if ui.button("Cancel").clicked() {
                                        cancel_rename = true;
                                    }
                                });
                                true
                            }
                            _ => false,
                        };
                        if !renaming {
                            ui.label(
                                egui::RichText::new(saved.individual.name.as_str())
                                    .font(theme::body_strong())
                                    .color(theme.palette.text_primary),
                            );
                        }
                        let species = if saved.individual.species_name.trim().is_empty() {
                            "Captured plant"
                        } else {
                            saved.individual.species_name.as_str()
                        };
                        let age = saved
                            .individual
                            .age
                            .map(|years| format!(", {years:.0} yr"))
                            .unwrap_or_default();
                        let dabs = saved.individual.params.sculpt.len();
                        ui.label(
                            egui::RichText::new(format!(
                                "{species}{age} · seed {} · {dabs} sculpt dabs",
                                saved.individual.variation_seed
                            ))
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                        );
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if ui
                                .button("Open")
                                .on_hover_text("Open this individual as a new plant.")
                                .clicked()
                            {
                                opened = Some(index);
                            }
                            if ui
                                .button("Place in forest")
                                .on_hover_text("Add this individual to the forest species mix.")
                                .clicked()
                            {
                                placed = Some(index);
                            }
                            if ui
                                .button("Rename")
                                .on_hover_text("Rename this individual.")
                                .clicked()
                            {
                                start_rename = Some((index, saved.individual.name.clone()));
                            }
                            if ui
                                .button("Delete")
                                .on_hover_text("Delete this individual and its thumbnail.")
                                .clicked()
                            {
                                deleted = Some(index);
                            }
                        });
                    });
                });
            });
        ui.add_space(4.0);
    }
    if cancel_rename {
        state.individual_rename = None;
    } else if let Some((index, text)) = finish_rename {
        match state.rename_individual(index, &text) {
            Ok(()) => state.individual_rename = None,
            Err(error) => {
                state.status.error(error.clone());
                state.individuals_status = error;
            }
        }
    } else if let Some(rename) = start_rename {
        state.individual_rename = Some(rename);
    }
    if let Some(index) = opened {
        if let Err(error) = state.open_individual(index) {
            state.status.error(error.clone());
            state.individuals_status = error;
        } else {
            state.individuals_window = false;
        }
    }
    if let Some(index) = placed {
        if let Err(error) = state.place_individual_in_forest(index) {
            state.status.error(error.clone());
            state.individuals_status = error;
        } else {
            state.individuals_window = false;
        }
    }
    if let Some(index) = deleted {
        if let Err(error) = state.delete_individual(index) {
            state.status.error(error.clone());
            state.individuals_status = error;
        } else {
            state.individual_rename = None;
        }
    }
}

/// Draw a coloured heat map of a forest field: `columns` cells across the
/// area, dark for 0 and bright for 1, with the same colours as the viewport
/// heat maps. Shared by the Ground cover window density map and the small
/// Soil and water preview in the Forest panel. Returns the painted rectangle.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_field_grid(
    ui: &mut egui::Ui,
    theme: &Theme,
    width: f32,
    depth: f32,
    columns: usize,
    desired_width: f32,
    height: f32,
    sample: impl Fn(f32, f32) -> f32,
) -> egui::Rect {
    let width = width.max(0.1);
    let depth = depth.max(0.1);
    let columns = columns.max(4);
    let (rect, _) = ui.allocate_exact_size(
        vec2(desired_width.max(40.0), height.max(24.0)),
        Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    let viewport = theme.tokens.components.viewport;
    painter.rect_filled(rect, 3.0, viewport.heat_bg);
    let rows = ((columns as f32 * depth / width).round() as usize).clamp(8, 96);
    let cell_w = rect.width() / columns as f32;
    let cell_h = rect.height() / rows as f32;
    let low = viewport.heat_low;
    let high = viewport.heat_high;
    for row in 0..rows {
        for column in 0..columns {
            let x = -width * 0.5 + (column as f32 + 0.5) / columns as f32 * width;
            let z = -depth * 0.5 + (row as f32 + 0.5) / rows as f32 * depth;
            let value = sample(x, z).clamp(0.0, 1.0);
            let colour = theme::mix(low, high, value);
            let min = pos2(
                rect.left() + column as f32 * cell_w,
                rect.top() + row as f32 * cell_h,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(min, vec2(cell_w + 0.5, cell_h + 0.5)),
                0.0,
                colour,
            );
        }
    }
    painter.rect_stroke(
        rect,
        3.0,
        Stroke::new(1.0, theme.palette.border_strong),
        egui::StrokeKind::Inside,
    );
    rect
}

/// The Growth window: the same species at Seedling, Sapling, Young, Mature
/// and Old side by side. Every picture comes from the real viewport pipeline
/// at the current tree, materials and season, so the stage changes the real
/// generator inputs.
/// The Ground cover window: the ecosystem density map across the forest area
/// as a coloured grid, the placed trees coloured by canopy layer, and the
/// layer counts. It reads the same [`crate::tree::ecosystem::EcosystemField`]
/// the scatter uses.
fn ground_cover_window(ui: &mut egui::Ui, state: &mut AppState) {
    use crate::tree::ecosystem::CanopyLayer;
    let theme = state.theme;
    let forest = state.forest_params().clamped();
    let field = state.ground_cover_field();
    let trees = state.ground_cover_trees();
    let width = forest.width.max(0.1);
    let depth = forest.depth.max(0.1);
    let side = 340.0f32;
    let rect = draw_field_grid(
        ui,
        &theme,
        width,
        depth,
        48,
        side,
        side * (depth / width).clamp(0.35, 1.0),
        |x, z| field.density_at(x, z),
    );
    let painter = ui.painter_at(rect);
    // Trees, coloured by canopy layer.
    let mut counts = [0usize; 4];
    for (position, layer) in &trees {
        let u = (position[0] / width + 0.5).clamp(0.0, 1.0);
        let v = (position[1] / depth + 0.5).clamp(0.0, 1.0);
        let point = pos2(
            rect.left() + u * rect.width(),
            rect.top() + v * rect.height(),
        );
        let rgb = layer.colour();
        let colour = theme::tokens::rgb_bytes(rgb[0], rgb[1], rgb[2]);
        painter.circle_filled(
            point,
            if *layer == CanopyLayer::Emergent {
                3.2
            } else {
                2.2
            },
            colour,
        );
        let slot = match layer {
            CanopyLayer::Emergent => 0,
            CanopyLayer::Canopy => 1,
            CanopyLayer::Understory => 2,
            CanopyLayer::Ground => 3,
        };
        counts[slot] += 1;
    }
    painter.rect_stroke(
        rect,
        3.0,
        Stroke::new(1.0, theme.palette.border_strong),
        egui::StrokeKind::Inside,
    );
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(format!(
            "Density map: red 0 to green 1   \u{b7}   {} m x {} m   \u{b7}   {} trees",
            width.round(),
            depth.round(),
            trees.len()
        ))
        .font(theme::caption())
        .color(theme.palette.text_secondary),
    );
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for (index, layer) in CanopyLayer::ALL.iter().enumerate() {
            let rgb = layer.colour();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let (swatch, _) = ui.allocate_exact_size(vec2(9.0, 9.0), Sense::hover());
                ui.painter().circle_filled(
                    swatch.center(),
                    4.0,
                    theme::tokens::rgb_bytes(rgb[0], rgb[1], rgb[2]),
                );
                ui.label(
                    egui::RichText::new(format!("{} {}", layer.label(), counts[index]))
                        .font(theme::caption())
                        .color(theme.palette.text_primary),
                );
            });
        }
    });
    ui.add_space(4.0);
    let (low_h, high_h) = crate::tree::ecosystem::layer_height_bounds(CanopyLayer::Ground);
    let _ = (low_h, high_h);
    ui.label(
        egui::RichText::new("Layers by tree height: Ground below 1.2 m, Understory 1.2 to 4 m, Canopy 4 to 12 m, Emergent 12 m and up.")
            .font(theme::micro())
            .color(theme.palette.text_secondary),
    );
    if !forest.ecosystem.on {
        ui.label(
            egui::RichText::new("Ecosystem is off: the density is 1 everywhere and only layers show. Turn Ecosystem on in the Forest panel for the density map.")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
    }
}

/// The Live growth window: age, max age, growth rate and the site
/// conditions. Every row is a slider with a live viewport preview while it
/// moves and a settled rebuild when it is released.
fn live_growth_window(ui: &mut egui::Ui, state: &mut AppState) {
    use crate::app::LiveControl;
    let theme = state.theme;
    ui.label(
        egui::RichText::new("Live growth and site conditions")
            .font(theme::title())
            .color(theme.palette.text_primary),
    );
    ui.label(
        egui::RichText::new(
            "Drag a slider: the viewport previews each step. Release: Grove does a settled rebuild. Max age is the lifespan where the tree reaches Old.",
        )
        .font(theme::caption())
        .color(theme.palette.text_secondary),
    );
    ui.add_space(4.0);
    for control in LiveControl::ALL {
        if matches!(
            control,
            LiveControl::Light
                | LiveControl::Moisture
                | LiveControl::Nutrients
                | LiveControl::Temperature
                | LiveControl::SlopeLimit
        ) && control == LiveControl::Light
        {
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Site conditions")
                    .font(theme::micro())
                    .color(theme.palette.text_muted),
            );
        }
        let value = state.live_control_value(control);
        let (range, decimals, suffix) = match control {
            LiveControl::Age => (0.0..=state.age_max().max(1.0), 0, " yr"),
            LiveControl::MaxAge => (1.0..=5000.0, 0, " yr"),
            LiveControl::GrowthRate => (0.05..=10.0, 2, "×"),
            LiveControl::Light | LiveControl::Moisture | LiveControl::Nutrients => {
                (0.0..=1.0, 2, "")
            }
            LiveControl::Temperature => (-30.0..=45.0, 0, " °C"),
            LiveControl::SlopeLimit => (2.0..=90.0, 0, "°"),
        };
        let mut shown = value;
        ui.horizontal(|ui| {
            ui.set_width(304.0);
            ui.label(
                egui::RichText::new(control.label())
                    .font(theme::micro())
                    .color(theme.palette.text_secondary),
            );
            let slider =
                crate::ui::kit::slider_inline(ui, &mut shown, range, (304.0_f32 - 150.0).max(80.0));
            ui.label(
                egui::RichText::new(format!("{shown:.*}{suffix}", decimals as usize))
                    .font(theme::micro())
                    .color(theme.palette.text_primary),
            );
            if slider.drag_started() {
                state.begin_live_edit();
            }
            if slider.changed() {
                state.preview_control(control, shown);
            }
            if slider.drag_stopped() {
                state.settle_live_edit();
            }
            let hint = match control {
                LiveControl::Age => "Age in years, from seed (0) to Max age.",
                LiveControl::MaxAge => "Lifespan in years: the age the tree reaches Old.",
                LiveControl::GrowthRate => {
                    "How fast the tree moves along the age curve; 1 is standard."
                }
                LiveControl::Light => "Site light: 0 is deep shade, 1 is full sun, 0.5 is neutral.",
                LiveControl::Moisture => "Site moisture: 0 is dry, 1 is wet, 0.5 is neutral.",
                LiveControl::Nutrients => "Site nutrients: 0 is poor, 1 is rich, 0.5 is neutral.",
                LiveControl::Temperature => "Air temperature in degrees Celsius; 15 °C is neutral.",
                LiveControl::SlopeLimit => {
                    "Slope where growth stops, in degrees; gentler slopes slow growth sooner."
                }
            };
            slider.on_hover_text(hint);
        });
    }
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(format!(
            "Live preview moves: {} · settled rebuilds: {}",
            state.live_preview_frames, state.settled_rebuilds
        ))
        .font(theme::micro())
        .color(theme.palette.text_muted),
    );
    if let Some(scene) = &state.forest_scene {
        let layers = scene.ecosystem_layer_counts();
        ui.label(
            egui::RichText::new(format!(
                "Layers: canopy {} · understory {} · shrub {} · ground {}",
                layers[0], layers[1], layers[2], layers[3]
            ))
            .font(theme::micro())
            .color(theme.palette.text_muted),
        );
    }
}

fn growth_window(ui: &mut egui::Ui, state: &mut AppState) {
    let theme = state.theme;
    if state.growth_thumb_texture_revision != state.growth_thumb_revision {
        let mut textures = Vec::new();
        for (index, (_, image)) in state.growth_thumbs.iter().enumerate() {
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [image.width() as usize, image.height() as usize],
                image.as_raw(),
            );
            textures.push(Some(ui.ctx().load_texture(
                format!("grove_growth_preview_{index}"),
                color,
                egui::TextureOptions::LINEAR,
            )));
        }
        state.growth_thumb_textures = textures;
        state.growth_thumb_texture_revision = state.growth_thumb_revision;
    }
    if !state.age_thumbs.is_empty() && state.age_thumb_texture_revision != state.age_thumb_revision
    {
        let mut textures = Vec::new();
        for (index, (_, image)) in state.age_thumbs.iter().enumerate() {
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [image.width() as usize, image.height() as usize],
                image.as_raw(),
            );
            textures.push(Some(ui.ctx().load_texture(
                format!("grove_age_preview_{index}"),
                color,
                egui::TextureOptions::LINEAR,
            )));
        }
        state.age_thumb_textures = textures;
        state.age_thumb_texture_revision = state.age_thumb_revision;
    }
    if let Some(error) = &state.growth_window_error {
        ui.label(
            egui::RichText::new(error)
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
    }
    ui.label(
        egui::RichText::new(
            "Stage, blend and age changes rebuild the plant from the generator where the stage or blend changes. When a growth value or site speed changes but the resolved stage and blend stay the same, the readouts update without a rebuild. In Forest mode, only trees whose stage or blend changes are rebuilt.",
        )
        .font(theme::caption())
        .color(theme.palette.text_secondary),
    );
    if state.growth_thumbs.is_empty() && state.age_thumbs.is_empty() {
        // The browser has no preview renderer: the Age row in the Generation
        // panel still sets the age, and the viewport shows the result.
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let (stage, _) = state.effective_stage();
            let (from, to) = state.age_stage_range();
            ui.label(
                egui::RichText::new(format!(
                    "Age {:.0} of {:.0} yr · {} · ages {:.0}–{:.0} yr",
                    state.age(),
                    state.age_max(),
                    stage.label(),
                    from,
                    to,
                ))
                .font(theme::caption())
                .color(theme.palette.text_secondary),
            );
        });
        return;
    }
    if !state.growth_thumbs.is_empty() {
        ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (index, stage) in GrowthStage::ALL.iter().enumerate() {
            let stage = *stage;
            ui.vertical(|ui| {
                ui.set_width(176.0);
                let (rect, response) = ui.allocate_exact_size(vec2(176.0, 212.0), Sense::click());
                if let Some(Some(texture)) = state.growth_thumb_textures.get(index) {
                    ui.painter().image(
                        texture.id(),
                        rect,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        theme::IMAGE_TINT,
                    );
                } else {
                    ui.painter().rect_filled(
                        rect,
                        egui::CornerRadius::same(4),
                        theme.palette.bg_raised,
                    );
                }
                let selected = state.stage == stage;
                if selected {
                    ui.painter().rect_stroke(
                        rect,
                        egui::CornerRadius::same(4),
                        Stroke::new(2.0, theme.palette.accent_default),
                        StrokeKind::Inside,
                    );
                }
                let look = stage.look();
                let response = response.on_hover_text(format!(
                    "{}: trunk height {:.0}%, girth {:.0}%, branches {:.0}% and length {:.0}%, leaf size {:.0}% and density {:.0}%, crown spread {:.0}%, root flare {:.0}%. Click to select this stage.",
                    stage.label(),
                    look.trunk_height_scale * 100.0,
                    look.trunk_girth_scale * 100.0,
                    look.branch_count_scale * 100.0,
                    look.branch_length_scale * 100.0,
                    look.leaf_size_scale * 100.0,
                    look.leaf_density_factor * 100.0,
                    look.crown_spread_scale * 100.0,
                    look.root_flare_scale * 100.0,
                ));
                if response.clicked() && !selected {
                    state.set_stage(stage);
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    ui.label(
                        egui::RichText::new(stage.label())
                            .font(theme::title())
                            .strong()
                            .color(if selected {
                                theme.palette.accent_default
                            } else {
                                theme.palette.text_primary
                            }),
                    );
                });
                ui.label(
                    egui::RichText::new(format!(
                        "H {:.0}% · G {:.0}% · Br {:.0}% · Lf {:.0}%",
                        look.trunk_height_scale * 100.0,
                        look.trunk_girth_scale * 100.0,
                        look.branch_count_scale * 100.0,
                        look.leaf_density_factor * 100.0,
                    ))
                    .font(theme::micro())
                    .color(theme.palette.text_secondary),
                );
            });
        }
    });
        ui.add_space(10.0);
    }
    // The age strip: the same species along the age curve from 0 to the
    // lifespan. Click a preview to set that age.
    ui.horizontal(|ui| {
        let (stage, _) = state.effective_stage();
        let (from, to) = state.age_stage_range();
        ui.label(
            egui::RichText::new("Age")
                .font(theme::title())
                .strong()
                .color(theme.palette.text_primary),
        );
        ui.label(
            egui::RichText::new(format!(
                "{:.0} of {:.0} yr · {} · ages {:.0}–{:.0} yr",
                state.age(),
                state.age_max(),
                stage.label(),
                from,
                to,
            ))
            .font(theme::caption())
            .color(theme.palette.text_secondary),
        );
    });
    ui.add_space(4.0);
    if state.age_thumbs.is_empty() {
        ui.label(
            egui::RichText::new("Age previews are drawn with the real GPU renderer on desktop.")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
    } else {
        let current = state.age();
        let lifespan = state.age_max().max(1.0);
        let ages: Vec<f32> = state.age_thumbs.iter().map(|(age, _)| *age).collect();
        let step = lifespan / (ages.len().max(2) - 1) as f32;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (index, age) in ages.into_iter().enumerate() {
                ui.vertical(|ui| {
                    ui.set_width(140.0);
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(140.0, 156.0), Sense::click());
                    if let Some(Some(texture)) = state.age_thumb_textures.get(index) {
                        ui.painter().image(
                            texture.id(),
                            rect,
                            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                            theme::IMAGE_TINT,
                        );
                    } else {
                        ui.painter().rect_filled(
                            rect,
                            egui::CornerRadius::same(4),
                            theme.palette.bg_raised,
                        );
                    }
                    let selected = (current - age).abs() <= step * 0.5;
                    if selected {
                        ui.painter().rect_stroke(
                            rect,
                            egui::CornerRadius::same(4),
                            Stroke::new(2.0, theme.palette.accent_default),
                            StrokeKind::Inside,
                        );
                    }
                    let (stage, blend) =
                        crate::tree::growth::age_to_stage(age, lifespan, state.growth_rate);
                    let look = stage.look_at(blend);
                    let response = response.on_hover_text(format!(
                        "{:.0} yr · {}: trunk height {:.0}%, girth {:.0}%, branches {:.0}% and length {:.0}%, leaf size {:.0}% and density {:.0}%, crown spread {:.0}%, root flare {:.0}%. Click to set this age.",
                        age,
                        stage.label(),
                        look.trunk_height_scale * 100.0,
                        look.trunk_girth_scale * 100.0,
                        look.branch_count_scale * 100.0,
                        look.branch_length_scale * 100.0,
                        look.leaf_size_scale * 100.0,
                        look.leaf_density_factor * 100.0,
                        look.crown_spread_scale * 100.0,
                        look.root_flare_scale * 100.0,
                    ));
                    if response.clicked() {
                        state.set_age(age);
                    }
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new(format!("{:.0} yr", age))
                            .font(theme::title())
                            .strong()
                            .color(if selected {
                                theme.palette.accent_default
                            } else {
                                theme.palette.text_primary
                            }),
                    );
                    ui.label(
                        egui::RichText::new(stage.label())
                            .font(theme::micro())
                            .color(theme.palette.text_secondary),
                    );
                });
            }
        });
    }
}

/// The Forest atlas window: the bark and leaf atlas images, their sizes and
/// the files the bake wrote.
/// The Season window: the same tree in all four seasons side by side. Every
/// picture comes from the real viewport pipeline at the base tree and base
/// materials, so leaf colour, leaf density, bark tint and snow are the same
/// values the viewport and the exports use.
/// Height of one node box at zoom 1: header plus the taller socket column.
fn shader_node_height(node: &crate::tree::shader::ShaderNode) -> f32 {
    let rows = node
        .kind
        .inputs()
        .len()
        .max(node.kind.outputs().len())
        .max(1);
    32.0 + rows as f32 * 18.0 + 6.0
}

fn shader_socket_colour(theme: &Theme, kind: crate::tree::shader::SocketKind) -> Color32 {
    use crate::tree::shader::SocketKind;
    match kind {
        SocketKind::Colour => theme.palette.accent_default,
        SocketKind::Float => theme.palette.status_info_text,
        SocketKind::Normal => theme.palette.status_warning_text,
    }
}

/// One point on the wire curve from `a` to `b`, with horizontal handles.
fn shader_wire_points(a: Pos2, b: Pos2) -> Vec<Pos2> {
    let bend = ((b.x - a.x).abs() * 0.5).max(36.0);
    let c1 = pos2(a.x + bend, a.y);
    let c2 = pos2(b.x - bend, b.y);
    let mut points = Vec::with_capacity(17);
    for step in 0..=16 {
        let t = step as f32 / 16.0;
        let u = 1.0 - t;
        points.push(pos2(
            u * u * u * a.x + 3.0 * u * u * t * c1.x + 3.0 * u * t * t * c2.x + t * t * t * b.x,
            u * u * u * a.y + 3.0 * u * u * t * c1.y + 3.0 * u * t * t * c2.y + t * t * t * b.y,
        ));
    }
    points
}

fn shader_distance_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let length_sq = ab.length_sq();
    if length_sq < 1e-6 {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / length_sq).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

/// One row in the node inspector: a label and a 0..1 drag value.
fn shader_param_row(
    ui: &mut egui::Ui,
    theme: &Theme,
    label: &str,
    value: &mut f32,
    min: f32,
    max: f32,
) -> bool {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(label)
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        ui.add(
            crate::ui::kit::Number::new(value)
                .range(min..=max)
                .speed(0.01)
                .fixed_decimals(2),
        )
        .changed()
    })
    .inner
}

/// The parameter editor of the selected node. Returns true when a value changed.
fn shader_node_inspector(
    ui: &mut egui::Ui,
    theme: &Theme,
    kind: &mut crate::tree::shader::ShaderNodeKind,
) -> bool {
    use crate::tree::shader::{GradientKind, MixMode, NoiseKind, ShaderNodeKind};
    let mut changed = false;
    match kind {
        ShaderNodeKind::Colour { color, alpha } => {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Colour")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                changed |= crate::ui::kit::color_field(ui, color, "Colour", true, 52.0).changed();
            });
            changed |= shader_param_row(ui, theme, "Alpha", alpha, 0.0, 1.0);
        }
        ShaderNodeKind::Texture { path, tiling, tint } => {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Image")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                changed |= crate::ui::kit::text_field_with(
                    ui,
                    path,
                    crate::ui::kit::TextInputOptions::new(170.0).label("Image path"),
                )
                .on_hover_text("Image path, such as assets/textures/leaf.png.")
                .changed();
            });
            changed |= shader_param_row(ui, theme, "Tiling", tiling, 0.05, 64.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Tint")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                changed |= crate::ui::kit::color_field(ui, tint, "Colour", true, 52.0).changed();
            });
        }
        ShaderNodeKind::Noise {
            kind,
            scale,
            detail,
            seed,
        } => {
            let mut pick = *kind;
            let options: Vec<(NoiseKind, &str)> =
                NoiseKind::ALL.iter().map(|o| (*o, o.label())).collect();
            if crate::ui::kit::select(ui, &mut pick, &options, 140.0, true, "Noise kind").changed()
            {
                *kind = pick;
                changed = true;
            }
            changed |= shader_param_row(ui, theme, "Scale", scale, 0.05, 64.0);
            changed |= shader_param_row(ui, theme, "Detail", detail, 1.0, 8.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Seed")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                changed |= ui
                    .add(
                        crate::ui::kit::Number::new(seed)
                            .range(0..=999_999)
                            .speed(1.0),
                    )
                    .changed();
            });
        }
        ShaderNodeKind::Gradient {
            kind,
            start,
            end,
            position,
            amount,
        } => {
            let mut pick = *kind;
            let options: Vec<(GradientKind, &str)> =
                GradientKind::ALL.iter().map(|o| (*o, o.label())).collect();
            if crate::ui::kit::select(ui, &mut pick, &options, 140.0, true, "Gradient kind")
                .changed()
            {
                *kind = pick;
                changed = true;
            }
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Start")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                changed |= crate::ui::kit::color_field(ui, start, "Colour", true, 52.0).changed();
                ui.label(
                    egui::RichText::new("End")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                changed |= crate::ui::kit::color_field(ui, end, "Colour", true, 52.0).changed();
            });
            changed |= shader_param_row(ui, theme, "Position", position, 0.0, 1.0);
            changed |= shader_param_row(ui, theme, "Amount", amount, 0.0, 1.0);
        }
        ShaderNodeKind::Mix { mode, factor } => {
            let mut pick = *mode;
            let options: Vec<(MixMode, &str)> =
                MixMode::ALL.iter().map(|o| (*o, o.label())).collect();
            if crate::ui::kit::select(ui, &mut pick, &options, 140.0, true, "Mix mode").changed() {
                *mode = pick;
                changed = true;
            }
            changed |= shader_param_row(ui, theme, "Factor", factor, 0.0, 1.0);
        }
        ShaderNodeKind::Fresnel {
            power,
            bias,
            strength,
        } => {
            changed |= shader_param_row(ui, theme, "Power", power, 0.1, 8.0);
            changed |= shader_param_row(ui, theme, "Bias", bias, 0.0, 1.0);
            changed |= shader_param_row(ui, theme, "Strength", strength, 0.0, 1.0);
        }
        ShaderNodeKind::Translucency { strength, warmth } => {
            changed |= shader_param_row(ui, theme, "Strength", strength, 0.0, 1.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Warmth")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                changed |= crate::ui::kit::color_field(ui, warmth, "Colour", true, 52.0).changed();
            });
        }
        ShaderNodeKind::Normal {
            map,
            strength,
            bump,
            scale,
        } => {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Map")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                changed |= crate::ui::kit::text_field_with(
                    ui,
                    map,
                    crate::ui::kit::TextInputOptions::new(170.0).label("Normal map path"),
                )
                .changed();
            });
            changed |= shader_param_row(ui, theme, "Strength", strength, 0.0, 1.0);
            changed |= shader_param_row(ui, theme, "Bump", bump, 0.0, 1.0);
            changed |= shader_param_row(ui, theme, "Scale", scale, 0.05, 32.0);
        }
        ShaderNodeKind::Roughness {
            value,
            variation,
            scale,
        } => {
            changed |= shader_param_row(ui, theme, "Value", value, 0.02, 1.0);
            changed |= shader_param_row(ui, theme, "Variation", variation, 0.0, 1.0);
            changed |= shader_param_row(ui, theme, "Scale", scale, 0.05, 32.0);
        }
        ShaderNodeKind::Snow {
            color,
            amount,
            threshold,
        } => {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Colour")
                        .font(theme::caption())
                        .color(theme.palette.text_secondary),
                );
                changed |= crate::ui::kit::color_field(ui, color, "Colour", true, 52.0).changed();
            });
            changed |= shader_param_row(ui, theme, "Amount", amount, 0.0, 1.0);
            changed |= shader_param_row(ui, theme, "Threshold", threshold, 0.0, 1.0);
        }
        ShaderNodeKind::Mapping {
            scale,
            offset,
            rotation,
        } => {
            changed |= shader_param_row(ui, theme, "Scale X", &mut scale[0], 0.05, 32.0);
            changed |= shader_param_row(ui, theme, "Scale Y", &mut scale[1], 0.05, 32.0);
            changed |= shader_param_row(ui, theme, "Offset X", &mut offset[0], -4.0, 4.0);
            changed |= shader_param_row(ui, theme, "Offset Y", &mut offset[1], -4.0, 4.0);
            changed |= shader_param_row(ui, theme, "Rotation", rotation, -180.0, 180.0);
        }
        ShaderNodeKind::Curvature { radius, strength } => {
            changed |= shader_param_row(ui, theme, "Radius", radius, 0.25, 16.0);
            changed |= shader_param_row(ui, theme, "Strength", strength, 0.0, 2.0);
        }
        ShaderNodeKind::AmbientOcclusion { strength } => {
            changed |= shader_param_row(ui, theme, "Strength", strength, 0.0, 1.0);
        }
        ShaderNodeKind::ObjectRandom { offset } => {
            changed |= shader_param_row(ui, theme, "Offset", offset, 0.0, 1.0);
        }
        ShaderNodeKind::HeightGradient { min_m, max_m } => {
            changed |= shader_param_row(ui, theme, "Min m", min_m, -100.0, 100.0);
            changed |= shader_param_row(ui, theme, "Max m", max_m, -100.0, 100.0);
        }
        ShaderNodeKind::ColorRamp { stops } => {
            let mut remove = None;
            let stop_count = stops.len();
            for (index, stop) in stops.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("Stop {}", index + 1))
                            .font(theme::caption())
                            .color(theme.palette.text_secondary),
                    );
                    changed |= ui
                        .add(
                            crate::ui::kit::Number::new(&mut stop.position)
                                .range(0.0..=1.0)
                                .speed(0.01)
                                .fixed_decimals(2),
                        )
                        .changed();
                    changed |=
                        crate::ui::kit::color_field(ui, &mut stop.color, "Colour", true, 44.0)
                            .changed();
                    if stop_count > 2 && ui.small_button("x").on_hover_text("Remove stop").clicked()
                    {
                        remove = Some(index);
                    }
                });
            }
            if let Some(index) = remove {
                stops.remove(index);
                changed = true;
            }
            let can_add = stops.len() < 8;
            let mut add = false;
            if can_add || stops.is_empty() {
                if ui.small_button("Add stop").clicked() {
                    if stops.len() < 8 {
                        add = true;
                    }
                }
            }
            if add {
                let position = stops
                    .last()
                    .map(|stop| (stop.position + 0.5).min(1.0))
                    .unwrap_or(1.0);
                stops.push(crate::tree::shader::RampStop {
                    position,
                    color: [0.8, 0.8, 0.8],
                });
                changed = true;
            }
            let _ = can_add;
        }
        ShaderNodeKind::Add { a, b } => {
            changed |= shader_param_row(ui, theme, "A", a, 0.0, 4.0);
            changed |= shader_param_row(ui, theme, "B", b, 0.0, 4.0);
        }
        ShaderNodeKind::Multiply { a, b } => {
            changed |= shader_param_row(ui, theme, "A", a, 0.0, 4.0);
            changed |= shader_param_row(ui, theme, "B", b, 0.0, 4.0);
        }
        ShaderNodeKind::Power { base, exponent } => {
            changed |= shader_param_row(ui, theme, "Base", base, 0.0, 4.0);
            changed |= shader_param_row(ui, theme, "Exponent", exponent, 0.0, 8.0);
        }
        ShaderNodeKind::Clamp { min, max } => {
            changed |= shader_param_row(ui, theme, "Min", min, -4.0, 4.0);
            changed |= shader_param_row(ui, theme, "Max", max, -4.0, 4.0);
        }
        ShaderNodeKind::SeparateColor => {
            ui.label(
                egui::RichText::new("Splits one colour into R, G and B value outputs.")
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
        }
        ShaderNodeKind::CombineColor => {
            ui.label(
                egui::RichText::new("Joins R, G and B value inputs into one colour.")
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
        }
        ShaderNodeKind::Bump { strength, distance } => {
            changed |= shader_param_row(ui, theme, "Strength", strength, 0.0, 2.0);
            changed |= shader_param_row(ui, theme, "Distance", distance, 0.0, 32.0);
        }
        ShaderNodeKind::Output => {
            ui.label(
                egui::RichText::new("The four inputs are the material channels: base colour, normal, roughness and translucency. Wire a node into an input to drive it.")
                    .font(theme::caption())
                    .color(theme.palette.text_secondary),
            );
        }
    }
    changed
}

/// The node shader editor: a palette on the left, the node canvas with real
/// sockets and wires, the selected node's values and the glTF export report.
/// Every edit is written straight into the scene materials, so the viewport
/// preview updates on the same frame.
fn shader_window(ui: &mut egui::Ui, state: &mut AppState) {
    use crate::tree::shader::{ShaderGraph, ShaderNodeKind, ShaderTarget};
    let theme = state.theme;
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Target")
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        for option in ShaderTarget::ALL {
            crate::ui::kit::selectable_value(ui, &mut state.shader_target, option, option.label());
        }
    });
    let target = state.shader_target;
    let has_graph = state.materials.shaders.get(target).is_some();
    ui.horizontal(|ui| {
        if ui.button("New graph").clicked() {
            state
                .materials
                .shaders
                .set(target, ShaderGraph::from_values(target, None, None, None));
            state.shader_selected = None;
            state.shader_selected_link = None;
            state.shader_wire_from = None;
            state.shader_status = format!("Created a {} graph.", target.label());
        }
        if ui.button("Use preset").clicked() {
            state
                .materials
                .shaders
                .set(target, ShaderGraph::preset(target));
            state.shader_selected = None;
            state.shader_selected_link = None;
            state.shader_wire_from = None;
            state.shader_status = format!("Loaded the {} preset graph.", target.label());
        }
        if has_graph && ui.button("Remove graph").clicked() {
            state.materials.shaders.clear(target);
            state.shader_selected = None;
            state.shader_selected_link = None;
            state.shader_wire_from = None;
            state.shader_status = format!(
                "Removed the {} graph. The plain material settings are used.",
                target.label()
            );
        }
        ui.separator();
        ui.label(
            egui::RichText::new("Drag a socket to the other node to wire. Drag a node to move it. Delete removes the selected node or wire.")
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
    });
    let Some(mut graph) = state.materials.shaders.get(target).cloned() else {
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(format!(
                "No {} shader graph yet. Make a new graph or load the built-in preset; the viewport then shows it live.",
                target.label()
            ))
            .font(theme::body())
            .color(theme.palette.text_secondary),
        );
        if ui.button(format!("New {} graph", target.label())).clicked() {
            state
                .materials
                .shaders
                .set(target, ShaderGraph::from_values(target, None, None, None));
            state.shader_selected = None;
            state.shader_selected_link = None;
            state.shader_status = format!("Created a {} graph.", target.label());
        }
        return;
    };
    let mut changed = false;
    let mut status: Option<String> = None;
    const NODE_W: f32 = 188.0;
    let selection_id = ui.make_persistent_id(("shader_selection", target));
    let box_mode_id = ui.make_persistent_id(("shader_box_mode", target));
    let box_start_id = ui.make_persistent_id(("shader_box_start", target));
    let box_end_id = ui.make_persistent_id(("shader_box_end", target));
    let mut selection: Vec<u32> =
        ui.data_mut(|data| data.get_temp::<Vec<u32>>(selection_id).unwrap_or_default());
    selection.retain(|id| graph.node(*id).is_some());
    if let Some(primary) = state.shader_selected
        && graph.node(primary).is_some()
        && !selection.contains(&primary)
    {
        selection.push(primary);
    }
    if ui
        .button("Tidy layout")
        .on_hover_text("Arrange every node in columns by dependency depth.")
        .clicked()
    {
        graph.tidy_layout();
        state.shader_selected = None;
        state.shader_selected_link = None;
        selection.clear();
        status = Some("Tidied the node layout.".to_owned());
        changed = true;
    }

    ui.horizontal_top(|ui| {
        // Node palette.
        ui.vertical(|ui| {
            ui.set_width(200.0);
            ui.label(egui::RichText::new("Nodes").strong().font(theme::body()));
            egui::ScrollArea::vertical()
                .id_salt(("shader_palette", target))
                .max_height(340.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let all = ShaderNodeKind::ALL;
                    let kinds: Vec<&ShaderNodeKind> = all
                        .iter()
                        .filter(|kind| !matches!(kind, ShaderNodeKind::Output))
                        .collect();
                    for row in kinds.chunks(2) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for kind in row {
                                let label = kind.label();
                                if ui
                                    .add_sized([96.0, 23.0], egui::Button::new(label))
                                    .on_hover_text(kind.summary())
                                    .clicked()
                                {
                                    let count = graph.nodes.len() as f32;
                                    let pos = [
                                        30.0 + (count % 3.0) * 46.0,
                                        40.0 + (count % 6.0) * 34.0,
                                    ];
                                    let id = graph.add_node((*kind).clone(), pos);
                                    state.shader_selected = Some(id);
                                    state.shader_selected_link = None;
                                    selection = vec![id];
                                    status = Some(format!("Added a {label} node."));
                                    changed = true;
                                }
                            }
                        });
                    }
                });
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(format!(
                    "{} nodes, {} wires",
                    graph.nodes.len(),
                    graph.links.len()
                ))
                .font(theme::micro())
                .color(theme.palette.text_secondary),
            );
        });
        ui.separator();
        // Canvas and inspector.
        ui.vertical(|ui| {
            let canvas_width = ui.available_width().max(360.0);
            let mut box_mode = ui
                .data(|data| data.get_temp::<bool>(box_mode_id).unwrap_or(false));
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(box_mode, "Box select")
                    .on_hover_text("Drag on empty canvas to select nodes in a box. Shift+drag also box selects.")
                    .clicked()
                {
                    box_mode = !box_mode;
                }
                if ui.small_button("Zoom -").clicked() {
                    state.shader_zoom = (state.shader_zoom - 0.1).clamp(0.45, 1.8);
                }
                if ui.small_button("Zoom +").clicked() {
                    state.shader_zoom = (state.shader_zoom + 0.1).clamp(0.45, 1.8);
                }
                ui.label(
                    egui::RichText::new("Drag to pan. Shift+click or box select adds nodes; drag one to move all selected.")
                        .font(theme::micro())
                        .color(theme.palette.text_secondary),
                );
            });
            ui.data_mut(|data| data.insert_temp(box_mode_id, box_mode));
            let (rect, response) =
                ui.allocate_exact_size(vec2(canvas_width, 372.0), Sense::click_and_drag());
            let painter = ui.painter().with_clip_rect(rect);
            painter.rect_filled(rect, 6.0, theme.palette.bg_sunken);
            let zoom = state.shader_zoom.clamp(0.45, 1.8);
            let origin = rect.min + state.shader_pan;
            // A dotted grid, so the canvas reads as a work area.
            let grid_colour = theme::with_alpha(theme.palette.text_muted, 46);
            let mut gx = rect.left() - origin.x.rem_euclid(24.0 * zoom);
            while gx < rect.right() {
                let mut gy = rect.top() - origin.y.rem_euclid(24.0 * zoom);
                while gy < rect.bottom() {
                    painter.circle_filled(pos2(gx, gy), 1.0, grid_colour);
                    gy += 24.0 * zoom;
                }
                gx += 24.0 * zoom;
            }
            let socket_pos =
                |node: &crate::tree::shader::ShaderNode, output: bool, index: usize| -> Pos2 {
                    let left = origin.x + node.pos[0] * zoom;
                    let top = origin.y + node.pos[1] * zoom;
                    let x = if output { left + NODE_W * zoom } else { left };
                    pos2(x, top + (40.0 + index as f32 * 18.0) * zoom)
                };
            // Pan and zoom on empty canvas space; Shift+drag or Box select
            // draws a selection rectangle instead of panning.
            let shift_down = ui.input(|i| i.modifiers.shift);
            let box_selecting = box_mode || shift_down;
            if response.drag_started() {
                if let Some(start) = response.interact_pointer_pos() {
                    ui.data_mut(|data| {
                        if box_selecting {
                            data.insert_temp(box_start_id, start);
                            data.insert_temp(box_end_id, start);
                        } else {
                            data.remove::<Pos2>(box_start_id);
                            data.remove::<Pos2>(box_end_id);
                        }
                    });
                }
            }
            if box_selecting && response.dragged() {
                if let Some(pointer) = response.interact_pointer_pos() {
                    ui.data_mut(|data| {
                        if data.get_temp::<Pos2>(box_start_id).is_none() {
                            data.insert_temp(box_start_id, pointer);
                        }
                        data.insert_temp(box_end_id, pointer);
                    });
                }
            }
            let box_rect_now = ui.data(|data| {
                match (
                    data.get_temp::<Pos2>(box_start_id),
                    data.get_temp::<Pos2>(box_end_id),
                ) {
                    (Some(a), Some(b)) if box_selecting => Some(Rect::from_two_pos(a, b)),
                    _ => None,
                }
            });
            if let Some(box_rect) = box_rect_now {
                painter.rect_filled(
                    box_rect,
                    0.0,
                    theme::with_alpha(theme.palette.accent_default, 28),
                );
                painter.rect_stroke(
                    box_rect,
                    0.0,
                    Stroke::new(1.5, theme.palette.accent_text),
                    StrokeKind::Inside,
                );
            }
            if response.drag_stopped() && box_selecting {
                let drawn = ui.data_mut(|data| {
                    let start = data.get_temp::<Pos2>(box_start_id);
                    let end = data.get_temp::<Pos2>(box_end_id);
                    data.remove::<Pos2>(box_start_id);
                    data.remove::<Pos2>(box_end_id);
                    match (start, end) {
                        (Some(a), Some(b)) => Some(Rect::from_two_pos(a, b)),
                        _ => None,
                    }
                });
                if let Some(box_rect) = drawn {
                    let hit: Vec<u32> = graph
                        .nodes
                        .iter()
                        .filter(|node| {
                            let left = origin.x + node.pos[0] * zoom;
                            let top = origin.y + node.pos[1] * zoom;
                            let node_rect = Rect::from_min_size(
                                pos2(left, top),
                                vec2(NODE_W * zoom, shader_node_height(node) * zoom),
                            );
                            node_rect.intersects(box_rect)
                        })
                        .map(|node| node.id)
                        .collect();
                    if !hit.is_empty() {
                        selection = hit;
                        state.shader_selected = selection.last().copied();
                        state.shader_selected_link = None;
                        status = Some(format!("Selected {} nodes.", selection.len()));
                    }
                }
            }
            if response.dragged() && !box_selecting && state.shader_wire_from.is_none() {
                state.shader_pan += response.drag_delta();
            }
            if response.hovered() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll.abs() > 0.1 {
                    state.shader_zoom = (zoom * (1.0 + scroll * 0.001)).clamp(0.45, 1.8);
                }
            }
            let pointer = ui.ctx().pointer_interact_pos();
            // Click on a wire selects it; click on empty space clears.
            if response.clicked() {
                let mut hit = None;
                if let Some(pointer) = response.interact_pointer_pos() {
                    let mut best = 7.0f32;
                    for (index, link) in graph.links.iter().enumerate() {
                        let (Some(from), Some(to)) = (graph.node(link.from), graph.node(link.to))
                        else {
                            continue;
                        };
                        let points = shader_wire_points(
                            socket_pos(from, true, link.from_socket),
                            socket_pos(to, false, link.to_socket),
                        );
                        for pair in points.windows(2) {
                            let distance = shader_distance_to_segment(pointer, pair[0], pair[1]);
                            if distance < best {
                                best = distance;
                                hit = Some(index);
                            }
                        }
                    }
                }
                state.shader_selected_link = hit;
                if hit.is_none() {
                    state.shader_selected = None;
                    selection.clear();
                }
            }
            // Wires first, under the nodes.
            for (index, link) in graph.links.iter().enumerate() {
                let (Some(from), Some(to)) = (graph.node(link.from), graph.node(link.to)) else {
                    continue;
                };
                let points = shader_wire_points(
                    socket_pos(from, true, link.from_socket),
                    socket_pos(to, false, link.to_socket),
                );
                let selected = state.shader_selected_link == Some(index);
                let stroke = Stroke::new(
                    if selected { 3.2 } else { 1.8 },
                    if selected {
                        theme.palette.accent_text
                    } else {
                        theme.palette.accent_default
                    },
                );
                for pair in points.windows(2) {
                    painter.line_segment([pair[0], pair[1]], stroke);
                }
            }
            // The nodes, each with its sockets.
            let ids: Vec<u32> = graph.nodes.iter().map(|node| node.id).collect();
            for id in ids {
                let Some(node_snapshot) = graph.node(id).cloned() else {
                    continue;
                };
                let left = origin.x + node_snapshot.pos[0] * zoom;
                let top = origin.y + node_snapshot.pos[1] * zoom;
                let node_rect = Rect::from_min_size(
                    pos2(left, top),
                    vec2(NODE_W * zoom, shader_node_height(&node_snapshot) * zoom),
                );
                let node_resp = ui.interact(
                    node_rect,
                    egui::Id::unique(("shader_node", target, id)),
                    Sense::click_and_drag(),
                );
                let selected = state.shader_selected == Some(id) || selection.contains(&id);
                painter.rect_filled(node_rect, 7.0, theme.palette.bg_raised);
                let header_rect =
                    Rect::from_min_size(node_rect.min, vec2(node_rect.width(), 26.0 * zoom));
                painter.rect_filled(
                    header_rect,
                    7.0,
                    if selected {
                        theme.palette.accent_faint
                    } else {
                        theme.palette.bg_hover
                    },
                );
                painter.rect_stroke(
                    node_rect,
                    7.0,
                    Stroke::new(
                        if selected { 2.0 } else { 1.0 },
                        if selected {
                            theme.palette.accent_default
                        } else {
                            theme.palette.border_strong
                        },
                    ),
                    StrokeKind::Inside,
                );
                painter.text(
                    pos2(node_rect.left() + 8.0 * zoom, header_rect.center().y),
                    Align2::LEFT_CENTER,
                    node_snapshot.kind.label(),
                    crate::ui::typography::snapped(
                        painter.ctx(),
                        FontId::proportional((11.5 * zoom).max(8.0)),
                    ),
                    theme.palette.text_primary,
                );
                for (index, socket) in node_snapshot.kind.inputs().iter().enumerate() {
                    let p = socket_pos(&node_snapshot, false, index);
                    let colour = shader_socket_colour(&theme, socket.kind);
                    let socket_rect = Rect::from_center_size(p, vec2(16.0, 16.0));
                    let socket_resp = ui.interact(
                        socket_rect,
                        egui::Id::unique(("shader_socket", target, id, false, index)),
                        Sense::click_and_drag(),
                    );
                    painter.circle_filled(p, 5.0, colour);
                    painter.circle_stroke(p, 5.0, Stroke::new(1.0, theme.palette.bg_sunken));
                    painter.text(
                        pos2(p.x + 9.0 * zoom, p.y),
                        Align2::LEFT_CENTER,
                        socket.name,
                        crate::ui::typography::snapped(
                            painter.ctx(),
                            FontId::proportional((10.0 * zoom).max(8.0)),
                        ),
                        theme.palette.text_secondary,
                    );
                    if socket_resp.drag_stopped()
                        && let Some((from_id, from_socket)) = state.shader_wire_from.take()
                    {
                        match graph.link(from_id, from_socket, id, index) {
                            Ok(()) => {
                                status = Some(format!(
                                    "Connected {} to {} ({}).",
                                    node_snapshot.kind.label(),
                                    socket.name,
                                    socket.kind.label()
                                ));
                                changed = true;
                            }
                            Err(error) => status = Some(error),
                        }
                    }
                }
                for (index, socket) in node_snapshot.kind.outputs().iter().enumerate() {
                    let p = socket_pos(&node_snapshot, true, index);
                    let colour = shader_socket_colour(&theme, socket.kind);
                    let socket_rect = Rect::from_center_size(p, vec2(16.0, 16.0));
                    let socket_resp = ui.interact(
                        socket_rect,
                        egui::Id::unique(("shader_socket", target, id, true, index)),
                        Sense::click_and_drag(),
                    );
                    painter.circle_filled(p, 5.0, colour);
                    painter.circle_stroke(p, 5.0, Stroke::new(1.0, theme.palette.bg_sunken));
                    painter.text(
                        pos2(p.x - 9.0 * zoom, p.y),
                        Align2::RIGHT_CENTER,
                        socket.name,
                        crate::ui::typography::snapped(
                            painter.ctx(),
                            FontId::proportional((10.0 * zoom).max(8.0)),
                        ),
                        theme.palette.text_secondary,
                    );
                    if socket_resp.drag_started() {
                        state.shader_wire_from = Some((id, index));
                        status = Some(format!(
                            "Drag to an input socket to connect {} ({}).",
                            socket.name,
                            socket.kind.label()
                        ));
                    }
                }
                if node_resp.clicked() {
                    let shift = ui.input(|i| i.modifiers.shift);
                    state.shader_selected_link = None;
                    if shift {
                        if let Some(pos) = selection.iter().position(|other| *other == id) {
                            selection.remove(pos);
                            state.shader_selected = selection.last().copied();
                        } else {
                            selection.push(id);
                            state.shader_selected = Some(id);
                        }
                    } else {
                        selection = vec![id];
                        state.shader_selected = Some(id);
                    }
                }
                if node_resp.dragged() {
                    if !selection.contains(&id) {
                        selection = vec![id];
                    }
                    let delta = node_resp.drag_delta() / zoom;
                    for moved in &selection {
                        if let Some(node) = graph.node_mut(*moved) {
                            node.pos[0] += delta.x;
                            node.pos[1] += delta.y;
                        }
                    }
                    state.shader_selected = Some(id);
                    state.shader_selected_link = None;
                    changed = true;
                }
            }
            // The wire being dragged follows the pointer.
            if let Some((from_id, from_socket)) = state.shader_wire_from
                && let (Some(from), Some(pointer)) = (graph.node(from_id), pointer)
            {
                let a = socket_pos(from, true, from_socket);
                let points = shader_wire_points(a, pointer);
                let stroke = Stroke::new(2.0, theme.palette.accent_text);
                for pair in points.windows(2) {
                    painter.line_segment([pair[0], pair[1]], stroke);
                }
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                state.shader_wire_from = None;
            }
            // Delete removes the selected wire or node. The Output stays.
            if canvas_has_pointer(ui, rect)
                && !ui.ctx().egui_wants_keyboard_input()
                && ui.input(|i| {
                    i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)
                })
            {
                if let Some(index) = state.shader_selected_link.take() {
                    if graph.unlink(index) {
                        status = Some("Removed the selected wire.".to_owned());
                        changed = true;
                    }
                } else if !selection.is_empty() || state.shader_selected.is_some() {
                    let mut targets = selection.clone();
                    if targets.is_empty()
                        && let Some(id) = state.shader_selected
                    {
                        targets.push(id);
                    }
                    let mut removed = 0usize;
                    let mut kept_output = false;
                    for id in targets {
                        let is_output = matches!(
                            graph.node(id).map(|node| &node.kind),
                            Some(ShaderNodeKind::Output)
                        );
                        if is_output {
                            kept_output = true;
                        } else if graph.remove_node(id) {
                            removed += 1;
                        }
                    }
                    if removed > 0 {
                        state.shader_selected = None;
                        selection.clear();
                        status = Some(format!("Removed {removed} selected nodes and their wires."));
                        changed = true;
                    } else if kept_output {
                        state.shader_selected = None;
                        selection.clear();
                        status =
                            Some("The Output node stays; remove its wires instead.".to_owned());
                    }
                }
            }
            ui.data_mut(|data| data.insert_temp(selection_id, selection.clone()));
            // Selected node values and the export report side by side.
            ui.add_space(6.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(236.0);
                    ui.label(
                        egui::RichText::new("Node values")
                            .strong()
                            .font(theme::body()),
                    );
                    match state.shader_selected {
                        Some(id) if graph.node(id).is_some() => {
                            let label = graph.node(id).map(|node| node.kind.label()).unwrap_or("");
                            ui.label(
                                egui::RichText::new(label)
                                    .font(theme::caption())
                                    .color(theme.palette.accent_text),
                            );
                            if let Some(node) = graph.node_mut(id) {
                                changed |= shader_node_inspector(ui, &theme, &mut node.kind);
                            }
                        }
                        _ => {
                            ui.label(
                                egui::RichText::new(
                                    "Click a node on the canvas to edit its values here.",
                                )
                                .font(theme::caption())
                                .color(theme.palette.text_secondary),
                            );
                        }
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    ui.label(
                        egui::RichText::new("glTF export report")
                            .strong()
                            .font(theme::body()),
                    );
                    let fallback = match target {
                        ShaderTarget::Bark => state.materials.tinted_bark(),
                        ShaderTarget::Leaf => state.materials.tinted_leaves(),
                        ShaderTarget::Snow => crate::tree::season::snow_color(),
                    };
                    let report = graph.export_report(fallback, state.materials.effective_snow());
                    for line in report.lines() {
                        ui.label(egui::RichText::new(line).font(theme::micro()).color(
                            if report.exportable {
                                theme.palette.text_secondary
                            } else {
                                theme.palette.status_warning_text
                            },
                        ));
                    }
                });
            });
        });
    });
    if changed {
        graph.clamped();
        state.materials.shaders.set(target, graph);
    }
    if let Some(status) = status {
        state.shader_status = status;
    } else if !state.shader_status.is_empty() {
        ui.add_space(2.0);
        ui.label(
            egui::RichText::new(state.shader_status.clone())
                .font(theme::micro())
                .color(theme.palette.text_secondary),
        );
    }
}

/// True when the pointer is inside the canvas rect.
fn canvas_has_pointer(ui: &egui::Ui, rect: Rect) -> bool {
    ui.ctx()
        .pointer_hover_pos()
        .is_some_and(|pointer| rect.contains(pointer))
}

fn season_window(ui: &mut egui::Ui, state: &mut AppState) {
    let theme = state.theme;
    if state.season_thumb_texture_revision != state.season_thumb_revision {
        let mut textures = Vec::new();
        for (index, (_, image)) in state.season_thumbs.iter().enumerate() {
            let color = egui::ColorImage::from_rgba_unmultiplied(
                [image.width() as usize, image.height() as usize],
                image.as_raw(),
            );
            textures.push(Some(ui.ctx().load_texture(
                format!("grove_season_preview_{index}"),
                color,
                egui::TextureOptions::LINEAR,
            )));
        }
        state.season_thumb_textures = textures;
        state.season_thumb_texture_revision = state.season_thumb_revision;
    }
    if let Some(error) = &state.season_window_error {
        ui.label(
            egui::RichText::new(error)
                .font(theme::caption())
                .color(theme.palette.text_secondary),
        );
        if state.season_thumbs.is_empty() {
            return;
        }
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for (index, season) in Season::ALL.iter().enumerate() {
            let season = *season;
            ui.vertical(|ui| {
                ui.set_width(216.0);
                let (rect, _) = ui.allocate_exact_size(vec2(216.0, 252.0), Sense::hover());
                if let Some(Some(texture)) = state.season_thumb_textures.get(index) {
                    ui.painter().image(
                        texture.id(),
                        rect,
                        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                        theme::IMAGE_TINT,
                    );
                } else {
                    ui.painter().rect_filled(
                        rect,
                        egui::CornerRadius::same(4),
                        theme.palette.bg_raised,
                    );
                }
                let selected = state.season == season;
                if selected {
                    ui.painter().rect_stroke(
                        rect,
                        egui::CornerRadius::same(4),
                        Stroke::new(2.0, theme.palette.accent_default),
                        StrokeKind::Inside,
                    );
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    ui.label(
                        egui::RichText::new(season.label())
                            .font(theme::title())
                            .strong()
                            .color(if selected {
                                theme.palette.accent_default
                            } else {
                                theme.palette.text_primary
                            }),
                    );
                    let look = season.look();
                    ui.label(
                        egui::RichText::new(format!(
                            "Leaves {}% · Snow {}%",
                            (look.leaf_density * 100.0).round() as i32,
                            (look.snow * 100.0).round() as i32
                        ))
                        .font(theme::micro())
                        .color(theme.palette.text_secondary),
                    );
                });
            });
        }
    });
    ui.add_space(4.0);
    let previous = state.season.previous();
    ui.label(
        egui::RichText::new(format!(
            "Same tree and base colours in all four seasons. Each view is the full season drawn by the real Grove renderer. Current: {} at {:.0}% (0 is {}, 1 is {}).",
            state.season.label(),
            state.season_amount * 100.0,
            previous.label(),
            state.season.label()
        ))
        .font(theme::micro())
        .color(theme.palette.text_secondary),
    );
}

fn atlas_window(ui: &mut egui::Ui, state: &mut AppState) {
    let theme = state.theme;
    if state.atlas_bark_texture.is_none()
        && let Some(image) = state
            .atlas_view
            .as_ref()
            .and_then(|view| view.bark.as_ref())
    {
        let colour = egui::ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        );
        state.atlas_bark_texture = Some(ui.ctx().load_texture(
            "grove_atlas_bark",
            colour,
            egui::TextureOptions::LINEAR,
        ));
    }
    if state.atlas_leaf_texture.is_none()
        && let Some(image) = state
            .atlas_view
            .as_ref()
            .and_then(|view| view.leaf.as_ref())
    {
        let colour = egui::ColorImage::from_rgba_unmultiplied(
            [image.width() as usize, image.height() as usize],
            image.as_raw(),
        );
        state.atlas_leaf_texture = Some(ui.ctx().load_texture(
            "grove_atlas_leaf",
            colour,
            egui::TextureOptions::LINEAR,
        ));
    }
    let mut close = false;
    let Some(view) = state.atlas_view.as_ref() else {
        ui.label("No forest atlas has been baked yet.");
        return;
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let bark_title = format!(
            "Bark atlas · {}×{} · {} tile{}",
            view.bark_size[0],
            view.bark_size[1],
            view.bark_tiles,
            if view.bark_tiles == 1 { "" } else { "s" }
        );
        let leaf_title = format!(
            "Leaf atlas · {}×{} · {} tile{}",
            view.leaf_size[0],
            view.leaf_size[1],
            view.leaf_tiles,
            if view.leaf_tiles == 1 { "" } else { "s" }
        );
        atlas_preview(
            ui,
            &theme,
            state.atlas_bark_texture.as_ref(),
            &bark_title,
            view.bark_size,
        );
        atlas_preview(
            ui,
            &theme,
            state.atlas_leaf_texture.as_ref(),
            &leaf_title,
            view.leaf_size,
        );
    });
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(format!(
            "{} trees · {} UVs remapped · {} px padding",
            view.trees,
            thousands(view.remapped_vertices),
            view.padding
        ))
        .font(theme::body())
        .strong()
        .color(theme.palette.text_primary),
    );
    ui.label(
        egui::RichText::new(format!(
            "Wrote {} in {}",
            view.files.join(", "),
            view.folder
        ))
        .font(theme::caption())
        .color(theme.palette.text_secondary),
    );
    ui.add_space(4.0);
    if ui.button("Close").clicked() {
        close = true;
    }
    if close {
        state.atlas_window = false;
    }
}

/// One atlas picture in a framed box, scaled to fit the window column.
fn atlas_preview(
    ui: &mut egui::Ui,
    theme: &Theme,
    texture: Option<&egui::TextureHandle>,
    title: &str,
    size: [u32; 2],
) {
    ui.vertical(|ui| {
        ui.label(
            egui::RichText::new(title)
                .font(theme::caption())
                .color(theme.palette.text_primary),
        );
        let (max_width, max_height) = (286.0, 210.0);
        let (width, height) = if size[0] > 0 && size[1] > 0 {
            let scale = (max_width / size[0] as f32).min(max_height / size[1] as f32);
            (
                (size[0] as f32 * scale).clamp(32.0, max_width),
                (size[1] as f32 * scale).clamp(32.0, max_height),
            )
        } else {
            (max_width, max_height)
        };
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        ui.painter().rect_filled(rect, 4.0, theme.palette.bg_sunken);
        if let Some(texture) = texture {
            ui.painter().image(
                texture.id(),
                rect.shrink(1.0),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                theme::IMAGE_TINT,
            );
        }
        ui.painter().rect_stroke(
            rect,
            4.0,
            Stroke::new(1.0, theme.palette.border_strong),
            StrokeKind::Inside,
        );
    });
}

fn thousands(value: usize) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tokens::{Density, Theme};

    fn tokens(density: Density) -> Theme {
        Theme::with(crate::theme::ThemeMode::Dark.to_tokens(), density, false)
    }

    #[test]
    fn icon_cells_share_one_pitch_in_both_densities() {
        for density in Density::ALL {
            let t = tokens(density);
            let tb = t.components.toolbar;
            let scale = t.density_scale();
            let _ = tb;
            for label_w in [24.0f32, 52.0, 78.0] {
                assert_eq!(
                    icon_cell_width(&t, label_w),
                    crate::ui::tokens::space::S2 * 3.0 + scale.icon + label_w
                );
            }
            let grid = ToolbarGrid {
                widths: vec![vec![40.0, 52.0, 64.0], vec![48.0, 48.0]],
                gap: tb.gap,
                caption_h: tb.row,
                item_h: scale.control_h,
                pad: tb.pad,
            };
            assert_eq!(grid.block_width(0), 40.0 + 52.0 + 64.0 + 2.0 * tb.gap);
            assert_eq!(grid.block_width(1), 48.0 + 48.0 + tb.gap);
            assert_eq!(grid.row_pitch(), tb.gap + tb.row + scale.control_h);
            assert_eq!(grid.bar_height(2), 2.0 * grid.row_pitch() + tb.gap);
            // The toggle cell draws the same pitch: pad_x + icon + gap + label + pad_x.
            let toggle = t.components.toggle;
            assert_eq!(toggle.pad_x, crate::ui::tokens::space::S2);
            assert_eq!(toggle.icon, scale.icon);
            assert_eq!(toggle.gap, crate::ui::tokens::space::S2);
        }
    }

    #[test]
    fn shelf_toolbar_packs_three_rows_at_1280_comfortable() {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        crate::ui::typography::install(&ctx);
        let rows_at = |density: Density, centre_w: f32| {
            let t = tokens(density);
            let tb = t.components.toolbar;
            let scale = t.density_scale();
            let grid = ToolbarGrid {
                widths: TOOL_CELLS
                    .iter()
                    .map(|cell| {
                        cell.items
                            .iter()
                            .map(|item| {
                                let w = crate::ui::typography::measure(
                                    &ctx,
                                    item.label,
                                    crate::ui::typography::TypeRole::BodyStrong,
                                );
                                icon_cell_width(&t, w)
                            })
                            .collect()
                    })
                    .collect(),
                gap: tb.gap,
                caption_h: tb.row,
                item_h: scale.control_h,
                pad: tb.pad,
            };
            let rows = toolbar_rows(&grid, tb.pad, centre_w - tb.pad);
            let heights: Vec<f32> = (0..TOOL_CELLS.len()).map(|i| grid.block_width(i)).collect();
            (rows, heights, grid.bar_height(rows))
        };
        // The centre column is 548 px at 1280 wide and 712 px at 1440 wide.
        let (rows, widths, _) = rows_at(Density::Comfortable, 548.0);
        assert!(
            rows <= 3,
            "1280 comfortable rows = {rows}, widths = {widths:?}"
        );
        let (rows, widths, _) = rows_at(Density::Dense, 548.0);
        assert!(rows <= 3, "1280 dense rows = {rows}, widths = {widths:?}");
        let (rows, widths, height) = rows_at(Density::Dense, 712.0);
        assert!(rows <= 2, "1440 dense rows = {rows}, widths = {widths:?}");
        assert_eq!(height, 2.0 * (4.0 + 20.0 + 22.0) + 4.0);
    }

    #[test]
    fn top_bar_and_theme_switch_share_one_row_height() {
        for density in Density::ALL {
            let t = tokens(density);
            let control = crate::theme::row_height(&t);
            let tab_h = crate::theme::bar_height(&t, TAB_H);
            assert!(tab_h >= control, "the top bar must hold the control row");
            assert_eq!(
                crate::theme::bar_height(&t, HEADER_H),
                HEADER_H + (control - crate::ui::tokens::DensityScale::dense().control_h)
            );
            assert_eq!(
                crate::theme::bar_height(&t, TAB_H),
                TAB_H + (control - 22.0)
            );
            assert_eq!(t.components.toolbar.row, t.density_scale().row_h);
            assert_eq!(t.components.toolbar.row, t.components.table.row_h);
        }
    }
}
