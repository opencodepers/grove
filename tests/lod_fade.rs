//! Instanced LOD crossfade: the fade band sits inside the 12 percent
//! hysteresis edges, a tree inside the band is drawn at both LOD levels
//! through the same instanced pipeline with complementary dissolve weights,
//! a tree outside it is drawn at one level, and the draw-call count does not
//! grow with the number of trees in the band. `--lod-fade` 0 is the old hard
//! switch.

use glam::{Mat4, Vec3};
use grove::model::{Materials, TreeParams, Wind};
use grove::renderer::{COLOR_FORMAT, DEPTH_FORMAT, DisplayMode, ForestGroup, SceneRenderer};
use grove::tree::forest::{
    self, BILLBOARD_LEVEL, ForestCamera, ForestParams, ForestScene, ForestSpecies, GroupPlan,
    InstanceGroup, LOD_FADE_MAX, LOD_HYSTERESIS, TreeInstance, lod_fade_targets,
    single_lod_fade_targets,
};

/// A cheap tree so the tests stay fast in a debug build.
fn light_params() -> TreeParams {
    TreeParams {
        branch_count: 2,
        children_per_split: 2,
        levels: 1,
        leaf_density: 0.12,
        radial_segments: 3,
        segments_per_branch: 2,
        ..TreeParams::default()
    }
}

/// A tree with enough branches and leaves that LOD 0 and LOD 1 are clearly
/// different pictures.
fn detailed_params() -> TreeParams {
    TreeParams {
        branch_count: 3,
        children_per_split: 3,
        levels: 2,
        leaf_density: 0.4,
        leaf_size: 0.22,
        radial_segments: 3,
        segments_per_branch: 2,
        ..TreeParams::default()
    }
}

/// A narrow, shallow stand with one species capped at LOD 1 and no
/// billboards, so every tree crosses the LOD 0 / LOD 1 switch at nearly the
/// same camera distance.
fn test_forest(lod_fade: f32) -> ForestParams {
    ForestParams {
        count: 4,
        width: 4.0,
        depth: 1.0,
        jitter: 0.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 5,
        lod_fade,
        species: vec![ForestSpecies {
            name: "test".to_owned(),
            share: 100.0,
            scale_min: 1.0,
            scale_max: 1.0,
            lod: 1,
            billboards: false,
            ..ForestSpecies::default()
        }],
        ..ForestParams::default()
    }
}

/// The camera distance at which a tree of `height` fills `fraction` of the
/// frame for a 45 degree field of view, matching `ForestCamera`.
fn distance_for(fraction: f32, height: f32) -> f32 {
    let half = 22.5_f32.to_radians();
    height / (2.0 * fraction * half.tan())
}

/// The number of trees drawn in two groups (both LOD levels) in a plan: one
/// negative partner weight per tree inside a fade band.
fn inside_trees(plan: &[GroupPlan]) -> usize {
    plan.iter()
        .filter(|group| group.species != usize::MAX)
        .map(|group| group.fades.iter().filter(|fade| **fade < 0.0).count())
        .sum()
}

/// Tree groups only: the ground draw groups carry no trees.
fn tree_groups(plan: &[GroupPlan]) -> Vec<&GroupPlan> {
    plan.iter()
        .filter(|group| group.species != usize::MAX)
        .collect()
}

/// The signed dissolve weight of each LOD level for one tree, from a plan:
/// `(level, weight)` entries, positive for the outgoing tree and negative
/// for the incoming partner.
fn weights_by_level(plan: &[GroupPlan], tree: u32) -> Vec<(usize, f32)> {
    let mut out = Vec::new();
    for group in tree_groups(plan) {
        for (index, entry) in group.instances.iter().enumerate() {
            if entry.index == tree {
                out.push((group.level, group.fades[index]));
            }
        }
    }
    out.sort_by_key(|(level, _)| *level);
    out
}

