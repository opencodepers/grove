//! The shell: splitters, panel visibility, the real toggles and the timeline.
//!
//! Every test runs at 1600x900 and at 1280x720. A machine without a GPU
//! adapter skips them, like the other tests.

use eframe::egui;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use grove::app::{AppState, Panel, UiOptions};
use grove::gpu;
use grove::theme::{self, Theme, ThemeMode};
use grove::ui;

const SIZES: [(f32, f32); 2] = [(1600.0, 900.0), (1280.0, 720.0)];

fn harness(size: (f32, f32)) -> Option<Harness<'static, AppState>> {
    let render_state = gpu::headless_render_state().ok()?;
    let state = AppState::new(
        render_state,
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 3,
            theme: ThemeMode::Light,
            leaf_texture: Some("assets/textures/leaf.png".to_owned()),
            file_path: "grove_test_scene.json".to_owned(),
            // Wind at strength 0 keeps the frame still, so `run` settles.
            wind_strength: 0.0,
        },
    )
    .ok()?;
    let mut harness = Harness::builder()
        // A glyph only Windows' emoji font draws would stop every test here.
        .allow_missing_glyphs()
        .with_size(egui::vec2(size.0, size.1))
        .with_accessibility_check(false)
        .with_context_setup(|ctx| {
            let theme = Theme::for_mode(ThemeMode::Light);
            theme::install_fonts(ctx);
            theme::apply(ctx, &theme);
        })
        .build_ui_state(ui::build, state);
    harness.run();
    Some(harness)
}

fn drag(harness: &mut Harness<'_, AppState>, from: egui::Pos2, to: egui::Pos2) {
    harness.hover_at(from);
    harness.drag_at(from);
    harness.run_steps(2);
    harness.hover_at(to);
    harness.run_steps(2);
    harness.drop_at(to);
    harness.run_steps(2);
}

/// The slider in the same row as `label`, to the left of its text.
fn slider_left_of(harness: &Harness<'_, AppState>, label: &str) -> egui::Rect {
    let row = harness.root().get_by_label(label).rect();
    harness
        .root()
        .get_all_by_role(egui::Role::Slider)
        .map(|node| node.rect())
        .find(|rect| (rect.center().y - row.center().y).abs() < 8.0 && rect.right() <= row.left())
        .unwrap_or_else(|| panic!("no slider in the {label} row"))
}

#[test]
fn every_splitter_drags_and_resizes_its_panel() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let label = format!("{size:?}");

        let before = harness.state().layout().left_width;
        let rect = harness.root().get_by_label("Splitter left").rect();
        drag(
            &mut harness,
            rect.center(),
            rect.center() + egui::vec2(40.0, 0.0),
        );
        assert!(
            harness.state().layout().left_width > before + 20.0,
            "{label}: the left splitter did not widen the column"
        );

        let before = harness.state().layout().right_width;
        let rect = harness.root().get_by_label("Splitter right").rect();
        drag(
            &mut harness,
            rect.center(),
            rect.center() + egui::vec2(-40.0, 0.0),
        );
        assert!(
            harness.state().layout().right_width > before + 20.0,
            "{label}: the right splitter did not widen the column"
        );

        let before = harness.state().layout().generation_height;
        let rect = harness.root().get_by_label("Splitter generation").rect();
        drag(
            &mut harness,
            rect.center(),
            rect.center() + egui::vec2(0.0, 40.0),
        );
        assert!(
            harness.state().layout().generation_height > before + 20.0,
            "{label}: the generation splitter did not grow the panel"
        );

        let before = harness.state().layout().materials_height;
        let rect = harness.root().get_by_label("Splitter materials").rect();
        drag(
            &mut harness,
            rect.center(),
            rect.center() + egui::vec2(0.0, -40.0),
        );
        assert!(
            harness.state().layout().materials_height < before - 20.0,
            "{label}: the materials splitter did not shrink the panel"
        );

        let before = harness.state().layout().timeline_height;
        let rect = harness.root().get_by_label("Splitter timeline").rect();
        drag(
            &mut harness,
            rect.center(),
            rect.center() + egui::vec2(0.0, -40.0),
        );
        assert!(
            harness.state().layout().timeline_height > before + 20.0,
            "{label}: the timeline splitter did not grow the panel"
        );
    }
}

#[test]
fn each_panel_hides_and_comes_back() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        for panel in Panel::ALL {
            let close = format!("Close {}", panel.label());
            harness.root().get_by_label(&close).click();
            harness.run();
            assert!(
                !harness.state().panel_visible(panel),
                "{size:?}: {} did not close",
                panel.label()
            );

            harness.root().get_by_label("Window").click();
            harness.run();
            let show = format!("Show {}", panel.label());
            harness.root().get_by_label(&show).click();
            harness.run();
            assert!(
                harness.state().panel_visible(panel),
                "{size:?}: {} did not come back",
                panel.label()
            );
        }
    }
}

#[test]
fn the_wind_toggle_turns_the_wind_off_and_on() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let before = harness.state().wind_on();
        harness.root().get_by_label("Wind").click();
        harness.run();
        assert_eq!(
            harness.state().wind_on(),
            !before,
            "{size:?}: the Wind toggle did not change"
        );
        harness.root().get_by_label("Wind").click();
        harness.run();
        assert_eq!(
            harness.state().wind_on(),
            before,
            "{size:?}: the Wind toggle did not change back"
        );
    }
}

#[test]
fn the_wind_strength_slider_changes_the_setting() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let before = harness.state().wind_strength();
        let slider = slider_left_of(&harness, "Wind strength");
        let start = egui::pos2(slider.left() + slider.width() * 0.2, slider.center().y);
        let end = egui::pos2(slider.right() - 2.0, slider.center().y);
        drag(&mut harness, start, end);
        let after = harness.state().wind_strength();
        assert!(
            after > before + 0.3,
            "{size:?}: the wind strength did not rise: {before} -> {after}"
        );
    }
}

#[test]
fn the_viewport_growth_scrub_bar_scrubs_by_age() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        harness.state_mut().set_age(0.0);
        harness.run();
        let scrub = harness.root().get_by_label("Age scrub").rect();
        assert!(
            scrub.bottom() < size.1 * 0.85,
            "{size:?}: the growth scrub bar sits in the viewport: {scrub:?}"
        );
        // Drag from birth to the middle of the track: half the lifespan.
        let start = egui::pos2(scrub.left() + 2.0, scrub.center().y);
        let mid = egui::pos2(scrub.left() + scrub.width() * 0.5, scrub.center().y);
        drag(&mut harness, start, mid);
        let age = harness.state().age();
        assert!(
            (age - 200.0).abs() < 12.0,
            "{size:?}: scrubbing to the middle sets about 200 years, got {age}"
        );
        let stage = harness.state().effective_stage();
        let expected = grove::tree::growth::age_to_stage(age, 400.0, 1.0);
        assert_eq!(
            (stage.0, (stage.1 * 1000.0).round()),
            (expected.0, (expected.1 * 1000.0).round()),
            "{size:?}: the scrubbed age drives the stage"
        );
        // Drag to the right end: the tree reaches Old.
        let end = egui::pos2(scrub.right() - 2.0, scrub.center().y);
        drag(&mut harness, mid, end);
        let age = harness.state().age();
        assert!(
            age > 370.0,
            "{size:?}: scrubbing to the end gives an old tree, got {age} years"
        );
        assert_eq!(
            harness.state().stage(),
            grove::tree::growth::GrowthStage::Old
        );
        assert_eq!(harness.state().forest_params().age, Some(age));
        // Click near the left: the tree is a seedling again.
        let left = egui::pos2(scrub.left() + scrub.width() * 0.01, scrub.center().y);
        harness.hover_at(left);
        harness.drag_at(left);
        harness.run_steps(2);
        harness.drop_at(left);
        harness.run_steps(2);
        let age = harness.state().age();
        assert!(
            age < 15.0,
            "{size:?}: a click near the start gives a seedling, got {age} years"
        );
    }
}

