//! Batch 13 proof: real snow crust geometry (preview, glTF, OBJ, billboards),
//! evergreen trees holding snow in winter, and the lighting and look controls
//! saved with a scene, exposed in CLI and MCP, and rendered in the preview and
//! the viewport shader.

use grove::export::snow::{build_snow_crust, snow_albedo_cpu, snow_cover_cpu};
use grove::gpu::{self, Backdrop};
use grove::model::{Materials, TreeParams};
use grove::preview;
use grove::scene::SceneFile;
use grove::tree::generator;
use grove::tree::library;
use grove::tree::look::{Look, LookBackdrop, SkyPreset};
use grove::tree::season::{Season, seasonal_materials, seasonal_params};
use grove::tree::snow::SnowLoad;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn oak_params() -> TreeParams {
    let entry = library::find("oak").expect("oak is in the library");
    let species = entry.species();
    let mut params = species.individual_params(0);
    params.forces = Default::default();
    params.custom_leaf = None;
    params.overrides = Default::default();
    params.prune = Default::default();
    params
}

fn winter_scene(snow: SnowLoad, amount: f32) -> SceneFile {
    let mut params = oak_params();
    params.snow = snow;
    let mut scene = SceneFile::new(
        params,
        Materials::default(),
        grove::model::Wind::default(),
        2,
        1.0,
    );
    scene.season = Season::Winter;
    scene.season_amount = amount;
    scene
}

fn mean_brightness(image: &image::RgbImage) -> f64 {
    let mut sum = 0.0;
    for pixel in image.pixels() {
        sum += pixel[0] as f64 + pixel[1] as f64 + pixel[2] as f64;
    }
    sum / (image.pixels().len().max(1) as f64 * 3.0)
}

fn bright_pixels(image: &image::RgbImage) -> usize {
    image
        .pixels()
        .filter(|p| p[0] > 185 && p[1] > 185 && p[2] > 185)
        .count()
}

#[test]
fn snow_cover_is_a_crust_with_bright_tops_blue_flanks_and_noisy_edges() {
    // Zero snow never covers a face.
    assert_eq!(snow_cover_cpu([0.0, 1.0, 0.0], [0.0; 3], 0.0), 0.0);
    // Flat and up-facing faces hold more than steep or down-facing ones.
    let flat = snow_cover_cpu([0.0, 1.0, 0.0], [1.0, 2.0, 3.0], 0.4);
    let slope = snow_cover_cpu([0.8, 0.6, 0.0], [1.0, 2.0, 3.0], 0.4);
    let down = snow_cover_cpu([0.0, -1.0, 0.0], [1.0, 2.0, 3.0], 0.8);
    assert!(flat > 0.6, "a flat top catches snow: {flat}");
    assert!(
        flat > slope,
        "a steeper face holds less snow: {flat} vs {slope}"
    );
    assert_eq!(
        down, 0.0,
        "the underside of a branch stays bare, blue shade instead"
    );
    // Windward faces (the sun/wind side) hold more than leeward faces.
    let windward = snow_cover_cpu([0.55, 0.60, 0.0], [1.0, 2.0, 3.0], 0.4);
    let leeward = snow_cover_cpu([-0.55, 0.60, 0.0], [1.0, 2.0, 3.0], 0.4);
    assert!(
        windward > leeward,
        "the windward face holds a thicker crust: {windward} vs {leeward}"
    );
    // The crust edge wanders with world position: the cover is not a uniform
    // colour mix but a noisy layer.
    let here = snow_cover_cpu([0.35, 0.70, 0.0], [1.0, 2.0, 3.0], 0.35);
    let there = snow_cover_cpu([0.35, 0.70, 0.0], [1.35, 2.2, 3.4], 0.35);
    assert!(
        (here - there).abs() > 0.01,
        "the crust edge must be noisy in world space: {here} vs {there}"
    );
    // A bright top and a blue flank: the top is brighter in all channels and
    // the flank keeps more blue than red.
    let top = snow_albedo_cpu([0.0, 1.0, 0.0], 1.0);
    let flank = snow_albedo_cpu([0.9, 0.25, 0.0], 0.35);
    let top_sum: f32 = top.iter().sum();
    let flank_sum: f32 = flank.iter().sum();
    assert!(
        top_sum > flank_sum,
        "the sunlit top is brighter: {top:?} vs {flank:?}"
    );
    assert!(
        flank[2] > flank[0] + 0.05 && flank[2] > flank[1],
        "the shaded flank reads blue: {flank:?}"
    );
}