#[test]
fn the_fade_band_sits_inside_the_hysteresis_edges() {
    let params = TreeParams::default();
    let switch = params.lod_switch;
    let billboard = grove::lod::billboard_screen_size(4);
    let cap = 3usize;
    for fade in [LOD_FADE_MAX, 0.06, 0.03] {
        // Every LOD threshold: the finer level's fade toward the coarser
        // level ends at the lower hysteresis edge T * (1 - m), where
        // `level_for_stable` flips the tree; the coarser level's fade toward
        // the finer one ends at the upper edge T * (1 + m).
        for level in 1..=cap {
            let threshold = switch[level - 1];
            let width = threshold * fade;
            let camera = ForestCamera {
                eye: Vec3::ZERO,
                fov_degrees: 45.0,
                lod_switch: switch,
                billboard_size: billboard,
            };
            let height = 1.0;
            assert!(
                width <= threshold * LOD_HYSTERESIS + 1e-6,
                "the band never overruns the hysteresis width"
            );
            // Fine side: level L on its way toward the finer level L - 1.
            let edge = threshold * (1.0 + LOD_HYSTERESIS);
            let fraction = edge - width * 0.25;
            let (targets, count) =
                lod_fade_targets(level, fraction, switch, billboard, cap, true, fade);
            assert_eq!(
                count, 2,
                "level {level} fine band at {fraction} with fade {fade}"
            );
            assert_eq!(targets[0].0, level);
            assert_eq!(targets[1].0, level - 1);
            let own = targets[0].1;
            let partner = targets[1].1;
            assert!(own > 0.0 && own < 1.0, "outgoing weight {own}");
            assert!(partner < 0.0 && partner > -1.0, "partner weight {partner}");
            assert!(
                (own + (-partner) - 1.0).abs() < 1e-5,
                "the two weights must add to one: {own} and {partner}"
            );
            // Below the band the tree draws at its own level only.
            let (_, below) = lod_fade_targets(
                level,
                edge - width - 1e-4,
                switch,
                billboard,
                cap,
                true,
                fade,
            );
            assert_eq!(below, 1, "outside the band one group");
            // Just past the edge the blend is complete: only the finer level
            // is left, so the level flip a hair later changes nothing.
            let (at_edge, edge_count) =
                lod_fade_targets(level, edge + 1e-5, switch, billboard, cap, true, fade);
            assert_eq!(edge_count, 1);
            assert_eq!(at_edge[0], (level - 1, 1.0));
            // The hysteresis edges themselves did not move: the tree still
            // holds `level` at the edge distance and flips just inside it.
            let far = distance_for(edge * (1.0 - 1e-4), height);
            let near = distance_for(edge * (1.0 + 1e-4), height);
            assert_eq!(camera.level_for_stable(level, far, height), level);
            assert_eq!(camera.level_for_stable(level, near, height), level - 1);

            // Coarse side: level L on its way toward the coarser neighbour,
            // at the switch into L + 1 (or the billboard from the cap).
            let coarse_threshold = if level < cap {
                switch[level]
            } else {
                billboard
            };
            let coarse_width = coarse_threshold * fade;
            let edge = coarse_threshold * (1.0 - LOD_HYSTERESIS);
            let fraction = edge + coarse_width * 0.25;
            let (targets, count) =
                lod_fade_targets(level, fraction, switch, billboard, cap, true, fade);
            let coarse = if level < cap {
                level + 1
            } else {
                BILLBOARD_LEVEL
            };
            assert_eq!(
                count, 2,
                "level {level} coarse band at {fraction} with fade {fade}"
            );
            assert_eq!(targets[0].0, level);
            assert_eq!(targets[1].0, coarse);
            let own = targets[0].1;
            let partner = targets[1].1;
            assert!(own > 0.0 && own < 1.0 && partner < 0.0 && partner > -1.0);
            assert!((own + (-partner) - 1.0).abs() < 1e-5);
            let (at_edge, edge_count) =
                lod_fade_targets(level, edge - 1e-5, switch, billboard, cap, true, fade);
            assert_eq!(edge_count, 1);
            assert_eq!(at_edge[0], (coarse, 1.0));
            let far = distance_for(edge * (1.0 + 1e-4), height);
            let further = distance_for(edge * (1.0 - 1e-4), height);
            assert_eq!(camera.level_for_stable(level, far, height), level);
            assert_eq!(camera.level_for_stable(level, further, height), coarse);
        }
        // The billboard at its fine edge fades into the coarsest mesh.
        let width = billboard * fade;
        let edge = billboard * (1.0 + LOD_HYSTERESIS);
        let fraction = edge - width * 0.25;
        let (targets, count) = lod_fade_targets(
            BILLBOARD_LEVEL,
            fraction,
            switch,
            billboard,
            cap,
            true,
            fade,
        );
        assert_eq!(count, 2);
        assert_eq!(targets[0].0, BILLBOARD_LEVEL);
        assert_eq!(targets[1].0, cap);
        assert!(targets[0].1 > 0.0 && targets[1].1 < 0.0);
        assert!((targets[0].1 + (-targets[1].1) - 1.0).abs() < 1e-5);
        // Without a billboard the coarsest mesh has no coarse partner.
        let (targets, count) = lod_fade_targets(
            cap,
            billboard * (1.0 - LOD_HYSTERESIS) + billboard * fade * 0.25,
            switch,
            billboard,
            cap,
            false,
            fade,
        );
        assert_eq!(count, 1);
        assert_eq!(targets[0], (cap, 1.0));
    }
    // Fade 0 is the old hard switch: one group, weight 1, at every fraction.
    for level in 0..=BILLBOARD_LEVEL {
        for step in 1..100 {
            let fraction = step as f32 / 100.0;
            let (targets, count) =
                lod_fade_targets(level, fraction, switch, billboard, cap, true, 0.0);
            assert_eq!(count, 1, "fade 0 draws one level inside the band too");
            let expected = if level == BILLBOARD_LEVEL {
                BILLBOARD_LEVEL
            } else {
                level.min(cap)
            };
            assert_eq!(targets[0], (expected, 1.0));
        }
    }
    // Non-finite values give the hard switch; a huge value clamps to the
    // hysteresis width instead of overrunning it.
    let threshold = switch[0];
    let edge = threshold * (1.0 + LOD_HYSTERESIS);
    let width = threshold * LOD_FADE_MAX;
    let middle = edge - width * 0.5;
    let (_, nan_count) = lod_fade_targets(1, middle, switch, billboard, cap, true, f32::NAN);
    assert_eq!(nan_count, 1);
    let (clamped, huge_count) = lod_fade_targets(1, middle, switch, billboard, cap, true, 10.0);
    assert_eq!(huge_count, 2);
    let (reference, _) = lod_fade_targets(1, middle, switch, billboard, cap, true, LOD_FADE_MAX);
    assert_eq!(
        clamped, reference,
        "a huge fade behaves exactly like the hysteresis width"
    );
    let (_, outside) = lod_fade_targets(1, edge - width - 1e-4, switch, billboard, cap, true, 10.0);
    assert_eq!(
        outside, 1,
        "a huge fade clamps to the hysteresis width, not beyond"
    );
}