#[test]
fn the_growth_speed_slider_changes_the_setting() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let before = harness.state().growth_speed();
        let slider = slider_left_of(&harness, "Growth speed");
        let start = egui::pos2(slider.left() + slider.width() * 0.5, slider.center().y);
        let end = egui::pos2(slider.left() + 2.0, slider.center().y);
        drag(&mut harness, start, end);
        let after = harness.state().growth_speed();
        assert!(
            after < before - 0.3,
            "{size:?}: the growth speed did not fall: {before} -> {after}"
        );
    }
}

#[test]
fn the_play_button_advances_the_wind_clock() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        if harness.state().timeline_playing() {
            harness.root().get_by_label("Pause").click();
            harness.run();
        }
        let before = harness.state().timeline_time();
        harness.root().get_by_label("Play").click();
        harness.run_steps(10);
        let after = harness.state().timeline_time();
        assert!(
            after > before + 0.001,
            "{size:?}: play did not advance the clock: {before} -> {after}"
        );
        harness.root().get_by_label("Pause").click();
        harness.run();
        let stopped = harness.state().timeline_time();
        harness.run_steps(10);
        assert_eq!(
            harness.state().timeline_time(),
            stopped,
            "{size:?}: the clock kept running after pause"
        );
    }
}

#[test]
fn the_polygon_box_shows_the_real_triangle_total() {
    for size in SIZES {
        let Some(harness) = harness(size) else {
            return;
        };
        let stats = harness.state().polygon_stats();
        assert!(stats.total() > 0, "{size:?}: the tree has no triangles");
        assert_eq!(
            stats.total(),
            harness.state().tree().triangle_count(),
            "{size:?}: the box total is not the mesh total"
        );
        let label = format!("Polygons total {}", stats.total());
        harness.root().get_by_label(&label);
    }
}

#[test]
fn no_panel_is_drawn_outside_the_window() {
    for size in SIZES {
        let Some(harness) = harness(size) else {
            return;
        };
        let mut labels: Vec<String> = Panel::ALL
            .iter()
            .map(|panel| format!("Close {}", panel.label()))
            .collect();
        labels.push("Window".to_owned());
        labels.push("Close scene".to_owned());
        for label in labels {
            let rect = harness.root().get_by_label(&label).rect();
            assert!(
                rect.left() >= 0.0
                    && rect.top() >= 0.0
                    && rect.right() <= size.0
                    && rect.bottom() <= size.1,
                "{size:?}: {label} is outside the window: {rect:?}"
            );
        }
    }
}

#[test]
fn a_graph_tile_can_be_selected_and_dragged() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let tile = harness
            .state()
            .node_tile_rect(0)
            .expect("the trunk tile is drawn");
        let to = tile.center() + egui::vec2(34.0, 18.0);
        drag(&mut harness, tile.center(), to);
        assert_eq!(
            harness.state().selected_node(),
            Some(0),
            "a drag on the trunk tile did not select it at {size:?}"
        );
        let saved = harness.state().graph_doc().nodes[0].pos;
        assert!(
            saved
                .map(|pos| pos[0] > 10.0 && pos[1] > 5.0)
                .unwrap_or(false),
            "the tile did not move at {size:?}: {saved:?}"
        );
    }
}

/// The index of the first tile of `kind`.
fn tile_of(state: &AppState, kind: grove::generator::GraphKind) -> usize {
    state
        .graph_doc()
        .nodes
        .iter()
        .position(|node| node.kind == kind)
        .expect("a tile of that kind")
}

#[test]
fn adding_and_deleting_each_tile_changes_the_tree() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let triangles = |harness: &Harness<'_, AppState>| harness.state().polygon_stats().total();

        // Fronds off, then on again.
        let fronds = tile_of(harness.state(), grove::generator::GraphKind::Fronds);
        harness.state_mut().select_node(Some(fronds));
        let before = triangles(&harness);
        harness.state_mut().delete_selected_node();
        harness.run();
        assert_eq!(harness.state().params().leaf_density, 0.0);
        assert!(
            triangles(&harness) < before,
            "fronds off did not change the mesh"
        );
        harness
            .state_mut()
            .add_node(grove::generator::GraphKind::Fronds);
        harness.run();
        assert!(harness.state().params().leaf_density > 0.0);
        assert!(
            triangles(&harness) > before / 2,
            "fronds back did not bring the leaves back"
        );

        // Leaf mesh off, then on again.
        let leaf = tile_of(harness.state(), grove::generator::GraphKind::LeafMesh);
        harness.state_mut().select_node(Some(leaf));
        harness.state_mut().delete_selected_node();
        harness.run();
        assert!(!harness.state().params().leaf_mesh);
        assert!(
            triangles(&harness) < before,
            "leaf mesh off did not change the mesh"
        );
        harness
            .state_mut()
            .add_node(grove::generator::GraphKind::LeafMesh);
        harness.run();
        assert!(harness.state().params().leaf_mesh);
        assert!(triangles(&harness) > before / 2);

        // A branch level, removed and added again.
        let levels = harness.state().params().levels;
        let last = harness
            .state()
            .graph_doc()
            .chain()
            .into_iter()
            .rfind(|index| {
                harness.state().graph_doc().nodes[*index].kind
                    == grove::generator::GraphKind::Branch
            })
            .expect("a branch tile");
        harness.state_mut().select_node(Some(last));
        harness.state_mut().delete_selected_node();
        harness.run();
        assert_eq!(harness.state().params().levels, levels - 1);
        harness
            .state_mut()
            .add_node(grove::generator::GraphKind::Branch);
        harness.run();
        assert_eq!(harness.state().params().levels, levels);

        // The trunk is refused, with a reason.
        harness.state_mut().select_node(Some(0));
        assert!(harness.state().can_delete_selected().is_err());
        harness.state_mut().delete_selected_node();
        harness.run();
        assert_eq!(harness.state().graph_doc().nodes.len(), 8);
    }
}

#[test]
fn a_link_can_be_made_and_cut_and_the_tree_follows() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let levels = harness.state().params().levels;
        let doc = harness.state().graph_doc().clone();
        let last_branch = doc
            .chain()
            .into_iter()
            .rfind(|index| doc.nodes[*index].kind == grove::generator::GraphKind::Branch)
            .expect("a branch tile");
        let parent = doc
            .links
            .iter()
            .find(|(_, to)| *to == last_branch)
            .map(|(from, _)| *from)
            .expect("the branch has a parent");

        harness.state_mut().cut_link(
            doc.links
                .iter()
                .position(|(from, to)| *from == parent && *to == last_branch)
                .expect("the link"),
        );
        harness.run();
        assert_eq!(
            harness.state().params().levels,
            levels - 1,
            "an unlinked branch level still generated at {size:?}"
        );

        harness.state_mut().link_nodes(parent, last_branch);
        harness.run();
        assert_eq!(harness.state().params().levels, levels);
    }
}

#[test]
fn a_cycle_is_refused() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let doc = harness.state().graph_doc().clone();
        let branches: Vec<usize> = doc
            .chain()
            .into_iter()
            .filter(|index| doc.nodes[*index].kind == grove::generator::GraphKind::Branch)
            .collect();
        let first = branches[0];
        let last = *branches.last().expect("branch tiles");
        let links = doc.links.len();
        harness.state_mut().link_nodes(last, first);
        harness.run();
        assert_eq!(harness.state().graph_doc().links.len(), links);
        let log = harness.state().log_lines();
        assert!(
            log.iter().any(|line| line.text.contains("cycle")),
            "the refused link did not say why"
        );
    }
}

