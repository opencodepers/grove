//! Procedural root systems: the tap, lateral and fine generators, the
//! ground-following shape, wind and seasons, exports, round trips, CLI and MCP
//! flags, and the off switch that keeps the classic tree unchanged.

use glam::Vec3;
use grove::agent::{self, SceneOptions};
use grove::export::gltf::{export_gltf, export_gltf_with};
use grove::export::wind_bake::WindBake;
use grove::export::{export_obj, obj::obj_text};
use grove::generator::{generate, mesh_stats};
use grove::mesh::{Bounds, MeshData, TreeMesh};
use grove::model::{Materials, RootGen, Roots, TreeParams, Wind};
use grove::presets;
use grove::preview;
use grove::reuse::{self, PresetKind, SetupPreset};
use grove::scene::SceneFile;
use grove::species::SpeciesFile;
use grove::tree::forest::{ForestParams, ForestScene, ForestSpecies, ForestVariation, SceneMode};
use grove::tree::roots;
use grove::tree::season;
use grove::tree::season::Season;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

fn small_params() -> TreeParams {
    TreeParams {
        branch_count: 4,
        children_per_split: 2,
        levels: 2,
        leaf_density: 0.4,
        radial_segments: 5,
        segments_per_branch: 2,
        leaf_count_per_meter: 12.0,
        seed: 17,
        ..TreeParams::default()
    }
}

fn roots_on(mut params: TreeParams) -> TreeParams {
    params.roots = Roots {
        on: true,
        ..Roots::default()
    };
    params
}

