//! Large-forest performance: instanced draw groups, incremental tile rebuilds
//! and LOD hysteresis by distance.

use glam::Vec3;
use grove::lod::LOD_COUNT;
use grove::model::{Materials, TreeParams};
use grove::species::{SeedMode, SpeciesFile, Variation};
use grove::tree::forest::{
    self, BILLBOARD_LEVEL, ForestCamera, ForestParams, ForestScene, ForestSpecies, ForestVariation,
    LOD_HYSTERESIS,
};
use grove::tree::paint::{self, PaintBrush, PaintMode, PaintStroke};
use std::collections::BTreeSet;

/// A cheap tree so a 500-tree build stays fast in a debug test.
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

fn fingerprint(mesh: &grove::mesh::TreeMesh) -> u64 {
    let mut value = 0xcbf2_9ce4_8422_2325u64;
    for position in &mesh.bark.positions {
        for channel in position {
            value = (value ^ u64::from(channel.to_bits())).wrapping_mul(0x100_0000_01b3);
        }
    }
    for index in &mesh.bark.indices {
        value = (value ^ u64::from(*index)).wrapping_mul(0x100_0000_01b3);
    }
    value
}

#[test]
fn five_hundred_trees_draw_in_an_order_of_magnitude_fewer_calls() {
    let params = light_params();
    let forest = ForestParams {
        count: 500,
        width: 110.0,
        depth: 90.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 7,
        // The hard switch: one group per tree. The crossfade band is proved
        // in tests/lod_fade.rs.
        lod_fade: 0.0,
        ..ForestParams::default()
    };
    let camera = ForestCamera::new(Vec3::new(0.0, 14.0, 78.0), 55.0, &params, 4);
    let scene = ForestScene::build(&params, &forest, 1.0, &camera, None);
    assert_eq!(scene.len(), 500);

    let report = scene.perf_report(camera.eye);
    assert_eq!(report.trees, 500);
    assert_eq!(report.groups, scene.instance_groups(camera.eye).len());
    assert!(
        report.groups <= 10,
        "one species and four LODs plus billboards need few groups: {}",
        report.groups
    );
    assert!(
        report.draw_calls <= 20,
        "instanced draw calls: {}",
        report.draw_calls
    );
    assert!(
        report.draw_calls * 10 <= report.draw_calls_one_per_tree,
        "{} instanced calls against {} one-per-tree calls is not an order of magnitude",
        report.draw_calls,
        report.draw_calls_one_per_tree
    );
    assert!(
        report.draw_calls_one_per_tree >= 1000,
        "one draw call per tree with bark, roots and leaves is at least 1000 for 500 trees: {}",
        report.draw_calls_one_per_tree
    );
    assert!(report.saved_factor() >= 10.0, "{}x", report.saved_factor());
    assert_eq!(report.instance_bytes, 500 * forest::INSTANCE_BYTES);

    // Every tree is in exactly one group, each group has one shared mesh and
    // an instance buffer with its own transform, tint and wind place.
    let groups = scene.instance_groups(camera.eye);
    let mut seen = BTreeSet::new();
    let mut total = 0usize;
    for group in &groups {
        assert!(!group.instances.is_empty());
        assert!(group.draw_calls() >= 1 && group.draw_calls() <= 2);
        for instance in &group.instances {
            assert!(seen.insert(instance.index), "tree {} twice", instance.index);
            assert_eq!(instance.species as usize, group.species);
        }
        total += group.instances.len();
    }
    assert_eq!(total, 500);
    let keys: BTreeSet<(usize, usize, usize)> = groups
        .iter()
        .map(|group| (group.species, group.level, group.view))
        .collect();
    assert_eq!(keys.len(), groups.len(), "one group per species and LOD");

    // Scaling the species count scales the groups, not the calls per tree.
    let mut mixed = forest.clone();
    mixed.species = vec![
        ForestSpecies::from_definition(
            SpeciesFile::from_plant("Oak", &params, &Materials::default()),
            50.0,
        ),
        ForestSpecies::from_definition(
            SpeciesFile::from_plant("Birch", &params, &Materials::default()),
            50.0,
        ),
    ];
    let mixed_scene = ForestScene::build(&params, &mixed, 1.0, &camera, None);
    let mixed_report = mixed_scene.perf_report(camera.eye);
    assert_eq!(mixed_report.trees, 500);
    assert_eq!(mixed_report.species, 2);
    assert!(
        mixed_report.draw_calls <= 2 * 20,
        "two species draw calls: {}",
        mixed_report.draw_calls
    );
    assert!(
        mixed_report.draw_calls * 10 <= mixed_report.draw_calls_one_per_tree,
        "mixed forest: {} against {}",
        mixed_report.draw_calls,
        mixed_report.draw_calls_one_per_tree
    );
}