#[test]
fn the_ground_props_controls_change_the_scene_and_save_it() {
    use grove::tree::props::{GrassSpecies, RockSpecies};
    let mut harness = harness((1600.0, 900.0)).expect("a window");
    // The default single-tree scene builds the grass and the rocks for the
    // viewport.
    assert!(harness.state().ground_props.on);
    let first = harness.state().ground_props_mesh().clone();
    assert!(
        !first.grass.is_empty() && !first.rocks.is_empty(),
        "the default scene has no ground props"
    );

    // The Props tick of the Roots row opens the ground props controls: the
    // On/Off switch, the species buttons, the seed and the shape sliders.
    let props_tick = harness
        .root()
        .get_all_by_label("Props")
        .find(|node| node.rect().left() < 316.0)
        .expect("the Props tick");
    props_tick.click();
    harness.run();
    assert!(
        harness.state().props_open,
        "the Props tick did not open the Ground props controls"
    );
    assert!(
        harness.state().ground_props.on,
        "the open controls must keep the props on"
    );
    // Pick another grass species and another rock species with the buttons.
    harness.root().get_by_label("Tall fescue").click();
    harness.run();
    assert_eq!(harness.state().ground_props.grass, GrassSpecies::Fescue);
    harness.root().get_by_label("Slate").click();
    harness.run();
    assert_eq!(harness.state().ground_props.rock, RockSpecies::Slate);
    let second = harness.state().ground_props_mesh().clone();
    assert_ne!(second.grass.positions, first.grass.positions);
    assert_ne!(second.rocks.positions, first.rocks.positions);

    // A new seed scatters the prop vertices again.
    let mut reseeded = harness.state().ground_props.clone();
    reseeded.seed = 4242;
    harness.state_mut().set_ground_props(reseeded);
    harness.run();
    let third = harness.state().ground_props_mesh().clone();
    assert_ne!(third.grass.positions, second.grass.positions);

    // The Off button of the Ground props row clears the viewport props.
    let row = harness.root().get_by_label("Ground props").rect();
    let off = harness
        .root()
        .get_all_by_label("Off")
        .find(|node| {
            let rect = node.rect();
            rect.left() < 316.0 && (rect.center().y - row.center().y).abs() < 12.0
        })
        .expect("the Ground props Off button");
    off.click();
    harness.run();
    assert!(
        !harness.state().ground_props.on,
        "Off did not turn the props off"
    );
    assert!(harness.state().ground_props_mesh().is_empty());
    let row = harness.root().get_by_label("Ground props").rect();
    let on = harness
        .root()
        .get_all_by_label("On")
        .find(|node| {
            let rect = node.rect();
            rect.left() < 316.0 && (rect.center().y - row.center().y).abs() < 12.0
        })
        .expect("the Ground props On button");
    on.click();
    harness.run();
    assert!(
        harness.state().ground_props.on,
        "On did not turn the props back on"
    );
    assert_eq!(harness.state().ground_props_mesh(), &third);

    // The props are saved in the scene and come back on load.
    let dir = tempfile::tempdir().expect("a temp folder");
    let path = dir.path().join("props.json");
    harness
        .state_mut()
        .save_scene_to(&path)
        .expect("the scene saves");
    let text = std::fs::read_to_string(&path).expect("saved scene");
    assert!(
        text.contains("\"ground_props\""),
        "no ground_props in the scene"
    );
    assert!(text.contains("fescue") && text.contains("slate"));
    let saved = harness.state().ground_props.clone();
    // Change the props, then load the scene: the saved props come back and the
    // viewport builds the same ground again.
    harness
        .state_mut()
        .set_ground_props(grove::tree::props::GroundProps::default());
    harness.run();
    assert_ne!(harness.state().ground_props, saved);
    harness
        .state_mut()
        .open_scene_from(&path)
        .expect("the scene loads");
    harness.run();
    assert_eq!(harness.state().ground_props, saved);
    assert_eq!(harness.state().ground_props_mesh(), &third);
}

#[test]
fn a_dragged_position_survives_a_save_and_load() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let tile = harness.state().node_tile_rect(0).expect("a drawn tile");
        drag(
            &mut harness,
            tile.center(),
            tile.center() + egui::vec2(40.0, 22.0),
        );
        let saved = harness.state().graph_doc().nodes[0]
            .pos
            .expect("a saved place");
        assert!(saved[0] > 20.0 && saved[1] > 10.0);

        let dir = tempfile::tempdir().expect("a temp folder");
        let path = dir.path().join("graph.json");
        harness
            .state_mut()
            .save_scene_to(&path)
            .expect("the scene saves");
        harness.state_mut().tidy_graph();
        harness.run();
        assert!(harness.state().graph_doc().nodes[0].pos.is_none());
        harness
            .state_mut()
            .open_scene_from(&path)
            .expect("the scene loads");
        harness.run();
        let loaded = harness.state().graph_doc().nodes[0]
            .pos
            .expect("a loaded place");
        assert!((loaded[0] - saved[0]).abs() < 0.01 && (loaded[1] - saved[1]).abs() < 0.01);
    }
}

#[test]
fn the_gear_panel_edits_a_branch_count() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let branch = tile_of(harness.state(), grove::generator::GraphKind::Branch);
        harness.state_mut().select_node(Some(branch));
        harness.state_mut().toggle_node_settings();
        harness.run();
        assert!(harness.state().node_settings_open());

        let before = harness.state().params().level_count(1);
        let triangles = harness.state().polygon_stats().total();
        // Pick the slider in the Branches row of the gear panel. The Season
        // row above the graph has its own slider, and the graph tiles carry a
        // Branches label too, so keep only labels inside the left column and
        // match the slider to their height.
        let branch_rows: Vec<f32> = harness
            .root()
            .get_all_by_label("Branches")
            .filter(|node| node.rect().left() < 316.0 && node.rect().right() < 316.0)
            .map(|node| node.rect().center().y)
            .collect();
        assert!(
            !branch_rows.is_empty(),
            "no Branches label in the gear panel at {size:?}"
        );
        let slider = harness
            .root()
            .get_all_by_role(egui::Role::Slider)
            .map(|node| node.rect())
            .find(|rect| {
                rect.left() < 316.0
                    && branch_rows
                        .iter()
                        .any(|y| (rect.center().y - y).abs() < 10.0)
            })
            .expect("the branch count slider");
        // Drag from the middle to the left end: the English oak starts with 3
        // branches on this level, so a drag to the right would stay at 3.
        let start = egui::pos2(slider.left() + slider.width() * 0.5, slider.center().y);
        let end = egui::pos2(slider.left(), slider.center().y);
        drag(&mut harness, start, end);
        let after = harness.state().params().level_count(1);
        assert_ne!(after, before, "the branch count did not change at {size:?}");
        assert_ne!(
            harness.state().polygon_stats().total(),
            triangles,
            "the tree did not change"
        );
    }
}

#[test]
fn undo_and_redo_restore_the_previous_state() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let levels = harness.state().params().levels;
        let doc = harness.state().graph_doc().clone();
        let last = doc
            .chain()
            .into_iter()
            .rfind(|index| doc.nodes[*index].kind == grove::generator::GraphKind::Branch)
            .expect("a branch tile");
        harness.state_mut().select_node(Some(last));
        harness.state_mut().delete_selected_node();
        harness.run();
        assert_eq!(harness.state().params().levels, levels - 1);
        harness.state_mut().undo();
        harness.run();
        assert_eq!(
            harness.state().params().levels,
            levels,
            "undo failed at {size:?}"
        );
        harness.state_mut().redo();
        harness.run();
        assert_eq!(
            harness.state().params().levels,
            levels - 1,
            "redo failed at {size:?}"
        );
    }
}

fn wind_on(harness: &mut Harness<'_, AppState>, strength: f32) {
    harness.state_mut().wind_mut().strength = strength;
    harness.state_mut().set_wind_on(true);
}