fn base_materials() -> Materials {
    Materials {
        bark_color: [0.36, 0.27, 0.19],
        leaf_color: [0.31, 0.55, 0.22],
        ..Materials::default()
    }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn position_array(mesh: &MeshData) -> Vec<[f32; 3]> {
    mesh.positions.clone()
}

fn only_group(mut params: TreeParams, which: &str, count: u32) -> TreeParams {
    params.roots = Roots {
        on: true,
        tap: RootGen {
            count: 0,
            ..Roots::default().tap
        },
        lateral: RootGen {
            count: 0,
            ..Roots::default().lateral
        },
        fine: RootGen {
            count: 0,
            ..Roots::default().fine
        },
        ..Roots::default()
    };
    match which {
        "tap" => {
            params.roots.tap = RootGen {
                count,
                ..Roots::default().tap
            }
        }
        "lateral" => {
            params.roots.lateral = RootGen {
                count,
                ..Roots::default().lateral
            }
        }
        _ => {
            params.roots.fine = RootGen {
                count,
                ..Roots::default().fine
            }
        }
    }
    params
}

#[test]
fn roots_off_is_exactly_the_classic_tree() {
    let params = small_params();
    assert!(!params.roots.on);
    let tree = generate(&params);
    assert!(
        tree.roots.is_empty(),
        "default tree must have no root geometry"
    );
    assert_eq!(tree.roots.vertex_count(), 0);
    assert_eq!(tree.roots.triangle_count(), 0);

    let stats = mesh_stats(&params, 1.0, 0);
    assert_eq!(stats.root_tris, 0);
    assert_eq!(
        stats.total(),
        stats.branch_tris + stats.cap_tris + stats.frond_tris + stats.leaf_tris
    );

    // A tree with roots on has the same bark, leaves and skeleton; only the
    // root mesh and the bounds grow.
    let with_roots = generate(&roots_on(params.clone()));
    assert!(!with_roots.roots.is_empty());
    assert_eq!(position_array(&with_roots.bark), position_array(&tree.bark));
    assert_eq!(
        position_array(&with_roots.leaves),
        position_array(&tree.leaves)
    );
    assert_eq!(with_roots.skeleton.bones.len(), tree.skeleton.bones.len());
    let stats_with = mesh_stats(&roots_on(params.clone()), 1.0, 0);
    assert!(stats_with.root_tris > 0);
    assert_eq!(stats_with.total(), with_roots.triangle_count());
    assert_eq!(stats_with.root_tris, with_roots.roots.triangle_count());
    assert!(with_roots.bounds.min.y < tree.bounds.min.y - 0.2);
    assert!(with_roots.bounds.min.y <= -0.02);

    // An old scene file without the roots block loads with roots off and gives
    // the same mesh.
    let mut value = serde_json::to_value(&params).expect("params json");
    value.as_object_mut().expect("object").remove("roots");
    let loaded: TreeParams = serde_json::from_value(value).expect("old params load");
    assert_eq!(loaded.roots, Roots::default());
    assert!(!loaded.roots.on);
    let old_tree = generate(&loaded);
    assert_eq!(position_array(&old_tree.bark), position_array(&tree.bark));
    assert!(old_tree.roots.is_empty());
}

#[test]
fn tap_lateral_and_fine_generators_build_real_roots() {
    // Profile curves: deep near the centre, shallow at the rim, and thin tips.
    assert!(roots::depth_profile(0.28) > roots::depth_profile(0.0));
    assert!(roots::depth_profile(0.28) > roots::depth_profile(0.82));
    assert!(roots::depth_profile(0.82) > roots::depth_profile(1.0));
    assert!(roots::taper_profile(1.0, 0.4) < 0.1);
    assert!(roots::taper_profile(0.5, 0.4) > roots::taper_profile(1.0, 0.4));

    // Each generator builds its own roots when it is the only one on.
    let tap_only = only_group(small_params(), "tap", 1);
    let tap_tubes = roots::build(&tap_only);
    assert_eq!(tap_tubes.len(), 1);
    let lateral_only = only_group(small_params(), "lateral", 5);
    let lateral_tubes = roots::build(&lateral_only);
    assert_eq!(lateral_tubes.len(), 5);
    let fine_only = only_group(small_params(), "fine", 3);
    assert!(
        roots::build(&fine_only).is_empty(),
        "fine roots need a parent"
    );

    // Fine roots branch off every tap and lateral root.
    let mut fine_on = roots_on(small_params());
    fine_on.roots.lateral.count = 2;
    fine_on.roots.fine.count = 2;
    let tubes = roots::build(&fine_on);
    assert_eq!(tubes.len(), 1 + 2 + (1 + 2) * 2);

    // Every spine stays at or below the ground and moves outward and down
    // from the trunk base, then fades to a thin tip.
    for (tube_index, tube) in tubes.iter().enumerate() {
        assert!(tube.spine.len() >= 4);
        assert_eq!(tube.spine.len(), tube.radii.len());
        for point in &tube.spine {
            assert!(
                point.y <= -0.019,
                "a root vertex crossed above the ground: {point}"
            );
        }
        let start = tube.spine[0];
        let end = *tube.spine.last().expect("tip");
        let reach = (Vec3::new(end.x, 0.0, end.z) - Vec3::new(start.x, 0.0, start.z)).length();
        assert!(reach > 0.05, "a root did not grow outward: {reach}");
        assert!(
            end.y < start.y,
            "root {tube_index} did not grow down: start {start:?}, end {end:?}"
        );
        assert!(
            tube.radii[0] > tube.radii[tube.radii.len() - 1] * 4.0,
            "a root did not fade toward its tip"
        );
    }

    // The tap root reaches deeper than it spreads; lateral roots spread
    // wider than they are deep.
    let tap = &tap_tubes[0];
    let tap_depth = -tap.spine.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let tap_spread = tap
        .spine
        .iter()
        .map(|p| (p.x * p.x + p.z * p.z).sqrt())
        .fold(0.0f32, f32::max);
    assert!(tap_depth > tap_spread);
    let lateral = &lateral_tubes[0];
    let lateral_depth = -lateral
        .spine
        .iter()
        .map(|p| p.y)
        .fold(f32::INFINITY, f32::min);
    let lateral_spread = lateral
        .spine
        .iter()
        .map(|p| (p.x * p.x + p.z * p.z).sqrt())
        .fold(0.0f32, f32::max);
    assert!(lateral_spread > lateral_depth * 1.5);

    // The controls change the geometry: angle, spread, depth, taper, count.
    let mut steep = small_params();
    steep.roots.on = true;
    steep.roots.tap.angle = 90.0;
    steep.roots.tap.spread = 0.2;
    steep.roots.lateral.count = 0;
    steep.roots.fine.count = 0;
    let mut shallow = steep.clone();
    shallow.roots.tap.angle = 5.0;
    let steep_y = roots::build(&steep)[0]
        .spine
        .iter()
        .map(|p| p.y)
        .fold(0.0f32, f32::min);
    let shallow_y = roots::build(&shallow)[0]
        .spine
        .iter()
        .map(|p| p.y)
        .fold(0.0f32, f32::min);
    assert!(steep_y < shallow_y - 0.2, "angle did not change the depth");

    let mut wide = tap_only.clone();
    wide.roots.tap.spread = 3.0;
    let narrow_tip = roots::build(&tap_only)[0].spine.last().copied().unwrap();
    let wide_tip = roots::build(&wide)[0].spine.last().copied().unwrap();
    assert!(
        wide_tip.x.abs().max(wide_tip.z.abs()) > narrow_tip.x.abs().max(narrow_tip.z.abs()) + 1.0
    );

    let mut deep = tap_only.clone();
    deep.roots.tap.depth = 4.0;
    let shallow_tip = roots::build(&tap_only)[0]
        .spine
        .iter()
        .map(|p| p.y)
        .fold(0.0f32, f32::min);
    let deep_tip = roots::build(&deep)[0]
        .spine
        .iter()
        .map(|p| p.y)
        .fold(0.0f32, f32::min);
    assert!(
        deep_tip < shallow_tip - 1.0,
        "depth did not change the root"
    );

    let mut blunt = tap_only.clone();
    blunt.roots.tap.taper = 0.9;
    let sharp_ratio = {
        let t = &roots::build(&tap_only)[0];
        t.radii[t.radii.len() - 1] / t.radii[0]
    };
    let blunt_ratio = {
        let t = &roots::build(&blunt)[0];
        t.radii[t.radii.len() - 1] / t.radii[0]
    };
    assert!(
        blunt_ratio > sharp_ratio + 0.02,
        "taper did not change the tip"
    );

    // The same seed gives the same roots; another seed changes them.
    let again = roots::build(&fine_on);
    assert_eq!(again, tubes);
    let mut other = fine_on.clone();
    other.seed = 99;
    assert_ne!(roots::build(&other), tubes);

    // Count changes the mesh triangle count, and the controls clamp.
    for tube in &tubes {
        assert!(tube.spine.iter().all(|p| p.is_finite()));
        assert!(tube.radii.iter().all(|r| r.is_finite() && *r > 0.0));
    }
    let dirty = Roots {
        on: true,
        tap: RootGen {
            count: 99,
            angle: -10.0,
            taper: 4.0,
            spread: f32::NAN,
            depth: 99.0,
        },
        lateral: RootGen {
            count: 99,
            ..Roots::default().lateral
        },
        fine: RootGen {
            count: 99,
            ..Roots::default().fine
        },
        levels: 99,
        spread: 99.0,
        depth: -4.0,
        spread_angle: f32::NAN,
        length_ratio: 9.0,
        ground_depth: 99.0,
        obstacles: (0..64)
            .map(|index| grove::model::RootObstacle {
                center: [index as f32, f32::NAN],
                radius: 99.0,
                height: 99.0,
            })
            .collect(),
    }
    .clamped();
    assert_eq!(dirty.tap.count, 2);
    assert_eq!(dirty.tap.angle, 0.0);
    assert_eq!(dirty.tap.taper, 0.95);
    assert!(dirty.tap.spread.is_finite());
    assert_eq!(dirty.tap.depth, 8.0);
    assert_eq!(dirty.lateral.count, 16);
    assert_eq!(dirty.fine.count, 6);
    assert_eq!(dirty.levels, 3);
    assert!(close(dirty.spread, 12.0));
    assert!(close(dirty.depth, 0.05));
    assert!(close(dirty.spread_angle, 12.0));
    assert!(close(dirty.length_ratio, 0.95));
    assert!(close(dirty.ground_depth, 12.0));
    assert_eq!(dirty.obstacles.len(), 32);
    assert!(
        dirty
            .obstacles
            .iter()
            .all(|obstacle| obstacle.center[1].is_finite())
    );
}

#[test]
fn roots_carry_wind_channels_and_seasons() {
    let params = roots_on(small_params());
    let tree = generate(&params);
    assert!(tree.roots.positions.len() > 24);
    assert_eq!(tree.roots.sway.len(), tree.roots.positions.len());
    assert_eq!(tree.roots.phase.len(), tree.roots.positions.len());
    assert_eq!(tree.roots.pivots.len(), tree.roots.positions.len());
    assert_eq!(tree.roots.trunk.len(), tree.roots.positions.len());
    assert!(tree.roots.sway.iter().any(|s| *s > 0.01));
    assert!(tree.roots.phase.iter().any(|p| *p > 0.01));
    assert!(
        tree.roots.trunk.iter().all(|w| *w == 0.0),
        "roots must not get trunk weight, so they stay in the ground"
    );

    // Wind moves the roots, and adding roots does not change the bark wind.
    let wind = Wind {
        strength: 1.0,
        speed: 1.0,
        ..Wind::default()
    };
    let mut with_roots = tree.clone();
    let mut without_roots = generate(&small_params());
    let roots_before = with_roots.roots.positions.clone();
    let bark_before = with_roots.bark.positions.clone();
    grove::wind::apply(&mut with_roots, &wind, 1.4);
    grove::wind::apply(&mut without_roots, &wind, 1.4);
    assert_ne!(
        with_roots.roots.positions, roots_before,
        "wind must move roots"
    );
    assert_eq!(
        with_roots.bark.positions, without_roots.bark.positions,
        "roots must not change the bark wind pose"
    );
    assert_ne!(with_roots.bark.positions, bark_before);
    assert!(
        with_roots
            .roots
            .positions
            .iter()
            .zip(&roots_before)
            .all(|(after, before)| after[1] <= before[1] + 1e-4),
        "wind must not lift a root tip out of the ground"
    );

    // Seasons tint roots with the bark colour: render only the root mesh in
    // summer and winter colours and check the images differ.
    let materials = base_materials();
    let summer = season::seasonal_materials(&materials, Season::Summer, 1.0);
    let winter = season::seasonal_materials(&materials, Season::Winter, 1.0);
    assert_ne!(summer.bark_color, winter.bark_color);
    let roots_only = TreeMesh {
        bark: MeshData::default(),
        roots: tree.roots.clone(),
        leaves: MeshData::default(),
        bounds: Bounds::from_meshes(&[&tree.roots]),
        skeleton: Default::default(),
        bark_tube: Vec::new(),
        leaf_tube: Vec::new(),
    };
    let summer_image =
        preview::render_tree_materials(&roots_only, &summer, 96, 96, roots_only.bounds);
    let winter_image =
        preview::render_tree_materials(&roots_only, &winter, 96, 96, roots_only.bounds);
    assert_ne!(summer_image.as_raw(), winter_image.as_raw());
    let mean = |image: &image::RgbImage| {
        let raw = image.as_raw();
        let lit = raw
            .chunks_exact(3)
            .filter(|p| p.iter().any(|c| *c > 8))
            .count();
        let sum: u64 = raw
            .chunks_exact(3)
            .map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64)
            .sum();
        (lit, sum)
    };
    let (summer_lit, summer_sum) = mean(&summer_image);
    let (winter_lit, winter_sum) = mean(&winter_image);
    assert!(summer_lit > 20, "the root preview must draw roots");
    assert!(winter_lit > 20, "the winter root preview must draw roots");
    assert_ne!(summer_sum, winter_sum, "season must tint the roots");
}