/// Sweep one tree's stored level and weights as a camera moves away from it
/// in small steps. With a fade every change of level passes through the
/// dissolve band, so the drawn levels and weights change continuously and
/// never jump from one whole level to another; with fade 0 the sweep jumps
/// straight from one whole level to the next at every threshold.
#[test]
fn the_crossfade_never_pops_and_zero_switches_hard() {
    let params = TreeParams::default();
    let switch = params.lod_switch;
    let billboard = grove::lod::billboard_screen_size(4);
    let height = 4.0;
    let camera = ForestCamera {
        eye: Vec3::ZERO,
        fov_degrees: 45.0,
        lod_switch: switch,
        billboard_size: billboard,
    };
    let sweep = |fade: f32| -> (usize, usize) {
        let mut level = 0usize;
        let mut previous: Option<Vec<(usize, f32)>> = None;
        let mut pops = 0usize;
        let mut blends = 0usize;
        // Fraction falls from 0.95 to 0.02 in 2000 steps: the camera pulls
        // away across every LOD switch and the billboard switch.
        for step in 0..=2000 {
            let fraction = 0.95 - 0.93 * step as f32 / 2000.0;
            let distance = distance_for(fraction, height);
            level = camera.level_for_stable(level, distance, height);
            let (targets, count) =
                lod_fade_targets(level, fraction, switch, billboard, 3, true, fade);
            let mut drawn = targets[..count].to_vec();
            drawn.sort_by_key(|(level, _)| *level);
            if count == 2 {
                blends += 1;
            }
            if let Some(before) = &previous {
                let before_whole = before.len() == 1 && before[0].1 == 1.0;
                let after_whole = drawn.len() == 1 && drawn[0].1 == 1.0;
                if before_whole
                    && after_whole
                    && before[0].0 != drawn[0].0
                    && before[0].0.abs_diff(drawn[0].0) <= 1
                {
                    pops += 1;
                }
            }
            previous = Some(drawn);
        }
        (pops, blends)
    };
    let (pops, blends) = sweep(LOD_FADE_MAX);
    assert!(
        blends > 20,
        "the sweep crossed fade bands: {blends} blended steps"
    );
    assert_eq!(pops, 0, "a whole-level pop inside the crossfade sweep");
    let (hard_pops, hard_blends) = sweep(0.0);
    assert_eq!(hard_blends, 0, "fade 0 never draws two levels");
    assert_eq!(
        hard_pops, 4,
        "fade 0 pops once per switch: 3 LODs and the billboard"
    );
}

#[test]
fn the_single_tree_preview_uses_the_same_dissolve_band() {
    let params = TreeParams::default();
    let switch = params.lod_switch;
    for fade in [LOD_FADE_MAX, 0.06] {
        // Finer level L just above the switch into level L + 1.
        for level in 0..3usize {
            let threshold = switch[level];
            let width = threshold * fade;
            let fraction = threshold + width * 0.25;
            let (targets, count) = single_lod_fade_targets(level, fraction, switch, 4, fade);
            assert_eq!(count, 2, "single level {level} at {fraction}");
            assert_eq!(targets[0].0, level);
            assert_eq!(targets[1].0, level + 1);
            assert!(targets[0].1 > 0.0 && targets[0].1 < 1.0);
            assert!(targets[1].1 < 0.0 && targets[1].1 > -1.0);
            assert!((targets[0].1 + (-targets[1].1) - 1.0).abs() < 1e-5);
        }
        // Coarser level L (1..4) just below its switch toward L - 1.
        for level in 1..4usize {
            let threshold = switch[level - 1];
            let width = threshold * fade;
            let fraction = threshold - width * 0.25;
            let (targets, count) = single_lod_fade_targets(level, fraction, switch, 4, fade);
            assert_eq!(count, 2, "single level {level} at {fraction}");
            assert_eq!(targets[0].0, level);
            assert_eq!(targets[1].0, level - 1);
            assert!(targets[0].1 > 0.0 && targets[0].1 < 1.0);
            assert!(targets[1].1 < 0.0 && targets[1].1 > -1.0);
            assert!((targets[0].1 + (-targets[1].1) - 1.0).abs() < 1e-5);
        }
        // The weights are continuous across the hard-switch boundary: at the
        // first threshold both sides agree on half and half.
        let threshold = switch[0];
        let (fine, fine_count) = single_lod_fade_targets(0, threshold, switch, 4, fade);
        let (coarse, coarse_count) = single_lod_fade_targets(1, threshold - 1e-5, switch, 4, fade);
        assert_eq!((fine_count, coarse_count), (2, 2));
        assert!(
            (fine[0].1 - 0.5).abs() < 1e-3,
            "half at the switch: {}",
            fine[0].1
        );
        assert!(
            (coarse[0].1 - 0.5).abs() < 1e-3,
            "half on the other side: {}",
            coarse[0].1
        );
        assert_eq!(fine[1].0, 1);
        assert_eq!(coarse[1].0, 0);
        // Far above and far below every switch one level is drawn whole.
        let (targets, count) = single_lod_fade_targets(0, 0.95, switch, 4, fade);
        assert_eq!(count, 1);
        assert_eq!(targets[0], (0, 1.0));
        let (targets, count) = single_lod_fade_targets(3, 0.01, switch, 4, fade);
        assert_eq!(count, 1);
        assert_eq!(targets[0], (3, 1.0));
    }
    // Fade 0 keeps the hard switch on every fraction.
    for step in 0..100 {
        let fraction = step as f32 / 100.0;
        for level in 0..4usize {
            let (targets, count) = single_lod_fade_targets(level, fraction, switch, 4, 0.0);
            assert_eq!(count, 1);
            assert_eq!(targets[0], (level, 1.0));
        }
    }
}

