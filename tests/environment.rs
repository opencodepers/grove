//! Environment-aware growth: terrain and slope, surface types and snow,
//! terrain-following roots, light-aware branches, branch obstacles, saves,
//! CLI, MCP and the neutral default that keeps old trees unchanged.

use glam::Vec3;
use grove::generator::generate;
use grove::model::{RootObstacle, TreeParams};
use grove::presets;
use grove::scene::SceneFile;
use grove::species::SpeciesFile;
use grove::tree::environment::{
    Environment, GrowthEnv, SurfaceKind, TerrainField, TerrainSource, branch_dies_back,
    shaded_length_multiplier,
};
use grove::tree::forest::ForestParams;
use grove::tree::roots;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

fn test_params() -> TreeParams {
    let mut params = presets::find_builtin("oak").expect("oak preset").params;
    // A small, flat-crowned two-level tree with classic oval leaves. The
    // shape is pinned here, so this test does not depend on how the built-in
    // oak preset looks in the viewport.
    params.trunk_height = 6.8;
    params.base_radius = 0.46;
    params.taper = 0.12;
    params.curve = 0.12;
    params.lean_degrees = 1.5;
    params.branch_count = 6;
    params.branch_start = 0.25;
    params.split_angle = 58.0;
    params.spread = 0.55;
    params.levels = 2;
    params.children_per_split = 2;
    params.length_ratio = 0.72;
    params.crown_taper = 0.35;
    params.branch_droop = 0.25;
    params.gnarl = 0.35;
    params.leaf_size = 0.2;
    params.leaf_aspect = 0.9;
    params.level_overrides = Vec::new();
    params.segments_per_branch = 3;
    params.radial_segments = 5;
    params.leaf_density = 0.25;
    params.leaf_count_per_meter = 10.0;
    params.seed = 23;
    params
}

fn env_on() -> Environment {
    Environment {
        on: true,
        ..Environment::default()
    }
}

/// A procedural terrain and seed whose slope at the origin is steep enough to
/// be past `limit` degrees.
fn steep_seed(limit: f32) -> u64 {
    for seed in 0..500u64 {
        let env = Environment {
            on: true,
            terrain: TerrainSource::Procedural,
            height_scale: 16.0,
            wavelength: 8.0,
            ..Environment::default()
        };
        let field = TerrainField::from_environment(&env, seed);
        if field.slope_degrees(0.0, 0.0) > limit + 4.0 {
            return seed;
        }
    }
    panic!("no steep seed found");
}

fn tree_height(params: &TreeParams) -> f32 {
    generate(params).bounds.size().y
}

#[test]
fn the_default_environment_is_neutral_and_old_scenes_load_it() {
    let default = Environment::default();
    assert!(!default.on);
    assert!(default.is_neutral());
    assert_eq!(default.terrain, TerrainSource::Flat);
    assert_eq!(default.surface, SurfaceKind::Soil);
    assert!(default.light_on);
    assert!(default.obstacle_bend);

    // A default tree and a tree with the environment explicitly off are the
    // same tree, vertex for vertex.
    let plain = test_params();
    let mut off = plain.clone();
    off.environment = env_on();
    off.environment.on = false;
    let a = generate(&plain);
    let b = generate(&off);
    assert_eq!(a.bark.positions, b.bark.positions);
    assert_eq!(a.leaves.positions, b.leaves.positions);

    // An old scene file with no environment block loads with neutral defaults.
    let mut value = serde_json::to_value(SceneFile::new(
        test_params(),
        Default::default(),
        Default::default(),
        3,
        1.0,
    ))
    .expect("scene json");
    value["params"]
        .as_object_mut()
        .unwrap()
        .remove("environment");
    let old: SceneFile = serde_json::from_value(value).expect("old scene loads");
    assert!(!old.params.environment.on);
    assert_eq!(old.params.environment, Environment::default());
    let rebuilt: TreeParams = serde_json::from_value(json!({ "seed": 5 })).expect("old params");
    assert!(rebuilt.environment.is_neutral());

    // A species file and a forest file carry the environment block.
    let mut species = SpeciesFile::from_plant("Env oak", &plain, &Default::default());
    let mut env = env_on();
    env.terrain = TerrainSource::Procedural;
    env.surface = SurfaceKind::Snow;
    env.light_strength = 0.8;
    env.sun_azimuth = 210.0;
    env.slope_limit = 25.0;
    species.generator.environment = env.clone();
    let round: SpeciesFile =
        serde_json::from_str(&serde_json::to_string(&species).expect("species")).expect("load");
    assert_eq!(round.params().environment, env.clamped());

    let forest = ForestParams {
        environment: env.clone(),
        ..ForestParams::default()
    };
    let round_forest: ForestParams =
        serde_json::from_str(&serde_json::to_string(&forest).expect("forest")).expect("load");
    assert_eq!(round_forest.environment, env.clamped());
}