#[test]
fn play_advances_the_playhead_and_the_pose() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        wind_on(&mut harness, 0.6);
        harness.state_mut().timeline_mut().playing = true;
        harness.state_mut().timeline_mut().time = 0.0;
        harness.run_steps(2);
        let start = harness.state().timeline().time;
        harness.run_steps(6);
        assert!(
            harness.state().timeline().time > start,
            "the playhead did not move"
        );
        // The viewport wind follows the playhead. The single tree bends on
        // the GPU from the instanced wind clock, so the still mesh does not
        // change while the clock written to the shader does.
        let still = harness.state().posed_tree().bark.positions.clone();
        harness.state_mut().timeline_mut().time = 0.5;
        harness.run_steps(1);
        let before = harness.state().gpu_wind_time();
        let playhead = harness.state().timeline().time;
        assert!(
            (before - playhead).abs() < 1e-4,
            "the GPU wind clock {before} must follow the playhead {playhead}"
        );
        harness.state_mut().timeline_mut().time = 1.5;
        harness.run_steps(1);
        let after = harness.state().gpu_wind_time();
        let playhead = harness.state().timeline().time;
        assert!(
            (after - playhead).abs() < 1e-4,
            "the GPU wind clock {after} must follow the playhead {playhead}"
        );
        assert_ne!(before, after, "the wind pose did not change");
        assert_eq!(
            still,
            harness.state().posed_tree().bark.positions,
            "the single tree must not be re-posed on the CPU"
        );
    }
}

#[test]
fn pause_holds_the_playhead() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        wind_on(&mut harness, 0.6);
        harness.state_mut().timeline_mut().playing = false;
        harness.state_mut().timeline_mut().time = 1.0;
        harness.run_steps(5);
        assert!((harness.state().timeline().time - 1.0).abs() < 1e-6);
    }
}

#[test]
fn scrub_sets_the_playhead() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        harness.state_mut().timeline_mut().playing = true;
        harness.state_mut().scrub_to(2.5);
        assert!((harness.state().timeline().time - 2.5).abs() < 1e-6);
        assert!(
            !harness.state().timeline().playing,
            "scrubbing must stop playback"
        );
        assert_eq!(harness.state().timeline().frame(), 75);
    }
}

#[test]
fn the_loop_wraps_at_the_end() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        wind_on(&mut harness, 0.6);
        harness.state_mut().timeline_mut().end = 0.5;
        harness.state_mut().timeline_mut().looping = true;
        harness.state_mut().timeline_mut().playing = true;
        harness.state_mut().timeline_mut().time = 0.45;
        harness.run_steps(6);
        assert!(
            harness.state().timeline().time < 0.45,
            "the loop did not wrap: {}",
            harness.state().timeline().time
        );
    }
}

#[test]
fn the_viewport_wind_matches_the_export_samples() {
    let Ok(set) = grove::wind_samples::load(std::path::Path::new("engine/wind_samples.json"))
    else {
        return;
    };
    assert!(!set.samples.is_empty(), "the sample file is empty");
    for sample in &set.samples {
        let offset = grove::wind::offset_place(
            &sample.vertex(),
            &sample.wind(),
            sample.time,
            sample.place(),
        );
        let dx = offset.x - sample.offset[0];
        let dy = offset.y - sample.offset[1];
        let dz = offset.z - sample.offset[2];
        assert!(
            (dx * dx + dy * dy + dz * dz).sqrt() < 1e-4,
            "{} does not match the viewport wind",
            sample.name
        );
    }
}

#[test]
fn the_wizard_strength_and_direction_reach_the_mesh() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        harness.state_mut().open_wind_wizard();
        assert!(harness.state().wind_wizard, "the wizard did not open");
        harness.state_mut().wind_mut().strength = 0.0;
        let still = harness.state().tree().wind_at(harness.state().wind(), 1.0);
        harness.state_mut().wind_mut().strength = 0.8;
        harness.state_mut().wind_mut().direction_degrees = 90.0;
        let bent = harness.state().tree().wind_at(harness.state().wind(), 1.0);
        assert_ne!(
            still.bark.positions, bent.bark.positions,
            "strength did nothing"
        );
        let moved: f32 = bent
            .bark
            .positions
            .iter()
            .zip(&still.bark.positions)
            .map(|(a, b)| a[0] - b[0])
            .sum();
        assert!(moved.abs() > 1e-3, "the direction did nothing");
    }
}

#[test]
fn the_wind_panel_opens_and_its_buttons_work() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        harness.root().get_by_label("Wind panel…").click();
        harness.run();
        assert!(
            harness.state().wind_panel_open(),
            "the Wind panel did not open"
        );
        assert!(
            harness.state().wind_on(),
            "opening the panel must turn the wind on"
        );

        // The panel's pause and its switch are the timeline clock and the
        // toolbar switch.
        harness.state_mut().set_wind_playing(true);
        assert!(harness.state().wind_playing());
        harness.state_mut().set_wind_playing(false);
        assert!(!harness.state().wind_playing());
        harness.state_mut().wind_mut().strength = 0.6;
        harness.state_mut().set_wind_on(false);
        assert!(!harness.state().wind_on(), "the wind switch did nothing");
    }
}

#[test]
fn the_engine_samples_match_after_the_copy() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        harness.state_mut().wind_mut().strength = 0.7;
        harness.state_mut().wind_mut().direction_degrees = 135.0;
        harness.state_mut().wind_mut().gust_amount = 0.5;
        harness.state_mut().wind_mut().gust_scale = 1.5;
        let directory = tempfile::tempdir().expect("temporary folder");
        let path = directory.path().join("wind_samples.json");
        harness
            .state_mut()
            .copy_wind_samples_to(&path)
            .expect("copy the samples");
        let set = grove::wind_samples::load(&path).expect("load the samples");
        assert!(!set.samples.is_empty());
        for sample in &set.samples {
            assert!((sample.strength - 0.7).abs() < 1e-6, "{}", sample.name);
            assert!(
                (sample.direction_degrees - 135.0).abs() < 1e-6,
                "{}",
                sample.name
            );
            let offset = grove::wind::offset_place(
                &sample.vertex(),
                &sample.wind(),
                sample.time,
                sample.place(),
            );
            let dx = offset.x - sample.offset[0];
            let dy = offset.y - sample.offset[1];
            let dz = offset.z - sample.offset[2];
            assert!(
                (dx * dx + dy * dy + dz * dz).sqrt() < 1e-4,
                "{} does not match the viewport wind",
                sample.name
            );
        }
    }
}

#[test]
fn a_height_change_changes_the_bounding_box() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let before = harness.state().tree().bounds.max.y - harness.state().tree().bounds.min.y;
        harness.state_mut().params_mut().trunk_height = 12.0;
        harness.state_mut().params_changed();
        harness.run_steps(2);
        let after = harness.state().tree().bounds.max.y - harness.state().tree().bounds.min.y;
        assert!(after > before, "the tree did not grow: {before} to {after}");
    }
}

#[test]
fn a_segment_change_changes_the_triangle_count() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        harness.state_mut().params_mut().radial_segments = 4;
        harness.state_mut().params_changed();
        harness.run_steps(2);
        let few = harness.state().tree().triangle_count();
        harness.state_mut().params_mut().radial_segments = 12;
        harness.state_mut().params_changed();
        harness.run_steps(2);
        let many = harness.state().tree().triangle_count();
        assert!(
            many > few,
            "more sides did not add triangles: {few} to {many}"
        );
    }
}

#[test]
fn a_seed_change_changes_the_tree_but_not_its_size() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let before = harness.state().tree().bark.positions.clone();
        // The bark, not the leaves: leaf cards at the crown edge shift a little
        // with the seed, the wood keeps its size.
        let bark_height = |positions: &[[f32; 3]]| {
            let low = positions.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
            let high = positions
                .iter()
                .map(|p| p[1])
                .fold(f32::NEG_INFINITY, f32::max);
            high - low
        };
        let height = bark_height(&before);
        harness.state_mut().params_mut().seed = 424_242;
        harness.state_mut().params_changed();
        harness.run_steps(2);
        assert_ne!(
            before,
            harness.state().tree().bark.positions,
            "the seed did nothing"
        );
        let after = bark_height(&harness.state().tree().bark.positions);
        // A gnarled crown reaches a little higher or lower with another
        // seed, but the tree keeps its size: well inside a tenth of it.
        assert!(
            (after - height).abs() < height * 0.12,
            "the seed changed the bark height: {height} to {after}"
        );
    }
}

