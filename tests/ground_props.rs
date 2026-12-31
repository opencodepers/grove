//! Ground props under the single tree: grass tufts around the base plus rocks
//! and stones, with species and seed control.
//!
//! Proves that the props build from the settings, that species and seed change
//! them, that they live in the scene file, that the headless render and the OBJ
//! and glTF exports carry them, and that the real viewport draws them.

use grove::agent;
use grove::generator;
use grove::presets::find_builtin;
use grove::tree::props::{
    GrassSpecies, GroundProps, GroundPropsMesh, RockSpecies, build, scene_props,
};
use std::path::Path;

fn oak() -> (grove::model::TreeParams, grove::mesh::TreeMesh) {
    let preset = find_builtin("oak").expect("oak preset");
    let mut params = grove::model::TreeParams::default();
    let mut materials = grove::model::Materials::default();
    preset.apply(&mut params, &mut materials);
    let tree = generator::generate(&params);
    (params, tree)
}

fn diff_pixels(a: &image::RgbaImage, b: &image::RgbaImage) -> usize {
    assert_eq!(a.dimensions(), b.dimensions());
    a.pixels()
        .zip(b.pixels())
        .filter(|(p, q)| {
            (p[0] as i32 - q[0] as i32).abs()
                + (p[1] as i32 - q[1] as i32).abs()
                + (p[2] as i32 - q[2] as i32).abs()
                > 18
        })
        .count()
}

#[test]
fn the_default_ground_has_grass_tufts_and_rocks_around_the_base() {
    let (params, tree) = oak();
    let props = GroundProps::default();
    assert!(props.on, "the ground props are on by default");
    let mesh = build(&props, &params, tree.bounds);
    assert!(!mesh.grass.is_empty() && !mesh.rocks.is_empty());
    assert!(mesh.grass.triangle_count() > 4000, "grass triangles");
    assert!(mesh.rocks.triangle_count() > 800, "rock triangles");
    // Every vertex has a colour and a canopy shade value inside 0..1.
    for data in [&mesh.grass, &mesh.rocks] {
        assert_eq!(data.positions.len(), data.colors.len());
        assert_eq!(data.positions.len(), data.normals.len());
        assert_eq!(data.positions.len(), data.shade.len());
        assert_eq!(data.positions.len(), data.uvs.len());
        for colour in &data.colors {
            assert!(colour.iter().all(|c| (0.0..=1.0).contains(c)));
        }
        for shade in &data.shade {
            assert!((0.0..=1.0).contains(shade), "shade {shade}");
        }
        assert!(data.indices.len() % 3 == 0);
        assert!(
            data.indices
                .iter()
                .all(|i| (*i as usize) < data.positions.len())
        );
    }
    // Rocks stand on the ground: the foot is buried a little, and the top
    // rises clearly above the ground line.
    let low = mesh
        .rocks
        .positions
        .iter()
        .map(|p| p[1])
        .fold(f32::INFINITY, f32::min);
    let high = mesh
        .rocks
        .positions
        .iter()
        .map(|p| p[1])
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        low >= -props.rock_size * 1.6,
        "a rock hangs far below the ground: {low}"
    );
    assert!(
        high > props.rock_size * 0.5 && high < props.rock_size * 2.6,
        "rock top {high} for size {}",
        props.rock_size
    );
    // Both stay inside the scatter radii, with room for the rock size.
    let radius = |data: &grove::mesh::MeshData| {
        data.positions
            .iter()
            .map(|p| (p[0] * p[0] + p[2] * p[2]).sqrt())
            .fold(0.0f32, f32::max)
    };
    let grass_reach = radius(&mesh.grass);
    let rock_reach = radius(&mesh.rocks);
    assert!(
        grass_reach <= props.grass_radius + 0.5,
        "grass reaches {grass_reach:.2} m, past its {:.1} m radius",
        props.grass_radius
    );
    assert!(
        grass_reach >= props.grass_radius * 0.6,
        "grass reach {grass_reach:.2}"
    );
    assert!(
        rock_reach <= props.rock_radius + props.rock_size * 1.5,
        "rocks reach {rock_reach:.2} m, past their radius"
    );
    // A clear ring around the trunk: no blade or stone pokes through the bark.
    let trunk = params.base_radius * 1.05;
    let near = |data: &grove::mesh::MeshData| {
        data.positions
            .iter()
            .map(|p| (p[0] * p[0] + p[2] * p[2]).sqrt())
            .fold(f32::INFINITY, f32::min)
    };
    assert!(near(&mesh.grass) > trunk * 0.9, "grass inside the trunk");
    assert!(near(&mesh.rocks) > trunk * 0.8, "a rock touches the trunk");
    // The scatter is a pure function of the settings.
    let again = build(&props, &params, tree.bounds);
    assert_eq!(
        mesh, again,
        "the same seed and settings must give the same ground"
    );
    // Off gives nothing, and scene_props reports that.
    let off = GroundProps {
        on: false,
        ..GroundProps::default()
    };
    assert!(scene_props(&off, &params, &tree).is_none());
    assert!(scene_props(&props, &params, &tree).is_some());
}

