//! Development tool: the Batch 13 quality proof pictures into
//! `docs/shots/quality/`. Every set has 1440x900 and 1280x800 images in the
//! Light and Dark themes; the plant close-ups are 1440x900.
//!
//! Run with: `cargo run --bin render_quality [snow|lighting|vegetation|crisp]`

use grove::theme::ThemeMode;
use grove::tree::look::{Look, LookBackdrop, SkyPreset};
use grove::tree::season::Season;
use grove::tree::snow::SnowLoad;
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const LEAF_TEXTURE: &str = "assets/textures/leaf.png";
const DIR: &str = "docs/shots/quality";
const LONG_PATH: &str = "C:/Users/skyray/Documents/Grove/exports/tropical-jungle-collection/renders/final/jungle-canopy-tree-export.glb";
const NEW_PLANTS: [&str; 8] = [
    "monstera",
    "banana",
    "areca_palm",
    "tree_fern",
    "calathea",
    "red_ti",
    "hibiscus",
    "clover",
];

fn render_set(
    stem: &str,
    build: impl Fn(ThemeMode) -> RenderOptions,
    notes: &str,
    extra: serde_json::Value,
) -> Result<(), String> {
    // GROVE_OUT writes the shots to another folder: useful for trying a
    // camera or a light without touching the docs shots.
    let output_override = std::env::var_os("GROVE_OUT").map(std::path::PathBuf::from);
    let output = output_override.as_deref().unwrap_or(Path::new(DIR));
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    // GROVE_ONE=1 renders only the 1440x900 light shot, for a quick look
    // while tuning a scene. GROVE_THEME=light|dark and GROVE_SIZE=1440|1280
    // narrow a full run to one theme or one size without touching the others.
    let one = std::env::var("GROVE_ONE").is_ok();
    let theme_filter = std::env::var("GROVE_THEME").ok();
    let size_filter = std::env::var("GROVE_SIZE").ok();
    let sizes: &[(u32, u32)] = if one { &SIZES[..1] } else { &SIZES[..] };
    let themes: &[(ThemeMode, &str)] = if one {
        &[(ThemeMode::Light, "light")]
    } else {
        &[(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")]
    };
    let files: Vec<String> = SIZES
        .iter()
        .flat_map(|&(width, height)| {
            ["light", "dark"]
                .iter()
                .map(move |label| format!("{stem}-{label}-{width}x{height}.png"))
        })
        .collect();
    for &(width, height) in sizes {
        for &(mode, label) in themes {
            if theme_filter
                .as_deref()
                .is_some_and(|wanted| wanted != label)
            {
                continue;
            }
            if size_filter
                .as_deref()
                .is_some_and(|wanted| !width.to_string().starts_with(wanted))
            {
                continue;
            }
            let mut options = build(mode);
            options.width = width;
            options.height = height;
            let rendered = ui_render::render(&options)?;
            let name = format!("{stem}-{label}-{width}x{height}.png");
            let path = output.join(&name);
            rendered
                .image
                .save(&path)
                .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
            println!("Wrote {} via {}", path.display(), rendered.adapter);
        }
    }
    let mut metadata = json!({
        "sizes": ["1440x900", "1280x800"],
        "themes": ["light", "dark"],
        "files": files,
        "notes": notes,
    });
    if let (Some(map), Some(extra)) = (metadata.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            map.insert(key.clone(), value.clone());
        }
    }
    let scene_path = output.join(format!("{stem}-scene.json"));
    fs::write(
        &scene_path,
        serde_json::to_string_pretty(&metadata).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Cannot write {}: {e}", scene_path.display()))?;
    println!("Wrote {}", scene_path.display());
    Ok(())
}

/// A float environment override for camera trials in `render_quality`.
fn env_f32(name: &str, fallback: f32) -> f32 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.trim().parse::<f32>().ok())
        .unwrap_or(fallback)
}

fn golden_look() -> Look {
    let mut look = Look::default();
    look.time_of_day = 17.8;
    look.apply_time_of_day();
    look.apply_sky_preset(SkyPreset::GoldenHour);
    look.sun_elevation = 17.0;
    look.sun_azimuth = 58.0;
    look.sun_intensity = 1.32;
    look.sun_colour = [1.22, 0.84, 0.52];
    look.ambient_intensity = 0.68;
    look.ambient_colour = [0.86, 0.84, 0.96];
    look.ground_bounce = [0.42, 0.32, 0.2];
    look.fog_density = 0.004;
    look.fog_colour = [0.93, 0.76, 0.58];
    look.saturation = 1.1;
    look.clamped()
}

