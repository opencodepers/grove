//! Development tool: the ecosystem timeline pictures into
//! `docs/shots/ecosystem-timeline/`. It writes a mixed oak and palm stand at
//! year 0, 25 and 50 of a 50-year scrub at 1440x900 and 1280x800 in light and
//! dark, with the ECOSYSTEM TIMELINE section and the viewport scrub bar in
//! view.
//!
//! Run with: `cargo run --release --bin render_timeline [filter]`

use grove::theme::ThemeMode;
use grove::tree::forest::ForestSpecies;
use grove::tree::timeline::EcosystemTimeline;
use grove::ui_render::{self, RenderOptions};
use serde_json::json;
use std::fs;
use std::path::Path;

const OUTPUT_DIR: &str = "docs/shots/ecosystem-timeline";
const SIZES: [(u32, u32); 2] = [(1440, 900), (1280, 800)];
const LEAF_TEXTURE: &str = "assets/textures/leaf.png";
const OAK: &str = "examples/species/meadow_oak.species.json";
const PALM: &str = "examples/species/island_palm.species.json";

fn main() -> Result<(), String> {
    let output = Path::new(OUTPUT_DIR);
    fs::create_dir_all(output).map_err(|e| format!("Cannot create {}: {e}", output.display()))?;
    if !Path::new(OAK).is_file() || !Path::new(PALM).is_file() {
        return Err(format!("{OAK} or {PALM} is missing."));
    }
    if !Path::new(LEAF_TEXTURE).is_file() {
        return Err(format!("{LEAF_TEXTURE} is missing."));
    }
    let filter: Option<String> = std::env::args().nth(1);
    let species = vec![
        ForestSpecies::from_file(OAK, 1.0),
        ForestSpecies::from_file(PALM, 1.0),
    ];
    let mut files = Vec::new();
    for (width, height) in SIZES {
        for (mode, label) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            for (year, state) in [(0.0, "year-0"), (25.0, "year-25"), (50.0, "year-50")] {
                if let Some(filter) = &filter
                    && !state.contains(filter.as_str())
                {
                    continue;
                }
                let options = RenderOptions {
                    width,
                    height,
                    preset: "oak".to_owned(),
                    theme: mode,
                    texture: Some(LEAF_TEXTURE.to_owned()),
                    forest: true,
                    forest_species: species.clone(),
                    forest_count: Some(40),
                    forest_width: Some(32.0),
                    forest_depth: Some(32.0),
                    forest_spacing: Some(2.4),
                    forest_cluster: Some(0.2),
                    forest_seed: Some(41),
                    forest_age: Some(20.0),
                    timeline: Some(EcosystemTimeline {
                        on: true,
                        years: 50.0,
                        year,
                        seed_fall: 0.5,
                        spread: 12.0,
                        die_off: 0.35,
                    }),
                    camera_target: Some([0.0, 3.5, 0.0]),
                    camera_yaw: Some(0.55),
                    camera_pitch: Some(0.28),
                    camera_distance: Some(46.0),
                    library_open: Some(false),
                    forest_controls_scroll: Some(262.0),
                    ..RenderOptions::default()
                };
                let rendered = ui_render::render(&options)?;
                let name = format!("timeline-{state}-{label}-{width}x{height}.png");
                let path = output.join(&name);
                rendered
                    .image
                    .save(&path)
                    .map_err(|e| format!("Cannot save {}: {e}", path.display()))?;
                println!(
                    "{width}x{height} {label} {state} via {} saved to {}",
                    rendered.adapter,
                    path.display()
                );
                files.push(name);
            }
        }
    }
    let metadata = json!({
        "species": [OAK, PALM],
        "years": 50.0,
        "seed_fall": 0.5,
        "spread_m": 12.0,
        "die_off": 0.35,
        "seed": 41,
        "states": ["year-0", "year-25", "year-50"],
        "files": files,
        "notes": "Forest mode with the ecosystem timeline on, scrubbed to year 0, 25 and 50. The Forest panel shows the ECOSYSTEM TIMELINE section (On, Play, Step, Year 0, Years, Year, Seed fall, Spread, Die-off and the year readout) and the viewport scrub bar sits above the growth bar.",
    });
    let scene_path = output.join("scene.json");
    fs::write(
        &scene_path,
        serde_json::to_string_pretty(&metadata)
            .map_err(|e| format!("Cannot encode scene.json: {e}"))?,
    )
    .map_err(|e| format!("Cannot write {}: {e}", scene_path.display()))?;
    println!("Wrote {}", scene_path.display());
    Ok(())
}