#[test]
fn species_and_seed_control_the_grass_and_the_rocks() {
    let (params, tree) = oak();
    let base = GroundProps::default();
    let reference = build(&base, &params, tree.bounds);
    // Every grass species makes its own blades: a different count, shape or
    // colour from the meadow default and from each other.
    let mut grass_meshes: Vec<GroundPropsMesh> = Vec::new();
    for species in GrassSpecies::ALL {
        let props = GroundProps {
            grass: species,
            ..base.clone()
        };
        let mesh = build(&props, &params, tree.bounds);
        assert!(!mesh.grass.is_empty(), "{} made no grass", species.label());
        if species != base.grass {
            assert_ne!(
                mesh.grass.positions,
                reference.grass.positions,
                "{} grew the same blades as the meadow",
                species.label()
            );
            assert_ne!(
                mesh.grass.colors,
                reference.grass.colors,
                "{} has the meadow colour",
                species.label()
            );
        }
        grass_meshes.push(mesh);
    }
    for i in 0..grass_meshes.len() {
        for j in (i + 1)..grass_meshes.len() {
            assert_ne!(
                grass_meshes[i].grass.triangle_count(),
                grass_meshes[j].grass.triangle_count(),
                "grass species {} and {} build the same tufts",
                GrassSpecies::ALL[i].label(),
                GrassSpecies::ALL[j].label()
            );
        }
    }
    // Each species parses back from its id, so a scene file or a command can
    // name it.
    for species in GrassSpecies::ALL {
        assert_eq!(GrassSpecies::parse(species.id()), Some(species));
        assert_eq!(GrassSpecies::parse(species.label()), Some(species));
    }
    // Rock species change the stone colour and how flat it lies.
    let mut rock_heights: Vec<(f32, [f32; 3])> = Vec::new();
    for species in RockSpecies::ALL {
        let props = GroundProps {
            rock: species,
            ..base.clone()
        };
        let mesh = build(&props, &params, tree.bounds);
        assert!(!mesh.rocks.is_empty(), "{} made no rocks", species.label());
        let high = mesh
            .rocks
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            high > base.rock_size * 0.4,
            "{} rock is not above ground",
            species.label()
        );
        let mean: [f32; 3] = mesh.rocks.colors.iter().fold([0.0; 3], |mut sum, c| {
            sum[0] += c[0];
            sum[1] += c[1];
            sum[2] += c[2];
            sum
        });
        let count = mesh.rocks.colors.len().max(1) as f32;
        rock_heights.push((high, [mean[0] / count, mean[1] / count, mean[2] / count]));
        assert_eq!(RockSpecies::parse(species.id()), Some(species));
    }
    for i in 0..rock_heights.len() {
        for j in (i + 1)..rock_heights.len() {
            let (a, b) = (rock_heights[i], rock_heights[j]);
            let colour_gap =
                (a.1[0] - b.1[0]).abs() + (a.1[1] - b.1[1]).abs() + (a.1[2] - b.1[2]).abs();
            assert!(
                colour_gap > 0.03 || (a.0 - b.0).abs() > 0.03,
                "rock species {} and {} look the same",
                RockSpecies::ALL[i].label(),
                RockSpecies::ALL[j].label()
            );
        }
    }
    // Slate is the flattest and granite the roundest.
    let height_of = |species: RockSpecies| {
        let props = GroundProps {
            rock: species,
            ..base.clone()
        };
        let mesh = build(&props, &params, tree.bounds);
        let high = mesh
            .rocks
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);
        high
    };
    assert!(height_of(RockSpecies::Slate) < height_of(RockSpecies::Granite));
    // A different seed makes a different scatter; the same seed is exact.
    let mut changed = 0;
    let mut total = 0;
    for seed in [8u64, 9, 10, 77, 1234] {
        let props = GroundProps {
            seed,
            ..base.clone()
        };
        let mesh = build(&props, &params, tree.bounds);
        assert!(!mesh.grass.is_empty() && !mesh.rocks.is_empty());
        total += reference.grass.positions.len() + reference.rocks.positions.len();
        for (a, b) in mesh
            .grass
            .positions
            .iter()
            .zip(reference.grass.positions.iter())
        {
            if a != b {
                changed += 1;
            }
        }
    }
    assert!(
        changed > total / 2,
        "the seed moved only {changed} of {total} vertices"
    );
    // Count zero removes the grass or the rocks, the other stays.
    let no_rocks = GroundProps {
        rock_count: 0,
        ..base.clone()
    };
    let mesh = build(&no_rocks, &params, tree.bounds);
    assert!(mesh.rocks.is_empty() && !mesh.grass.is_empty());
    let no_grass = GroundProps {
        grass_count: 0,
        ..base
    };
    let mesh = build(&no_grass, &params, tree.bounds);
    assert!(mesh.grass.is_empty() && !mesh.rocks.is_empty());
}