#[test]
fn roots_export_in_obj_and_gltf_as_their_own_node_with_bark_material() {
    let params = roots_on(small_params());
    let tree = generate(&params);
    let materials = base_materials();
    let dir = tempfile::tempdir().expect("temp dir");

    // OBJ: its own `Roots` block with the `Bark` material.
    let obj_path = dir.path().join("oak.obj");
    export_obj(&obj_path, &tree, &materials).expect("export obj");
    let text = std::fs::read_to_string(&obj_path).expect("read obj");
    let roots_at = text
        .find("\no Roots\n")
        .expect("OBJ must have a Roots object");
    let roots_block = &text[roots_at + 1..];
    let next_object = roots_block[5..]
        .find("\no ")
        .map(|offset| offset + 6)
        .unwrap_or(roots_block.len());
    let block = &roots_block[..next_object];
    assert!(
        block.contains("usemtl Bark"),
        "roots must use bark material:\n{block}"
    );
    assert!(block.contains("v "), "roots object has vertices");
    assert!(block.contains("f "), "roots object has faces");
    assert_eq!(block.matches("\no ").count(), 0, "roots is its own block");

    // glTF: a `roots` node and mesh with the bark material.
    let glb_path = dir.path().join("oak.glb");
    export_gltf(&glb_path, &tree, &materials).expect("export glb");
    let (document, buffers, _images) = gltf::import(&glb_path).expect("load glb");
    let root_node = document
        .default_scene()
        .and_then(|scene| scene.nodes().next())
        .expect("LOD0 node");
    let mut children: Vec<&str> = root_node
        .children()
        .map(|node| node.name().unwrap_or(""))
        .collect();
    children.sort_unstable();
    assert_eq!(children, vec!["bark", "leaves", "roots"]);

    let roots_node = root_node
        .children()
        .find(|node| node.name() == Some("roots"))
        .expect("roots node");
    let roots_mesh = roots_node.mesh().expect("roots mesh");
    assert_eq!(roots_mesh.name(), Some("roots"));
    let mut roots_triangles = 0usize;
    let mut roots_vertices = 0usize;
    for primitive in roots_mesh.primitives() {
        let material = primitive.material();
        assert_eq!(
            material.name(),
            Some("bark"),
            "roots primitive must use the bark material"
        );
        let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
        let positions = reader.read_positions().expect("positions").count();
        let indices: Vec<u32> = reader.read_indices().expect("indices").into_u32().collect();
        assert!(positions > 0);
        roots_vertices += positions;
        roots_triangles += indices.len() / 3;
        assert!(
            reader.read_tex_coords(1).is_some(),
            "wind channel 1 on roots"
        );
        assert!(
            reader.read_tex_coords(2).is_some(),
            "wind channel 2 on roots"
        );
        assert!(
            reader.read_tex_coords(3).is_some(),
            "wind channel 3 on roots"
        );
    }
    assert_eq!(roots_vertices, tree.roots.vertex_count());
    assert_eq!(roots_triangles, tree.roots.triangle_count());

    // A roots-off tree keeps the old two-node export.
    let plain_path = dir.path().join("plain.glb");
    export_gltf(&plain_path, &generate(&small_params()), &materials).expect("export plain glb");
    let (plain, _buffers, _images) = gltf::import(&plain_path).expect("load plain glb");
    let plain_children: Vec<&str> = plain
        .default_scene()
        .and_then(|scene| scene.nodes().next())
        .expect("LOD0")
        .children()
        .map(|node| node.name().unwrap_or(""))
        .collect();
    assert_eq!(plain_children.len(), 2);
    assert!(!plain_children.contains(&"roots"));

    // Wind bake: bark and leaves are skinned, roots stay their own static node
    // and are still in the same GLB.
    let bake = WindBake {
        enabled: true,
        seconds: 1.0,
        fps: 12,
    };
    let baked_path = dir.path().join("oak_wind.glb");
    export_gltf_with(&baked_path, &tree, &materials, &Wind::default(), &bake).expect("baked glb");
    let (baked, _buffers, _images) = gltf::import(&baked_path).expect("load baked glb");
    let baked_root = baked
        .default_scene()
        .and_then(|scene| scene.nodes().next())
        .expect("LOD0");
    let baked_nodes: Vec<(String, bool)> = baked_root
        .children()
        .map(|node| (node.name().unwrap_or("").to_owned(), node.skin().is_some()))
        .collect();
    assert!(baked_nodes.contains(&("roots".to_owned(), false)));
    assert!(baked_nodes.contains(&("bark".to_owned(), true)));
    assert_eq!(baked.animations().count(), 1);
}