#[test]
fn a_steeper_slope_gives_shorter_growth() {
    let limit = 38.0;
    let seed = steep_seed(limit);
    let flat_env = Environment {
        on: true,
        terrain: TerrainSource::Flat,
        slope_limit: limit,
        light_on: false,
        ..Environment::default()
    };
    let steep_env = Environment {
        on: true,
        terrain: TerrainSource::Procedural,
        height_scale: 16.0,
        wavelength: 8.0,
        slope_limit: limit,
        light_on: false,
        ..Environment::default()
    };
    let field = TerrainField::from_environment(&steep_env, seed);
    let slope = field.slope_degrees(0.0, 0.0);
    assert!(slope > limit, "seed {seed} slope {slope}");

    let mut flat = test_params();
    flat.seed = seed;
    flat.environment = flat_env;
    let mut steep = flat.clone();
    steep.environment = steep_env;

    let flat_env_growth = GrowthEnv::new(&flat);
    let steep_env_growth = GrowthEnv::new(&steep);
    assert!(close(flat_env_growth.growth_scale(), 1.0));
    assert!(
        steep_env_growth.growth_scale() <= 0.06,
        "a slope past the limit must stop growth, got {}",
        steep_env_growth.growth_scale()
    );

    let flat_tree = generate(&flat);
    let steep_tree = generate(&steep);
    let flat_height = flat_tree.bounds.size().y;
    let steep_height = steep_tree.bounds.size().y;
    assert!(
        steep_height < flat_height * 0.6,
        "steep tree {steep_height} should be much shorter than flat tree {flat_height}"
    );

    // A gentler slope slows growth smoothly: steeper ground is shorter at
    // every step, and the growth scale is monotonic in slope.
    let mut previous = f32::INFINITY;
    for amplitude in [0.0f32, 0.5, 1.0, 2.0, 4.0] {
        let env = Environment {
            on: true,
            terrain: TerrainSource::Procedural,
            height_scale: amplitude,
            wavelength: 8.0,
            slope_limit: 89.0,
            light_on: false,
            ..Environment::default()
        };
        let mut params = test_params();
        params.seed = seed;
        params.environment = env;
        let height = tree_height(&params);
        assert!(
            height <= previous + 0.5,
            "amplitude {amplitude} grew taller: {height} > {previous}"
        );
        previous = height;
    }
}