#[test]
fn the_scene_file_saves_and_loads_the_ground_props() {
    let mut scene = agent::new_scene("oak", Some(11212)).expect("oak scene");
    assert!(scene.ground_props.on, "a new oak scene has ground props on");
    scene.ground_props = GroundProps {
        seed: 4242,
        grass: GrassSpecies::Fescue,
        grass_count: 77,
        grass_radius: 5.5,
        grass_height: 0.48,
        rock: RockSpecies::Slate,
        rock_count: 9,
        rock_radius: 4.8,
        rock_size: 0.33,
        ..GroundProps::default()
    };
    let text = scene.to_json().expect("scene JSON");
    let value: serde_json::Value = serde_json::from_str(&text).expect("JSON value");
    assert_eq!(value["ground_props"]["grass"], "fescue");
    assert_eq!(value["ground_props"]["rock"], "slate");
    assert_eq!(value["ground_props"]["seed"], 4242);
    assert_eq!(value["ground_props"]["grass_count"], 77);
    let loaded = grove::tree::scene::SceneFile::from_json(&text).expect("scene loads");
    assert_eq!(loaded.ground_props, scene.ground_props);
    // An older scene without the field loads with the default props on.
    let mut old = value.clone();
    old.as_object_mut().expect("object").remove("ground_props");
    let older = grove::tree::scene::SceneFile::from_json(&old.to_string()).expect("old scene");
    assert_eq!(older.ground_props, GroundProps::default());
    // Out-of-range values clamp on load instead of breaking the scene.
    let mut wild = value.clone();
    wild["ground_props"]["grass_count"] = serde_json::json!(99_999);
    wild["ground_props"]["rock_size"] = serde_json::json!(50.0);
    let clamped =
        grove::tree::scene::SceneFile::from_json(&wild.to_string()).expect("clamped scene");
    assert_eq!(clamped.ground_props.grass_count, 400);
    assert_eq!(clamped.ground_props.rock_size, 2.5);
}