#[test]
fn roots_save_in_scenes_species_presets_and_forest_files() {
    let roots = Roots {
        on: true,
        levels: 2,
        spread: 3.4,
        depth: 2.2,
        spread_angle: 22.0,
        length_ratio: 0.6,
        ground_depth: 3.5,
        obstacles: vec![grove::model::RootObstacle {
            center: [1.4, -0.6],
            radius: 0.7,
            height: 1.3,
        }],
        tap: RootGen {
            count: 2,
            angle: 70.0,
            taper: 0.45,
            spread: 0.4,
            depth: 3.1,
        },
        lateral: RootGen {
            count: 7,
            angle: 60.0,
            taper: 0.25,
            spread: 3.2,
            depth: 0.9,
        },
        fine: RootGen {
            count: 4,
            angle: 30.0,
            taper: 0.6,
            spread: 1.1,
            depth: 0.5,
        },
    };
    let mut params = small_params();
    params.roots = roots.clone();
    let materials = base_materials();

    // Scene file.
    let dir = tempfile::tempdir().expect("temp dir");
    let mut scene = SceneFile::new(params.clone(), materials.clone(), Wind::default(), 2, 1.0);
    let scene_path = dir.path().join("tree.json");
    grove::scene::save_scene(&scene_path, &scene).expect("save scene");
    let scene_back = grove::scene::load_scene(&scene_path).expect("load scene");
    assert_eq!(scene_back.params.roots, roots);
    scene.mode = SceneMode::Forest;
    scene.forest.species = vec![ForestSpecies::default()];

    // Species file (saved through the real JSON API).
    let species = SpeciesFile::from_plant("Rooted oak", &params, &materials);
    let species_json = species.to_json().expect("species json");
    assert!(species_json.contains("\"roots\""));
    let species_back = SpeciesFile::from_json(&species_json).expect("species back");
    assert_eq!(species_back.generator.roots, roots);
    assert_eq!(species_back.params().roots, roots);
    let species_path = dir.path().join("rooted.species.json");
    grove::species::save_species_file(&species_path, &species_back).expect("save species");
    let species_file_back =
        grove::species::load_any_species_file(&species_path).expect("load species file");
    assert_eq!(species_file_back.generator.roots, roots);

    // Presets: plant, forest with embedded species, and project.
    let plant = SetupPreset::from_species("Rooted plant", species_back.clone());
    let plant_back =
        SetupPreset::from_json(&plant.to_json().expect("plant json")).expect("plant preset back");
    assert_eq!(
        plant_back.to_scene().expect("plant scene").params.roots,
        roots
    );

    let forest_params = ForestParams {
        count: 4,
        width: 12.0,
        depth: 12.0,
        species: vec![ForestSpecies {
            name: "Rooted oak".to_owned(),
            definition: Some(species_back.clone()),
            ..ForestSpecies::default()
        }],
        ..ForestParams::default()
    };
    let forest_file = serde_json::to_string_pretty(&forest_params).expect("forest json");
    assert!(forest_file.contains("\"roots\""));
    let forest_path = dir.path().join("forest.json");
    std::fs::write(&forest_path, &forest_file).expect("write forest file");
    let loaded_forest = agent::load_forest_file(&forest_path).expect("load forest file");
    assert_eq!(
        loaded_forest.species[0]
            .definition
            .as_ref()
            .expect("embedded species")
            .generator
            .roots,
        roots
    );
    let forest_preset = SetupPreset::from_forest("Rooted forest", &loaded_forest, &species_back);
    let forest_preset_back =
        SetupPreset::from_json(&forest_preset.to_json().expect("forest preset json"))
            .expect("forest preset back");
    let forest_scene = forest_preset_back.to_scene().expect("forest scene");
    assert_eq!(
        forest_scene.forest.species[0]
            .definition
            .as_ref()
            .expect("embedded species")
            .generator
            .roots,
        roots
    );

    let camera = grove::camera::OrbitCamera::default();
    let project = reuse::preset_from_scene(PresetKind::Project, "Rooted project", &scene, &camera);
    let project_back = SetupPreset::from_json(&project.to_json().expect("project json"))
        .expect("project preset back");
    assert_eq!(
        project_back.to_scene().expect("project scene").params.roots,
        roots
    );

    // The built forest uses the same generator and carries roots per tree.
    let built = ForestScene::build_export_at_with_variation_and_materials(
        &params,
        &materials,
        &ForestParams {
            count: 3,
            width: 10.0,
            depth: 10.0,
            ..ForestParams::default()
        },
        &ForestVariation::default(),
        1.0,
        0,
    );
    assert_eq!(built.trees.len(), 3);
    for tree in &built.trees {
        assert!(!tree.mesh.roots.is_empty(), "forest tree must carry roots");
        assert!(tree.mesh.roots.triangle_count() > 0);
    }
    let mut composed = TreeMesh::default();
    built.compose_still(&mut composed);
    assert!(!composed.roots.is_empty(), "composed forest keeps roots");
    let groups = built.compose_groups();
    assert!(
        groups.iter().any(|group| !group.mesh.roots.is_empty()),
        "forest groups keep roots"
    );
}