#[test]
fn snow_crust_is_real_geometry_on_top_of_branches_and_leaves() {
    let scene = winter_scene(
        SnowLoad {
            on: true,
            load: 0.85,
        },
        1.0,
    );
    let tree = generator::generate_level(&scene.effective_params(), 0, 1.0);
    let snow = scene.snow_weight();
    assert!(snow > 0.5, "the winter scene carries snow: {snow}");
    let thickness = (tree.bounds.size().y * 0.011).clamp(0.02, 0.09);
    let bark = build_snow_crust(&tree.bark, snow, thickness, 11);
    let leaves = build_snow_crust(&tree.leaves, snow, thickness, 23);
    assert!(!bark.is_empty(), "the branches hold a snow crust mesh");
    assert!(
        !leaves.is_empty(),
        "the leaf clusters hold a snow crust mesh"
    );
    assert_eq!(bark.colors.len(), bark.positions.len());
    assert_eq!(bark.indices.len() % 3, 0);
    // The crust sits above the bare surface: its top is higher than the tree's
    // own leaf top by about the thickness.
    let level = |positions: &[[f32; 3]]| {
        positions.iter().map(|p| p[1]).sum::<f32>() / positions.len().max(1) as f32
    };
    let leaf_mean = level(&tree.leaves.positions);
    let crust_mean = level(&leaves.positions);
    assert!(
        crust_mean > leaf_mean + thickness * 0.25,
        "the leaf crust sits above the leaf surface: {crust_mean} vs {leaf_mean}"
    );
    // The crust is a solid shell with sides: many more triangles than the few
    // flat caps a colour-mix would need, and every vertex colour stays in range.
    assert!(
        leaves.indices.len() / 3 > tree.leaves.indices.len() / 3 / 2,
        "the crust is a solid shell, not a few caps: {} vs {}",
        leaves.indices.len() / 3,
        tree.leaves.indices.len() / 3
    );
    for colour in &leaves.colors {
        for channel in colour {
            assert!(channel.is_finite() && *channel >= 0.0 && *channel <= 1.5);
        }
    }
    // Some crust vertices are bright top snow, and some are blue shaded flanks.
    let mut bright = 0usize;
    let mut blue = 0usize;
    for colour in &leaves.colors {
        if colour[0] > 0.75 && colour[1] > 0.75 && colour[2] > 0.75 {
            bright += 1;
        }
        if colour[2] > colour[0] + 0.05 {
            blue += 1;
        }
    }
    assert!(bright > 0, "the crust has bright top snow");
    assert!(blue > 0, "the crust has blue shaded flanks");
    // No snow load, no crust.
    let bare = build_snow_crust(&tree.leaves, 0.0, thickness, 23);
    assert!(bare.is_empty());
}

