//! Stronger wind: the travelling gust term and the per-zone wind response.
//!
//! The gust is a slow waveset that moves over the ground plane, so a forest
//! bends tree by tree as the crest reaches them. Each trunk, branch and leaves
//! zone has its own sway and flutter multiplier and phase offset, baked into
//! the mesh channels. These tests hold the maths, the mesh channels, the
//! forest view, the billboard and wind bake, the CLI and MCP settings together.

use glam::Vec3;
use grove::agent;
use grove::billboard;
use grove::export::gltf::export_gltf_with;
use grove::export::wind_bake::{WindBake, bake_clip};
use grove::generator::{generate, generate_at, generate_lods};
use grove::model::{Materials, TreeParams, Wind};
use grove::presets;
use grove::tree::forest::{ForestParams, ForestScene};
use grove::tree::zones::{ZoneKind, ZoneProperties, flat_curve};
use grove::wind::{self, WindPlace, WindVertex};
use grove::wind_shader::{self, ShaderVertex, ShaderWind};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

fn oak() -> TreeParams {
    presets::find_builtin("oak").expect("the oak preset").params
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

fn gusty_wind() -> Wind {
    Wind {
        strength: 0.9,
        speed: 1.0,
        direction_degrees: 0.0,
        gust_amount: 0.0,
        gust_scale: 1.0,
        trunk: 1.0,
        flutter: 1.0,
        gust_strength: 1.0,
        gust_length: 14.0,
        gust_speed: 8.0,
    }
}

/// Mean distance a tree moves between two poses, over the bark vertices.
fn pose_gap(a: &grove::mesh::TreeMesh, b: &grove::mesh::TreeMesh) -> f32 {
    let count = a.bark.positions.len().min(b.bark.positions.len());
    if count == 0 {
        return 0.0;
    }
    let mut total = 0.0;
    for index in 0..count {
        total += (Vec3::from_array(a.bark.positions[index])
            - Vec3::from_array(b.bark.positions[index]))
        .length();
    }
    total / count as f32
}

#[test]
fn travelling_gust_is_a_sharp_wave_that_moves_along_the_wind() {
    let wind = gusty_wind();
    let here = WindPlace {
        origin: [0.0, 0.0],
        seed: 0.0,
    };

    // Over one period the gust is zero most of the time and a short crest once:
    // the envelope is sharp, not a steady hum.
    let period = wind.gust_length / wind.gust_speed;
    let mut peak = 0.0f32;
    let mut peak_time = 0.0f32;
    let mut quiet = 0usize;
    let samples = 400;
    for index in 0..samples {
        let time = index as f32 * period / samples as f32;
        let value = wind::travelling_gust(&wind, here, time);
        assert!((0.0..=1.0).contains(&value), "gust {value} out of range");
        if value > peak {
            peak = value;
            peak_time = time;
        }
        if value < 0.05 {
            quiet += 1;
        }
    }
    assert!(peak > 0.6, "the gust never got strong: peak {peak}");
    assert!(
        quiet * 10 > samples * 5,
        "the envelope is not sharp: only {quiet} of {samples} samples are quiet"
    );
    assert!(
        peak_time < period,
        "the peak must sit inside one period, got {peak_time}"
    );

    // A gust moves downwind at gust_speed: 8 m away at the same time is the
    // same as here one second earlier.
    let downwind = WindPlace {
        origin: [8.0, 0.0],
        seed: 0.0,
    };
    for index in 0..40 {
        let time = 1.1 + index as f32 * 0.05;
        let moved = wind::travelling_gust(&wind, downwind, time);
        let earlier = wind::travelling_gust(&wind, here, time - 1.0);
        assert!(
            (moved - earlier).abs() < 1e-4,
            "at t = {time} the 8 m gust is {moved} but here a second earlier it is {earlier}"
        );
    }
    // Across the wind the crest bows, but it still travels with the same speed.
    let across = WindPlace {
        origin: [0.0, 4.0],
        seed: 0.0,
    };
    let bows = (0..=100).any(|index| {
        let time = index as f32 * period / 100.0;
        (wind::travelling_gust(&wind, across, time) - wind::travelling_gust(&wind, here, time))
            .abs()
            > 0.02
    });
    assert!(bows, "the crest must bow across the wind");

    // Gust length sets the wavelength: at the same place a longer gust differs.
    let longer = Wind {
        gust_length: 28.0,
        ..wind.clone()
    };
    let differs = (0..30).any(|index| {
        let time = index as f32 * 0.1;
        (wind::travelling_gust(&wind, here, time) - wind::travelling_gust(&longer, here, time))
            .abs()
            > 0.05
    });
    assert!(differs, "gust length did not change the wave");

    // Gust speed moves the wave: twice the speed covers the same ground in
    // half the time, at every point of the profile.
    let faster = Wind {
        gust_speed: 16.0,
        ..wind.clone()
    };
    for index in 0..20 {
        let time = 0.15 + index as f32 * 0.05;
        let fast = wind::travelling_gust(&faster, downwind, time);
        let twice = wind::travelling_gust(&wind, downwind, time * 2.0);
        assert!(
            (fast - twice).abs() < 1e-4,
            "at t = {time} the faster gust is {fast} but the normal one twice as late is {twice}"
        );
    }

    // Strength 0 turns the term off; a seed shifts the wave a little.
    let off = Wind {
        gust_strength: 0.0,
        ..wind.clone()
    };
    assert_eq!(wind::travelling_gust(&off, here, peak_time), 0.0);
    let other_seed = WindPlace {
        origin: [0.0, 0.0],
        seed: 0.5,
    };
    let shifted = (0..=100).any(|index| {
        let time = index as f32 * period / 100.0;
        (wind::travelling_gust(&wind, other_seed, time) - wind::travelling_gust(&wind, here, time))
            .abs()
            > 0.02
    });
    assert!(shifted, "the seed must shift the gust");

    // The settings clamp into the documented ranges and old files get defaults.
    let wild = Wind {
        gust_strength: 9.0,
        gust_length: 0.1,
        gust_speed: -4.0,
        ..wind.clone()
    }
    .clamped();
    assert!(close(wild.gust_strength, 1.0));
    assert!(close(wild.gust_length, 2.0));
    assert!(close(wild.gust_speed, 0.0));
    let defaults = Wind::default();
    assert!((0.0..=1.0).contains(&defaults.gust_strength));
    assert!(defaults.gust_length >= 2.0);
    assert!(defaults.gust_speed > 0.0);
    let legacy: Wind = serde_json::from_str(r#"{"strength":0.5,"speed":1.0}"#).unwrap();
    assert_eq!(legacy.gust_strength, defaults.gust_strength);
    assert_eq!(legacy.gust_length, defaults.gust_length);
    assert_eq!(legacy.gust_speed, defaults.gust_speed);
}

#[test]
fn the_same_time_and_seed_give_the_same_pose() {
    let params = oak();
    let wind = gusty_wind();
    let tree = generate_lods(&params, 1).remove(0);

    // Find a time where the gust at the viewport tree's place is strong.
    let place = WindPlace::from_seed(params.seed);
    let time = (0..400)
        .map(|index| index as f32 * 0.02)
        .find(|time| wind::travelling_gust(&wind, place, *time) > 0.5)
        .expect("a gust should reach the tree");
    let calm = Wind {
        gust_strength: 0.0,
        ..wind.clone()
    };

    let first = tree.wind_at_place(&wind, time, place);
    let second = tree.wind_at_place(&wind, time, place);
    assert_eq!(first, second, "same time and seed must give the same pose");

    let other_seed = tree.wind_at_place(
        &wind,
        time,
        WindPlace {
            origin: place.origin,
            seed: place.seed + 0.5,
        },
    );
    assert_ne!(
        first.bark.positions, other_seed.bark.positions,
        "a different seed must give a different pose"
    );
    let other_time = tree.wind_at_place(&wind, time + 0.3, place);
    assert_ne!(
        first.bark.positions, other_time.bark.positions,
        "a different time must give a different pose"
    );

    // The gust bends the tree well past the steady wind.
    let steady = tree.wind_at_place(&calm, time, place);
    let lift = pose_gap(&first, &steady);
    assert!(
        lift > 0.01,
        "a full gust must bend the tree, lift is only {lift:.5} m"
    );

    // The fast viewport path and the reference maths agree with the place.
    let mut fast = tree.clone();
    let mut cache = wind::PoseCache::default();
    tree.wind_into_place(&mut fast, &mut cache, &wind, time, place);
    let mut worst = 0.0f32;
    for (a, b) in fast
        .bark
        .positions
        .iter()
        .chain(&fast.leaves.positions)
        .zip(first.bark.positions.iter().chain(&first.leaves.positions))
    {
        worst = worst.max((Vec3::from_array(*a) - Vec3::from_array(*b)).length());
    }
    assert!(
        worst < 1e-4,
        "the fast pose is {worst:.6} m from the reference"
    );

    // The software preview path (`generate_at`) uses the plant seed's place.
    let preview = generate_at(&params, &wind, time);
    assert_eq!(
        preview.bark.positions, first.bark.positions,
        "the preview pose must match the viewport pose for the same seed"
    );
    assert_ne!(
        preview.bark.positions, steady.bark.positions,
        "the software preview must bend with the gust"
    );
}

#[test]
fn a_gust_moves_through_a_forest_and_trees_bend_as_it_reaches_them() {
    let params = oak();
    let forest = ForestParams {
        count: 30,
        width: 90.0,
        depth: 30.0,
        seed: 11,
        ..ForestParams::default()
    };
    let mut scene = ForestScene::build_export(&params, &forest, 1.0);
    let wind = gusty_wind();

    // The most upwind and the most downwind tree, along +X (direction 0).
    let placed: Vec<(usize, f32)> = scene
        .trees
        .iter()
        .enumerate()
        .map(|(index, tree)| (index, tree.instance.position[0]))
        .collect();
    let upwind = *placed
        .iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .expect("a tree");
    let downwind = *placed
        .iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("a tree");
    let distance = downwind.1 - upwind.1;
    assert!(
        distance > 25.0,
        "the forest needs two trees far apart along the wind, got {distance} m"
    );

    let places: Vec<WindPlace> = scene
        .trees
        .iter()
        .map(|tree| WindPlace::at(tree.instance.position, tree.instance.seed_offset))
        .collect();
    let peak_of = |place: WindPlace| -> (f32, f32) {
        let mut best = (0.0f32, -1.0f32);
        for step in 0..=600 {
            let time = step as f32 * 0.02;
            let value = wind::travelling_gust(&wind, place, time);
            if value > best.1 {
                best = (time, value);
            }
        }
        best
    };
    let (up_time, up_peak) = peak_of(places[upwind.0]);
    assert!(up_peak > 0.6, "the upwind tree gets a gust");
    // The same crest must reach the downwind tree at gust_speed: one gust
    // length later it is `distance / gust_speed` seconds further along.
    let predicted = up_time + distance / wind.gust_speed;
    let period = wind.gust_length / wind.gust_speed;
    let (down_time, down_peak) = {
        let place = places[downwind.0];
        let mut best = (predicted, -1.0f32);
        for step in -60..=60 {
            let time = predicted + step as f32 * period / 120.0;
            let value = wind::travelling_gust(&wind, place, time);
            if value > best.1 {
                best = (time, value);
            }
        }
        best
    };
    assert!(
        down_peak > 0.5,
        "the crest must reach the downwind tree, peak there is {down_peak}"
    );
    assert!(
        (down_time - predicted).abs() < 0.35,
        "the crest should reach the downwind tree at {predicted:.2} s, got {down_time:.2} s"
    );

    // How far a tree bends only because of the travelling gust, at one moment:
    // the pose at the crest minus the same tree's pose at the same time with
    // the travelling gust switched off. The base wind and pulse gusts are the
    // same in both, so the difference is the gust alone.
    let still = scene
        .trees
        .iter()
        .map(|tree| tree.mesh.clone())
        .collect::<Vec<_>>();
    let mut steady_wind = wind.clone();
    steady_wind.gust_strength = 0.0;
    let lift_at = |scene: &mut ForestScene, index: usize, time: f32| -> f32 {
        scene.pose(&wind, time);
        let peak = scene.posed_tree(index).cloned().expect("the posed tree");
        scene.pose(&steady_wind, time);
        let steady = scene.posed_tree(index).cloned().expect("the posed tree");
        pose_gap(&peak, &steady)
    };
    let up_now = lift_at(&mut scene, upwind.0, up_time);
    let down_now = lift_at(&mut scene, downwind.0, up_time);
    let up_later = lift_at(&mut scene, upwind.0, down_time);
    let down_later = lift_at(&mut scene, downwind.0, down_time);
    assert!(
        up_now > down_now * 1.5 && up_now > 0.01,
        "when the crest is on the upwind tree it must bend far more: up {up_now:.4} m, down {down_now:.4} m"
    );
    assert!(
        down_later > up_later * 1.5 && down_later > 0.01,
        "after the crest reaches the downwind tree it must bend far more: down {down_later:.4} m, up {up_later:.4} m"
    );
    assert!(
        down_later > down_now * 1.5 && up_now > up_later * 1.5,
        "each tree bends most when the crest is on it: up {up_now:.4}/{up_later:.4} m, down {down_now:.4}/{down_later:.4} m"
    );

    // The still frames match the built meshes: the gust did not change shape.
    for (tree, mesh) in scene.trees.iter().zip(&still) {
        assert_eq!(tree.mesh.bark.positions, mesh.bark.positions);
    }
}

#[test]
fn per_zone_response_scales_sway_and_flutter_and_zero_keeps_a_zone_still() {
    let ae = ZoneProperties {
        wind_sway: 0.5,
        wind_flutter: 0.4,
        wind_phase: 35.0,
        ..ZoneProperties::default()
    };
    assert!(close(ae.wind_sway, 0.5));

    // A trunk zone with response 0, a branch 1 zone with response 0 and a phase
    // shift, and leaves with flutter stopped.
    let mut params = oak();
    params.seed_zones();
    assert!(
        params.set_zone_wind(ZoneKind::Trunk, 0, Some(0.0), Some(1.0), Some(0.0)),
        "the trunk zone exists"
    );
    assert!(
        params.set_zone_wind(ZoneKind::Branches, 1, Some(0.0), Some(1.0), Some(40.0)),
        "branch zone 1 exists"
    );
    assert!(params.set_zone_wind(ZoneKind::Branches, 2, Some(0.6), Some(1.0), Some(-25.0)));
    assert!(params.set_zone_wind(ZoneKind::Leaves, 0, Some(1.0), Some(0.0), Some(0.0)));
    assert!(
        !params.set_zone_wind(ZoneKind::Branches, 4, Some(0.5), None, None) || params.levels >= 4,
        "a zone that does not exist is refused"
    );
    let bundle = params.zone_wind(ZoneKind::Branches, 2);
    assert!(close(bundle.0, 0.6));
    assert!(close(bundle.1, 1.0));
    assert!(close(bundle.2.to_degrees(), -25.0));

    let tree = generate_lods(&params, 1).remove(0);
    let bark_count = tree.bark.positions.len();
    assert_eq!(tree.bark.sway_response.len(), bark_count);
    assert_eq!(tree.bark.flutter_response.len(), bark_count);
    assert_eq!(tree.leaves.sway_response.len(), tree.leaves.positions.len());

    // The trunk response stops the whole-tree lean on every vertex.
    let max_trunk = tree
        .bark
        .trunk
        .iter()
        .chain(&tree.leaves.trunk)
        .fold(0.0f32, |a, b| a.max(*b));
    assert!(
        max_trunk < 1e-4,
        "a zero trunk response must remove the whole-tree lean, got {max_trunk}"
    );

    // The baked response channels of the generated tree follow the zones.
    let mut zeros = 0usize;
    let mut partial = 0usize;
    for value in &tree.bark.sway_response {
        if *value == 0.0 {
            zeros += 1;
        }
        if close(*value, 0.6) {
            partial += 1;
        }
    }
    assert!(zeros > 0, "branch 1 and the trunk must carry response 0");
    assert!(partial > 0, "branch 2 must carry its 0.6 response");
    let leaves_flutter: Vec<f32> = tree.leaves.flutter_response.clone();
    assert!(
        leaves_flutter.iter().all(|value| *value == 0.0),
        "the leaves zone flutter response must be 0 on every leaf vertex"
    );

    // Wind on: vertices with response 0 stay exactly where they are, while the
    // rest of the tree moves.
    let wind = Wind {
        strength: 0.9,
        gust_amount: 0.4,
        ..Wind::default()
    };
    let mut posed = tree.clone();
    wind::apply(&mut posed, &wind, 1.1);
    let mut still_zero = 0usize;
    let mut moved_partial = 0usize;
    for index in 0..bark_count {
        let moved = (Vec3::from_array(tree.bark.positions[index])
            - Vec3::from_array(posed.bark.positions[index]))
        .length();
        if tree.bark.sway_response[index] == 0.0 {
            assert!(
                moved < 1e-6,
                "vertex {index} has response 0 but moved {moved} m"
            );
            still_zero += 1;
        } else if close(tree.bark.sway_response[index], 0.6) && moved > 1e-4 {
            moved_partial += 1;
        }
    }
    assert!(still_zero > 0, "some bark vertices had response 0");
    assert!(
        moved_partial > 0,
        "vertices of the 0.6 branch zone must still move"
    );

    // The leaves zone has flutter 0: they still sway, but the flutter term is
    // gone. With flutter dial 2 the leaves pose differs from the full response.
    let flutter_wind = Wind {
        strength: 0.9,
        flutter: 2.0,
        ..Wind::default()
    };
    let mut no_flutter = tree.clone();
    wind::apply(&mut no_flutter, &flutter_wind, 1.1);
    let mut full_params = params.clone();
    full_params.set_zone_wind(ZoneKind::Leaves, 0, Some(1.0), Some(1.0), Some(0.0));
    let full = generate_lods(&full_params, 1).remove(0);
    let mut full_posed = full.clone();
    wind::apply(&mut full_posed, &flutter_wind, 1.1);
    assert_ne!(
        no_flutter.leaves.positions, full_posed.leaves.positions,
        "the leaves flutter response must change the leaf pose"
    );
    assert_ne!(
        no_flutter.leaves.positions, tree.leaves.positions,
        "the leaves must still sway when only their flutter is stopped"
    );

    // A zone phase offset shifts the motion: the same branch with a 40 degree
    // offset does not move in step with the branch without it.
    let mut phased = oak();
    phased.seed_zones();
    phased.set_zone_wind(ZoneKind::Branches, 1, Some(1.0), Some(1.0), Some(90.0));
    let mut unphased = oak();
    unphased.seed_zones();
    unphased.set_zone_wind(ZoneKind::Branches, 1, Some(1.0), Some(1.0), Some(0.0));
    let a = generate_lods(&phased, 1).remove(0);
    let b = generate_lods(&unphased, 1).remove(0);
    let mut posed_a = a.clone();
    let mut posed_b = b.clone();
    wind::apply(&mut posed_a, &wind, 0.7);
    wind::apply(&mut posed_b, &wind, 0.7);
    assert_ne!(
        posed_a.bark.positions, posed_b.bark.positions,
        "the zone phase offset must change the pose"
    );

    // One vertex seen through the reference maths: the zone multipliers scale
    // the sway linearly and a zero sway response gives no offset at all.
    let base_vertex = WindVertex {
        position: Vec3::new(1.0, 4.0, 0.5),
        pivot: Vec3::new(0.0, 3.0, 0.0),
        sway: 0.8,
        phase: 0.3,
        trunk: 0.0,
        sway_response: 1.0,
        flutter_response: 1.0,
        leaf: false,
    };
    let unit = wind::offset(&base_vertex, &wind, 0.9);
    assert!(unit.length() > 0.01);
    let half = wind::offset(
        &WindVertex {
            sway_response: 0.5,
            ..base_vertex
        },
        &wind,
        0.9,
    );
    assert!(
        (half - unit * 0.5).length() < 1e-5,
        "half the zone sway response must give half the sway"
    );
    let still = wind::offset(
        &WindVertex {
            sway_response: 0.0,
            ..base_vertex
        },
        &wind,
        0.9,
    );
    assert_eq!(
        still,
        Vec3::ZERO,
        "a zero sway response keeps the zone still"
    );

    // The shader copy of the maths agrees with the app for zone responses too.
    let shader_vertex = ShaderVertex {
        position: base_vertex.position.to_array(),
        sway: base_vertex.sway,
        phase: base_vertex.phase,
        pivot: base_vertex.pivot.to_array(),
        trunk: base_vertex.trunk,
        sway_response: 0.5,
        flutter_response: 0.0,
        leaf: false,
    };
    let shader_wind = ShaderWind {
        strength: wind.strength,
        speed: wind.speed,
        direction_degrees: wind.direction_degrees,
        gust_amount: wind.gust_amount,
        gust_scale: wind.gust_scale,
        trunk_strength: wind.trunk,
        flutter_strength: wind.flutter,
        gust_strength: wind.gust_strength,
        gust_length: wind.gust_length,
        gust_speed: wind.gust_speed,
        origin: [0.0, 0.0],
        seed: 0.0,
    };
    let shader_offset = wind_shader::offset(&shader_vertex, &shader_wind, 0.9);
    assert!(
        (Vec3::from_array(shader_offset) - half).length() < 1e-3,
        "the shader copy does not match the app for the zone response"
    );
}

#[test]
fn gusts_and_zones_reach_the_billboard_bake_and_the_wind_bake() {
    let params = oak();
    let wind = gusty_wind();
    let lods = generate_lods(&params, 2);

    // Billboard: the crossed cards carry the response channels, and a full
    // gust moves the top corner more than the steady wind does.
    let cards = billboard::bake(&lods[0], &Materials::default()).expect("bake the billboard");
    let card_mesh = &cards.mesh.leaves;
    assert_eq!(card_mesh.sway_response.len(), card_mesh.positions.len());
    assert_eq!(card_mesh.flutter_response.len(), card_mesh.positions.len());
    assert!(card_mesh.sway_response.iter().all(|value| *value == 1.0));
    assert!(card_mesh.flutter_response.iter().all(|value| *value == 1.0));

    let bounds = lods[0].bounds;
    let top = card_mesh
        .positions
        .iter()
        .enumerate()
        .max_by(|a, b| a.1[1].total_cmp(&b.1[1]))
        .map(|(index, _)| index)
        .expect("a card corner");
    let corner = WindVertex {
        position: Vec3::from_array(card_mesh.positions[top]),
        pivot: Vec3::from_array(card_mesh.pivots[top]),
        sway: card_mesh.sway[top],
        phase: card_mesh.phase[top],
        trunk: card_mesh.trunk[top],
        sway_response: card_mesh.sway_response[top],
        flutter_response: card_mesh.flutter_response[top],
        leaf: true,
    };
    assert!(corner.position.y > bounds.min.y + 1.0);
    let place = WindPlace {
        origin: [0.0, 0.0],
        seed: 0.2,
    };
    let gust_time = (0..200)
        .map(|index| index as f32 * 0.02)
        .find(|time| wind::travelling_gust(&wind, place, *time) > 0.6)
        .expect("a gusty moment");
    let calm = Wind {
        gust_strength: 0.0,
        ..wind.clone()
    };
    let gust_offset = wind::offset_place(&corner, &wind, gust_time, place);
    let calm_offset = wind::offset_place(&corner, &calm, gust_time, place);
    assert!(
        gust_offset.length() > calm_offset.length() * 1.3,
        "the billboard card must lean more in a gust: {} against {}",
        gust_offset.length(),
        calm_offset.length()
    );

    // The baked glTF clip uses the travelling gust and the zone responses.
    let bake = WindBake {
        enabled: true,
        seconds: 2.0,
        fps: 12,
    };
    let gust_clip = bake_clip(&lods[0], &wind, &bake).expect("bake the gusty clip");
    let calm_clip = bake_clip(&lods[0], &calm, &bake).expect("bake the calm clip");
    assert_ne!(
        gust_clip.rotations, calm_clip.rotations,
        "the wind bake must follow the travelling gust"
    );
    assert_eq!(gust_clip.times.first(), Some(&0.0));
    assert!(close(*gust_clip.times.last().expect("a last key"), 2.0));
    assert_eq!(
        gust_clip.rotations[0].first(),
        gust_clip.rotations[0].last(),
        "the clip still loops on itself"
    );

    let mut muting = params.clone();
    muting.seed_zones();
    muting.set_zone_wind(ZoneKind::Trunk, 0, Some(0.0), None, None);
    muting.set_zone_wind(ZoneKind::Branches, 1, Some(0.0), None, Some(60.0));
    let muted_tree = generate_lods(&muting, 1).remove(0);
    let muted_clip = bake_clip(&muted_tree, &wind, &bake).expect("bake the muted clip");
    assert_ne!(
        muted_clip.rotations, gust_clip.rotations,
        "zero zone responses must reach the wind bake"
    );
    // The trunk bone has no motion left once the trunk zone response is 0.
    for key in &muted_clip.rotations[0] {
        let rotation = glam::Quat::from_xyzw(key[0], key[1], key[2], key[3]);
        let angle = 2.0 * rotation.w.abs().clamp(-1.0, 1.0).acos();
        assert!(
            angle < 1e-3,
            "the trunk bone must stay still, got {angle} rad"
        );
    }

    // The export path with the wind bake enabled carries the settings through.
    let dir = tempfile::tempdir().expect("temp dir");
    let glb = dir.path().join("gusty.glb");
    export_gltf_with(&glb, &lods[0], &Materials::default(), &wind, &bake)
        .expect("export the gusty glb");
    let (document, _buffers, _images) = gltf::import(&glb).expect("load the glb");
    let animations: Vec<_> = document.animations().collect();
    assert_eq!(animations.len(), 1, "one baked wind clip");
    let mut has_uv4 = false;
    for mesh in document.meshes() {
        for primitive in mesh.primitives() {
            if primitive
                .attributes()
                .any(|(semantic, _)| semantic == gltf::Semantic::TexCoords(4))
            {
                has_uv4 = true;
            }
        }
    }
    assert!(has_uv4, "the exported mesh must carry TEXCOORD_4");
}

struct McpClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl McpClient {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_grove"))
            .arg("--mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("start grove --mcp");
        let stdin = child.stdin.take().expect("stdin");
        let stdout = BufReader::new(child.stdout.take().expect("stdout"));
        Self {
            child,
            stdin,
            stdout,
        }
    }

    fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
        let line = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        }))
        .expect("json");
        writeln!(self.stdin, "{line}").expect("write request");
        self.stdin.flush().expect("flush");
        let mut reply = String::new();
        self.stdout.read_line(&mut reply).expect("read response");
        serde_json::from_str(&reply).expect("response json")
    }

    fn call_tool(&mut self, id: u64, name: &str, arguments: Value) -> String {
        let response = self.request(
            id,
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        let result = &response["result"];
        assert_eq!(result["isError"], false, "tool {name} failed: {result}");
        result["content"][0]["text"]
            .as_str()
            .expect("text")
            .to_owned()
    }
}