#[test]
fn surface_types_follow_slope_and_elevation() {
    let env = Environment {
        on: true,
        terrain: TerrainSource::Procedural,
        height_scale: 8.0,
        wavelength: 8.0,
        surface: SurfaceKind::Soil,
        rock_slope: 34.0,
        snow_line: 0.72,
        sand_level: 0.2,
        ..Environment::default()
    };
    // The pure rule: steep is rock, high soil is snow, low soil is sand.
    assert_eq!(env.surface_for(45.0, 0.5), SurfaceKind::Rock);
    assert_eq!(env.surface_for(10.0, 0.9), SurfaceKind::Snow);
    assert_eq!(env.surface_for(10.0, 0.1), SurfaceKind::Sand);
    assert_eq!(env.surface_for(10.0, 0.5), SurfaceKind::Soil);

    // A plain surface type applies everywhere on flat ground.
    for surface in SurfaceKind::ALL {
        let mut plain = env.clone();
        plain.terrain = TerrainSource::Flat;
        plain.surface = surface;
        let field = TerrainField::from_environment(&plain, 1);
        assert_eq!(field.surface(3.0, -2.0), surface);
    }
    assert_eq!(SurfaceKind::parse("snow"), Some(SurfaceKind::Snow));
    assert_eq!(SurfaceKind::parse("stone"), Some(SurfaceKind::Rock));
    assert_eq!(SurfaceKind::parse("mud"), None);

    // On the procedural field, steep spots come out as rock.
    let field = TerrainField::from_environment(&env, 7);
    let mut saw_rock = false;
    for ix in -10..=10 {
        for iz in -10..=10 {
            let x = ix as f32 * 2.5;
            let z = iz as f32 * 2.5;
            if field.slope_degrees(x, z) >= env.rock_slope {
                assert_eq!(field.surface(x, z), SurfaceKind::Rock);
                saw_rock = true;
            }
        }
    }
    assert!(saw_rock, "the procedural terrain should have rocky slopes");
}

#[test]
fn a_snow_surface_shortens_the_season() {
    let soil = Environment {
        on: true,
        terrain: TerrainSource::Flat,
        surface: SurfaceKind::Soil,
        light_on: false,
        snow_shorten: 0.8,
        ..Environment::default()
    };
    let snow = Environment {
        surface: SurfaceKind::Snow,
        ..soil.clone()
    };
    let mut soil_params = test_params();
    soil_params.environment = soil;
    let mut snow_params = test_params();
    snow_params.environment = snow;
    let soil_env = GrowthEnv::new(&soil_params);
    let snow_env = GrowthEnv::new(&snow_params);
    assert_eq!(soil_env.surface(), SurfaceKind::Soil);
    assert_eq!(snow_env.surface(), SurfaceKind::Snow);
    assert!(close(soil_env.growth_scale(), 1.0));
    assert!(snow_env.growth_scale() < 0.75);

    let soil_height = tree_height(&soil_params);
    let snow_height = tree_height(&snow_params);
    assert!(
        snow_height < soil_height * 0.85,
        "snow {snow_height} should be shorter than soil {soil_height}"
    );
    let soil_tree = generate(&soil_params);
    let snow_tree = generate(&snow_params);
    assert!(
        snow_tree.leaves.positions.len() < soil_tree.leaves.positions.len(),
        "a shorter season carries fewer leaves"
    );
}

#[test]
fn roots_follow_the_terrain_surface() {
    let flat = Environment {
        on: true,
        terrain: TerrainSource::Flat,
        ..Environment::default()
    };
    let hilly = Environment {
        on: true,
        terrain: TerrainSource::Procedural,
        height_scale: 4.0,
        wavelength: 10.0,
        light_on: false,
        ..Environment::default()
    };
    let mut flat_params = test_params();
    flat_params.roots.on = true;
    flat_params.roots.levels = 0;
    flat_params.environment = flat;
    let mut hilly_params = flat_params.clone();
    hilly_params.environment = hilly;

    let flat_roots = roots::build(&flat_params);
    let hilly_roots = roots::build(&hilly_params);
    assert_eq!(flat_roots.len(), hilly_roots.len());
    let env = GrowthEnv::new(&hilly_params);
    let field = TerrainField::from_environment(&hilly_params.environment, hilly_params.seed);
    let mut moved = 0usize;
    for (flat_root, hilly_root) in flat_roots.iter().zip(&hilly_roots) {
        for point in hilly_root.spine.iter().skip(1) {
            let surface = env.surface_offset(point.x, point.z);
            // No root goes above the ground surface or deeper than the ground
            // depth below it.
            assert!(
                point.y <= surface - 0.019,
                "root above the surface at {point:?}, surface {surface}"
            );
            assert!(
                point.y >= surface - hilly_params.roots.ground_depth - 1e-3,
                "root below the ground depth at {point:?}"
            );
            // And it follows the real terrain at its world place.
            let world = field.height(point.x, point.z) - field.height(0.0, 0.0);
            assert!((surface - world).abs() < 1e-4);
        }
        for (flat_point, hilly_point) in flat_root.spine.iter().zip(&hilly_root.spine).skip(1) {
            if (flat_point.y - hilly_point.y).abs() > 0.05 {
                moved += 1;
            }
        }
    }
    assert!(moved > 3, "the terrain must lift and lower the roots");
}