#[test]
fn a_one_species_change_rebuilds_only_trees_in_the_changed_tiles() {
    let base = light_params();
    let oak = SpeciesFile::from_plant("Oak", &base, &Materials::default());
    let mut birch_params = base.clone();
    birch_params.leaf_density = 0.2;
    let birch = SpeciesFile::from_plant("Birch", &birch_params, &Materials::default());
    let forest = ForestParams {
        count: 80,
        width: 48.0,
        depth: 48.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 11,
        species: vec![
            ForestSpecies::from_definition(oak.clone(), 50.0),
            ForestSpecies::from_definition(birch.clone(), 50.0),
        ],
        ..ForestParams::default()
    };
    let camera = ForestCamera::new(Vec3::new(0.0, 10.0, 46.0), 50.0, &base, 4);
    let materials = Materials::default();
    let variation = ForestVariation {
        variation: Variation::small(),
        seed_mode: SeedMode::Fixed,
        individual_offset: 0,
    };
    let mut scene = ForestScene::build_with_variation_and_materials(
        &base,
        &materials,
        &forest,
        &variation,
        1.0,
        &camera,
        &[None, None],
    );
    let before: Vec<u64> = scene
        .trees
        .iter()
        .map(|tree| fingerprint(&tree.mesh))
        .collect();
    let species_one = forest::instances(&forest)
        .iter()
        .filter(|tree| tree.species == 1)
        .count();
    assert!(species_one > 0 && species_one < 80);
    let tiles: BTreeSet<(i32, i32)> = forest::instances(&forest)
        .iter()
        .filter(|tree| tree.species == 1)
        .map(|tree| paint::tile_key(tree.position))
        .collect();
    assert!(
        !tiles.is_empty(),
        "the changed species covers some 8 m tiles"
    );

    // Change only the birch species definition, then rebuild only its tiles
    // and only its trees.
    let mut changed = forest.clone();
    let mut new_birch_params = base.clone();
    new_birch_params.leaf_density = 0.45;
    new_birch_params.branch_count = 3;
    new_birch_params.seed = 99;
    changed.species[1] = ForestSpecies::from_definition(
        SpeciesFile::from_plant("Birch", &new_birch_params, &Materials::default()),
        50.0,
    );
    let report = scene.rebuild_tiles(
        &base,
        &materials,
        &changed,
        Some(&variation),
        1.0,
        &camera,
        &tiles,
        Some(1),
    );
    assert_eq!(report.tiles, tiles.len());
    assert_eq!(
        report.trees_rebuilt, species_one,
        "only the trees of the changed species are rebuilt"
    );
    assert!(report.trees_rebuilt < scene.len());
    let mut changed_birch = 0usize;
    for (index, tree) in scene.trees.iter().enumerate() {
        let after = fingerprint(&tree.mesh);
        if tree.instance.species == 0 {
            assert_eq!(after, before[index], "an oak tree was rebuilt");
        } else {
            assert!(
                tiles.contains(&paint::tile_key(tree.instance.position)),
                "a birch tree outside the changed tiles was rebuilt"
            );
            if after != before[index] {
                changed_birch += 1;
            }
        }
    }
    assert!(
        changed_birch > 0,
        "the changed birch definition must change the birch meshes"
    );

    // A variation seed change touches every tile and rebuilds every tree once.
    let mut moved = variation;
    moved.variation.seed = moved.variation.seed.wrapping_add(17);
    moved.variation.trunk_height = 0.2;
    let all_tiles: BTreeSet<(i32, i32)> = paint::tiles(&forest).into_keys().collect();
    let report = scene.rebuild_tiles(
        &base,
        &materials,
        &forest,
        Some(&moved),
        1.0,
        &camera,
        &all_tiles,
        None,
    );
    assert_eq!(report.tiles, all_tiles.len());
    assert_eq!(report.trees_rebuilt, 80);

    // A paint stroke still builds only the new trees of its own tiles.
    let mut stroked = forest.clone();
    let stroke = PaintStroke::new(
        &PaintBrush {
            mode: PaintMode::Add,
            radius: 4.0,
            density: 0.3,
            scale: 1.0,
            rotation: 0.0,
            species: 0,
        },
        1234,
        vec![[0.0, 0.0]],
    );
    let keys: BTreeSet<(i32, i32)> = paint::stroke_tiles(&stroke, &stroked).into_iter().collect();
    stroked.paint_strokes.push(stroke.clone());
    let instances = paint::apply_strokes(&stroked, forest::instances(&forest));
    let built = scene.update_instances(
        &base,
        &materials,
        &stroked,
        Some(&variation),
        1.0,
        &camera,
        instances,
    );
    assert!(built > 0, "the stroke must add trees");
    assert!(
        built < scene.len(),
        "a stroke adds trees, it does not rebuild the forest: {built}"
    );
    let stroked_tiles: BTreeSet<(i32, i32)> = scene
        .trees
        .iter()
        .filter(|tree| tree.instance.index >= 1_000_000)
        .map(|tree| paint::tile_key(tree.instance.position))
        .collect();
    assert!(
        stroked_tiles.is_subset(&keys),
        "painted trees sit only in the stroke tiles"
    );
}