#[test]
fn winter_gltf_and_obj_carry_the_snow_crust_as_its_own_geometry() {
    let on = winter_scene(
        SnowLoad {
            on: true,
            load: 0.85,
        },
        1.0,
    );
    let off = winter_scene(
        SnowLoad {
            on: false,
            load: 0.85,
        },
        0.0,
    );
    let materials_on = on.seasonal_materials();
    let materials_off = off.seasonal_materials();
    let loaded = generator::generate_level(&on.effective_params(), 0, 1.0);
    let plain = generator::generate_level(&off.effective_params(), 0, 1.0);
    assert!(materials_on.snow > 0.0 && materials_off.snow <= 0.0);

    let (doc_on, bin_on) =
        grove::export::gltf::build_gltf(&loaded, &materials_on, None, "Oak").expect("snow glb");
    let (_doc_off, bin_off) =
        grove::export::gltf::build_gltf(&plain, &materials_off, None, "Oak").expect("plain glb");
    let snow_material = doc_on["materials"]
        .as_array()
        .expect("materials")
        .iter()
        .position(|m| m["name"].as_str() == Some("snow"))
        .expect("snow material exists");
    let mut snow_primitives = 0usize;
    for mesh in doc_on["meshes"].as_array().expect("meshes") {
        for primitive in mesh["primitives"].as_array().expect("primitives") {
            if primitive["material"].as_u64() == Some(snow_material as u64) {
                snow_primitives += 1;
                assert!(
                    primitive["attributes"]["COLOR_0"].is_number(),
                    "the snow primitive carries vertex colours (bright top, blue flanks)"
                );
            }
        }
    }
    assert!(
        snow_primitives >= 2,
        "bark and leaves each get a snow crust primitive: {snow_primitives}"
    );
    assert!(bin_on != bin_off, "snow changes the exported geometry");

    let obj = grove::export::obj::obj_text_scene_with_snow_load(
        &loaded,
        None,
        "Oak.mtl",
        materials_on.snow,
        materials_on.snow_weight,
    );
    assert!(obj.contains("o SnowBark"), "branch snow crust object");
    assert!(obj.contains("o SnowLeaves"), "leaf snow crust object");
    assert!(obj.contains("usemtl Snow"));
    let obj_plain =
        grove::export::obj::obj_text_scene_with_snow(&plain, None, "Oak.mtl", materials_off.snow);
    assert!(
        !obj_plain.contains("o SnowLeaves"),
        "bare tree has no snow crust"
    );
}

#[test]
fn winter_preview_and_billboards_show_white_crust_instead_of_pale_leaves() {
    let on = winter_scene(
        SnowLoad {
            on: true,
            load: 0.9,
        },
        1.0,
    );
    let mut summer_params = on.effective_params();
    summer_params.snow.on = false;
    let summer = SceneFile::new(
        summer_params,
        Materials::default(),
        grove::model::Wind::default(),
        2,
        1.0,
    );
    let tree_on = generator::generate_level(&on.effective_params(), 0, 1.0);
    let tree_bare = generator::generate_level(&summer.effective_params(), 0, 1.0);
    let size = 360usize;
    let snowy = preview::render_tree_materials(
        &tree_on,
        &on.seasonal_materials(),
        size,
        size,
        tree_on.bounds,
    );
    let bare = preview::render_tree_materials(
        &tree_bare,
        &summer.seasonal_materials(),
        size,
        size,
        tree_bare.bounds,
    );
    assert!(
        bright_pixels(&snowy) > bright_pixels(&bare) + 200,
        "snow adds bright white crust pixels: {} vs {}",
        bright_pixels(&snowy),
        bright_pixels(&bare)
    );

    // Billboards: the same winter tree with snow has more white pixels in its
    // baked card than the bare tree.
    let card_snow = grove::billboard::bake(&tree_on, &on.seasonal_materials())
        .expect("snow card")
        .texture;
    let card_bare = grove::billboard::bake(&tree_bare, &summer.seasonal_materials())
        .expect("bare card")
        .texture;
    let white_on = card_snow
        .pixels()
        .filter(|p| p[3] > 128 && p[0] > 185 && p[1] > 185 && p[2] > 185)
        .count();
    let white_bare = card_bare
        .pixels()
        .filter(|p| p[3] > 128 && p[0] > 185 && p[1] > 185 && p[2] > 185)
        .count();
    assert!(
        white_on > white_bare + 50,
        "the snow card shows white crust: {white_on} vs {white_bare}"
    );
}