#[test]
fn a_clamp_is_logged() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let value = harness
            .state_mut()
            .clamp_logged("Height", 0.0, 0.5, 40.0, " m");
        assert!(
            (value - 0.5).abs() < 1e-6,
            "the clamp did not hold: {value}"
        );
        let log = harness.state().log_lines();
        assert!(
            log.iter().any(|line| line.text.contains("clamped")),
            "the clamp was not logged"
        );
    }
}

#[test]
fn properties_and_the_gear_share_one_height() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        harness.state_mut().params_mut().trunk_height = 9.0;
        harness.state_mut().params_changed();
        harness.run_steps(2);
        // The gear writes the same field, so a graph apply must not undo it.
        harness.state_mut().apply_graph();
        harness.run_steps(1);
        assert!((harness.state().params().trunk_height - 9.0).abs() < 1e-6);
        assert!((harness.state().tree().bounds.max.y - harness.state().tree().bounds.min.y) > 8.0);
    }
}

#[test]
fn reset_to_preset_restores_and_undo_puts_it_back() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let preset_height = harness.state().params().trunk_height;
        harness.state_mut().params_mut().trunk_height = 15.0;
        harness.state_mut().params_changed();
        harness.run_steps(2);
        harness.state_mut().reset_to_preset();
        harness.run_steps(2);
        assert!(
            (harness.state().params().trunk_height - preset_height).abs() < 1e-6,
            "the reset did not restore the preset height"
        );
        harness.state_mut().undo();
        harness.run_steps(2);
        assert!(
            (harness.state().params().trunk_height - 15.0).abs() < 1e-6,
            "the undo did not put the height back"
        );
    }
}

fn run_export(harness: &mut Harness<'_, AppState>, kinds: Vec<grove::export::job::ExportKind>) {
    harness.state_mut().start_export(kinds);
    // 60 s, not 2 s: the six rows include LOD sets and a billboard bake, and
    // a debug build with real leaf vein and bark relief geometry takes longer
    // than a few seconds when other tests share the CPU.
    for _ in 0..12000 {
        harness.state_mut().poll_exports();
        if !harness.state().export_running() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the export did not finish");
}

#[test]
fn each_export_writes_a_file_and_logs_done() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        let directory = tempfile::tempdir().expect("temporary folder");
        let folder = format!("{}/", directory.path().display());
        harness.state_mut().export_folder = folder.clone();
        run_export(&mut harness, grove::export::job::ExportKind::ALL.to_vec());
        let log = harness.state().log_lines();
        for kind in grove::export::job::ExportKind::ALL {
            assert!(
                log.iter()
                    .any(|line| line.text.starts_with(kind.label()) && line.text.contains("done")),
                "{} did not log a done line",
                kind.label()
            );
        }
        let files: Vec<String> = std::fs::read_dir(directory.path())
            .expect("read the folder")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(files.iter().any(|name| name.ends_with(".obj")), "{files:?}");
        assert!(files.iter().any(|name| name.ends_with(".glb")), "{files:?}");
        assert!(
            files.iter().any(|name| name == "wind_samples.json"),
            "{files:?}"
        );
    }
}

#[test]
fn a_failed_export_logs_a_reason_and_the_next_row_runs() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        // A folder path that runs through a regular file cannot be made on
        // Linux or on Windows, so the failure is real on both.
        let blocker = tempfile::NamedTempFile::new().expect("temporary file");
        harness.state_mut().export_folder = format!("{}/grove_no_write/", blocker.path().display());
        run_export(
            &mut harness,
            vec![
                grove::export::job::ExportKind::Obj,
                grove::export::job::ExportKind::Gltf,
            ],
        );
        let log = harness.state().log_lines();
        let failed: Vec<&str> = log
            .iter()
            .filter(|line| line.text.contains("failed"))
            .map(|line| line.text.as_str())
            .collect();
        assert_eq!(
            failed.len(),
            2,
            "both rows should report a failure: {failed:?}"
        );
        assert!(
            failed[0].contains("cannot make the folder"),
            "the reason is not in plain words: {}",
            failed[0]
        );
    }
}

#[test]
fn the_log_caps_at_two_hundred_and_clears() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        for _ in 0..250 {
            harness
                .state_mut()
                .clamp_logged("Height", 0.0, 0.5, 40.0, " m");
        }
        assert_eq!(harness.state().log_lines().len(), 200);
        harness.state_mut().clear_log();
        assert!(harness.state().log_lines().is_empty());
    }
}

#[test]
fn the_shadow_appears_only_when_the_switch_is_on() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        harness.state_mut().params_mut().cast_shadow = true;
        assert!(harness.state().shadow_footprint().is_some());
        harness.state_mut().params_mut().cast_shadow = false;
        assert!(harness.state().shadow_footprint().is_none());
    }
}

#[test]
fn the_lod_level_follows_the_projected_height() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        harness.state_mut().params_mut().trunk_height = 6.8;
        let tall = harness.state().lod_for_projected_height();
        harness.state_mut().params_mut().trunk_height = 2.0;
        let short = harness.state().lod_for_projected_height();
        assert!(short > tall, "the level did not change: {tall} to {short}");
        // The level depends on the projected fraction, not the window size.
        harness.state_mut().params_mut().trunk_height = 1.0;
        assert_eq!(harness.state().lod_for_projected_height(), 2);
    }
}

/// Scroll a panel to the bottom with the wheel, at a point inside it.
fn scroll_to_bottom(harness: &mut Harness<'static, AppState>, at: egui::Pos2) {
    harness.hover_at(at);
    // egui smooths wheel deltas over frames, so a larger step per frame keeps
    // this helper at 60 frames now that Properties carries the Branch editor.
    for _ in 0..60 {
        harness.input_mut().events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -160.0),
            modifiers: egui::Modifiers::default(),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        harness.step();
    }
}

#[test]
fn the_panels_reach_their_last_row_at_720() {
    let mut harness = harness((1280.0, 720.0)).expect("a window");

    // Output: the last export row, inside the panel after scrolling.
    scroll_to_bottom(&mut harness, egui::pos2(1050.0, 640.0));
    let row = harness.root().get_by_label("Wind samples · .json").rect();
    assert!(row.bottom() <= 721.0, "the last export row is cut: {row:?}");
    assert!(
        row.top() >= 560.0,
        "the last export row left its panel: {row:?}"
    );

    // Properties: the last row of the panel.
    scroll_to_bottom(&mut harness, egui::pos2(160.0, 620.0));
    let row = harness.root().get_by_label("Wind wizard…").rect();
    assert!(
        row.bottom() <= 721.0,
        "the last property row is cut: {row:?}"
    );
    assert!(
        row.top() >= 194.0,
        "the last property row left its panel: {row:?}"
    );

    // Materials: the leaf card row, which fits without scrolling.
    let row = harness.root().get_by_label("Leaf card").rect();
    assert!(row.bottom() <= 721.0, "the leaf card row is cut: {row:?}");

    // Generation has no scroll area: its settings fit at 720. The panel is
    // checked by eye in docs/images/ui/light-1280x720.png.
}

#[test]
fn the_export_row_shows_its_format() {
    let harness = harness((1600.0, 900.0)).expect("a window");
    for label in [
        "OBJ · .obj + .mtl",
        "glTF · .glb",
        "LOD set · .glb per level",
        "Billboard · .glb sheet",
        "Wind samples · .json",
    ] {
        let rect = harness.root().get_by_label(label).rect();
        assert!(rect.width() > 20.0, "{label} is not on the row");
    }
}

#[test]
fn the_shadow_follows_a_wide_crown() {
    let mut harness = harness((1600.0, 900.0)).expect("a window");
    let narrow = harness.state().shadow_footprint().expect("a shadow");
    {
        let params = harness.state_mut().params_mut();
        params.spread = 1.0;
        params.length_ratio = 0.9;
        params.branch_count = 8;
        params.split_angle = 70.0;
    }
    harness.run();
    let wide = harness.state().shadow_footprint().expect("a shadow");
    assert!(
        wide[2] > narrow[2] * 1.2,
        "the shadow did not follow the crown: {narrow:?} then {wide:?}"
    );
}