#[test]
fn cli_flags_set_the_roots() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene_path = dir.path().join("rooted.json");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "new",
            "--preset",
            "oak",
            "--seed",
            "5",
            "--roots",
            "on",
            "--root-tap-count",
            "2",
            "--root-tap-angle",
            "70",
            "--root-tap-taper",
            "0.45",
            "--root-tap-spread",
            "0.4",
            "--root-tap-depth",
            "3.2",
            "--root-lateral-count",
            "5",
            "--root-lateral-angle",
            "55",
            "--root-lateral-taper",
            "0.3",
            "--root-lateral-spread",
            "2.8",
            "--root-lateral-depth",
            "0.8",
            "--root-fine-count",
            "2",
            "--root-fine-angle",
            "25",
            "--root-fine-taper",
            "0.6",
            "--root-fine-spread",
            "0.9",
            "--root-fine-depth",
            "0.4",
            "--root-levels",
            "2",
            "--root-spread",
            "3.3",
            "--root-depth",
            "2.1",
            "--root-spread-angle",
            "18",
            "--root-length-ratio",
            "0.6",
            "--root-ground-depth",
            "3.6",
            "--root-obstacle",
            "1.5,0.2,0.6,1.4",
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
    assert!(scene.params.roots.on);
    assert_eq!(scene.params.roots.tap.count, 2);
    assert!(close(scene.params.roots.tap.angle, 70.0));
    assert!(close(scene.params.roots.tap.taper, 0.45));
    assert!(close(scene.params.roots.tap.spread, 0.4));
    assert!(close(scene.params.roots.tap.depth, 3.2));
    assert_eq!(scene.params.roots.lateral.count, 5);
    assert!(close(scene.params.roots.lateral.angle, 55.0));
    assert!(close(scene.params.roots.lateral.taper, 0.3));
    assert!(close(scene.params.roots.lateral.spread, 2.8));
    assert!(close(scene.params.roots.lateral.depth, 0.8));
    assert_eq!(scene.params.roots.fine.count, 2);
    assert!(close(scene.params.roots.fine.angle, 25.0));
    assert!(close(scene.params.roots.fine.taper, 0.6));
    assert!(close(scene.params.roots.fine.spread, 0.9));
    assert!(close(scene.params.roots.fine.depth, 0.4));
    assert_eq!(scene.params.roots.levels, 2);
    assert!(close(scene.params.roots.spread, 3.3));
    assert!(close(scene.params.roots.depth, 2.1));
    assert!(close(scene.params.roots.spread_angle, 18.0));
    assert!(close(scene.params.roots.length_ratio, 0.6));
    assert!(close(scene.params.roots.ground_depth, 3.6));
    assert_eq!(scene.params.roots.obstacles.len(), 1);
    assert!(close(scene.params.roots.obstacles[0].center[0], 1.5));
    assert!(close(scene.params.roots.obstacles[0].center[1], 0.2));
    assert!(close(scene.params.roots.obstacles[0].radius, 0.6));
    assert!(close(scene.params.roots.obstacles[0].height, 1.4));

    // Export with an override: --roots off makes no Roots object.
    let glb = dir.path().join("rooted.glb");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "export",
            scene_path.to_str().expect("path"),
            "--format",
            "glb",
            "--out",
            glb.to_str().expect("glb"),
        ])
        .output()
        .expect("run grove export");
    assert!(
        output.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let (document, _buffers, _images) = gltf::import(&glb).expect("load glb");
    let child_names: Vec<String> = document
        .default_scene()
        .and_then(|scene| scene.nodes().next())
        .expect("LOD0")
        .children()
        .filter_map(|node| node.name().map(str::to_owned))
        .collect();
    assert!(
        child_names.iter().any(|name| name == "roots"),
        "{child_names:?}"
    );

    let off_scene = dir.path().join("plain.json");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "new",
            "--preset",
            "oak",
            "--roots",
            "off",
            "--out",
            off_scene.to_str().expect("path"),
        ])
        .output()
        .expect("run grove new off");
    assert!(output.status.success());
    let off = grove::scene::load_scene(&off_scene).expect("load plain");
    assert!(!off.params.roots.on);

    let obj_path = dir.path().join("rooted.obj");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "export",
            scene_path.to_str().expect("path"),
            "--format",
            "obj",
            "--out",
            obj_path.to_str().expect("obj"),
        ])
        .output()
        .expect("run grove export obj");
    assert!(output.status.success());
    let text = std::fs::read_to_string(&obj_path).expect("read obj");
    assert!(
        text.contains("\no Roots\n"),
        "CLI export must include roots"
    );

    // The agent option path also accepts the root overrides.
    let mut options = SceneOptions::default();
    options.roots.on = Some(true);
    options.roots.lateral.spread = Some(4.0);
    let mut scene_for_agent =
        SceneFile::new(small_params(), base_materials(), Wind::default(), 2, 1.0);
    agent::apply_scene_options(&mut scene_for_agent, &options).expect("apply options");
    assert!(scene_for_agent.params.roots.on);
    assert!(close(scene_for_agent.params.roots.lateral.spread, 4.0));

    // An unknown root option is still rejected.
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(["new", "--preset", "oak", "--root-tap-bogus", "1"])
        .output()
        .expect("run grove bad option");
    assert!(!output.status.success());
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
fn mcp_tools_carry_and_apply_the_root_settings() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut client = McpClient::start();
    let init = client.request(
        1,
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "grove-roots-test", "version": "1" },
        }),
    );
    assert_eq!(init["result"]["serverInfo"]["name"], "grove");
    let line =
        serde_json::to_string(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .unwrap();
    writeln!(client.stdin, "{line}").unwrap();
    client.stdin.flush().unwrap();

    // Every relevant tool schema documents the root fields.
    let tools = client.request(2, "tools/list", json!({}));
    let list = tools["result"]["tools"].as_array().expect("tools");
    for tool_name in ["new_tree", "export", "render_preview", "preset_save"] {
        let tool = list
            .iter()
            .find(|tool| tool["name"] == tool_name)
            .unwrap_or_else(|| panic!("missing tool {tool_name}"));
        let props = &tool["inputSchema"]["properties"];
        assert!(
            props.get("roots").is_some(),
            "{tool_name} schema needs roots"
        );
        assert!(
            props.get("root_tap_count").is_some(),
            "{tool_name} schema needs root_tap_count"
        );
        assert!(
            props.get("root_lateral_spread").is_some(),
            "{tool_name} schema needs root_lateral_spread"
        );
        assert!(
            props.get("root_fine_depth").is_some(),
            "{tool_name} schema needs root_fine_depth"
        );
        for field in [
            "root_levels",
            "root_spread",
            "root_depth",
            "root_spread_angle",
            "root_length_ratio",
            "root_ground_depth",
            "root_obstacles",
        ] {
            assert!(
                props.get(field).is_some(),
                "{tool_name} schema needs {field}"
            );
        }
    }

    let scene_path = dir.path().join("mcp_roots.json");
    let created = client.call_tool(
        3,
        "new_tree",
        json!({
            "preset": "oak",
            "seed": 12,
            "roots": true,
            "root_tap_count": 2,
            "root_tap_angle": 75,
            "root_lateral_count": 4,
            "root_lateral_spread": 2.5,
            "root_fine_count": 2,
            "root_fine_depth": 0.35,
            "root_levels": 2,
            "root_spread": 3.1,
            "root_depth": 1.9,
            "root_spread_angle": 20,
            "root_length_ratio": 0.6,
            "root_ground_depth": 3.2,
            "root_obstacles": [
                { "center": [1.2, 0.3], "radius": 0.55, "height": 1.5 }
            ],
            "out": scene_path.to_str().expect("path"),
        }),
    );
    assert!(created.contains("Created"), "{created}");
    let params: Value =
        serde_json::from_str(&client.call_tool(4, "get_params", json!({}))).expect("params");
    assert_eq!(params["roots"]["on"], true);
    assert_eq!(params["roots"]["tap"]["count"], 2);
    assert!(close(
        params["roots"]["tap"]["angle"].as_f64().unwrap() as f32,
        75.0
    ));
    assert_eq!(params["roots"]["lateral"]["count"], 4);
    assert!(close(
        params["roots"]["lateral"]["spread"].as_f64().unwrap() as f32,
        2.5
    ));
    assert_eq!(params["roots"]["fine"]["count"], 2);
    assert!(close(
        params["roots"]["fine"]["depth"].as_f64().unwrap() as f32,
        0.35
    ));
    assert_eq!(params["roots"]["levels"], 2);
    assert!(close(
        params["roots"]["spread"].as_f64().unwrap() as f32,
        3.1
    ));
    assert!(close(
        params["roots"]["depth"].as_f64().unwrap() as f32,
        1.9
    ));
    assert!(close(
        params["roots"]["spread_angle"].as_f64().unwrap() as f32,
        20.0
    ));
    assert!(close(
        params["roots"]["length_ratio"].as_f64().unwrap() as f32,
        0.6
    ));
    assert!(close(
        params["roots"]["ground_depth"].as_f64().unwrap() as f32,
        3.2
    ));
    assert_eq!(params["roots"]["obstacles"][0]["radius"], 0.55);
    assert_eq!(params["roots"]["obstacles"][0]["height"], 1.5);
    assert_eq!(params["roots"]["obstacles"][0]["center"][1], 0.3);

    let glb_path = dir.path().join("mcp_roots.glb");
    let exported = client.call_tool(
        5,
        "export",
        json!({ "format": "glb", "out": glb_path.to_str().expect("path") }),
    );
    assert!(exported.contains("mcp_roots.glb"), "{exported}");
    let (document, _buffers, _images) = gltf::import(&glb_path).expect("load glb");
    let names: Vec<String> = document
        .default_scene()
        .and_then(|scene| scene.nodes().next())
        .expect("LOD0")
        .children()
        .filter_map(|node| node.name().map(str::to_owned))
        .collect();
    assert!(names.iter().any(|name| name == "roots"), "{names:?}");

    let saved_scene = grove::scene::load_scene(&scene_path).expect("load saved scene");
    assert!(saved_scene.params.roots.on);
    assert_eq!(saved_scene.params.roots.tap.count, 2);
    assert_eq!(saved_scene.params.roots.lateral.count, 4);
    assert_eq!(saved_scene.params.roots.levels, 2);
    assert!(close(saved_scene.params.roots.spread, 3.1));
    assert!(close(saved_scene.params.roots.ground_depth, 3.2));
    assert_eq!(saved_scene.params.roots.obstacles.len(), 1);

    // preset_save accepts root overrides too.
    let preset_path = dir.path().join("rooted.preset.json");
    client.call_tool(
        6,
        "preset_save",
        json!({
            "out": preset_path.to_str().expect("path"),
            "roots": true,
            "root_lateral_count": 3,
        }),
    );
    let preset_json = std::fs::read_to_string(&preset_path).expect("read preset");
    assert!(preset_json.contains("\"roots\""), "{preset_json}");
}