/// Clear daylight for the single-tree close-up: warm sun from the front, a
/// pale blue horizon and no green shaft veil, so bark and leaf veins read
/// clearly while the distant ground still darkens into the horizon haze.
fn closeup_look() -> Look {
    let mut look = Look {
        time_of_day: 10.5,
        ..Look::default()
    };
    look.apply_time_of_day();
    look.sun_elevation = 46.0;
    look.sun_azimuth = 128.0;
    look.sun_intensity = 1.45;
    look.sun_colour = [1.14, 1.01, 0.84];
    look.ambient_intensity = 0.64;
    look.ambient_colour = [0.80, 0.86, 0.96];
    look.ground_bounce = [0.40, 0.35, 0.24];
    look.fog_density = 0.0025;
    look.fog_colour = [0.64, 0.74, 0.84];
    look.fog_height = 1.2;
    look.fog_falloff = 10.0;
    look.fog_distance = 70.0;
    look.contrast = 1.10;
    look.saturation = 1.12;
    look.shadow_strength = 0.70;
    look.light_shafts = 0.0;
    look.clamped()
}

fn jungle_look() -> Look {
    let mut look = Look::default();
    look.time_of_day = 11.0;
    look.apply_time_of_day();
    look.apply_sky_preset(SkyPreset::Jungle);
    look.sun_elevation = 58.0;
    look.sun_azimuth = 122.0;
    look.sun_intensity = 1.38;
    look.sun_colour = [1.10, 0.99, 0.80];
    look.ambient_intensity = 0.56;
    look.ambient_colour = [0.72, 0.82, 0.90];
    look.ground_bounce = [0.30, 0.34, 0.18];
    look.fog_density = 0.007;
    look.fog_colour = [0.40, 0.56, 0.48];
    look.contrast = 1.12;
    look.saturation = 1.16;
    look.shadow_strength = 0.72;
    // A gentle shaft so the sunlit canopy reads without washing the bark and
    // leaf colour in a green veil.
    look.light_shafts = 0.22;
    look.clamped()
}

