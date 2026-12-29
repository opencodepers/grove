//! Offscreen app shots for ecosystems and natural distribution, in
//! `docs/shots/ecosystems/`: the real Grove window in Forest mode with a mixed
//! forest on the heightfield ground, the Ecosystem section on (elevation band,
//! slope limit, seeded moisture, exclusion circle and rectangle, competition
//! spacing), three species with their own elevation bands, and the Ground
//! cover window drawing the density map and the canopy layers.
//!
//! Run with: `cargo run --release --bin render_ecosystems`

use grove::model::TreeParams;
use grove::presets;
use grove::species::SpeciesFile;
use grove::theme::ThemeMode;
use grove::tree::ecosystem::{Ecosystem, Exclusion};
use grove::tree::environment::{Environment, SurfaceKind, TerrainSource};
use grove::tree::forest::{ForestParams, ForestSpecies, ScatterMode};
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/ecosystems";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const DENSITY: f32 = 2.6;
const WIDTH: f32 = 74.0;
const DEPTH: f32 = 58.0;
const HILL_HEIGHT: f32 = 8.0;
const HILL_SCALE: f32 = 46.0;

fn oak() -> TreeParams {
    presets::find_builtin("oak").expect("oak preset").params
}

fn species(name: &str, mut params: TreeParams, scale: f32, elevation: [f32; 2]) -> ForestSpecies {
    params.seed = 7;
    let definition = SpeciesFile::from_plant(name, &params, &Default::default());
    let mut entry = ForestSpecies::from_definition(definition, 1.0);
    entry.name = name.to_owned();
    entry.scale_min = scale;
    entry.scale_max = scale;
    entry.elevation_range = elevation;
    entry
}

fn ecosystem() -> Ecosystem {
    Ecosystem {
        on: true,
        elevation_min: -9.0,
        elevation_max: 9.0,
        slope_limit: 27.0,
        moisture_min: 0.0,
        moisture_max: 1.0,
        moisture_map: String::new(),
        mask: String::new(),
        exclusions: vec![
            Exclusion::Circle {
                center: [9.0, 6.0],
                radius: 8.5,
            },
            Exclusion::Rect {
                center: [-17.0, -10.0],
                size: [15.0, 11.0],
            },
        ],
        spacing: 2.0,
        ..Ecosystem::default()
    }
}

fn environment() -> Environment {
    Environment {
        on: true,
        terrain: TerrainSource::Flat,
        surface: SurfaceKind::Soil,
        rock_slope: 34.0,
        slope_limit: 36.0,
        snow_shorten: 0.6,
        light_on: true,
        light_strength: 0.7,
        sun_azimuth: 120.0,
        sun_elevation: 40.0,
        obstacle_bend: true,
        ..Environment::default()
    }
}

fn forest_settings() -> ForestParams {
    ForestParams {
        placement: ScatterMode::Density,
        density: DENSITY,
        width: WIDTH,
        depth: DEPTH,
        spacing: 0.0,
        cluster_strength: 0.0,
        ground: grove::tree::terrain::GroundKind::Heightfield,
        hill_height: HILL_HEIGHT,
        hill_scale: HILL_SCALE,
        slope_max: 90.0,
        slope_min: 0.0,
        seed: 2026,
        ecosystem: ecosystem(),
        environment: environment(),
        ..ForestParams::default()
    }
    .clamped()
}

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;

    let base = oak();
    let mut under = base.clone();
    under.trunk_height = 4.2;
    under.branch_start = 0.35;
    under.branch_count = 6;
    under.levels = 2;
    let mut giant = base.clone();
    giant.trunk_height = 15.5;
    let mut shrub = base.clone();
    shrub.trunk_height = 1.8;
    shrub.branch_start = 0.4;
    shrub.branch_count = 3;
    shrub.levels = 1;
    // With the default forest seed 2026 the heightfield elevation runs about
    // -2.8 to 6.9 m over the area; the four elevation bands split it into
    // roughly equal quarters.
    let species_list = vec![
        species("Ground shrub", shrub, 0.4, [-20.0, -1.9]),
        species("Understory oak", under, 0.75, [-2.1, -1.2]),
        species("Canopy oak", base.clone(), 0.9, [-1.4, 1.0]),
        species("Emergent oak", giant, 1.0, [0.8, 20.0]),
    ];
    let mut forest = forest_settings();
    forest.species = species_list.clone();
    forest = forest.clamped();
    let count = forest.resolved_count();

    let mut files = Vec::new();
    for (width, height) in SIZES {
        let options = RenderOptions {
            width,
            height,
            preset: "oak".to_owned(),
            theme: ThemeMode::Dark,
            forest: true,
            // forest_demo sets the heightfield ground and density scatter;
            // the overrides below set the size, density and species.
            forest_demo: true,
            forest_density: Some(DENSITY),
            forest_width: Some(WIDTH),
            forest_depth: Some(DEPTH),
            forest_spacing: Some(0.0),
            forest_cluster: Some(0.0),
            forest_species: species_list.clone(),
            ecosystem: Some(ecosystem()),
            forest_environment: Some(environment()),
            ground_cover_window: true,
            camera_target: Some([0.0, 3.0, 0.0]),
            camera_yaw: Some(0.55),
            camera_pitch: Some(0.3),
            camera_distance: Some(58.0),
            forest_controls_scroll: Some(985.0),
            library_open: Some(false),
            ..RenderOptions::default()
        };
        let rendered = ui_render::render(&options)?;
        let file = output.join(format!("ecosystems-{width}x{height}.png"));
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
        files.push(format!("ecosystems-{width}x{height}.png"));
    }

    let factory = forest.clone();
    let field = grove::tree::ecosystem::EcosystemField::from_forest(&factory);
    let _ = &field;
    let metadata = json!({
        "files": files,
        "forest": {
            "placement": "density",
            "density_per_100_m2": DENSITY,
            "width_m": WIDTH,
            "depth_m": DEPTH,
            "tree_count": count,
            "ground": "heightfield",
            "hill_height_m": HILL_HEIGHT,
            "hill_scale_m": HILL_SCALE,
            "seed": forest.seed,
            "species": species_list.iter().map(|entry| json!({
                "name": entry.name,
                "share": entry.share,
                "scale": entry.scale_min,
                "elevation_range": entry.elevation_range,
                "slope_range": entry.slope_range,
                "moisture_range": entry.moisture_range,
            })).collect::<Vec<_>>(),
        },
        "ecosystem": forest.ecosystem,
        "environment": {
            "on": forest.environment.on,
            "terrain": forest.environment.terrain.id(),
            "slope_limit_deg": forest.environment.slope_limit,
            "snow_shorten": forest.environment.snow_shorten,
            "light_on": forest.environment.light_on,
            "light_strength": forest.environment.light_strength,
            "sun_azimuth_deg": forest.environment.sun_azimuth,
            "sun_elevation_deg": forest.environment.sun_elevation,
        },
        "window": { "mode": "Forest", "ground_cover_window": true },
        "notes": "Forest mode on the heightfield ground: a mixed forest of four oak species with their own elevation bands (Ground shrub lowest, Understory oak, Canopy oak, Emergent oak highest), an exclusion circle and an exclusion rectangle with no trees, a 27 degree slope limit, seeded moisture, a 2 m competition spacing floor and terrain-aware growth. The Forest panel is scrolled to the Ecosystem section and the Ground cover window draws the density map (red 0 to green 1) with the exclusion areas empty, the placed trees coloured by canopy layer and the layer counts. The two sizes are 1440x900 and 1280x800.",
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