#[test]
fn a_shaded_branch_stretches_and_a_low_dark_branch_dies_back() {
    // The two rules read directly: more shade means a longer branch, and a low
    // branch in deep shade dies while a high or lit one stays.
    assert!(shaded_length_multiplier(0.0, 0.6) == 1.0);
    assert!(shaded_length_multiplier(0.8, 0.6) > shaded_length_multiplier(0.3, 0.6));
    assert!(shaded_length_multiplier(0.8, 0.0) == 1.0);
    assert!(branch_dies_back(0.8, 0.2, 0.6));
    assert!(
        !branch_dies_back(0.8, 0.7, 0.6),
        "a high branch does not die"
    );
    assert!(
        !branch_dies_back(0.0, 0.2, 0.6),
        "a lit branch does not die"
    );
    assert!(
        !branch_dies_back(0.8, 0.2, 0.0),
        "strength 0 keeps the branch"
    );

    // Sky visibility against the plant's own geometry: an occluder on the sun
    // ray blocks the sky, open air does not.
    let mut params = test_params();
    let mut env = env_on();
    env.light_on = true;
    env.light_strength = 0.8;
    env.sun_azimuth = 0.0;
    env.sun_elevation = 30.0;
    params.environment = env.clone();
    let mut growth = GrowthEnv::new(&params);
    let point = Vec3::new(0.0, 1.0, 0.0);
    let ray = params.environment.sun_direction();
    let shaded = point + ray * 1.2;
    growth.add_occluder(shaded, 0.35);
    let shade = growth.shade_at(point);
    let open = growth.shade_at(Vec3::new(-8.0, 5.0, 0.0));
    assert!(shade > 0.0, "the occluder must shade the point");
    assert_eq!(open, 0.0, "open sky is not shaded");
    assert!(shaded_length_multiplier(shade, 0.8) > 1.0);

    // A generated tree with light on differs from one with light off, and
    // turning the sun around changes the shaded side.
    let mut lit = test_params();
    lit.leaf_density = 0.0;
    let mut light_on = env.clone();
    light_on.light_strength = 1.0;
    let mut light_off = light_on.clone();
    light_off.light_on = false;
    let mut a = lit.clone();
    a.environment = light_on.clone();
    let mut b = lit.clone();
    b.environment = light_off;
    let tree_a = generate(&a);
    let tree_b = generate(&b);
    assert_ne!(
        tree_a.bark.positions, tree_b.bark.positions,
        "light response must change the tree"
    );
    let mut turned = lit.clone();
    turned.environment = light_on;
    turned.environment.sun_azimuth = 180.0;
    let tree_c = generate(&turned);
    assert_ne!(tree_a.bark.positions, tree_c.bark.positions);
}