#[test]
fn lod_selection_is_stable_for_a_camera_moving_across_a_threshold() {
    let params = light_params();
    let camera = ForestCamera::new(Vec3::ZERO, 40.0, &params, 4);
    let height = 10.0f32;
    let half = (camera.fov_degrees * 0.5).to_radians();
    let distance_for = |fraction: f32| height / (2.0 * half.tan() * fraction);
    const {
        assert!(LOD_HYSTERESIS > 0.0);
    };

    // Around the LOD0/LOD1 switch: a 5 percent wobble either side of the
    // threshold must not change a level that is already settled.
    let threshold = camera.lod_switch[0];
    let near = distance_for(threshold * 1.05);
    let far = distance_for(threshold * 0.95);
    let plain_near = camera.level_for(near, height);
    let plain_far = camera.level_for(far, height);
    assert_ne!(
        plain_near, plain_far,
        "the plain rule switches in this band"
    );
    for step in 0..20 {
        let distance = if step % 2 == 0 { near } else { far };
        assert_eq!(
            camera.level_for_stable(0, distance, height),
            0,
            "level 0 must hold at step {step}"
        );
        assert_eq!(
            camera.level_for_stable(1, distance, height),
            1,
            "level 1 must hold at step {step}"
        );
    }
    // Clearly beyond the hysteresis band the level changes.
    assert_eq!(
        camera.level_for_stable(0, distance_for(threshold * 0.75), height),
        1
    );
    assert_eq!(
        camera.level_for_stable(1, distance_for(threshold * 1.3), height),
        0
    );

    // Around the billboard switch: same stability, both directions.
    let billboard = camera.billboard_size;
    let near_bb = distance_for(billboard * 1.05);
    let far_bb = distance_for(billboard * 0.95);
    for step in 0..20 {
        let distance = if step % 2 == 0 { near_bb } else { far_bb };
        assert_eq!(
            camera.level_for_stable(LOD_COUNT as usize - 1, distance, height),
            LOD_COUNT as usize - 1,
            "the coarsest LOD must hold near the billboard switch"
        );
        assert_eq!(
            camera.level_for_stable(BILLBOARD_LEVEL, distance, height),
            BILLBOARD_LEVEL,
            "the billboard must hold near its own switch at step {step}"
        );
    }
    assert_eq!(
        camera.level_for_stable(
            LOD_COUNT as usize - 1,
            distance_for(billboard * 0.75),
            height
        ),
        BILLBOARD_LEVEL
    );
    assert!(
        camera.level_for_stable(BILLBOARD_LEVEL, distance_for(billboard * 1.4), height)
            < BILLBOARD_LEVEL,
        "a billboard becomes a mesh again when the camera is clearly nearer"
    );

    // A real scene: sweep the camera toward the forest until a tree changes
    // level, then wobble across that camera distance. The level must hold.
    let forest = ForestParams {
        count: 24,
        width: 30.0,
        depth: 10.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 5,
        ..ForestParams::default()
    };
    let start = ForestCamera::new(Vec3::new(0.0, 5.0, 70.0), 40.0, &params, 4);
    let mut scene = ForestScene::build(&params, &forest, 1.0, &start, None);
    let mut switch_z = None;
    let mut z = 70.0f32;
    while z > 12.0 {
        z -= 0.4;
        let camera = ForestCamera::new(Vec3::new(0.0, 5.0, z), 40.0, &params, 4);
        if scene.relevel(&camera) {
            switch_z = Some(z);
            break;
        }
    }
    let switch_z = switch_z.expect("the sweep must cross a level switch");
    let before: Vec<usize> = scene.trees.iter().map(|tree| tree.level).collect();
    let mut changes = 0usize;
    for step in 0..40 {
        let wobble = if step % 2 == 0 { -0.25 } else { 0.25 };
        let camera = ForestCamera::new(Vec3::new(0.0, 5.0, switch_z + wobble), 40.0, &params, 4);
        if scene.relevel(&camera) {
            changes += 1;
        }
    }
    let after: Vec<usize> = scene.trees.iter().map(|tree| tree.level).collect();
    assert!(
        changes <= 1,
        "a 0.5 m wobble across the switch flipped levels {changes} times"
    );
    assert_eq!(
        before.len(),
        after.len(),
        "the tree list stays the same across a camera wobble"
    );
}