impl Drop for McpClient {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn cli_and_mcp_take_the_gust_and_zone_settings() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene_path = dir.path().join("gusty.json");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "new",
            "--preset",
            "oak",
            "--seed",
            "3",
            "--gust-strength",
            "0.8",
            "--gust-length",
            "18",
            "--gust-speed",
            "9.5",
            "--wind-zone",
            "trunk:0.5:-:30",
            "--wind-zone",
            "branch1:0.25:0.4:-45",
            "--wind-zone",
            "leaves:-:0.2:-",
            "--out",
            scene_path.to_str().expect("path"),
        ])
        .output()
        .expect("run grove new");
    assert!(
        output.status.success(),
        "grove new failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let scene = grove::scene::load_scene(&scene_path).expect("load scene");
    assert!(close(scene.wind.gust_strength, 0.8));
    assert!(close(scene.wind.gust_length, 18.0));
    assert!(close(scene.wind.gust_speed, 9.5));

    let trunk = scene.params.zone(ZoneKind::Trunk, 0).expect("trunk zone");
    assert!(close(trunk.properties.wind_sway, 0.5));
    assert!(close(trunk.properties.wind_flutter, 1.0));
    assert!(close(trunk.properties.wind_phase, 30.0));
    let branch1 = scene
        .params
        .zone(ZoneKind::Branches, 1)
        .expect("branch 1 zone");
    assert!(close(branch1.properties.wind_sway, 0.25));
    assert!(close(branch1.properties.wind_flutter, 0.4));
    assert!(close(branch1.properties.wind_phase, -45.0));
    let leaves = scene.params.zone(ZoneKind::Leaves, 0).expect("leaves zone");
    assert!(close(leaves.properties.wind_sway, 1.0));
    assert!(close(leaves.properties.wind_flutter, 0.2));
    assert!(close(leaves.properties.wind_phase, 0.0));

    // The generated tree carries the response channels from the saved zones.
    let tree = generate(&scene.params);
    assert!(
        tree.bark
            .sway_response
            .iter()
            .any(|value| close(*value, 0.25))
    );
    assert!(
        tree.leaves
            .flutter_response
            .iter()
            .all(|value| close(*value, 0.2))
    );

    // A zone that does not exist is a clear error.
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "new",
            "--preset",
            "oak",
            "--wind-zone",
            "branch9:0.5:0.5:0",
            "--out",
            dir.path().join("bad.json").to_str().expect("path"),
        ])
        .output()
        .expect("run grove new");
    assert!(!output.status.success(), "a bad zone name must fail");
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(
        message.contains("branch9") || message.contains("Unknown wind zone"),
        "unexpected error: {message}"
    );

    // MCP: the tool schemas document the fields and new_tree applies them.
    let mut client = McpClient::start();
    let init = client.request(
        1,
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "grove-wind-test", "version": "1" },
        }),
    );
    assert_eq!(init["result"]["serverInfo"]["name"], "grove");
    let line =
        serde_json::to_string(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .unwrap();
    writeln!(client.stdin, "{line}").unwrap();
    client.stdin.flush().unwrap();

    let tools = client.request(2, "tools/list", json!({}));
    let list = tools["result"]["tools"].as_array().expect("tools");
    for tool_name in ["new_tree", "export", "render_preview", "preset_save"] {
        let tool = list
            .iter()
            .find(|tool| tool["name"] == tool_name)
            .unwrap_or_else(|| panic!("missing tool {tool_name}"));
        let props = &tool["inputSchema"]["properties"];
        for field in ["gust_strength", "gust_length", "gust_speed", "wind_zones"] {
            assert!(
                props.get(field).is_some(),
                "{tool_name} schema needs {field}"
            );
        }
    }

    let mcp_scene = dir.path().join("mcp_wind.json");
    let created = client.call_tool(
        3,
        "new_tree",
        json!({
            "preset": "oak",
            "seed": 9,
            "gust_strength": 0.7,
            "gust_length": 16,
            "gust_speed": 7.5,
            "wind_zones": [
                { "zone": "trunk", "sway": 0.4, "phase": 20 },
                { "zone": "branch2", "flutter": 0.3, "phase": -15 },
                { "zone": "leaves", "flutter": 0.0 }
            ],
            "out": mcp_scene.to_str().expect("path"),
        }),
    );
    assert!(created.contains("Created"), "{created}");
    let params: Value = serde_json::from_str(&client.call_tool(
        4,
        "get_params",
        json!({ "path": mcp_scene.to_str().expect("path") }),
    ))
    .expect("params");
    let zones = params["zones"].as_array().expect("zones");
    let zone = |name: &str| -> Value {
        zones
            .iter()
            .find(|zone| zone["name"] == name)
            .unwrap_or_else(|| panic!("missing zone {name} in {zones:?}"))
            .clone()
    };
    let trunk = zone("Trunk");
    assert!(close(
        trunk["properties"]["wind_sway"].as_f64().unwrap() as f32,
        0.4
    ));
    assert!(close(
        trunk["properties"]["wind_phase"].as_f64().unwrap() as f32,
        20.0
    ));
    let branch2 = zone("Branches 2");
    assert!(close(
        branch2["properties"]["wind_flutter"].as_f64().unwrap() as f32,
        0.3
    ));
    assert!(close(
        branch2["properties"]["wind_phase"].as_f64().unwrap() as f32,
        -15.0
    ));
    let leaves = zone("Leaves");
    assert!(close(
        leaves["properties"]["wind_flutter"].as_f64().unwrap() as f32,
        0.0
    ));

    let saved = grove::scene::load_scene(&mcp_scene).expect("load the MCP scene");
    assert!(close(saved.wind.gust_strength, 0.7));
    assert!(close(saved.wind.gust_length, 16.0));
    assert!(close(saved.wind.gust_speed, 7.5));
    assert!(close(
        saved
            .params
            .zone(ZoneKind::Branches, 2)
            .expect("branch 2 zone")
            .properties
            .wind_flutter,
        0.3
    ));
}

/// Keep the unused-import linter quiet about helpers that document intent.
#[test]
fn zone_curve_helper_and_agent_helpers_stay_available() {
    let curve = flat_curve(0.5);
    assert!(!curve.is_empty());
    let parsed = agent::parse_zone_name("Branches 3").expect("a branch zone");
    assert_eq!(parsed, (ZoneKind::Branches, 3));
    let parsed = agent::parse_zone_name("leaves").expect("the leaves zone");
    assert_eq!(parsed, (ZoneKind::Leaves, 0));
    assert!(agent::parse_zone_name("branch0").is_err());
}