#[test]
fn root_wind_moves_with_the_gusts() {
    // A calm wind keeps the roots almost still; a strong gust moves them more.
    let params = roots_on(small_params());
    let wind = Wind {
        strength: 1.0,
        speed: 1.2,
        gust_amount: 0.8,
        ..Wind::default()
    };
    let static_tree = generate(&params);
    let mut posed = static_tree.clone();
    grove::wind::apply(&mut posed, &wind, 2.0);
    let max_shift = posed
        .roots
        .positions
        .iter()
        .zip(&static_tree.roots.positions)
        .map(|(a, b)| {
            let d = Vec3::from_array(*a) - Vec3::from_array(*b);
            (d.x * d.x + d.y * d.y + d.z * d.z).sqrt()
        })
        .fold(0.0f32, f32::max);
    assert!(max_shift > 1e-4, "gusts must move at least the fine roots");
    assert!(max_shift < 0.6, "roots must stay near the trunk base");
    // The root triangles exported in OBJ are stable across a fresh build.
    assert_eq!(
        obj_text(&static_tree, "x.mtl"),
        obj_text(&generate(&params), "x.mtl")
    );
}

#[test]
fn roots_follow_the_form_rules() {
    // Roots are real geometry: vertex count above zero and the same seed
    // always gives the same roots.
    for preset in ["oak", "bush"] {
        let mut params = presets::find_builtin(preset).expect("preset").params;
        params.roots = Roots {
            on: true,
            ..Roots::default()
        };
        let tubes = roots::build(&params);
        assert!(!tubes.is_empty(), "{preset} must grow roots");
        let tree = generate(&params);
        assert!(
            tree.roots.vertex_count() > 24,
            "{preset} roots must be real geometry, got {} vertices",
            tree.roots.vertex_count()
        );
        let again = generate(&params);
        assert_eq!(
            tree.roots.positions, again.roots.positions,
            "{preset}: the same seed must give identical roots"
        );
        assert_eq!(tree.roots.indices, again.roots.indices);
        let stats = mesh_stats(&params, 1.0, 0);
        assert_eq!(stats.root_tris, tree.roots.triangle_count());
        assert!(stats.root_tris > 0);
    }

    // Grass tufts and ferns grow a small fibrous mat: many thin, short and
    // shallow roots fanning out from the base.
    for preset in ["grass", "fern"] {
        let mut params = presets::find_builtin(preset).expect("preset").params;
        params.roots = Roots {
            on: true,
            ..Roots::default()
        };
        let tubes = roots::build(&params);
        assert!(
            tubes.len() >= 8,
            "{preset} needs a fibrous mat, got {} tubes",
            tubes.len()
        );
        let tree = generate(&params);
        assert!(
            tree.roots.vertex_count() > 0,
            "{preset} mat must be real geometry"
        );
        let reach = tubes
            .iter()
            .flat_map(|tube| tube.spine.iter())
            .map(|p| (p.x * p.x + p.z * p.z).sqrt())
            .fold(0.0f32, f32::max);
        let depth = tubes
            .iter()
            .flat_map(|tube| tube.spine.iter())
            .map(|p| -p.y)
            .fold(0.0f32, f32::max);
        assert!(reach < 1.0, "{preset} mat must be small, reach {reach}");
        assert!(depth < 0.6, "{preset} mat must be shallow, depth {depth}");
        assert!(
            tubes
                .iter()
                .all(|tube| tube.radii.iter().all(|radius| *radius <= 0.031)),
            "{preset} mat fibers must be thin"
        );
    }

    // The palm gets a shallow spread: wide, but much shallower than a tree.
    let mut palm = presets::find_builtin("palm").expect("palm").params;
    palm.roots = Roots {
        on: true,
        ..Roots::default()
    };
    let palm_tubes = roots::build(&palm);
    assert!(
        !palm_tubes.is_empty(),
        "the palm must grow a shallow spread"
    );
    let palm_reach = palm_tubes
        .iter()
        .flat_map(|tube| tube.spine.iter())
        .map(|p| (p.x * p.x + p.z * p.z).sqrt())
        .fold(0.0f32, f32::max);
    let palm_depth = palm_tubes
        .iter()
        .flat_map(|tube| tube.spine.iter())
        .map(|p| -p.y)
        .fold(0.0f32, f32::max);
    let tree_tubes = roots::build(&roots_on(small_params()));
    let tree_depth = tree_tubes
        .iter()
        .flat_map(|tube| tube.spine.iter())
        .map(|p| -p.y)
        .fold(0.0f32, f32::max);
    assert!(
        palm_reach > 1.5,
        "palm spread must be wide, got {palm_reach}"
    );
    assert!(
        palm_depth < tree_depth * 0.6,
        "palm spread must be shallow: {palm_depth} against a tree's {tree_depth}"
    );

    // Roots off stays empty for every form.
    for preset in ["oak", "bush", "grass", "fern", "palm"] {
        let params = presets::find_builtin(preset).expect("preset").params;
        assert!(
            roots::build(&params).is_empty(),
            "{preset} must have no roots when they are off"
        );
    }
}