fn main() -> Result<(), String> {
    if !Path::new(LEAF_TEXTURE).is_file() {
        return Err(format!("{LEAF_TEXTURE} is missing."));
    }
    let filter = std::env::args().nth(1);
    let wanted = |name: &str| filter.as_deref().is_none_or(|value| value == name);

    if wanted("snow") {
        render_set(
            "snow-winter",
            |mode| RenderOptions {
                preset: "oak".to_owned(),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                season: Some(Season::Winter),
                season_amount: Some(1.0),
                snow: Some(SnowLoad {
                    on: true,
                    load: 0.9,
                }),
                library_open: Some(false),
                hide_timeline: true,
                grid: Some(false),
                camera_target: Some([0.0, 4.0, 0.0]),
                camera_yaw: Some(0.5),
                camera_pitch: Some(0.18),
                camera_distance: Some(15.5),
                ..RenderOptions::default()
            },
            "Winter oak with the snow load on at 0.9: real snow crust geometry (thickness on top of branches and twigs with noisy edges, bright sunlit tops and blue shaded flanks), bare twigs where the leaves dropped, and shading that follows the sun and the shadow.",
            json!({
                "preset": "oak",
                "season": "winter",
                "snow_load": {"on": true, "load": 0.9},
            }),
        )?;
        render_set(
            "snow-evergreen",
            |mode| RenderOptions {
                preset: "bush".to_owned(),
                species_library: Some("scots_pine".to_owned()),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                season: Some(Season::Winter),
                season_amount: Some(1.0),
                snow: Some(SnowLoad {
                    on: true,
                    load: 0.9,
                }),
                library_open: Some(false),
                hide_timeline: true,
                grid: Some(false),
                camera_target: Some([0.0, 8.5, 0.0]),
                camera_yaw: Some(0.5),
                camera_pitch: Some(0.12),
                camera_distance: Some(24.0),
                ..RenderOptions::default()
            },
            "Scots Pine (evergreen) in winter with the snow load on: dark needles stay on the tree and hold the snow crust on top instead of dropping to bare twigs.",
            json!({
                "species": "scots_pine",
                "evergreen": true,
                "season": "winter",
                "snow_load": {"on": true, "load": 0.9},
            }),
        )?;
    }

    if wanted("lighting") {
        render_set(
            "lighting-golden",
            |mode| RenderOptions {
                preset: "oak".to_owned(),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                look: Some(golden_look()),
                lighting_open: true,
                generation_height: Some(840.0),
                generation_scroll: Some(150.0),
                hide_timeline: true,
                grid: Some(false),
                camera_target: Some([0.0, 4.5, 0.0]),
                camera_yaw: Some(0.5),
                camera_pitch: Some(0.12),
                camera_distance: Some(15.0),
                library_open: Some(false),
                ..RenderOptions::default()
            },
            "The Lighting section of the Generation panel open over the viewport: Golden Hour sky, time of day 18.1, sun elevation and azimuth, softness, sky colours, backdrop, ambient and bounce, exposure, contrast, gamma, saturation, shadow strength and softness and fog, every value a live control. The viewport shows the live golden light, rim-lit leaf edges and the soft ground shadow.",
            json!({
                "preset": "oak",
                "look": {"sky_preset": "golden_hour", "time_of_day": 18.1, "lighting_open": true},
            }),
        )?;
        render_set(
            "lighting-jungle",
            |mode| {
                // No ground rocks in this shot: the pale boulder that sat a
                // hand's width from the lens read as a washed-out, blurry
                // foreground. Grass stays, thinner, and the camera stands on
                // the sun side so the leaves are front lit.
                let mut props = grove::tree::props::GroundProps::default();
                props.grass_density = 0.35;
                props.rock_scatter = 0.0;
                RenderOptions {
                    preset: "bush".to_owned(),
                    species_library: Some("monstera".to_owned()),
                    theme: mode,
                    texture: Some(LEAF_TEXTURE.to_owned()),
                    look: Some(jungle_look()),
                    ground_props: Some(props),
                    lighting_open: true,
                    generation_height: Some(840.0),
                    generation_scroll: Some(150.0),
                    hide_timeline: true,
                    grid: Some(false),
                    library_open: Some(false),
                    camera_target: Some([0.0, 0.85, 0.0]),
                    camera_yaw: Some(1.55),
                    camera_pitch: Some(0.22),
                    camera_distance: Some(3.1),
                    ..RenderOptions::default()
                }
            },
            "The Lighting section with the Jungle sky preset on a monstera: the ray-based sky gradient with a warm horizon glow, the Light shafts control on, front-lit glossy leaves, green ambient bounce, lowered sun and deeper saturation, all set from the panel and saved with the plant. Ground rocks are off for this shot and the camera stands on the sun side, so the foreground is clean.",
            json!({
                "species": "monstera",
                "look": {"sky_preset": "jungle", "lighting_open": true, "light_shafts": 1.0},
                "ground_props": {"grass_density": 0.35, "rock_scatter": 0.0},
            }),
        )?;
        // A studio backdrop with the lighting panel: the backdrop option and
        // the sun colour in action.
        render_set(
            "lighting-studio",
            |mode| RenderOptions {
                preset: "oak".to_owned(),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                look: Some(Look {
                    backdrop: LookBackdrop::StudioNeutral,
                    sky_preset: SkyPreset::Studio,
                    time_of_day: 13.0,
                    ..Look::default()
                }),
                lighting_open: true,
                generation_height: Some(840.0),
                generation_scroll: Some(150.0),
                hide_timeline: true,
                grid: Some(false),
                library_open: Some(false),
                ..RenderOptions::default()
            },
            "Studio neutral backdrop with the Lighting section open: a calm light backdrop for inspecting a plant, with exposure and contrast raised slightly.",
            json!({"backdrop": "studio_neutral", "sky_preset": "studio"}),
        )?;
    }

    let mut closeups = Vec::new();
    if wanted("vegetation") || wanted("bush") {
        render_set(
            "vegetation-bush",
            |mode| {
                let mut props = grove::tree::props::GroundProps::default();
                props.grass_density = 1.0;
                // No stones in this shot: a boulder in the foreground used to
                // crowd the bush. Stones stay in every other scene.
                props.rock_scatter = 0.0;
                RenderOptions {
                    preset: "bush".to_owned(),
                    theme: mode,
                    texture: Some(LEAF_TEXTURE.to_owned()),
                    look: Some(jungle_look()),
                    ground_props: Some(props),
                    props_open: true,
                    generation_scroll: Some(0.0),
                    hide_timeline: true,
                    grid: Some(false),
                    library_open: Some(false),
                    camera_target: Some([0.0, 0.85, 0.0]),
                    camera_yaw: Some(0.55),
                    camera_pitch: Some(0.32),
                    camera_distance: Some(3.6),
                    ..RenderOptions::default()
                }
            },
            "A layered undergrowth bush with the ground cover: fuller curved grass blades with colour variation, clover patches and small rosettes on a soil floor, with no boulder in front of the bush (Rock scatter 0 for this shot). The Generation panel shows the Ground colour, Grass density and Rock scatter controls.",
            json!({"preset": "bush", "ground_props": {"grass_density": 1.0, "rock_scatter": 0.0}}),
        )?;
    }

    // A single plant id as the filter renders just that close-up.
    let plant_filter = filter.as_deref().filter(|value| NEW_PLANTS.contains(value));
    if wanted("vegetation") || wanted("closeups") || plant_filter.is_some() {
        // A close-up beauty shot for each new plant, through the app's own
        // viewport and species library.
        let closeup_dir = Path::new(DIR);
        fs::create_dir_all(closeup_dir)
            .map_err(|e| format!("Cannot create {}: {e}", closeup_dir.display()))?;
        // The close-up camera per plant: target height, distance and pitch,
        // framed so the leaves fill the viewport.
        let cameras: [(&str, f32, f32, f32); 8] = [
            ("monstera", 0.85, 3.1, 0.22),
            ("banana", 3.15, 6.0, 0.03),
            ("areca_palm", 3.1, 11.5, 0.12),
            ("tree_fern", 1.9, 6.6, 0.20),
            ("calathea", 0.42, 2.5, 0.34),
            ("red_ti", 0.8, 3.2, 0.24),
            ("hibiscus", 0.58, 2.1, 0.24),
            ("clover", 0.06, 0.75, 0.42),
        ];
        let mut closeup_props = grove::tree::props::GroundProps::default();
        closeup_props.grass_density = 0.3;
        closeup_props.rock_scatter = 0.0;
        for id in NEW_PLANTS {
            if let Some(only) = plant_filter
                && only != id
            {
                continue;
            }
            let (_, target_y, distance, pitch) = cameras
                .iter()
                .find(|(plant, _, _, _)| *plant == id)
                .copied()
                .expect("close-up camera");
            let mut plant_props = closeup_props.clone();
            if id == "clover" {
                plant_props.grass_density = 0.08;
                plant_props.rock_scatter = 0.0;
            }
            if id == "hibiscus" {
                plant_props.grass_density = 0.18;
                plant_props.rock_scatter = 0.0;
            }
            // Every plant close-up is rendered in the Light theme at both sizes
            // under its long standing name. The hibiscus is the pass 6 plant
            // proof shot, so it gets Light and Dark at both sizes with the
            // -light- / -dark- names as well, including the exact
            // plant-hibiscus-light-1440x900.png the README links to.
            let hibiscus = id == "hibiscus";
            let themes: &[(ThemeMode, &str)] = if hibiscus {
                &[(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")]
            } else {
                &[(ThemeMode::Light, "light")]
            };
            for &(width, height) in &[(1440u32, 900u32), (1280, 800)] {
                for &(mode, label) in themes {
                    let options = RenderOptions {
                        preset: "bush".to_owned(),
                        species_library: Some(id.to_owned()),
                        theme: mode,
                        texture: Some(LEAF_TEXTURE.to_owned()),
                        look: Some(jungle_look()),
                        library_open: Some(false),
                        ground_props: Some(plant_props.clone()),
                        hide_timeline: true,
                        grid: Some(false),
                        camera_target: Some([0.0, target_y, 0.0]),
                        // The sun sits at azimuth 122 degrees in the jungle look:
                        // the camera stands near it, so leaf faces are front lit.
                        camera_yaw: Some(1.55),
                        camera_pitch: Some(pitch),
                        camera_distance: Some(distance),
                        width,
                        height,
                        ..RenderOptions::default()
                    };
                    let rendered = ui_render::render(&options)?;
                    let mut names = Vec::new();
                    if mode == ThemeMode::Light {
                        names.push(format!("plant-{id}-{width}x{height}.png"));
                    }
                    if hibiscus {
                        names.push(format!("plant-{id}-{label}-{width}x{height}.png"));
                    }
                    for name in names {
                        let path = closeup_dir.join(&name);
                        rendered
                            .image
                            .save(&path)
                            .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
                        println!("Wrote {} via {}", path.display(), rendered.adapter);
                        closeups.push(name);
                    }
                }
            }
        }
    }

    // A close single tree: the trunk fills the frame beside the lower crown,
    // so the bark plates, furrows, cracks and knots and the veined leaves
    // with their lighter edge rims read at once.
    if wanted("vegetation") || wanted("closeups") || wanted("tree") {
        let mut tree_props = grove::tree::props::GroundProps::default();
        tree_props.grass_density = 0.55;
        render_set(
            "tree-closeup",
            |mode| RenderOptions {
                preset: "oak".to_owned(),
                species_library: Some("magnolia".to_owned()),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                look: Some(closeup_look()),
                ground_props: Some(tree_props.clone()),
                library_open: Some(false),
                hide_timeline: true,
                grid: Some(false),
                camera_target: Some([0.0, 2.9, 0.0]),
                camera_yaw: Some(1.55),
                camera_pitch: Some(0.02),
                camera_distance: Some(4.0),
                ..RenderOptions::default()
            },
            "One magnolia tree in clear warm daylight, close enough to read the trunk and lower crown together: blocky bark plates split by deep vertical and horizontal cracks, raised knot collars, veined leaves with a midrib and secondary veins, leaf curl and cup, and distant ground fading into real height fog.",
            json!({
                "species": "magnolia",
                "look": {"fog_height": 1.2, "fog_falloff": 10.0, "fog_distance": 70.0},
                "camera": {"distance_m": 4.0, "yaw": 1.55, "pitch": 0.02, "target_y": 2.9},
            }),
        )?;
    }

    if wanted("vegetation") || wanted("jungle") {
        render_set(
            "jungle-scene",
            |mode| RenderOptions {
                preset: "oak".to_owned(),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                forest: true,
                ecosystem_preset: Some("Tropical jungle".to_owned()),
                ecosystem_density: Some(28.0),
                ecosystem_size: Some([24.0, 24.0]),
                look: Some(jungle_look()),
                library_open: Some(false),
                hide_timeline: true,
                grid: Some(false),
                camera_target: Some([
                    0.0,
                    env_f32("GROVE_TARGET_Y", 2.2),
                    env_f32("GROVE_TARGET_Z", 0.0),
                ]),
                camera_yaw: Some(env_f32("GROVE_YAW", 5.2)),
                camera_pitch: Some(env_f32("GROVE_PITCH", 0.16)),
                camera_distance: Some(env_f32("GROVE_DIST", 10.0)),
                ..RenderOptions::default()
            },
            "The full tropical jungle scene built inside Grove from the reference photo: the Tropical jungle ecosystem preset (banana and areca canopy over tree ferns, monstera, calathea, red ti, hibiscus, ferns, clover and grass) on a flat soil forest floor seen through the Jungle sky look with warm sun from above, glossy leaves, rich shade and red ti accents. No external assets and no visible grid: every plant, the ground and the light are Grove's own.",
            json!({
                "ecosystem_preset": "Tropical jungle",
                "look": {"sky_preset": "jungle"},
                "camera": {"distance_m": 10.0, "yaw": 5.2, "pitch": 0.16, "target_y": 2.2}, "density": 28.0, "size_m": [24.0, 24.0],
                "notes": "no grid, soil floor, flat ground (hill_height 0)",
                "closeups": closeups,
            }),
        )?;
    }

    if wanted("vegetation") || wanted("forest") {
        // A temperate forest stand: the same frame shows near trees clear and
        // far trees fading into the horizon haze with aerial perspective.
        let mut forest_look = Look {
            time_of_day: 15.5,
            ..Look::default()
        };
        forest_look.apply_time_of_day();
        forest_look.sun_elevation = 38.0;
        forest_look.sun_azimuth = 128.0;
        forest_look.sun_intensity = 1.35;
        forest_look.sun_colour = [1.15, 1.00, 0.82];
        forest_look.ambient_intensity = 0.60;
        forest_look.ambient_colour = [0.78, 0.84, 0.94];
        forest_look.fog_density = 0.0018;
        forest_look.fog_colour = [0.78, 0.84, 0.92];
        forest_look.fog_height = 2.0;
        forest_look.fog_falloff = 14.0;
        forest_look.fog_distance = 145.0;
        forest_look.saturation = 1.12;
        forest_look.contrast = 1.06;
        forest_look.shadow_strength = 0.66;
        let forest_look = forest_look.clamped();
        let forest_props = grove::tree::props::GroundProps {
            grass_density: 0.65,
            rock_scatter: 0.22,
            ..grove::tree::props::GroundProps::default()
        };
        render_set(
            "forest-scene",
            |mode| RenderOptions {
                preset: "oak".to_owned(),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                forest: true,
                forest_density: Some(4.2),
                forest_width: Some(30.0),
                forest_depth: Some(26.0),
                forest_spacing: Some(1.2),
                forest_cluster: Some(0.35),
                forest_cluster_size: Some(9.0),
                forest_age: Some(110.0),
                forest_seed: Some(2026),
                ground_props: Some(forest_props.clone()),
                look: Some(forest_look.clone()),
                library_open: Some(false),
                hide_timeline: true,
                grid: Some(false),
                camera_target: Some([0.0, env_f32("GROVE_TARGET_Y", 4.5), 0.0]),
                camera_yaw: Some(env_f32("GROVE_YAW", 1.55)),
                camera_pitch: Some(env_f32("GROVE_PITCH", 0.11)),
                camera_distance: Some(env_f32("GROVE_DIST", 46.0)),
                ..RenderOptions::default()
            },
            "A temperate oak forest stand in warm daylight: near trunks and crowns read clear, while the far trees fade into the horizon sky with height fog (density 0.0018, base height 2 m, falloff 14 m, distance 145 m) that veils the far trees and the distant ground into the same horizon tone with no hard band.",
            json!({
                "forest": "oak stand",
                "look": {"fog_height": 2.0, "fog_falloff": 14.0, "fog_distance": 145.0, "fog_density": 0.0018},
                "camera": {"distance_m": 46.0, "yaw": 1.55, "pitch": 0.11, "target_y": 4.5},
                "density": 4.2,
                "size_m": [30.0, 26.0],
                "age": 110.0,
            }),
        )?;
    }

    if wanted("fog") {
        // Low ground fog in an oak stand: the far trees' bases sink into the
        // fog layer while their crowns stay clear, because density decays
        // with height.
        let mut fog_look = Look {
            time_of_day: 15.2,
            ..Look::default()
        };
        fog_look.apply_time_of_day();
        fog_look.sun_elevation = 34.0;
        fog_look.sun_azimuth = 128.0;
        fog_look.sun_intensity = 1.32;
        fog_look.sun_colour = [1.14, 1.0, 0.84];
        fog_look.ambient_intensity = 0.62;
        fog_look.ambient_colour = [0.80, 0.86, 0.96];
        fog_look.fog_density = 0.05;
        fog_look.fog_height = 0.4;
        fog_look.fog_falloff = 3.2;
        fog_look.fog_distance = 55.0;
        fog_look.fog_colour = [0.76, 0.83, 0.92];
        fog_look.saturation = 1.10;
        fog_look.contrast = 1.06;
        fog_look.shadow_strength = 0.62;
        let fog_look = fog_look.clamped();
        let fog_props = grove::tree::props::GroundProps {
            grass_density: 0.6,
            rock_scatter: 0.2,
            ..grove::tree::props::GroundProps::default()
        };
        render_set(
            "fog-height",
            |mode| RenderOptions {
                preset: "oak".to_owned(),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                forest: true,
                forest_density: Some(1.5),
                forest_width: Some(20.0),
                forest_depth: Some(20.0),
                forest_spacing: Some(1.2),
                forest_cluster: Some(0.3),
                forest_cluster_size: Some(7.0),
                forest_age: Some(75.0),
                forest_seed: Some(2026),
                ground_props: Some(fog_props.clone()),
                leaf_vein_relief: Some(0.0),
                bark_relief_height: Some(0.0),
                look: Some(fog_look.clone()),
                library_open: Some(false),
                hide_timeline: true,
                grid: Some(false),
                camera_target: Some([0.0, 3.0, 0.0]),
                camera_yaw: Some(1.55),
                camera_pitch: Some(0.06),
                camera_distance: Some(30.0),
                ..RenderOptions::default()
            },
            "Real height fog in an oak stand: density decays with height from base height 0.4 m with a 3.2 m falloff and a 55 m fog distance. Far trunks and the distant ground sink into the bluish fog layer at their bases while the crowns above stay clear, and the fog warms toward the sun.",
            json!({
                "forest": "oak stand",
                "look": {
                    "fog_density": 0.05,
                    "fog_height": 0.4,
                    "fog_falloff": 3.2,
                    "fog_distance": 55.0,
                    "fog_colour": [0.76, 0.83, 0.92],
                },
                "camera": {"distance_m": 30.0, "yaw": 1.55, "pitch": 0.06, "target_y": 3.0},
                "density": 1.5,
                "size_m": [20.0, 20.0],
                "age": 75.0,
            }),
        )?;
    }

    if wanted("relief") {
        // Close-up on a magnolia: leaf vein ridges and bark relief stand out
        // in the silhouette at the default relief controls.
        let mut relief_props = grove::tree::props::GroundProps::default();
        relief_props.grass_density = 0.35;
        relief_props.rock_scatter = 0.0;
        render_set(
            "relief-closeup",
            |mode| RenderOptions {
                preset: "oak".to_owned(),
                species_library: Some("magnolia".to_owned()),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                look: Some(closeup_look()),
                ground_props: Some(relief_props.clone()),
                library_open: Some(false),
                hide_timeline: true,
                grid: Some(false),
                leaf_vein_relief: Some(0.008),
                bark_relief_height: Some(0.02),
                bark_relief_subdiv: Some(3),
                camera_target: Some([0.0, 2.8, 0.0]),
                camera_yaw: Some(1.55),
                camera_pitch: Some(0.02),
                camera_distance: Some(3.6),
                ..RenderOptions::default()
            },
            "Close-up of a magnolia tree showing real geometry relief at the default controls: raised leaf vein strips (midrib ridge and secondary vein pairs) standing above the blade and showing in the leaf silhouette from the low angle, and trunk and branch tubes displaced along their normals from the bark depth pattern with 3x subdivision, with the shader grain kept on top.",
            json!({
                "species": "magnolia",
                "relief": {"leaf_vein_relief_m": 0.008, "bark_relief_height_m": 0.020, "bark_relief_subdiv": 3},
                "camera": {"distance_m": 3.6, "yaw": 1.55, "pitch": 0.02, "target_y": 2.8},
            }),
        )?;
    }

    if wanted("crisp") {
        render_set(
            "crisp-text",
            |mode| RenderOptions {
                preset: "oak".to_owned(),
                theme: mode,
                texture: Some(LEAF_TEXTURE.to_owned()),
                output_only: true,
                right_width: Some(320.0),
                file_path: LONG_PATH.to_owned(),
                output_scroll: Some(0.0),
                library_open: Some(false),
                hide_timeline: true,
                grid: Some(false),
                ..RenderOptions::default()
            },
            "The Output panel at 100% scale with a long export path: labels and small text sit on whole physical pixels with no dithering, and the path field stays inside the panel showing the leading-ellipsis end of the path. At 125% and 150% the text stays sharp (crisp-text-*-125-1440x900.png and crisp-text-*-150-1440x900.png).",
            json!({
                "page": "Output",
                "scale_shots": ["125", "150"],
                "long_path": LONG_PATH,
            }),
        )?;
        for (scale, label) in [(1.25f32, "125"), (1.5f32, "150")] {
            let mut options = RenderOptions {
                preset: "oak".to_owned(),
                theme: ThemeMode::Light,
                texture: Some(LEAF_TEXTURE.to_owned()),
                output_only: true,
                right_width: Some(320.0),
                file_path: LONG_PATH.to_owned(),
                output_scroll: Some(0.0),
                library_open: Some(false),
                hide_timeline: true,
                grid: Some(false),
                pixels_per_point: Some(scale),
                width: 1440,
                height: 900,
                ..RenderOptions::default()
            };
            let rendered = ui_render::render(&options)?;
            let name = format!("crisp-text-light-{label}-1440x900.png");
            let path = Path::new(DIR).join(&name);
            rendered
                .image
                .save(&path)
                .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
            println!("Wrote {} via {}", path.display(), rendered.adapter);
            options.theme = ThemeMode::Dark;
            options.pixels_per_point = Some(scale);
            let rendered = ui_render::render(&options)?;
            let name = format!("crisp-text-dark-{label}-1440x900.png");
            let path = Path::new(DIR).join(&name);
            rendered
                .image
                .save(&path)
                .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
            println!("Wrote {} via {}", path.display(), rendered.adapter);
        }
    }

    Ok(())
}