#[test]
fn an_obstacle_bends_the_trunk_and_branches_clear_of_it() {
    let mut params = test_params();
    params.leaf_density = 0.0;
    params.trunk_height = 6.0;
    params.branch_start = 0.2;
    params.branch_count = 8;
    params.environment = env_on();
    params.environment.light_on = false;
    let obstacle = RootObstacle {
        center: [0.9, 0.0],
        radius: 0.35,
        height: 5.0,
    };
    params.roots.obstacles = vec![obstacle];
    assert!(
        params.environment.obstacle_bend,
        "obstacle bending is on by default"
    );

    let bent = generate(&params);
    let mut without = params.clone();
    without.roots.obstacles.clear();
    let straight = generate(&without);
    assert_ne!(
        bent.bark.positions, straight.bark.positions,
        "the obstacle must bend the tree"
    );

    // Every bark vertex inside the obstacle's height band stays outside the
    // cylinder: the trunk and every branch bent clear of it.
    let mut checked = 0usize;
    for position in &bent.bark.positions {
        let p = Vec3::from_array(*position);
        if p.y > 0.05 && p.y <= obstacle.height {
            let dx = p.x - obstacle.center[0];
            let dz = p.z - obstacle.center[1];
            let distance = dx.hypot(dz);
            assert!(
                distance >= obstacle.radius - 0.005,
                "vertex {p:?} is inside the obstacle (distance {distance})"
            );
            checked += 1;
        }
    }
    assert!(checked > 50);
    // Some vertices sit right on the obstacle surface, so the branch really
    // was pushed there rather than just never reaching it.
    let near = bent
        .bark
        .positions
        .iter()
        .filter(|position| {
            let p = Vec3::from_array(**position);
            p.y > 0.05
                && p.y <= obstacle.height
                && (p.x - obstacle.center[0]).hypot(p.z - obstacle.center[1])
                    < obstacle.radius + 0.25
        })
        .count();
    assert!(near > 0, "a branch should press against the obstacle side");

    // Bending off leaves the obstacle list inert.
    let mut inert = params.clone();
    inert.environment.obstacle_bend = false;
    let unbent = generate(&inert);
    assert_ne!(unbent.bark.positions, bent.bark.positions);
}