#[test]
fn roots_bend_around_obstacles_and_stop_at_the_ground_plane() {
    let mut base = roots_on(small_params());
    base.roots.levels = 0;
    base.roots.tap.count = 0;
    base.roots.lateral.count = 12;
    base.roots.lateral.spread = 4.0;
    base.roots.lateral.depth = 1.4;

    let obstacle = grove::model::RootObstacle {
        center: [1.2, 0.0],
        radius: 0.5,
        height: 2.0,
    };
    let mut tall = base.clone();
    tall.roots.obstacles = vec![obstacle];
    let tree = generate(&tall);
    assert!(!tree.roots.is_empty());
    let mut near = 0usize;
    for p in &tree.roots.positions {
        if p[1] > -obstacle.height {
            let d =
                ((p[0] - obstacle.center[0]).powi(2) + (p[2] - obstacle.center[1]).powi(2)).sqrt();
            assert!(
                d >= obstacle.radius,
                "root vertex {p:?} is inside the tall obstacle (distance {d})"
            );
            if d < obstacle.radius + 0.4 {
                near += 1;
            }
        }
    }
    assert!(
        near > 0,
        "the obstacle must bend at least one root, so the clearance check is real"
    );
    assert_ne!(
        tree.roots.positions,
        generate(&base).roots.positions,
        "the obstacle must change the root geometry"
    );

    // A taller obstacle keeps the deep roots clear too. A shallow one lets
    // deep roots pass under it, so the taller obstacle is what keeps the
    // whole system out of its cylinder.
    let mut shallow = base.clone();
    shallow.roots.obstacles = vec![grove::model::RootObstacle {
        height: 0.25,
        ..obstacle
    }];
    let inside_shallow = generate(&shallow)
        .roots
        .positions
        .iter()
        .filter(|p| {
            let d =
                ((p[0] - obstacle.center[0]).powi(2) + (p[2] - obstacle.center[1]).powi(2)).sqrt();
            d < obstacle.radius && p[1] < -0.4
        })
        .count();
    let inside_tall = tree
        .roots
        .positions
        .iter()
        .filter(|p| {
            let d =
                ((p[0] - obstacle.center[0]).powi(2) + (p[2] - obstacle.center[1]).powi(2)).sqrt();
            d < obstacle.radius
        })
        .count();
    assert!(
        inside_shallow > 0,
        "deep roots should pass under a shallow obstacle"
    );
    assert_eq!(
        inside_tall, 0,
        "a taller obstacle must keep roots clear of it"
    );

    // The system stops at the configurable ground plane depth.
    let mut shallow_ground = base.clone();
    shallow_ground.roots.tap.count = 1;
    shallow_ground.roots.ground_depth = 0.7;
    let tubes = roots::build(&shallow_ground);
    let deepest = tubes
        .iter()
        .flat_map(|tube| tube.spine.iter())
        .map(|p| -p.y)
        .fold(0.0f32, f32::max);
    assert!(
        deepest <= 0.7 + 1e-4,
        "roots went past the ground plane: {deepest}"
    );
    assert!(deepest > 0.6, "the tap root should reach the ground plane");
}