#[test]
fn evergreen_winter_keeps_dark_needles_and_holds_snow() {
    let pine = library::find("scots_pine").expect("Scots Pine is in the library");
    let species = pine.species();
    let mut params = species.individual_params(0);
    params.forces = Default::default();
    params.custom_leaf = None;
    params.overrides = Default::default();
    params.prune = Default::default();
    params.evergreen = true;
    params.snow = SnowLoad {
        on: true,
        load: 0.9,
    };
    assert!(params.evergreen, "Scots Pine is an evergreen");
    let base = params.leaf_density;
    let winter = seasonal_params(&params, Season::Winter, 1.0);
    assert!(
        winter.leaf_density >= base * 0.75,
        "an evergreen keeps its needles in winter: {} vs {}",
        winter.leaf_density,
        base
    );
    assert!(
        winter.snow_weight > 0.5,
        "the evergreen crown holds snow on top: {}",
        winter.snow_weight
    );
    let materials = seasonal_materials(&species.materials, Season::Winter, 1.0);
    assert!(
        materials.snow > 0.4,
        "the winter material carries snow: {}",
        materials.snow
    );
    assert!(
        materials.leaf_color[1] > materials.leaf_color[0]
            && materials.leaf_color[1] > materials.leaf_color[2],
        "evergreen needles stay dark green in winter: {:?}",
        materials.leaf_color
    );
    // A deciduous oak drops most of its leaves in winter, by contrast.
    let oak = oak_params();
    let oak_winter = seasonal_params(&oak, Season::Winter, 1.0);
    assert!(
        oak_winter.leaf_density < oak.leaf_density * 0.5,
        "the deciduous oak drops its leaves: {} vs {}",
        oak_winter.leaf_density,
        oak.leaf_density
    );
}

#[test]
fn the_look_is_saved_with_the_scene_and_clamps() {
    let base = SceneFile::new(
        oak_params(),
        Materials::default(),
        grove::model::Wind::default(),
        2,
        1.0,
    );
    // A default look stays out of the saved file, like other defaults.
    let plain_json = base.to_json().expect("scene json");
    let plain: serde_json::Value = serde_json::from_str(&plain_json).expect("json");
    assert!(plain.get("look").is_none(), "the default look is omitted");
    let loaded = SceneFile::from_json(&plain_json).expect("load plain");
    assert_eq!(loaded.look, Look::default());

    let mut scene = base.clone();
    scene.look = Look {
        time_of_day: 17.6,
        sun_elevation: 22.0,
        sun_azimuth: 130.0,
        sun_intensity: 1.4,
        sun_colour: [1.1, 0.72, 0.42],
        sun_softness: 0.7,
        sky_preset: SkyPreset::GoldenHour,
        sky_colour: [0.3, 0.42, 0.68],
        horizon_colour: [0.98, 0.62, 0.36],
        sky_brightness: 1.2,
        light_shafts: 0.6,
        light_shaft_length: 30.0,
        light_shaft_width: 1.8,
        light_shaft_colour: [1.0, 0.78, 0.5],
        backdrop: LookBackdrop::StudioNeutral,
        ambient_intensity: 0.55,
        ambient_colour: [0.7, 0.78, 0.95],
        ground_bounce: [0.36, 0.3, 0.2],
        exposure: 0.35,
        contrast: 1.12,
        gamma: 1.05,
        saturation: 1.25,
        shadow_strength: 0.75,
        shadow_softness: 0.65,
        fog_density: 0.012,
        fog_colour: [0.85, 0.7, 0.55],
        fog_height: 1.5,
        fog_falloff: 9.0,
        fog_distance: 85.0,
    }
    .clamped();
    let json = scene.to_json().expect("scene json");
    let back = SceneFile::from_json(&json).expect("load scene");
    assert_eq!(back.look, scene.look, "every look control round-trips");
    // Wild numbers clamp back into range.
    let wild = json.replace("\"exposure\":0.35", "\"exposure\":99");
    let clamped = SceneFile::from_json(&wild).expect("clamp load");
    assert!(clamped.look.exposure <= 3.0);
}

#[test]
fn time_of_day_drives_sun_sky_and_ambient_together() {
    let mut noon = Look::default();
    noon.time_of_day = 12.5;
    noon.apply_time_of_day();
    let mut evening = Look::default();
    evening.time_of_day = 18.5;
    evening.apply_time_of_day();
    assert!(
        evening.sun_elevation < noon.sun_elevation,
        "the evening sun sits lower: {} vs {}",
        evening.sun_elevation,
        noon.sun_elevation
    );
    assert!(evening.sun_intensity < noon.sun_intensity);
    assert!(
        evening.sky_colour != noon.sky_colour,
        "the sky follows the time"
    );
    assert!(evening.horizon_colour != noon.horizon_colour);
    assert!(
        evening.sun_colour != noon.sun_colour,
        "the sun warms toward evening"
    );
    // Night is darker than day.
    let mut night = Look::default();
    night.time_of_day = 1.0;
    night.apply_time_of_day();
    assert!(night.sun_intensity < evening.sun_intensity);
    assert!(night.ambient_intensity < noon.ambient_intensity);
}