/// The instanced draw path on a real GPU device: one draw per group, the
/// instance buffer places the trees and the vertex shader bends them in the
/// wind. Skipped when no GPU adapter is available, like the other GPU tests.
#[test]
fn the_instanced_gpu_path_draws_and_bends_in_the_wind() {
    use glam::Mat4;
    use grove::model::Wind;
    use grove::renderer::{COLOR_FORMAT, DEPTH_FORMAT, DisplayMode, SceneRenderer};

    let Ok(rs) = grove::gpu::headless_render_state() else {
        eprintln!("skipping the instanced GPU test: no adapter");
        return;
    };
    let params = light_params();
    let forest = ForestParams {
        count: 12,
        width: 24.0,
        depth: 10.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 3,
        ..ForestParams::default()
    };
    let eye = Vec3::new(0.0, 4.0, 24.0);
    let camera = ForestCamera::new(eye, 45.0, &params, 4);
    let scene = ForestScene::build(&params, &forest, 1.0, &camera, None);
    let groups: Vec<grove::renderer::ForestGroup> = scene
        .instance_groups(camera.eye)
        .into_iter()
        .map(|group| grove::renderer::ForestGroup {
            name: group.name,
            bark: group.bark,
            leaves: group.leaves,
            cards: group.cards,
            materials: group.materials,
            card_texture: group.card_texture,
            instances: group.instances,
            fades: group.fades,
        })
        .collect();
    assert!(!groups.is_empty());
    let mut renderer = SceneRenderer::new(&rs.device, &rs.queue);
    renderer.upload_forest(&rs.device, &rs.queue, &groups);

    let size = [320u32, 200u32];
    let color = rs.device.create_texture(&eframe::wgpu::TextureDescriptor {
        label: Some("forest perf colour"),
        size: eframe::wgpu::Extent3d {
            width: size[0],
            height: size[1],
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
    let depth = rs.device.create_texture(&eframe::wgpu::TextureDescriptor {
        label: Some("forest perf depth"),
        size: eframe::wgpu::Extent3d {
            width: size[0],
            height: size[1],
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
    let view = Mat4::look_at_rh(eye, Vec3::new(0.0, 2.5, 0.0), Vec3::Y);
    let projection = Mat4::perspective_rh(45.0f32.to_radians(), 320.0 / 200.0, 0.1, 500.0);
    let view_proj = projection * view;
    let materials = Materials::default();
    let mut frame = |wind: &Wind, time: f32| -> Vec<u8> {
        renderer.set_forest_wind(&rs.queue, wind, time);
        renderer.draw(
            &rs.device,
            &rs.queue,
            view_proj,
            &materials,
            DisplayMode::Lit,
            true,
            &color_view,
            &depth_view,
            grove::gpu::Backdrop::Transparent,
            None,
            true,
            false,
            None,
        );
        assert!(
            renderer.draw_calls() >= 2,
            "the instanced forest must draw its groups: {} calls",
            renderer.draw_calls()
        );
        rs.device
            .poll(eframe::wgpu::PollType::wait_indefinitely())
            .expect("the GPU finishes the frame");
        grove::gpu::read_texture(&rs.device, &rs.queue, &color, size)
            .expect("read the forest frame")
            .into_raw()
    };

    let still = frame(
        &Wind {
            strength: 0.0,
            ..Wind::default()
        },
        0.0,
    );
    let opaque = still.chunks(4).filter(|pixel| pixel[3] > 128).count();
    assert!(
        opaque > 500,
        "the instanced forest drew almost nothing: {opaque} opaque pixels"
    );
    let wind = Wind {
        strength: 0.9,
        speed: 1.0,
        direction_degrees: 0.0,
        gust_amount: 0.2,
        gust_strength: 0.8,
        gust_length: 16.0,
        gust_speed: 8.0,
        ..Wind::default()
    };
    let pose_a = frame(&wind, 0.4);
    let pose_b = frame(&wind, 1.3);
    assert_ne!(
        pose_a, pose_b,
        "the GPU wind pose changed between two times with the camera and instances unchanged"
    );
    let moved = still
        .chunks(4)
        .zip(pose_a.chunks(4))
        .filter(|(a, b)| a[3] > 128 && b[3] > 128 && a[..3] != b[..3])
        .count();
    assert!(
        moved > 100,
        "the wind pose differs from the still frame in only {moved} pixels"
    );
}