/// Minimal MCP stdio client, as in the other option tests.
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
fn cli_and_mcp_take_the_environment_settings() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene_path = dir.path().join("env_scene.json");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "new",
            "--preset",
            "oak",
            "--seed",
            "4",
            "--environment",
            "on",
            "--env-terrain",
            "procedural",
            "--env-height-scale",
            "9",
            "--env-wavelength",
            "24",
            "--env-surface",
            "snow",
            "--env-slope-limit",
            "27",
            "--env-snow-shorten",
            "0.7",
            "--env-light-strength",
            "0.8",
            "--env-sun-azimuth",
            "215",
            "--env-sun-elevation",
            "35",
            "--env-obstacle-bend",
            "off",
            "--root-obstacle",
            "1.2,0.3,0.5,2",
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
    let env = &scene.params.environment;
    assert!(env.on);
    assert_eq!(env.terrain, TerrainSource::Procedural);
    assert!(close(env.height_scale, 9.0));
    assert!(close(env.wavelength, 24.0));
    assert_eq!(env.surface, SurfaceKind::Snow);
    assert!(close(env.slope_limit, 27.0));
    assert!(close(env.snow_shorten, 0.7));
    assert!(close(env.light_strength, 0.8));
    assert!(close(env.sun_azimuth, 215.0));
    assert!(close(env.sun_elevation, 35.0));
    assert!(!env.obstacle_bend);
    assert_eq!(scene.params.roots.obstacles.len(), 1);
    assert!(close(scene.params.roots.obstacles[0].radius, 0.5));

    // The same flags also fill the forest environment.
    assert!(scene.forest.environment.on);
    assert_eq!(scene.forest.environment.surface, SurfaceKind::Snow);

    // A species save carries the environment block too.
    let species_path = dir.path().join("env.species.json");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "species",
            "save",
            species_path.to_str().expect("path"),
            "--preset",
            "oak",
            "--environment",
            "on",
            "--env-surface",
            "sand",
        ])
        .output()
        .expect("run grove species save");
    assert!(
        output.status.success(),
        "grove species save failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let saved = grove::species::load_any_species_file(&species_path).expect("load species");
    assert!(saved.params().environment.on);
    assert_eq!(saved.params().environment.surface, SurfaceKind::Sand);

    // MCP: schemas document the fields and new_tree applies them.
    let mut client = McpClient::start();
    let init = client.request(
        1,
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "grove-env-test", "version": "1" },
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
        for field in [
            "environment",
            "env_terrain",
            "env_surface",
            "env_slope_limit",
            "env_light_strength",
            "env_obstacle_bend",
            "eco",
            "eco_elevation_min",
            "eco_spacing",
            "eco_exclusions",
        ] {
            assert!(
                props.get(field).is_some(),
                "{tool_name} schema needs {field}"
            );
        }
    }

    let mcp_scene = dir.path().join("mcp_env.json");
    let created = client.call_tool(
        3,
        "new_tree",
        json!({
            "preset": "oak",
            "seed": 11,
            "environment": true,
            "env_terrain": "image",
            "env_heightmap": "terrain.png",
            "env_surface": "rock",
            "env_slope_limit": 21,
            "env_light_strength": 0.4,
            "env_sun_azimuth": 300,
            "env_obstacle_bend": false,
            "root_obstacles": [ { "center": [0.8, 0.2], "radius": 0.4, "height": 1.5 } ],
            "out": mcp_scene.to_str().expect("path"),
        }),
    );
    assert!(created.contains("Created"), "{created}");
    let saved = grove::scene::load_scene(&mcp_scene).expect("load the MCP scene");
    let env = &saved.params.environment;
    assert!(env.on);
    assert_eq!(env.terrain, TerrainSource::Image);
    assert_eq!(env.heightmap, "terrain.png");
    assert_eq!(env.surface, SurfaceKind::Rock);
    assert!(close(env.slope_limit, 21.0));
    assert!(close(env.light_strength, 0.4));
    assert!(close(env.sun_azimuth, 300.0));
    assert!(!env.obstacle_bend);
    assert_eq!(saved.params.roots.obstacles.len(), 1);
}

#[test]
fn forest_environment_shapes_species_and_exports_to_forest_json() {
    use grove::tree::forest::{ForestCamera, ForestScene};
    let params = test_params();
    let steep = Environment {
        on: true,
        terrain: TerrainSource::Procedural,
        height_scale: 16.0,
        wavelength: 8.0,
        slope_limit: 38.0,
        light_on: false,
        ..Environment::default()
    };
    let mut forest = ForestParams {
        width: 6.0,
        depth: 6.0,
        count: 3,
        seed: 0,
        environment: steep.clone(),
        ..ForestParams::default()
    };
    forest.ecosystem.on = false;
    forest.species.clear();
    let camera = ForestCamera::new(Vec3::new(0.0, 4.0, 40.0), 45.0, &params, 3);
    let with_env = ForestScene::build(&params, &forest, 1.0, &camera, None);
    let mut plain_forest = forest.clone();
    plain_forest.environment.on = false;
    let plain = ForestScene::build(&params, &plain_forest, 1.0, &camera, None);
    assert_eq!(with_env.len(), plain.len());
    let env_height = with_env.tallest();
    let plain_height = plain.tallest();
    assert!(
        env_height < plain_height * 0.8,
        "forest env {env_height} vs plain {plain_height}"
    );
    // forest.json carries the environment block.
    let text = grove::export::forest::forest_json_text_with(&forest, &[]).expect("forest json");
    let value: Value = serde_json::from_str(&text).expect("parse forest json");
    assert_eq!(value["forest"]["environment"]["on"], true);
    assert_eq!(value["forest"]["environment"]["terrain"], "procedural");
    assert_eq!(value["forest"]["environment"]["slope_limit"], 38.0);
    assert!(value["forest"].get("ecosystem").is_some());
    let _ = &mut forest;
}