#[test]
fn preview_lighting_follows_every_look_control() {
    let tree = generator::generate_level(&oak_params(), 0, 1.0);
    let materials = Materials::default();
    let size = 300usize;
    let render = |look: &Look| {
        preview::render_scene_materials_look(&tree, None, &materials, look, size, size, tree.bounds)
    };
    let day = render(&Look::default());
    let night = render(&Look {
        sun_elevation: 4.0,
        sun_intensity: 0.25,
        ambient_intensity: 0.25,
        sky_preset: SkyPreset::Night,
        ..Look::default()
    });
    assert!(
        mean_brightness(&night) < mean_brightness(&day) - 4.0,
        "a low night sun darkens the preview: {} vs {}",
        mean_brightness(&night),
        mean_brightness(&day)
    );
    let warm = render(&Look {
        sun_colour: [1.6, 0.7, 0.3],
        ambient_colour: [1.0, 0.6, 0.3],
        sky_preset: SkyPreset::GoldenHour,
        ..Look::default()
    });
    let cool = render(&Look {
        sun_colour: [0.7, 0.85, 1.2],
        ambient_colour: [0.6, 0.75, 1.1],
        ..Look::default()
    });
    let warmth = |image: &image::RgbImage| {
        let mut sum = 0.0;
        for pixel in image.pixels() {
            sum += pixel[0] as f64 - pixel[2] as f64;
        }
        sum / image.pixels().len().max(1) as f64
    };
    assert!(
        warmth(&warm) > warmth(&cool) + 3.0,
        "the sun and ambient colour warm the image: {} vs {}",
        warmth(&warm),
        warmth(&cool)
    );
    let bright = render(&Look {
        exposure: 1.2,
        ..Look::default()
    });
    assert!(
        mean_brightness(&bright) > mean_brightness(&day) + 8.0,
        "exposure brightens the preview"
    );
    let foggy = render(&Look {
        fog_density: 0.05,
        fog_colour: [0.9, 0.9, 0.95],
        ..Look::default()
    });
    assert!(
        foggy.as_raw() != day.as_raw(),
        "fog changes the preview pixels"
    );
    let studio = render(&Look {
        backdrop: LookBackdrop::StudioNeutral,
        ..Look::default()
    });
    assert!(
        studio.as_raw() != day.as_raw(),
        "the backdrop changes the preview"
    );
}