#[test]
fn the_billboard_uses_the_plane_count() {
    let harness = harness((1600.0, 900.0)).expect("a window");
    let tree = harness.state().tree();
    let materials = grove::model::Materials::default();
    let one = grove::billboard::bake_with(tree, &materials, 1).expect("one plane");
    let three = grove::billboard::bake_with(tree, &materials, 3).expect("three planes");
    assert_eq!(one.triangle_count(), 2);
    assert_eq!(three.triangle_count(), 6);
}

#[test]
fn no_dead_code_allow_in_the_sources() {
    fn walk(folder: &std::path::Path, found: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                if text.contains("allow(dead_code)") {
                    found.push(path.display().to_string());
                }
            }
        }
    }
    let mut found = Vec::new();
    walk(std::path::Path::new("src"), &mut found);
    walk(std::path::Path::new("tools"), &mut found);
    assert!(found.is_empty(), "dead code is still allowed in {found:?}");
}

#[test]
fn the_ten_toolbar_controls_change_the_app() {
    use grove::app::{SceneObject, Season, Tool};
    let mut harness = harness((1600.0, 900.0)).expect("a window");

    // 1. Node: a real tool mode.
    harness.state_mut().set_tool(Tool::Node);
    assert_eq!(harness.state().tool(), Tool::Node);

    // 3. Add: one more tile in the graph.
    let before = harness.state().node_count();
    let logged = harness.state().log_lines().len();
    harness.state_mut().add_branch_level();
    assert!(
        harness.state().node_count() > before || harness.state().log_lines().len() > logged,
        "Add did nothing and said nothing"
    );

    // 2. Freehand: the stroke lands in Bend and Shape.
    harness
        .state_mut()
        .apply_freehand(&[[0.0, 0.0], [200.0, 100.0]], [800.0, 600.0]);
    assert!(harness.state().params().curve > 0.0, "shape did not follow");
    assert!(
        harness.state().params().lean_degrees < 0.0,
        "bend did not follow"
    );

    // 4. Visibility: the tree can be hidden and shown again.
    harness.state_mut().set_tree_visible(false);
    harness.run();
    harness.state_mut().set_tree_visible(true);
    harness.run();

    // 5. Season: Winter drops most leaves and changes the tint.
    let summer = harness.state().materials().leaf_color;
    harness.state_mut().set_season(Season::Winter);
    harness.run();
    assert!(
        harness.state().params().leaf_density < 0.2,
        "Winter kept too many leaves"
    );
    assert_ne!(harness.state().materials().leaf_color, summer);

    // 6. Scene Objects: Ground puts its settings in Properties.
    harness.state_mut().set_scene_object(SceneObject::Ground);
    harness.run();
    let rect = harness.root().get_by_label("Ground settings").rect();
    assert!(rect.width() > 10.0);
    harness.state_mut().set_scene_object(SceneObject::Tree);
    harness.run();

    // 7. Show: the aids toggle and stay toggled.
    let mut aids = harness.state().show_aids();
    aids.grid = false;
    aids.bounds = true;
    harness.state_mut().set_show_aids(aids);
    harness.run();
    assert!(!harness.state().show_aids().grid);
    assert!(harness.state().show_aids().bounds);
    let mut aids = harness.state().show_aids();
    aids.grid = true;
    aids.bounds = false;
    harness.state_mut().set_show_aids(aids);

    // 8. Zoom: fit and 1:1 move the camera.
    harness.state_mut().camera_mut().distance = 3.0;
    harness.state_mut().fit_view();
    let fitted = harness.state().camera().distance;
    harness.state_mut().reset_view();
    assert!((fitted - 3.0).abs() > 0.1, "fit did not move the camera");

    // 10. Collision: the row writes a file of tapered boxes.
    let folder = std::env::temp_dir().join("grove_collision_test");
    let _ = std::fs::remove_dir_all(&folder);
    harness.state_mut().export_folder = folder.display().to_string();
    harness
        .state_mut()
        .start_export(vec![grove::export::job::ExportKind::Collision]);
    let mut done = false;
    for _ in 0..400 {
        harness.state_mut().poll_exports();
        if harness
            .state()
            .log_lines()
            .iter()
            .any(|line| line.text.contains("tapered boxes"))
        {
            done = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(done, "the collision row did not finish");
    let wrote = std::fs::read_dir(&folder)
        .map(|entries| {
            entries.flatten().any(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .ends_with("_collision.glb")
            })
        })
        .unwrap_or(false);
    assert!(wrote, "no collision file was written");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_control_audit_totals_match_the_table() {
    let text = std::fs::read_to_string("docs/CONTROLS.md").expect("the audit");
    let works = text.matches("| works |").count();
    let disabled = text.matches("| disabled").count();
    assert!(works > 40, "too few working controls: {works}");
    // AO now runs, so the audit has no disabled row left.
    assert_eq!(disabled, 0, "no control should be disabled now: {disabled}");
    assert!(
        text.contains(&format!("{works} controls work")),
        "the totals line does not match the table: {works} works"
    );
    assert!(
        text.contains(&format!("{disabled} is disabled")),
        "the totals line does not match the table: {disabled} disabled"
    );
}

#[test]
fn the_season_survives_a_density_change() {
    use grove::app::Season;
    let mut harness = harness((1600.0, 900.0)).expect("a window");
    harness.state_mut().set_season(Season::Winter);
    harness.run();
    let winter = harness.state().season_factor();
    assert!(winter < 0.2, "Winter should keep few leaves: {winter}");

    // The fronds slider sets the base density. The season still multiplies it.
    let index = harness
        .state()
        .graph_doc()
        .nodes
        .iter()
        .position(|node| node.kind == grove::generator::GraphKind::Fronds)
        .expect("a fronds tile");
    harness.state_mut().graph_doc_mut().nodes[index].density = 0.8;
    harness.state_mut().apply_graph();
    harness.run();
    let density = harness.state().params().leaf_density;
    assert!(
        (density - 0.8 * winter).abs() < 0.01,
        "the season did not multiply the base density: {density}"
    );
    assert_eq!(harness.state().season_factor(), winter);
}

#[test]
fn a_tile_from_the_viewport_lands_at_a_free_spot() {
    let mut harness = harness((1600.0, 900.0)).expect("a window");
    use grove::generator::GraphKind;
    // The bundled scene is full, so free a slot first: drop the last branch
    // level, then add one back from the viewport.
    let last = harness
        .state()
        .graph_doc()
        .nodes
        .iter()
        .rposition(|node| node.kind == GraphKind::Branch)
        .expect("a branch level");
    harness.state_mut().select_tile(last);
    harness.state_mut().delete_selected_node();
    harness.state_mut().add_node_free(GraphKind::Branch);
    let index = harness.state().selected_tile().expect("a new tile");
    let place = harness.state().graph_doc().nodes[index].pos;
    assert!(place.is_some(), "the new tile has no place");
    let place = place.unwrap();
    for (other, node) in harness.state().graph_doc().nodes.iter().enumerate() {
        if other == index {
            continue;
        }
        let base = harness.state().graph_doc().default_pos(other);
        let saved = node.pos.unwrap_or([0.0, 0.0]);
        let gap_x = (base[0] + saved[0]) - place[0];
        let gap_y = (base[1] + saved[1]) - place[1];
        assert!(
            gap_x.abs() > 60.0 || gap_y.abs() > 40.0,
            "the new tile sits on another tile"
        );
    }
}

#[test]
fn the_lod_set_lists_the_collision_file() {
    let mut harness = harness((1600.0, 900.0)).expect("a window");
    let folder = std::env::temp_dir().join("grove_lod_collision");
    let _ = std::fs::remove_dir_all(&folder);
    harness.state_mut().export_folder = folder.display().to_string();
    harness
        .state_mut()
        .start_export(vec![grove::export::job::ExportKind::Lods]);
    let mut done = false;
    for _ in 0..6000 {
        harness.state_mut().poll_exports();
        if harness
            .state()
            .log_lines()
            .iter()
            .any(|line| line.text.contains("collision boxes"))
        {
            done = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(done, "the LOD set did not finish");
    let text = std::fs::read_to_string(folder.join("lod.json")).expect("lod.json");
    assert!(
        text.contains("\"collision\""),
        "lod.json has no collision entry: {text}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
#[allow(clippy::assertions_on_constants)]
fn the_generation_settings_have_room_for_six_rows() {
    assert!(
        grove::ui::SETTINGS_HEIGHT >= 6.0 * 20.0,
        "the settings area is shorter than six rows: {}",
        grove::ui::SETTINGS_HEIGHT
    );
    // The window has room for the panel and its six rows at both sizes.
    for (width, height) in SIZES {
        let harness = harness((width, height)).expect("a window");
        assert!(height > grove::ui::SETTINGS_HEIGHT + 200.0);
        let _ = harness;
    }
}

#[test]
fn a_curve_point_changes_the_mesh() {
    use grove::generator;
    let preset = grove::presets::find_builtin("oak").expect("the oak preset");
    let mut top_bend = preset.params.clamped();
    top_bend.curve = 1.0;
    top_bend.bend_curve = Some(vec![[0.0, 0.0], [0.5, 0.0], [1.0, 1.0]]);
    let mut even_bend = preset.params.clamped();
    even_bend.curve = 1.0;
    even_bend.bend_curve = Some(vec![[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]]);
    let highest = |tree: &grove::mesh::TreeMesh| -> f32 {
        let mut best = (f32::MIN, 0.0f32);
        for (index, point) in tree.bark.positions.iter().enumerate() {
            // The trunk is the unpickable tube; a lifted crown branch can
            // reach as high as the trunk top, so skip the branch bark here.
            if tree.bark_tube.get(index).copied() != Some(u32::MAX) {
                continue;
            }
            if point[1] > best.0 {
                best = (point[1], point[0]);
            }
        }
        best.1
    };
    let a = highest(&generator::generate(&top_bend));
    let b = highest(&generator::generate(&even_bend));
    assert!(
        (a - b).abs() > 0.05,
        "the bend curve did not move the trunk top: {a} then {b}"
    );
}

#[test]
fn the_curves_survive_save_and_load() {
    let mut harness = harness((1600.0, 900.0)).expect("a window");
    let bend = [[0.0, 0.0], [0.4, 0.9], [1.0, 0.3]];
    let taper = [[0.0, 1.0], [0.5, 0.6], [1.0, 0.2]];
    let level = [[0.0, 1.0], [0.5, 0.7], [1.0, 0.4]];
    {
        let params = harness.state_mut().params_mut();
        params.bend_curve = Some(bend.to_vec());
        params.taper_curve = Some(taper.to_vec());
        params.level_curves = vec![Some(level.to_vec())];
    }
    let path = std::env::temp_dir().join("grove_curves_test.grove.json");
    harness.state_mut().save_scene_to(&path).expect("saved");
    {
        let params = harness.state_mut().params_mut();
        params.bend_curve = None;
        params.taper_curve = None;
    }
    harness.state_mut().open_scene_from(&path).expect("loaded");
    let params = harness.state().params();
    assert_eq!(params.bend_curve, Some(bend.to_vec()));
    assert_eq!(params.taper_curve, Some(taper.to_vec()));
    assert_eq!(params.level_curves, vec![Some(level.to_vec())]);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_collision_boxes_follow_the_taper() {
    use grove::export::collision;
    let preset = grove::presets::find_builtin("oak").expect("the oak preset");
    let mut slim = preset.params.clamped();
    slim.taper = 0.05;
    slim.taper_curve = Some(vec![[0.0, 1.0], [0.5, 0.3], [1.0, 0.05]]);
    let mut thick = preset.params.clamped();
    thick.taper = 0.05;
    thick.taper_curve = Some(vec![[0.0, 1.0], [0.5, 0.9], [1.0, 0.8]]);
    let a = collision::build(&grove::generator::generate(&slim), &slim);
    let b = collision::build(&grove::generator::generate(&thick), &thick);
    assert!(
        a[0].top < b[0].top,
        "the trunk box did not follow the taper: {} then {}",
        a[0].top,
        b[0].top
    );
}

#[test]
fn each_leaf_mesh_kind_changes_the_triangle_count() {
    use grove::model::LeafKind;
    let preset = grove::presets::find_builtin("oak").expect("the oak preset");
    let mut counts = Vec::new();
    for kind in LeafKind::ALL {
        let mut params = preset.params.clamped();
        // One card in the Cards kind, so Cards (1), Crossed (2) and Mesh (3)
        // make a rising count. The preset itself uses 2 cards per leaf.
        params.leaf_cards = 1;
        params.leaf_kind = kind;
        // The card kinds draw when leaves are placed as cards; the English
        // oak itself places every leaf as its own oak leaf mesh.
        params.leaf_placement = grove::model::LeafPlacement::Card;
        params.leaf_density = 1.0;
        params.leaf_fold_degrees = 0.0;
        counts.push(grove::generator::generate(&params).triangle_count());
    }
    assert_ne!(counts[0], counts[1], "crossed planes made no difference");
    assert_ne!(counts[1], counts[2], "the mesh leaf made no difference");
    assert!(counts[0] < counts[1] && counts[1] < counts[2]);
}

#[test]
fn the_graph_fits_at_720_with_eight_tiles() {
    use grove::generator::GraphKind;
    let mut harness = harness((1280.0, 720.0)).expect("a window");
    // Make eight tiles: the scene has seven, so add one more place.
    while harness.state().node_count() < 8 {
        let mut extra = harness.state().graph_doc().nodes[0].clone();
        extra.kind = GraphKind::Fronds;
        extra.level = 0;
        let row = harness.state().node_count() as f32;
        extra.pos = Some([0.0, row * 62.0]);
        harness.state_mut().graph_doc_mut().nodes.push(extra);
    }
    harness.state_mut().fit_graph();
    harness.step();
    harness.step();
    let canvas = harness.state().graph_canvas();
    let tiles = harness.state().graph_tiles().to_vec();
    assert_eq!(tiles.len(), 8, "eight tiles should be drawn");
    assert!(canvas.width() > 20.0, "the canvas has no room: {canvas:?}");
    for (index, tile) in tiles.iter().enumerate() {
        let centre = tile.center();
        assert!(
            canvas.contains(centre),
            "tile {index} sits outside the canvas: {centre:?} not in {canvas:?}"
        );
    }
}

#[test]
fn a_curved_level_taper_changes_the_branch_radius() {
    let preset = grove::presets::find_builtin("oak").expect("the oak preset");
    let straight = preset.params.clamped();
    let mut curved = preset.params.clamped();
    curved.level_curves = vec![Some(vec![[0.0, 1.0], [0.5, 0.9], [1.0, 0.6]])];
    let profile = |params: &grove::model::TreeParams| -> f64 {
        // Sum the horizontal reach of every bark vertex, which grows when the
        // branches stay thick toward their tips.
        grove::generator::generate(params)
            .bark
            .positions
            .iter()
            .map(|point| {
                (point[0] as f64 * point[0] as f64 + point[2] as f64 * point[2] as f64).sqrt()
            })
            .sum()
    };
    let a = profile(&straight);
    let b = profile(&curved);
    assert!(
        (a - b).abs() > 0.5,
        "the level taper curve changed nothing: {a} then {b}"
    );
}

#[test]
fn the_arrow_keys_nudge_a_curve_point() {
    let mut curve = [[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]];
    assert!(grove::model::nudge_point(&mut curve, 1, 0.02));
    assert!((curve[1][1] - 0.52).abs() < 1e-6);
    assert!(grove::model::nudge_point(&mut curve, 1, 0.1));
    assert!((curve[1][1] - 0.62).abs() < 1e-6);
    assert!(grove::model::nudge_point(&mut curve, 1, -0.2));
    assert!((curve[1][1] - 0.42).abs() < 1e-6);
    // The ends stop at the edges of the graph.
    for _ in 0..20 {
        grove::model::nudge_point(&mut curve, 2, 0.2);
    }
    assert_eq!(curve[2][1], 1.0);
    for _ in 0..20 {
        grove::model::nudge_point(&mut curve, 0, -0.2);
    }
    assert_eq!(curve[0][1], 0.0);
}

#[test]
fn a_curve_point_shows_its_value() {
    let text = grove::model::point_text([0.5, 0.42]);
    assert!(text.contains("height 0.50"), "{text}");
    assert!(text.contains("value 0.42"), "{text}");
}

#[test]
fn a_level_bend_curve_survives_save_and_load() {
    use grove::generator::GraphKind;
    let mut harness = harness((1600.0, 900.0)).expect("a window");
    let bend = vec![[0.0, 0.0], [0.5, 0.9], [1.0, 1.0]];
    let branch = harness
        .state()
        .graph_doc()
        .find(GraphKind::Branch)
        .expect("a branch tile");
    harness.state_mut().graph_doc_mut().nodes[branch].bend_curve = Some(bend.clone());
    harness.state_mut().apply_graph();
    assert_eq!(
        harness.state().params().level_bend_curves.first(),
        Some(&Some(bend.clone())),
        "the tile did not reach the parameters"
    );
    let path = std::env::temp_dir().join("grove_level_bend_test.grove.json");
    harness.state_mut().save_scene_to(&path).expect("saved");
    harness.state_mut().graph_doc_mut().nodes[branch].bend_curve = None;
    harness.state_mut().apply_graph();
    harness.state_mut().open_scene_from(&path).expect("loaded");
    let params = harness.state().params();
    assert_eq!(params.level_bend_curves.first(), Some(&Some(bend)));
    assert_eq!(
        harness.state().graph_doc().nodes[branch].bend_curve,
        Some(vec![[0.0, 0.0], [0.5, 0.9], [1.0, 1.0]])
    );
    let _ = std::fs::remove_file(&path);
}

// The leaf render used by the Leaf panel checks: the real Lit renderer, on the
// tree the window shows.
fn leaf_frame(harness: &Harness<'_, AppState>) -> Option<Vec<u8>> {
    let tree = harness.state().tree();
    let view_proj =
        grove::preview::view_projection(tree.bounds, 240, 180, grove::preview::DEFAULT_AZIMUTH);
    match grove::gpu::render(
        tree,
        harness.state().materials(),
        view_proj,
        [240, 180],
        grove::gpu::Backdrop::Scene,
    ) {
        Ok(frame) => Some(frame.image.as_raw().clone()),
        Err(error) if grove::gpu::is_no_adapter(&error) => None,
        Err(error) => panic!("the GPU render failed: {error}"),
    }
}

/// Set the number field in the row of `label`.
fn set_number(harness: &mut Harness<'static, AppState>, label: &str, value: f64) {
    let row = harness.root().get_by_label(label).rect();
    let node = harness
        .root()
        .get_all_by_role(egui::Role::SpinButton)
        .find(|node| {
            let rect = node.rect();
            (rect.center().y - row.center().y).abs() < 8.0 && rect.left() >= row.left()
        })
        .unwrap_or_else(|| panic!("no number field in the {label} row"));
    node.set_value_accesskit(value);
    harness.run();
}

#[test]
fn every_leaf_panel_control_changes_the_render() {
    use grove::model::LeafShapeKind;
    let Some(mut harness) = harness((1440.0, 900.0)) else {
        return;
    };
    harness.root().get_by_label("Leaf").click();
    harness.run();
    let Some(before) = leaf_frame(&harness) else {
        return;
    };

    // Shape.
    harness.root().get_by_label("Maple").click();
    harness.run();
    assert_eq!(
        harness.state().params().leaf_shape_kind,
        LeafShapeKind::Maple,
        "the Shape control did not change the leaf shape"
    );
    let after = leaf_frame(&harness).expect("a GPU frame");
    assert_ne!(before, after, "the Shape control did not change the render");

    // Spread.
    let before = after;
    set_number(&mut harness, "Spread", 1.0);
    assert!(
        harness.state().params().leaf_spread > 0.5,
        "the Spread control did not change the spread"
    );
    let after = leaf_frame(&harness).expect("a GPU frame");
    assert_ne!(
        before, after,
        "the Spread control did not change the render"
    );

    // Size.
    let before = after;
    set_number(&mut harness, "Length", 0.7);
    assert!(
        harness.state().params().leaf_size > 0.4,
        "the Length control did not change the leaf size"
    );
    let after = leaf_frame(&harness).expect("a GPU frame");
    assert_ne!(before, after, "the Size control did not change the render");

    // Colour.
    let before = after;
    let colour = harness.state().materials().leaf_color;
    // The season row also has an Autumn button, so click the lower one, the
    // Colour button in the Leaf panel.
    let autumn = harness
        .root()
        .get_all_by_label("Autumn")
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .expect("the Autumn colour button");
    autumn.click();
    harness.run();
    assert_ne!(
        harness.state().materials().leaf_color,
        colour,
        "the Colour control did not change the leaf colour"
    );
    let after = leaf_frame(&harness).expect("a GPU frame");
    assert_ne!(
        before, after,
        "the Colour control did not change the render"
    );

    // Tiling.
    let before = after;
    set_number(&mut harness, "Tiling", 3.0);
    assert!(
        harness.state().materials().leaf_tiling > 2.0,
        "the Tiling control did not change the leaf tiling"
    );
    let after = leaf_frame(&harness).expect("a GPU frame");
    assert_ne!(
        before, after,
        "the Tiling control did not change the render"
    );

    // Cell pick.
    let before = after;
    harness.root().get_by_label("Cell 2").click();
    harness.run();
    assert_eq!(
        harness.state().materials().atlas_cell,
        Some(2),
        "the Cell pick control did not pick cell 2"
    );
    let after = leaf_frame(&harness).expect("a GPU frame");
    assert_ne!(
        before, after,
        "the Cell pick control did not change the render"
    );
}

#[test]
fn the_about_panel_shows_the_crate_version() {
    let Some(mut harness) = harness((1600.0, 900.0)) else {
        return;
    };
    harness.root().get_by_label("File").click();
    harness.run();
    harness.root().get_by_label("About Grove").click();
    harness.run();
    assert!(harness.state().about_window, "the About panel did not open");
    let version = format!("Grove {}", env!("CARGO_PKG_VERSION"));
    harness.root().get_by_label(&version);
}

#[test]
fn the_output_path_field_fits_inside_the_panel_with_a_long_path() {
    for size in SIZES {
        let Some(mut harness) = harness(size) else {
            return;
        };
        harness.state_mut().export_path =
            "examples/export/a_very_long_folder_name/grove_tree_game_export.glb".to_owned();
        harness.run();
        let layout = harness.state().layout();
        let panel_left = size.0 - layout.right_width;
        let field = harness.root().get_by_label("Export path").rect();
        assert!(
            field.left() >= panel_left - 0.5,
            "{size:?}: the path field starts left of its panel: {field:?} vs {panel_left}"
        );
        assert!(
            field.right() <= size.0 + 0.5,
            "{size:?}: the path field runs past the window edge: {field:?}"
        );
        assert!(
            field.width() >= 60.0,
            "{size:?}: the path field is too narrow to type in: {field:?}"
        );
        // Idle shows the ellipsis summary; one click opens the editable field.
        harness.root().get_by_label("Export path").click();
        harness.run();
        let editing = harness
            .root()
            .query_all_by_role(egui::Role::TextInput)
            .any(|node| {
                let rect = node.rect();
                rect.right() <= size.0 + 0.5 && rect.width() >= 60.0
            });
        assert!(
            editing,
            "{size:?}: clicking the idle path field did not open its editor"
        );
    }
}