#[test]
fn root_levels_spread_depth_and_length_ratio_shape_the_system() {
    let mut base = roots_on(small_params());
    base.roots.tap.count = 1;
    base.roots.lateral.count = 4;
    base.roots.fine.count = 2;

    // Branching levels: 0 has no children, each further level adds a
    // generation.
    let mut no_children = base.clone();
    no_children.roots.levels = 0;
    let mut one_level = base.clone();
    one_level.roots.levels = 1;
    let mut two_levels = base.clone();
    two_levels.roots.levels = 2;
    let count = |params: &TreeParams| roots::build(params).len();
    let c0 = count(&no_children);
    let c1 = count(&one_level);
    let c2 = count(&two_levels);
    assert_eq!(c0, 5, "tap and four lateral roots only");
    assert!(c1 > c0, "one level adds fine roots: {c1} vs {c0}");
    assert!(c2 > c1, "two levels add grandchildren: {c2} vs {c1}");

    // The same generator, the same seed and the same settings give the same
    // root system.
    assert_eq!(roots::build(&two_levels), roots::build(&two_levels));

    // Top-level spread reaches further and top-level depth goes deeper.
    let reach = |params: &TreeParams| {
        roots::build(params)
            .iter()
            .flat_map(|tube| tube.spine.iter())
            .map(|p| (p.x * p.x + p.z * p.z).sqrt())
            .fold(0.0f32, f32::max)
    };
    let depth = |params: &TreeParams| {
        roots::build(params)
            .iter()
            .flat_map(|tube| tube.spine.iter())
            .map(|p| -p.y)
            .fold(0.0f32, f32::max)
    };
    let mut wide = base.clone();
    wide.roots.spread = 4.5;
    let mut deep = base.clone();
    deep.roots.depth = 4.0;
    deep.roots.ground_depth = 8.0;
    assert!(
        reach(&wide) > reach(&base) + 0.5,
        "top-level spread must reach further"
    );
    assert!(
        depth(&deep) > depth(&base) + 0.5,
        "top-level depth must go deeper"
    );

    // The child length ratio shortens or lengthens each branching level.
    let mut short = base.clone();
    short.roots.length_ratio = 0.3;
    let mut long = base.clone();
    long.roots.length_ratio = 0.9;
    let children =
        |params: &TreeParams| roots::build(params).into_iter().skip(5).collect::<Vec<_>>();
    let short_len: f32 = children(&short)
        .iter()
        .flat_map(|tube| tube.spine.windows(2))
        .map(|pair| pair[0].distance(pair[1]))
        .sum();
    let long_len: f32 = children(&long)
        .iter()
        .flat_map(|tube| tube.spine.windows(2))
        .map(|pair| pair[0].distance(pair[1]))
        .sum();
    assert!(
        long_len > short_len * 1.3,
        "length ratio must change the children: {long_len} vs {short_len}"
    );

    // The spread angle fans the roots out.
    let mut narrow = base.clone();
    narrow.roots.spread_angle = 0.0;
    let mut fan = base.clone();
    fan.roots.spread_angle = 80.0;
    assert_ne!(
        roots::build(&narrow),
        roots::build(&fan),
        "the spread angle must change the roots"
    );
}