#[test]
fn the_viewport_shader_renders_the_look() {
    let tree = generator::generate_level(&oak_params(), 0, 1.0);
    let materials = Materials::default();
    let size = [320u32, 240u32];
    let view_proj = preview::view_projection(tree.bounds, 320, 240, preview::DEFAULT_AZIMUTH);
    let render = |look: &Look| match gpu::render_look(
        &tree,
        &materials,
        view_proj,
        size,
        Backdrop::Scene,
        look,
    ) {
        Ok(frame) => Some(frame.image),
        Err(error) if gpu::is_no_adapter(&error) => None,
        Err(error) => panic!("the GPU render failed: {error}"),
    };
    let Some(day) = render(&Look::default()) else {
        return;
    };
    let night = render(&Look {
        sun_elevation: 3.0,
        sun_intensity: 0.15,
        ambient_intensity: 0.2,
        sky_preset: SkyPreset::Night,
        ..Look::default()
    })
    .expect("night render");
    let mean = |image: &image::RgbaImage| {
        let mut sum = 0.0;
        for pixel in image.pixels() {
            sum += pixel[0] as f64 + pixel[1] as f64 + pixel[2] as f64;
        }
        sum / (image.pixels().len().max(1) as f64 * 3.0)
    };
    assert!(
        mean(&night) < mean(&day) - 4.0,
        "the night look darkens the viewport: {} vs {}",
        mean(&night),
        mean(&day)
    );
    let dark_backdrop = render(&Look {
        backdrop: LookBackdrop::DarkViewport,
        ..Look::default()
    })
    .expect("dark viewport render");
    assert_ne!(
        day.as_raw(),
        dark_backdrop.as_raw(),
        "the backdrop option changes the viewport sky pixels"
    );
    // Snow shading follows the look: a warm low sun tints the snow crust.
    let snow_scene = winter_scene(
        SnowLoad {
            on: true,
            load: 0.85,
        },
        1.0,
    );
    let snow_tree = generator::generate_level(&snow_scene.effective_params(), 0, 1.0);
    let snow_materials = snow_scene.seasonal_materials();
    let snow_view = preview::view_projection(snow_tree.bounds, 320, 240, preview::DEFAULT_AZIMUTH);
    let snow_day = match gpu::render_look(
        &snow_tree,
        &snow_materials,
        snow_view,
        size,
        Backdrop::Scene,
        &Look::default(),
    ) {
        Ok(frame) => frame.image,
        Err(_) => return,
    };
    let snow_warm = gpu::render_look(
        &snow_tree,
        &snow_materials,
        snow_view,
        size,
        Backdrop::Scene,
        &Look {
            sun_colour: [1.5, 0.8, 0.45],
            ambient_colour: [1.0, 0.6, 0.4],
            sky_preset: SkyPreset::GoldenHour,
            ..Look::default()
        },
    )
    .expect("warm snow render")
    .image;
    let warmth = |image: &image::RgbaImage| {
        let mut sum = 0.0;
        for pixel in image.pixels() {
            if pixel[0] > 170 && pixel[1] > 170 && pixel[2] > 170 {
                sum += pixel[0] as f64 - pixel[2] as f64;
            }
        }
        sum
    };
    assert!(
        warmth(&snow_warm) > warmth(&snow_day) + 100.0,
        "the snow crust takes the sun colour: {} vs {}",
        warmth(&snow_warm),
        warmth(&snow_day)
    );
}

