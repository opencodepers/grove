//! Offscreen app shots for environment-aware growth, in
//! `docs/shots/environment/`: the real Grove window in Single Tree mode on the
//! oak preset with the Environment section on, a procedural hilly terrain, a
//! sun and light response, the branch obstacle list shared with the roots, the
//! tree bent by the terrain and the obstacle, and the Generation panel showing
//! the Environment controls.
//!
//! Run with: `cargo run --release --bin render_environment`

use grove::model::{RootObstacle, Roots};
use grove::theme::ThemeMode;
use grove::tree::environment::{Environment, SurfaceKind, TerrainSource};
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/environment";
const PRESET: &str = "oak";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];

fn environment() -> Environment {
    Environment {
        on: true,
        terrain: TerrainSource::Procedural,
        height_scale: 14.0,
        wavelength: 26.0,
        surface: SurfaceKind::Soil,
        rock_slope: 34.0,
        snow_line: 0.72,
        slope_limit: 34.0,
        snow_shorten: 0.6,
        light_on: true,
        light_strength: 0.8,
        sun_azimuth: 120.0,
        sun_elevation: 38.0,
        obstacle_bend: true,
        ..Environment::default()
    }
}

fn roots() -> Roots {
    let mut roots = Roots {
        on: true,
        levels: 2,
        spread: 3.0,
        depth: 2.4,
        ground_depth: 4.0,
        ..Roots::default()
    };
    roots.obstacles = vec![RootObstacle {
        center: [0.7, 0.1],
        radius: 0.5,
        height: 3.2,
    }];
    roots
}

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    let env = environment();
    let roots = roots();
    let mut files = Vec::new();
    for (width, height) in SIZES {
        let options = RenderOptions {
            width,
            height,
            preset: PRESET.to_owned(),
            theme: ThemeMode::Dark,
            environment: Some(env.clone()),
            roots: Some(roots.clone()),
            camera_target: Some([0.0, 3.4, 0.0]),
            camera_yaw: Some(0.55),
            camera_pitch: Some(0.22),
            camera_distance: Some(17.0),
            generation_height: Some(544.0),
            generation_scroll: Some(402.0),
            library_open: Some(false),
            ..RenderOptions::default()
        };
        let rendered = ui_render::render(&options)?;
        let file = output.join(format!("environment-{width}x{height}.png"));
        rendered
            .image
            .save(&file)
            .map_err(|e| format!("Cannot write {}: {e}", file.display()))?;
        println!(
            "Wrote {} ({}x{}, {})",
            file.display(),
            rendered.image.width(),
            rendered.image.height(),
            rendered.adapter
        );
        files.push(format!("environment-{width}x{height}.png"));
    }
    let metadata = json!({
        "preset": PRESET,
        "files": files,
        "environment": {
            "on": env.on,
            "terrain": env.terrain.id(),
            "height_scale_m": env.height_scale,
            "wavelength_m": env.wavelength,
            "surface": env.surface.id(),
            "rock_slope_deg": env.rock_slope,
            "snow_line": env.snow_line,
            "slope_limit_deg": env.slope_limit,
            "snow_shorten": env.snow_shorten,
            "light_on": env.light_on,
            "light_strength": env.light_strength,
            "sun_azimuth_deg": env.sun_azimuth,
            "sun_elevation_deg": env.sun_elevation,
            "obstacle_bend": env.obstacle_bend,
        },
        "roots": {
            "on": roots.on,
            "levels": roots.levels,
            "obstacles": roots.obstacles.iter().map(|obstacle| json!({
                "center": obstacle.center,
                "radius": obstacle.radius,
                "height": obstacle.height,
            })).collect::<Vec<_>>(),
        },
        "notes": "Single Tree mode on the oak preset. The Generation panel shows the Environment section: On, Terrain (Procedural), Height, Wavelength, Surface (Soil), Slope limit, Snow shorten, Light, Branch obstacles, Light response, Sun azimuth and Sun height. The viewport draws the same tree the generator builds: the hill slows growth, the roots follow the terrain surface, the obstacle bends the trunk and branches away and the light response stretches the shaded branches. The two sizes are 1440x900 and 1280x800.",
    });
    let scene_path = output.join("scene.json");
    fs::write(
        &scene_path,
        serde_json::to_string_pretty(&metadata).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Cannot write {}: {e}", scene_path.display()))?;
    println!("Wrote {}", scene_path.display());
    Ok(())
}