#[test]
fn the_headless_render_shows_the_ground_props() {
    let mut on = agent::new_scene("oak", Some(11212)).expect("oak scene");
    let mut off = on.clone();
    off.ground_props.on = false;
    let dir = std::env::temp_dir().join(format!("grove_props_render_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let on_path = dir.join("on.png");
    let off_path = dir.join("off.png");
    agent::render_scene(&on, &on_path, 240, 180, "lit").expect("render with props");
    agent::render_scene(&off, &off_path, 240, 180, "lit").expect("render without props");
    let a = image::open(&on_path).expect("with props").to_rgba8();
    let b = image::open(&off_path).expect("without props").to_rgba8();
    let changed = diff_pixels(&a, &b);
    assert!(
        changed > 60,
        "the headless render ignored the ground props: only {changed} pixels changed"
    );
    // A different grass species changes the render too: the meadow is not a
    // fixed stamp.
    on.ground_props.grass = GrassSpecies::Sedge;
    on.ground_props.rock = RockSpecies::Granite;
    let other_path = dir.join("other.png");
    agent::render_scene(&on, &other_path, 240, 180, "lit").expect("render other props");
    let c = image::open(&other_path).expect("other props").to_rgba8();
    assert!(
        diff_pixels(&a, &c) > 30,
        "the render did not follow the species"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_obj_export_writes_the_ground_props() {
    let mut scene = agent::new_scene("oak", Some(11212)).expect("oak scene");
    let dir = std::env::temp_dir().join(format!("grove_props_obj_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let with = dir.join("with.obj");
    agent::export_scene(&scene, "obj", &with).expect("OBJ with props");
    let text = std::fs::read_to_string(&with).expect("OBJ text");
    let mtl = std::fs::read_to_string(with.with_extension("mtl")).expect("MTL text");
    assert!(text.contains("\no GroundGrass\n"), "no grass object");
    assert!(text.contains("\no GroundRocks\n"), "no rock object");
    assert!(text.contains("usemtl GroundGrass"));
    assert!(text.contains("usemtl GroundRocks"));
    assert!(mtl.contains("newmtl GroundGrass"));
    assert!(mtl.contains("newmtl GroundRocks"));
    // Prop vertices carry a colour: `v x y z r g b`.
    let coloured = text
        .lines()
        .skip_while(|line| !line.starts_with("o GroundGrass"))
        .skip(1)
        .take_while(|line| line.starts_with("v "))
        .filter(|line| line.split_whitespace().count() == 7)
        .count();
    assert!(coloured > 1500, "only {coloured} coloured grass vertices");
    // With the props off the file is the plain tree again.
    scene.ground_props.on = false;
    let without = dir.join("without.obj");
    agent::export_scene(&scene, "obj", &without).expect("OBJ without props");
    let plain = std::fs::read_to_string(&without).expect("plain OBJ text");
    assert!(!plain.contains("GroundGrass") && !plain.contains("GroundRocks"));
    let plain_mtl = std::fs::read_to_string(without.with_extension("mtl")).expect("plain MTL");
    assert!(!plain_mtl.contains("GroundGrass"));
    let _ = std::fs::remove_dir_all(&dir);
}

fn glb_json(path: &Path) -> serde_json::Value {
    let bytes = std::fs::read(path).expect("glb bytes");
    assert_eq!(&bytes[0..4], b"glTF");
    let length = u32::from_le_bytes(bytes[12..16].try_into().expect("chunk length")) as usize;
    assert_eq!(&bytes[16..20], b"JSON");
    serde_json::from_slice(&bytes[20..20 + length]).expect("glb JSON chunk")
}

#[test]
fn the_gltf_export_writes_the_ground_props() {
    let mut scene = agent::new_scene("oak", Some(11212)).expect("oak scene");
    let (params, tree) = oak();
    let props = build(&scene.ground_props, &params, tree.bounds);
    let dir = std::env::temp_dir().join(format!("grove_props_gltf_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let with = dir.join("with.glb");
    agent::export_scene(&scene, "glb", &with).expect("glTF with props");
    let doc = glb_json(&with);
    let nodes = doc["nodes"].as_array().expect("nodes");
    let node = |name: &str| {
        nodes
            .iter()
            .position(|node| node["name"] == name)
            .unwrap_or_else(|| panic!("no {name} node"))
    };
    let grass_node = &nodes[node("ground_grass")];
    let rocks_node = &nodes[node("ground_rocks")];
    assert!(grass_node["mesh"].is_number() && rocks_node["mesh"].is_number());
    assert!(
        nodes[0]["children"]
            .as_array()
            .expect("root children")
            .iter()
            .any(|child| child.as_u64() == Some(node("ground_grass") as u64))
    );
    let meshes = doc["meshes"].as_array().expect("meshes");
    let check = |node: &serde_json::Value, mesh: &grove::mesh::MeshData, material: &str| {
        let mesh_json = &meshes[node["mesh"].as_u64().expect("mesh index") as usize];
        let primitive = &mesh_json["primitives"][0];
        let attributes = primitive["attributes"].as_object().expect("attributes");
        assert!(attributes.contains_key("POSITION"));
        assert!(attributes.contains_key("NORMAL"));
        assert!(attributes.contains_key("COLOR_0"), "no vertex colours");
        let material_name = &doc["materials"]
            [primitive["material"].as_u64().expect("material index") as usize]["name"];
        assert_eq!(material_name, material);
        let accessors = doc["accessors"].as_array().expect("accessors");
        let count = accessors[attributes["COLOR_0"].as_u64().unwrap() as usize]["count"]
            .as_u64()
            .unwrap();
        assert_eq!(count as usize, mesh.positions.len());
        let indices = accessors[primitive["indices"].as_u64().unwrap() as usize]["count"]
            .as_u64()
            .unwrap();
        assert_eq!(indices as usize, mesh.indices.len());
        let min = accessors[attributes["POSITION"].as_u64().unwrap() as usize]["min"]
            .as_array()
            .expect("min");
        for (axis, point) in min.iter().enumerate() {
            let want = mesh
                .positions
                .iter()
                .map(|p| p[axis])
                .fold(f32::INFINITY, f32::min);
            assert!((point.as_f64().unwrap() as f32 - want).abs() < 1e-3);
        }
    };
    check(grass_node, &props.grass, "ground_grass");
    check(rocks_node, &props.rocks, "ground_rocks");
    // The sidecar .gltf keeps the same nodes.
    let gltf = dir.join("with.gltf");
    agent::export_scene(&scene, "gltf", &gltf).expect("glTF JSON with props");
    let text = std::fs::read_to_string(&gltf).expect("gltf text");
    assert!(
        text.contains("ground_grass") && text.contains("ground_rocks") && text.contains("COLOR_0")
    );
    // Off: the plain tree export, with no prop nodes or materials.
    scene.ground_props.on = false;
    let without = dir.join("without.glb");
    agent::export_scene(&scene, "glb", &without).expect("glTF without props");
    let plain = glb_json(&without);
    let names: Vec<String> = plain["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .map(|node| node["name"].as_str().unwrap_or("").to_owned())
        .collect();
    assert!(!names.iter().any(|name| name.starts_with("ground_")));
    let materials: Vec<String> = plain["materials"]
        .as_array()
        .expect("materials")
        .iter()
        .map(|material| material["name"].as_str().unwrap_or("").to_owned())
        .collect();
    assert!(!materials.iter().any(|name| name.starts_with("ground_")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_viewport_draws_the_ground_props_and_follows_their_settings() {
    use grove::ui_render::{self, RenderOptions};
    let render = |props: GroundProps| -> Option<image::RgbaImage> {
        // A full-window render, so the viewport shows the tree base and the
        // grass and rocks around it.
        let options = RenderOptions {
            width: 1280,
            height: 800,
            ground_props: Some(props),
            ..RenderOptions::default()
        };
        match ui_render::render(&options) {
            Ok(rendered) => Some(rendered.image),
            Err(error) if grove::gpu::is_no_adapter(&error) => None,
            Err(error) => panic!("the UI render failed: {error}"),
        }
    };
    let base = GroundProps::default();
    let Some(on) = render(base.clone()) else {
        return;
    };
    let off = render(GroundProps {
        on: false,
        ..base.clone()
    })
    .expect("render with props off");
    let changed = diff_pixels(&on, &off);
    assert!(
        changed > 400,
        "the viewport ignored the ground props: only {changed} pixels changed"
    );
    // Species and seed reach the viewport too.
    let fescue = render(GroundProps {
        grass: GrassSpecies::Fescue,
        rock: RockSpecies::Sandstone,
        ..base.clone()
    })
    .expect("render fescue");
    assert!(
        diff_pixels(&on, &fescue) > 150,
        "the viewport ignored the species"
    );
    let reseeded = render(GroundProps {
        seed: 99,
        ..base.clone()
    })
    .expect("render reseeded");
    assert!(
        diff_pixels(&on, &reseeded) > 60,
        "the viewport ignored the props seed"
    );
}

#[test]
fn ground_material_controls_colour_density_and_scatter() {
    let (params, tree) = oak();
    let base = GroundProps::default();
    let reference = build(&base, &params, tree.bounds);
    assert_eq!(base.grass_density, 1.0);
    assert_eq!(base.rock_scatter, 1.0);
    assert_eq!(base.tuft_count(), base.grass_count);
    assert_eq!(base.placed_rock_count(), base.rock_count);

    // Grass density thins the tufts and the small plants with them.
    let half = build(
        &GroundProps {
            grass_density: 0.5,
            ..base.clone()
        },
        &params,
        tree.bounds,
    );
    assert!(
        half.grass.triangle_count() < reference.grass.triangle_count() * 7 / 10,
        "half density still drew {} of {} triangles",
        half.grass.triangle_count(),
        reference.grass.triangle_count()
    );
    assert!(half.grass.triangle_count() > reference.grass.triangle_count() / 4);
    assert_eq!(
        half.rocks, reference.rocks,
        "grass density must not move rocks"
    );
    let none = build(
        &GroundProps {
            grass_density: 0.0,
            ..base.clone()
        },
        &params,
        tree.bounds,
    );
    assert!(none.grass.is_empty(), "grass density 0 still drew grass");
    assert!(!none.rocks.is_empty(), "rock scatter 1 keeps the rocks");

    // Rock scatter thins the stones only.
    let sparse = build(
        &GroundProps {
            rock_scatter: 0.5,
            ..base.clone()
        },
        &params,
        tree.bounds,
    );
    assert!(sparse.rocks.triangle_count() < reference.rocks.triangle_count());
    assert!(sparse.rocks.triangle_count() > reference.rocks.triangle_count() / 3);
    // Rocks clear their own spots, so the grass shifts a little, but the
    // amount of grass stays the same within a few percent.
    let grass = sparse.grass.triangle_count() as f32;
    let reference_grass = reference.grass.triangle_count() as f32;
    assert!(
        (grass - reference_grass).abs() < reference_grass * 0.05,
        "rock scatter changed the grass from {reference_grass} to {grass} triangles"
    );
    let bare = build(
        &GroundProps {
            rock_scatter: 0.0,
            ..base.clone()
        },
        &params,
        tree.bounds,
    );
    assert!(bare.rocks.is_empty(), "rock scatter 0 still placed rocks");
    assert!(!bare.grass.is_empty());

    // The ground colour reaches both the blade bases and the stone feet.
    let red = build(
        &GroundProps {
            ground_color: [0.78, 0.22, 0.12],
            ..base.clone()
        },
        &params,
        tree.bounds,
    );
    assert_ne!(
        red.grass.colors, reference.grass.colors,
        "ground colour missed the grass"
    );
    assert_eq!(
        red.grass.positions, reference.grass.positions,
        "colour moved the blades"
    );
    assert_ne!(
        red.rocks.colors, reference.rocks.colors,
        "ground colour missed the rocks"
    );
    assert_eq!(
        red.rocks.positions.len(),
        reference.rocks.positions.len(),
        "ground colour must not move the stones"
    );

    // Out-of-range values clamp instead of breaking the builder.
    let wild = GroundProps {
        grass_density: f32::NAN,
        rock_scatter: 4.0,
        ground_color: [f32::INFINITY, 0.5, -1.0],
        clover_count: 99_999,
        rosette_count: 99_999,
        ..base.clone()
    }
    .clamped();
    assert_eq!(wild.grass_density, 1.0);
    assert_eq!(wild.rock_scatter, 1.0);
    assert_eq!(wild.ground_color, [0.20, 0.15, 0.10]);
    assert_eq!(wild.clover_count, grove::tree::props::MAX_CLOVER);
    assert_eq!(wild.rosette_count, grove::tree::props::MAX_ROSETTES);

    // The new fields save in the scene and old scenes load the defaults.
    let mut scene = agent::new_scene("oak", Some(11212)).expect("oak scene");
    scene.ground_props = GroundProps {
        ground_color: [0.40, 0.30, 0.20],
        grass_density: 0.6,
        rock_scatter: 0.4,
        clover_count: 12,
        rosette_count: 3,
        ..base.clone()
    };
    let text = scene.to_json().expect("scene JSON");
    let value: serde_json::Value = serde_json::from_str(&text).expect("JSON value");
    assert_eq!(value["ground_props"]["grass_density"], 0.6);
    assert_eq!(value["ground_props"]["rock_scatter"], 0.4);
    assert_eq!(value["ground_props"]["clover_count"], 12);
    let loaded = grove::tree::scene::SceneFile::from_json(&text).expect("scene loads");
    assert_eq!(loaded.ground_props, scene.ground_props);
    let mut old = value;
    for field in [
        "ground_color",
        "grass_density",
        "rock_scatter",
        "clover_count",
        "rosette_count",
    ] {
        old["ground_props"].as_object_mut().unwrap().remove(field);
    }
    let older = grove::tree::scene::SceneFile::from_json(&old.to_string()).expect("old scene");
    assert_eq!(older.ground_props, GroundProps::default());
}

#[test]
fn grass_blades_bend_vary_in_colour_and_rocks_are_grounded_boulders() {
    let (params, tree) = oak();
    let props = GroundProps::default();
    let mesh = build(&props, &params, tree.bounds);
    // The blades are not one flat colour: the palette spans deep green to
    // light and yellow-green with a few straw accents.
    let greens: Vec<f32> = mesh.grass.colors.iter().map(|c| c[1]).collect();
    let low = greens.iter().cloned().fold(f32::INFINITY, f32::min);
    let high = greens.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    assert!(
        high - low > 0.20,
        "grass colour range is only {low:.2}..{high:.2}"
    );
    let straw = mesh
        .grass
        .colors
        .iter()
        .filter(|c| c[0] > c[1] * 0.98 && c[2] < c[1] * 0.75)
        .count();
    assert!(straw > 0, "no dry straw accents among the blades");
    // Blades bend: within the grass mesh there are vertices far from the
    // tuft bases, and the blades arch outward rather than standing straight.
    let blade_verts = mesh
        .grass
        .positions
        .iter()
        .filter(|p| p[1] > 0.12 && p[1] < props.grass_height * 1.3)
        .count();
    assert!(
        blade_verts > 500,
        "few blade vertices at height: {blade_verts}"
    );

    // Clover and rosettes add small plants on top of the grass, and the
    // counts control them.
    let plain = build(
        &GroundProps {
            clover_count: 0,
            rosette_count: 0,
            ..props.clone()
        },
        &params,
        tree.bounds,
    );
    assert!(
        mesh.grass.triangle_count() > plain.grass.triangle_count() + 200,
        "clover and rosettes added {} triangles",
        mesh.grass.triangle_count() - plain.grass.triangle_count()
    );
    let more = build(
        &GroundProps {
            clover_count: 90,
            rosette_count: 30,
            ..props.clone()
        },
        &params,
        tree.bounds,
    );
    assert!(more.grass.triangle_count() > mesh.grass.triangle_count());
    assert_eq!(
        more.rocks, mesh.rocks,
        "small plants must not move the rocks"
    );

    // Every rock is grounded: the lowest vertex sits a little under the
    // ground plane, so nothing floats, and the boulders still rise clearly
    // above it. The lowest point tracks the rock size.
    for species in RockSpecies::ALL {
        let props = GroundProps {
            rock: species,
            rock_count: 24,
            ..GroundProps::default()
        };
        let mesh = build(&props, &params, tree.bounds);
        let low = mesh
            .rocks
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::INFINITY, f32::min);
        let high = mesh
            .rocks
            .positions
            .iter()
            .map(|p| p[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            low < 0.0 && low >= -props.rock_size * 0.9,
            "{} foot {low}",
            species.label()
        );
        assert!(
            high > props.rock_size * 0.45,
            "{} top {high}",
            species.label()
        );
    }
}