#[test]
fn the_scene_plan_draws_two_levels_inside_a_band_and_one_outside() {
    let params = light_params();
    let forest = test_forest(LOD_FADE_MAX);
    assert_eq!(forest.lod_fade, LOD_FADE_MAX);
    let start = ForestCamera::new(Vec3::new(0.0, 4.0, 34.0), 45.0, &params, 4);
    let mut scene = ForestScene::build(&params, &forest, 1.0, &start, None);
    assert_eq!(scene.len(), 4);
    let far_camera = ForestCamera::new(Vec3::new(0.0, 4.0, 40.0), 45.0, &params, 4);
    scene.relevel(&far_camera);
    let mut best_inside = 0usize;
    let mut band_eye = None;
    let mut outside_eye = None;
    let mut z = 40.0f32;
    while z > 4.0 {
        let eye = Vec3::new(0.0, 4.0, z);
        let camera = ForestCamera::new(eye, 45.0, &params, 4);
        scene.relevel(&camera);
        let plan = scene.group_plan(eye);
        let inside = inside_trees(&plan);
        if inside > best_inside {
            best_inside = inside;
            band_eye = Some(eye);
        }
        if inside == 0
            && outside_eye.is_none()
            && tree_groups(&plan)
                .iter()
                .all(|group| group.level <= 1 && group.instances.len() == 4)
        {
            outside_eye = Some(eye);
        }
        z -= 0.05;
    }
    assert!(
        best_inside >= 2,
        "the sweep crossed a fade band with trees in it: best {best_inside}"
    );
    let band_eye = band_eye.expect("band camera");
    let outside_eye = outside_eye.expect("outside camera");

    // Inside the band: each tree inside it sits in two groups, one at its
    // own level with a positive weight and one at the neighbouring level with
    // the complementary negative weight; trees outside it sit in one group.
    scene.relevel(&far_camera);
    let band_camera = ForestCamera::new(band_eye, 45.0, &params, 4);
    scene.relevel(&band_camera);
    let plan = scene.group_plan(band_eye);
    let inside = inside_trees(&plan);
    assert_eq!(inside, best_inside);
    assert_eq!(
        plan.iter()
            .filter(|group| group.species != usize::MAX)
            .count(),
        2
    );
    let mut entries = 0usize;
    for tree in 0..4u32 {
        let weights = weights_by_level(&plan, tree);
        entries += weights.len();
        match weights.len() {
            1 => assert_eq!(weights[0].1, 1.0, "a tree outside every band draws whole"),
            2 => {
                assert_eq!(weights[0].0.abs_diff(weights[1].0), 1);
                let positive = weights
                    .iter()
                    .find(|(_, fade)| *fade > 0.0)
                    .expect("outgoing weight");
                let negative = weights
                    .iter()
                    .find(|(_, fade)| *fade < 0.0)
                    .expect("partner weight");
                assert!(positive.1 < 1.0, "outgoing weight {}", positive.1);
                assert!(negative.1 > -1.0, "partner weight {}", negative.1);
                assert!((positive.1 + (-negative.1) - 1.0).abs() < 1e-5);
            }
            other => panic!("tree {tree} has {other} draw entries"),
        }
    }
    assert_eq!(entries, 4 + inside);
    // The instance groups carry the same fades as the plan.
    let groups = scene.instance_groups(band_eye);
    for group in &groups {
        let planned = plan
            .iter()
            .find(|planned| planned.name == group.name)
            .expect("every group is in the plan");
        assert_eq!(group.instances, planned.instances);
        assert_eq!(group.fades, planned.fades);
        assert_eq!(group.fades.len(), group.instances.len());
    }
    let report = scene.perf_report(band_eye);
    assert_eq!(report.instance_bytes, (4 + inside) * forest::INSTANCE_BYTES);
    // Draw calls stay flat: two species groups (LOD 0 and LOD 1), two parts
    // each, however many trees are blended in the band.
    let species_groups = groups
        .iter()
        .filter(|group| group.species != usize::MAX)
        .count();
    assert_eq!(species_groups, 2);
    let parts: usize = groups.iter().map(|group| group.draw_calls()).sum();
    assert_eq!(report.draw_calls, parts);
    assert_eq!(report.draw_calls, species_groups * 2);
    // Every tree in the band adds instances to the two existing groups, not
    // draw calls: the crossfade scene costs no more calls than the hard-switch
    // scene with the same species groups, and half of one call per tree.
    assert!(
        report.draw_calls * 2 <= report.draw_calls_one_per_tree,
        "{} draw calls for {} trees in {} groups, one call per tree would be {}",
        report.draw_calls,
        report.trees,
        report.groups,
        report.draw_calls_one_per_tree
    );

    // Outside every band: one group per tree, weight 1, and the fade scene
    // builds exactly the hard-switch plan (draw calls and instances equal).
    let outside_camera = ForestCamera::new(outside_eye, 45.0, &params, 4);
    let fade_scene = ForestScene::build(
        &params,
        &test_forest(LOD_FADE_MAX),
        1.0,
        &outside_camera,
        None,
    );
    let hard_scene = ForestScene::build(&params, &test_forest(0.0), 1.0, &outside_camera, None);
    let fade_plan = fade_scene.group_plan(outside_eye);
    let hard_plan = hard_scene.group_plan(outside_eye);
    assert_eq!(inside_trees(&fade_plan), 0);
    assert_eq!(
        fade_plan, hard_plan,
        "outside a band the crossfade plan is the hard-switch plan"
    );
    let fade_report = fade_scene.perf_report(outside_eye);
    let hard_report = hard_scene.perf_report(outside_eye);
    assert_eq!(fade_report.instance_bytes, 4 * forest::INSTANCE_BYTES);
    assert_eq!(fade_report.draw_calls, hard_report.draw_calls);
    assert_eq!(fade_report.groups, hard_report.groups);
}