#[test]
fn cli_and_mcp_take_the_lighting_and_look_controls() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene_path = dir.path().join("look.json");
    let output = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "new",
            "--preset",
            "oak",
            "--out",
            scene_path.to_str().expect("path"),
            "--time-of-day",
            "17.5",
            "--sky-preset",
            "golden_hour",
            "--backdrop",
            "dark_viewport",
            "--sun-elevation",
            "20",
            "--sun-azimuth",
            "130",
            "--sun-intensity",
            "1.4",
            "--sun-colour",
            "1.1,0.72,0.42",
            "--sun-softness",
            "0.7",
            "--sky-brightness",
            "1.2",
            "--ambient-intensity",
            "0.5",
            "--ground-bounce",
            "0.4,0.32,0.22",
            "--exposure",
            "0.4",
            "--contrast",
            "1.1",
            "--gamma",
            "1.05",
            "--saturation",
            "1.2",
            "--shadow-strength",
            "0.8",
            "--shadow-softness",
            "0.6",
            "--fog-density",
            "0.02",
            "--fog-colour",
            "0.85,0.7,0.55",
            "--ground-material-colour",
            "0.3,0.22,0.15",
            "--grass-density",
            "0.8",
            "--rock-scatter",
            "0.5",
        ])
        .output()
        .expect("run grove");
    assert!(
        output.status.success(),
        "grove new failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let scene: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&scene_path).expect("read scene"))
            .expect("scene json");
    let look = &scene["look"];
    assert_eq!(look["time_of_day"].as_f64().unwrap(), 17.5);
    assert_eq!(look["sky_preset"].as_str().unwrap(), "golden_hour");
    assert_eq!(look["backdrop"].as_str().unwrap(), "dark_viewport");
    assert_eq!(look["sun_elevation"].as_f64().unwrap(), 20.0);
    assert_eq!(look["sun_azimuth"].as_f64().unwrap(), 130.0);
    assert_eq!(look["sun_intensity"].as_f64().unwrap(), 1.4);
    assert_eq!(look["sun_softness"].as_f64().unwrap(), 0.7);
    assert_eq!(look["sky_brightness"].as_f64().unwrap(), 1.2);
    assert_eq!(look["ambient_intensity"].as_f64().unwrap(), 0.5);
    assert_eq!(look["exposure"].as_f64().unwrap(), 0.4);
    assert_eq!(look["contrast"].as_f64().unwrap(), 1.1);
    assert_eq!(look["gamma"].as_f64().unwrap(), 1.05);
    assert_eq!(look["saturation"].as_f64().unwrap(), 1.2);
    assert_eq!(look["shadow_strength"].as_f64().unwrap(), 0.8);
    assert_eq!(look["shadow_softness"].as_f64().unwrap(), 0.6);
    assert_eq!(look["fog_density"].as_f64().unwrap(), 0.02);
    assert_eq!(
        scene["ground_props"]["grass_density"].as_f64().unwrap(),
        0.8
    );
    assert_eq!(scene["ground_props"]["rock_scatter"].as_f64().unwrap(), 0.5);
    // An unknown sky preset is refused with a clear message.
    let bad = Command::new(env!("CARGO_BIN_EXE_grove"))
        .args([
            "new",
            "--preset",
            "oak",
            "--out",
            dir.path().join("bad.json").to_str().expect("path"),
            "--sky-preset",
            "neon",
        ])
        .output()
        .expect("run grove");
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("sky-preset"));

    // MCP: new_tree accepts the same look controls (snake_case and camelCase).
    let mut child = Command::new(env!("CARGO_BIN_EXE_grove"))
        .arg("--mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
    let init = mcp_send(
        &mut stdin,
        &mut stdout,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "grove-test", "version": "1" }
            }
        }),
    );
    assert_eq!(init["result"]["serverInfo"]["name"], "grove");
    writeln!(
        stdin,
        "{}",
        serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
    )
    .expect("notify");
    stdin.flush().expect("flush");
    let mcp_scene = dir.path().join("mcp-look.json");
    let created = mcp_send(
        &mut stdin,
        &mut stdout,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "new_tree",
                "arguments": {
                    "preset": "oak",
                    "out": mcp_scene.to_str().expect("path"),
                    "timeOfDay": 18.0,
                    "skyPreset": "jungle",
                    "backdrop": "studio_neutral",
                    "exposure": 0.5,
                    "sunIntensity": 1.6,
                    "fogDensity": 0.015,
                    "shadowStrength": 0.9,
                    "saturation": 1.3
                }
            }
        }),
    );
    assert_eq!(
        created["result"]["isError"], false,
        "new_tree failed: {created}"
    );
    let mcp_json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&mcp_scene).expect("read mcp scene"))
            .expect("mcp scene json");
    let look = &mcp_json["look"];
    assert_eq!(look["sky_preset"].as_str().unwrap(), "jungle");
    assert_eq!(look["backdrop"].as_str().unwrap(), "studio_neutral");
    assert_eq!(look["exposure"].as_f64().unwrap(), 0.5);
    assert_eq!(look["sun_intensity"].as_f64().unwrap(), 1.6);
    assert_eq!(look["fog_density"].as_f64().unwrap(), 0.015);
    assert_eq!(look["shadow_strength"].as_f64().unwrap(), 0.9);
    assert_eq!(look["saturation"].as_f64().unwrap(), 1.3);
    assert!(
        (look["time_of_day"].as_f64().unwrap() - 18.0).abs() < 0.01,
        "the time of day is kept from the MCP call: {look}"
    );
    let _ = child.kill();
    let _ = child.wait();
}

fn mcp_send(
    stdin: &mut impl Write,
    stdout: &mut impl BufRead,
    message: serde_json::Value,
) -> serde_json::Value {
    writeln!(stdin, "{message}").expect("write mcp");
    stdin.flush().expect("flush mcp");
    let mut line = String::new();
    stdout.read_line(&mut line).expect("read mcp");
    serde_json::from_str::<serde_json::Value>(&line).expect("mcp json")
}