const FRAME: [u32; 2] = [320, 200];

struct Targets {
    color: eframe::wgpu::Texture,
    _depth: eframe::wgpu::Texture,
    color_view: eframe::wgpu::TextureView,
    depth_view: eframe::wgpu::TextureView,
}

fn make_targets(device: &eframe::wgpu::Device) -> Targets {
    let color = device.create_texture(&eframe::wgpu::TextureDescriptor {
        label: Some("lod fade colour"),
        size: eframe::wgpu::Extent3d {
            width: FRAME[0],
            height: FRAME[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: eframe::wgpu::TextureDimension::D2,
        format: COLOR_FORMAT,
        usage: eframe::wgpu::TextureUsages::RENDER_ATTACHMENT
            | eframe::wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let color_view = color.create_view(&eframe::wgpu::TextureViewDescriptor::default());
    let depth = device.create_texture(&eframe::wgpu::TextureDescriptor {
        label: Some("lod fade depth"),
        size: eframe::wgpu::Extent3d {
            width: FRAME[0],
            height: FRAME[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: eframe::wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: eframe::wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let depth_view = depth.create_view(&eframe::wgpu::TextureViewDescriptor::default());
    Targets {
        color,
        _depth: depth,
        color_view,
        depth_view,
    }
}

fn draw_frame(
    rs: &eframe::egui_wgpu::RenderState,
    renderer: &mut SceneRenderer,
    targets: &Targets,
    view_proj: Mat4,
    materials: &Materials,
) -> Vec<u8> {
    renderer.set_forest_wind(
        &rs.queue,
        &Wind {
            strength: 0.0,
            ..Wind::default()
        },
        0.0,
    );
    renderer.draw(
        &rs.device,
        &rs.queue,
        view_proj,
        materials,
        DisplayMode::Lit,
        true,
        &targets.color_view,
        &targets.depth_view,
        grove::gpu::Backdrop::Transparent,
        None,
        true,
        false,
        None,
    );
    rs.device
        .poll(eframe::wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes the frame");
    grove::gpu::read_texture(&rs.device, &rs.queue, &targets.color, FRAME)
        .expect("read the frame")
        .into_raw()
}

/// The dissolve noise, copied from `lod_visible` in src/renderer.rs:
/// interleaved gradient noise in framebuffer pixels.
fn fract32(value: f32) -> f32 {
    value - value.floor()
}

fn lod_noise(x: f32, y: f32) -> f32 {
    let dot = x * 0.06711056f32 + y * 0.00583715f32;
    fract32(52.982_918_f32 * fract32(dot))
}

fn opaque(pixel: &[u8]) -> bool {
    pixel[3] > 0
}

/// Check a blended frame against the two whole-level frames pixel by pixel:
/// where the dissolve noise is below `weight` the frame must equal the
/// outgoing level, where it is above `weight` it must equal the incoming
/// partner. The outgoing and incoming masks partition the pixels, so both
/// LODs are drawn and neither is drawn whole.
fn check_dissolve(
    name: &str,
    outgoing: &[u8],
    partner: &[u8],
    blended: &[u8],
    weight: f32,
) -> (usize, usize) {
    let mut from_outgoing = 0usize;
    let mut from_partner = 0usize;
    let mut mismatches = 0usize;
    let mut opaque_blended = 0usize;
    for y in 0..FRAME[1] {
        for x in 0..FRAME[0] {
            let offset = ((y * FRAME[0] + x) * 4) as usize;
            let pixel = &blended[offset..offset + 4];
            if opaque(pixel) {
                opaque_blended += 1;
            }
            let noise = lod_noise(x as f32 + 0.5, y as f32 + 0.5);
            if (noise - weight).abs() < 1e-4 {
                // Boundary pixels can fall on either side of the comparison
                // by a last-bit rounding difference between the shader and
                // this replica.
                continue;
            }
            let expected = if noise < weight {
                &outgoing[offset..offset + 4]
            } else {
                &partner[offset..offset + 4]
            };
            if expected != pixel {
                mismatches += 1;
            } else if opaque(expected) {
                if noise < weight {
                    from_outgoing += 1;
                } else {
                    from_partner += 1;
                }
            }
        }
    }
    assert!(
        opaque_blended > 500,
        "{name}: the blended tree is almost empty: {opaque_blended} opaque pixels"
    );
    assert!(
        from_outgoing > 200,
        "{name}: outgoing LOD pixels {from_outgoing}"
    );
    assert!(
        from_partner > 200,
        "{name}: incoming LOD pixels {from_partner}"
    );
    assert_eq!(
        mismatches, 0,
        "{name}: {mismatches} blended pixels do not match the mask at weight {weight}"
    );
    (from_outgoing, from_partner)
}

fn count_differences(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4)
        .zip(b.chunks(4))
        .filter(|(left, right)| left != right)
        .count()
}

fn to_forest_group(
    group: &InstanceGroup,
    instances: Vec<TreeInstance>,
    fades: Vec<f32>,
) -> ForestGroup {
    ForestGroup {
        name: group.name.clone(),
        bark: group.bark.clone(),
        leaves: group.leaves.clone(),
        cards: group.cards.clone(),
        materials: group.materials.clone(),
        card_texture: group.card_texture.clone(),
        instances,
        fades,
    }
}

fn scene_to_forest_groups(scene: &ForestScene, eye: Vec3) -> Vec<ForestGroup> {
    scene
        .instance_groups(eye)
        .into_iter()
        .map(|group| ForestGroup {
            name: group.name,
            bark: group.bark,
            leaves: group.leaves,
            cards: group.cards,
            materials: group.materials,
            card_texture: group.card_texture,
            instances: group.instances,
            fades: group.fades,
        })
        .collect()
}

/// Sweep the camera toward the test stand and return `(band_eye, outside_eye)`:
/// the camera with the most trees inside a fade band, and a camera where
/// every tree is outside every band and only LOD 0 and LOD 1 exist.
fn band_and_outside_eyes(scene: &mut ForestScene, params: &TreeParams) -> (Vec3, Vec3) {
    let far = Vec3::new(0.0, 4.0, 40.0);
    scene.relevel(&ForestCamera::new(far, 45.0, params, 4));
    let mut best_inside = 0usize;
    let mut band_eye = None;
    let mut outside_eye = None;
    let mut z = 40.0f32;
    while z > 4.0 {
        let eye = Vec3::new(0.0, 4.0, z);
        let camera = ForestCamera::new(eye, 45.0, params, 4);
        scene.relevel(&camera);
        let plan = scene.group_plan(eye);
        let inside = inside_trees(&plan);
        if inside > best_inside {
            best_inside = inside;
            band_eye = Some(eye);
        }
        if inside == 0
            && outside_eye.is_none()
            && tree_groups(&plan)
                .iter()
                .all(|group| group.level <= 1 && group.instances.len() == 4)
        {
            outside_eye = Some(eye);
        }
        z -= 0.05;
    }
    assert!(
        best_inside >= 2,
        "sweep found a band with {best_inside} trees"
    );
    let band_eye = band_eye.expect("band camera");
    // Approach the band from the far side again, so the stored level is the
    // one that fades there, exactly as a camera moving in would see it.
    scene.relevel(&ForestCamera::new(far, 45.0, params, 4));
    scene.relevel(&ForestCamera::new(band_eye, 45.0, params, 4));
    (band_eye, outside_eye.expect("outside camera"))
}

#[test]
fn the_gpu_dissolve_draws_both_lods_inside_the_band_and_one_outside() {
    let Ok(rs) = grove::gpu::headless_render_state() else {
        eprintln!("skipping the LOD crossfade GPU test: no adapter");
        return;
    };
    let params = detailed_params();
    let materials = Materials::default();
    let targets = make_targets(&rs.device);
    let mut renderer = SceneRenderer::new(&rs.device, &rs.queue);

    // The forest pipeline's dissolve, on one canonical LOD pair drawn from
    // the real forest groups.
    let forest = test_forest(LOD_FADE_MAX);
    let start = ForestCamera::new(Vec3::new(0.0, 4.0, 34.0), 45.0, &params, 4);
    let mut scene = ForestScene::build(&params, &forest, 1.0, &start, None);
    let (band_eye, outside_eye) = band_and_outside_eyes(&mut scene, &params);
    let band_camera = ForestCamera::new(band_eye, 45.0, &params, 4);
    scene.relevel(&band_camera);
    let band_plan = scene.group_plan(band_eye);
    let band_groups = scene.instance_groups(band_eye);
    let level0 = band_groups
        .iter()
        .find(|group| group.species != usize::MAX && group.level == 0)
        .expect("a level 0 group in the band");
    let level1 = band_groups
        .iter()
        .find(|group| group.species != usize::MAX && group.level == 1)
        .expect("a level 1 group in the band");
    let instance = level0.instances[0];
    let origin = instance.origin();
    let height = level0
        .bark
        .positions
        .iter()
        .chain(level0.leaves.positions.iter())
        .map(|p| p[1])
        .fold(0.0f32, f32::max)
        .max(1.0);
    let eye = origin + Vec3::new(0.0, height * 0.6, height * 1.9);
    let target = origin + Vec3::new(0.0, height * 0.45, 0.0);
    let view_proj = Mat4::perspective_rh(45.0f32.to_radians(), 320.0 / 200.0, 0.1, 500.0)
        * Mat4::look_at_rh(eye, target, Vec3::Y);

    let level0_group = to_forest_group(level0, vec![instance], vec![1.0]);
    let level1_group = to_forest_group(level1, vec![instance], vec![1.0]);
    renderer.upload_forest(&rs.device, &rs.queue, std::slice::from_ref(&level0_group));
    let frame_a = draw_frame(&rs, &mut renderer, &targets, view_proj, &materials);
    assert_eq!(renderer.draw_calls(), 2, "one LOD draws two parts");
    renderer.upload_forest(&rs.device, &rs.queue, std::slice::from_ref(&level1_group));
    let frame_b = draw_frame(&rs, &mut renderer, &targets, view_proj, &materials);
    assert_eq!(renderer.draw_calls(), 2);
    let opaque_a = frame_a.chunks(4).filter(|pixel| opaque(pixel)).count();
    let opaque_b = frame_b.chunks(4).filter(|pixel| opaque(pixel)).count();
    assert!(opaque_a > 500, "level 0 tree covers {opaque_a} pixels");
    assert!(opaque_b > 500, "level 1 tree covers {opaque_b} pixels");
    let different = count_differences(&frame_a, &frame_b);
    assert!(
        different > 50,
        "the two LOD meshes are visibly different: {different} pixels differ, opaque {opaque_a} / {opaque_b}"
    );
    // Both LODs inside the band: weights +w and -(1 - w).
    for weight in [0.5f32, 0.25, 0.75] {
        let groups = [
            to_forest_group(level0, vec![instance], vec![weight]),
            to_forest_group(level1, vec![instance], vec![-(1.0 - weight)]),
        ];
        renderer.upload_forest(&rs.device, &rs.queue, &groups);
        let blended = draw_frame(&rs, &mut renderer, &targets, view_proj, &materials);
        assert_eq!(
            renderer.draw_calls(),
            4,
            "two LOD levels draw the same two parts each, one call per part"
        );
        check_dissolve("forest dissolve", &frame_a, &frame_b, &blended, weight);
    }
    // A weight-only update in place, no mesh upload: the same groups now
    // dissolve half and half.
    renderer.upload_forest(
        &rs.device,
        &rs.queue,
        &[
            to_forest_group(level0, vec![instance], vec![1.0]),
            to_forest_group(level1, vec![instance], vec![0.0]),
        ],
    );
    let _ = draw_frame(&rs, &mut renderer, &targets, view_proj, &materials);
    let plan = vec![
        GroupPlan {
            species: 0,
            level: 0,
            view: 0,
            variant: 0,
            name: level0_group.name.clone(),
            instances: vec![instance],
            fades: vec![0.5],
        },
        GroupPlan {
            species: 0,
            level: 1,
            view: 0,
            variant: 0,
            name: level1_group.name.clone(),
            instances: vec![instance],
            fades: vec![-0.5],
        },
    ];
    assert!(renderer.update_forest_fades(&rs.device, &rs.queue, &plan));
    let blended = draw_frame(&rs, &mut renderer, &targets, view_proj, &materials);
    assert_eq!(renderer.draw_calls(), 4);
    check_dissolve("in-place weight update", &frame_a, &frame_b, &blended, 0.5);

    // The real forest scene at the band camera: the GPU issues the plan's
    // flat call count, and the scene draws both LOD groups.
    let band_forest_groups = scene_to_forest_groups(&scene, band_eye);
    let report = scene.perf_report(band_eye);
    let band_view = Mat4::perspective_rh(45.0f32.to_radians(), 320.0 / 200.0, 0.1, 500.0)
        * Mat4::look_at_rh(band_eye, Vec3::new(0.0, 2.5, 0.0), Vec3::Y);
    renderer.upload_forest(&rs.device, &rs.queue, &band_forest_groups);
    let band_frame = draw_frame(&rs, &mut renderer, &targets, band_view, &materials);
    assert_eq!(
        renderer.draw_calls() as usize,
        report.draw_calls,
        "the GPU draws the plan's flat call count, not one call per tree in the band"
    );
    assert!(
        band_frame.chunks(4).filter(|pixel| opaque(pixel)).count() > 800,
        "the band forest drew something"
    );
    assert!(inside_trees(&band_plan) >= 2);

    // Outside the band: the freshly built crossfade scene has exactly the
    // hard-switch plan, one group entry per tree, and renders the identical
    // image with identical draw calls.
    let outside_camera = ForestCamera::new(outside_eye, 45.0, &params, 4);
    let fade_scene = ForestScene::build(
        &params,
        &test_forest(LOD_FADE_MAX),
        1.0,
        &outside_camera,
        None,
    );
    let hard_scene = ForestScene::build(&params, &test_forest(0.0), 1.0, &outside_camera, None);
    let outside_plan = fade_scene.group_plan(outside_eye);
    assert_eq!(inside_trees(&outside_plan), 0);
    assert_eq!(
        outside_plan
            .iter()
            .filter(|group| group.species != usize::MAX)
            .map(|group| group.instances.len())
            .sum::<usize>(),
        4,
        "one group entry per tree outside the band"
    );
    let outside_view = Mat4::perspective_rh(45.0f32.to_radians(), 320.0 / 200.0, 0.1, 500.0)
        * Mat4::look_at_rh(outside_eye, Vec3::new(0.0, 2.5, 0.0), Vec3::Y);
    renderer.upload_forest(
        &rs.device,
        &rs.queue,
        &scene_to_forest_groups(&fade_scene, outside_eye),
    );
    let outside_frame = draw_frame(&rs, &mut renderer, &targets, outside_view, &materials);
    let outside_calls = renderer.draw_calls();
    assert_eq!(
        outside_calls as usize,
        fade_scene.perf_report(outside_eye).draw_calls
    );
    renderer.upload_forest(
        &rs.device,
        &rs.queue,
        &scene_to_forest_groups(&hard_scene, outside_eye),
    );
    let hard_frame = draw_frame(&rs, &mut renderer, &targets, outside_view, &materials);
    assert_eq!(renderer.draw_calls(), outside_calls);
    assert_eq!(
        outside_frame, hard_frame,
        "outside every fade band the crossfade scene draws exactly the old hard-switch image"
    );
    assert!(
        outside_frame
            .chunks(4)
            .filter(|pixel| opaque(pixel))
            .count()
            > 300
    );
}

/// The single tree's instanced viewport path uses the same dissolve: one
/// `upload_single_tree` group outside the band, two LOD groups inside it,
/// each one instanced draw per material part, with the same noise mask.
#[test]
fn the_gpu_single_tree_dissolve_uses_the_same_path() {
    let Ok(rs) = grove::gpu::headless_render_state() else {
        eprintln!("skipping the single-tree LOD crossfade GPU test: no adapter");
        return;
    };
    let params = detailed_params();
    let materials = Materials::default();
    let lods = grove::generator::generate_lods_with_materials(&params, 3, 1.0, &materials);
    let lods = &lods[1..3];
    let cards = grove::mesh::TreeMesh::default();
    let targets = make_targets(&rs.device);
    let mut renderer = SceneRenderer::new(&rs.device, &rs.queue);
    let height = lods[0].bounds.size().y.max(1.0);
    let eye = Vec3::new(0.0, height * 0.55, height * 1.9);
    let target = Vec3::new(0.0, height * 0.45, 0.0);
    let view_proj = Mat4::perspective_rh(45.0f32.to_radians(), 320.0 / 200.0, 0.1, 500.0)
        * Mat4::look_at_rh(eye, target, Vec3::Y);

    renderer.upload_single_tree_lods(
        &rs.device,
        &rs.queue,
        &[(&lods[0], 1.0)],
        &cards,
        &materials,
        11,
    );
    assert!(
        !renderer.set_single_fade(&rs.queue, 0.5, Some(-0.5)),
        "no partner group is loaded yet"
    );
    let frame_a = draw_frame(&rs, &mut renderer, &targets, view_proj, &materials);
    assert_eq!(renderer.draw_calls(), 2, "the single tree draws two parts");
    renderer.upload_single_tree_lods(
        &rs.device,
        &rs.queue,
        &[(&lods[1], 1.0)],
        &cards,
        &materials,
        11,
    );
    let frame_b = draw_frame(&rs, &mut renderer, &targets, view_proj, &materials);
    assert_eq!(renderer.draw_calls(), 2);
    assert!(frame_a.chunks(4).filter(|pixel| opaque(pixel)).count() > 500);
    assert!(frame_b.chunks(4).filter(|pixel| opaque(pixel)).count() > 500);
    let different = count_differences(&frame_a, &frame_b);
    assert!(
        different > 100,
        "the two single-tree LOD meshes are visibly different: {different} pixels differ"
    );

    // Weight 1 on the outgoing level and -1 on the partner keeps only the
    // outgoing level; the partner is discarded completely.
    renderer.upload_single_tree_lods(
        &rs.device,
        &rs.queue,
        &[(&lods[0], 1.0), (&lods[1], -1.0)],
        &cards,
        &materials,
        11,
    );
    let only_a = draw_frame(&rs, &mut renderer, &targets, view_proj, &materials);
    assert_eq!(
        only_a,
        frame_a,
        "weight -1 must discard the partner entirely: opaque {} vs {}",
        only_a.chunks(4).filter(|pixel| opaque(pixel)).count(),
        frame_a.chunks(4).filter(|pixel| opaque(pixel)).count()
    );
    renderer.upload_single_tree_lods(
        &rs.device,
        &rs.queue,
        &[(&lods[0], -1.0), (&lods[1], 1.0)],
        &cards,
        &materials,
        11,
    );
    let only_b = draw_frame(&rs, &mut renderer, &targets, view_proj, &materials);
    assert_eq!(
        only_b,
        frame_b,
        "weight -1 must discard the outgoing level entirely: opaque {} vs {}",
        only_b.chunks(4).filter(|pixel| opaque(pixel)).count(),
        frame_b.chunks(4).filter(|pixel| opaque(pixel)).count()
    );
    // Inside the band: the two LOD draws, half and half, four instanced calls.
    renderer.upload_single_tree_lods(
        &rs.device,
        &rs.queue,
        &[(&lods[0], 0.5), (&lods[1], -0.5)],
        &cards,
        &materials,
        11,
    );
    let blended = draw_frame(&rs, &mut renderer, &targets, view_proj, &materials);
    assert_eq!(
        renderer.draw_calls(),
        4,
        "both LODs, one call per part each"
    );
    check_dissolve("single tree dissolve", &frame_a, &frame_b, &blended, 0.5);
    // An in-place weight update without any mesh upload.
    assert!(renderer.set_single_fade(&rs.queue, 0.25, Some(-0.75)));
    let weighted = draw_frame(&rs, &mut renderer, &targets, view_proj, &materials);
    assert_eq!(renderer.draw_calls(), 4);
    check_dissolve(
        "single tree in-place weights",
        &frame_a,
        &frame_b,
        &weighted,
        0.25,
    );
    // Leaving the band drops the partner group: one level, two calls.
    renderer.upload_single_tree_lods(
        &rs.device,
        &rs.queue,
        &[(&lods[0], 1.0)],
        &cards,
        &materials,
        11,
    );
    let whole = draw_frame(&rs, &mut renderer, &targets, view_proj, &materials);
    assert_eq!(renderer.draw_calls(), 2);
    assert_eq!(
        whole, frame_a,
        "outside the band the single tree draws one LOD whole"
    );
}
