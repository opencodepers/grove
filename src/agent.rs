//! Headless agent interface: command line and shared scene operations.
//!
//! The commands never open a window. `grove --mcp` lives in [`crate::mcp`]
//! and uses the same functions. Every failure returns one plain line.

use crate::billboard;
use crate::export;
use crate::generator;
use crate::lod::LOD_COUNT;
use crate::model::{
    LeafForm, LeafKind, LeafPlacement, LeafShapeKind, Materials, PlantForm, RootGen, Roots,
    TreeParams, Wind,
};
use crate::presets;
use crate::preview;
use crate::scene::{self, SceneFile};
use crate::species::{self, SeedMode, SpeciesFile};
use crate::tree::forest::{ForestParams, ForestScene, ForestSpecies, SceneMode};
use std::fs;
use std::path::{Path, PathBuf};

/// The command names the agent interface answers to.
pub const COMMANDS: [&str; 14] = [
    "presets",
    "preset",
    "species",
    "variation",
    "individual",
    "ecosystem",
    "forest",
    "new",
    "set",
    "export",
    "atlas",
    "render",
    "import-lods",
    "batch",
];

/// Run the CLI or MCP server when the arguments ask for it. Returns the exit
/// code when one was handled, or `None` so `main` opens the window.
pub fn run_if_requested() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let first = args.first().map(String::as_str);
    if first == Some("--mcp") {
        let code = crate::mcp::serve_stdio();
        return Some(code);
    }
    if matches!(first, Some("help" | "--help" | "-h")) {
        println!("{}", usage());
        return Some(0);
    }
    if first.is_some_and(|name| COMMANDS.contains(&name)) {
        let code = match run_cli(&args) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("Error: {}", one_line(&error));
                1
            }
        };
        return Some(code);
    }
    None
}

pub fn usage() -> String {
    [
        "Grove - procedural tree generator",
        "",
        "Usage:",
        "  grove                                  Open the window",
        "  grove --mcp                            Run the MCP server over stdio",
        "  grove presets                          List the eight presets",
        "  grove preset list [--dir DIR]          List reusable built-in and saved presets",
        "  grove preset save out.preset.json --kind forest --species oak.species.json --forest-density 1.6",
        "         kinds: plant, forest, project (default: forest for Forest mode, else plant)",
        "  grove new --preset-file woodland.preset.json --out forest.json",
        "  grove export --preset-file woodland.preset.json --format glb --out forest.glb",
        "  grove atlas forest.json --out atlas_dir [--format glb|obj] [--atlas-size 4096] [--atlas-padding 8]",
        "         bakes all bark and leaf textures of a forest into one atlas per type and writes one-material files",
        "  grove render --preset-file woodland.preset.json --out forest.png",
        "  grove species list                     List built-in and saved species",
        "  grove species save oak.species.json --preset oak --name \"Meadow oak\"",
        "  grove species save my.species.json --scene tree.json",
        "  grove species save oak.species.json --species-library oak          Save a library species as a species file",
        "  grove species list --library                 List the built-in species library with groups",
        "  grove variation list                         List named variation presets (grove_variations and examples)",
        "  grove variation save my.variation.json --name \"Wide grove\" --species oak.species.json --amount 1.2 --mutation 0.08",
        "  grove new --species-library scots_pine --out pine.json",
        "         variation options: --variation-preset NAME, --variation-file FILE, --variation-amount N,",
        "         --crown-spread N, --leaf-color N, --mutation N",
        "  grove individual list                     List captured individuals in grove_individuals/",
        "  grove individual save my.individual.json --species-library oak --name \"Old oak\"",
        "  grove individual save tree.individual.json --forest forest.json --tree 3",
        "  grove individual open my.individual.json [--out tree.json]",
        "  grove new --forest-file forest.json --individual-capture 3 --out captured.json",
        "  grove forest regrow forest.json --trees 1,4 [--out forest.json]",
        "  grove forest swap forest.json --trees 1,4 --species-library birch",
        "  grove forest delete forest.json --trees 1,4",
        "  grove forest age forest.json --trees 1,4 --age 25 | --clear-age",
        "  grove forest select forest.json --trees 1,4",
        "  grove new --species examples/species/meadow_oak.species.json --out tree.json",
        "  grove new --preset oak --seed 42 --out tree.json",
        "  grove set tree.json trunk.height=12 seed=7",
        "  grove export tree.json --format glb --out oak.glb",
        "         formats: glb, obj, lod, billboard",
        "  grove render tree.json --out oak.png --size 1280x800 --mode lit",
        "  grove import-lods lod.json --engine unity --out GroveLodGroup.cs",
        "         engines: unity, unreal",
        "  grove batch manifest.json            Build and export every job in a JSON manifest, in parallel",
        "         jobs: kind species (species file or preset), scene (scene JSON), population (species list,",
        "         count, width, depth, seed); outputs resolve relative to the manifest folder",
        "  grove export tree.json --format glb --out oak.glb --wind-bake on --wind-seconds 4 --wind-fps 30",
        "         glTF wind bake options: --wind-bake on|off, --wind-seconds, --wind-fps",
        "         billboard options: --billboard-views 1|4|8, --billboard-atlas 512|1024|2048",
        "         atlas option: --atlas on bakes the forest textures into one bark and one leaf atlas",
        "         --species FILE builds the plant from a species file for new, export and render",
        "  grove export --species oak.species.json --format glb --out oak.glb --variation-seed 9 --individual 3",
        "  grove export --species oak.species.json --format glb --out forest.glb --forest --forest-seed 12 --forest-count 20",
        "         variation options: --variation-seed N, --individual N, --seed-mode fixed|random",
        "         forest options: --forest [on|off], --forest-seed N, --forest-count N",
        "         mixed forest: --forest-species FILE[:SHARE] (repeat), --forest-file FILE,",
        "         --forest-density N, --forest-spacing M, --forest-cluster 0..1, --forest-cluster-size M, --forest-tilt DEG, --lod-fade FRAC,
         --competition on|off, --competition-strength F, --competition-shading F, --competition-die-out F, --competition-tolerance F",
        "         --soil on|off, --soil-seed N, --soil-scale M, --soil-depth-min F, --soil-depth-max F, --soil-quality-min F, --soil-quality-max F, --soil-water-min F, --soil-water-max F, --soil-depth-map PATH, --soil-quality-map PATH, --soil-water-map PATH",
        "         --snow on|off, --snow-load F (0..1; weight is season snow times load, 0 in summer)",
        "         season options: --season spring|summer|autumn|winter, --season-amount 0..1, --season-blend 0..1 (preview mix), --season-blend-seconds S (transition seconds)",
        "         shader options: --shader-preset bark|leaf|snow, --shader-graph FILE, --shader-target bark|leaf|snow,",
        "         --shader-colour R,G,B, --shader-roughness 0..1, --shader-noise 0..1 (export report lists every drop)",
        "         bake options: --bake-ao on|off, --bake-normal-map on|off, --bake-resolution 64..1024, --bake-strength 0..1",
        "         per-LOD materials: --lod-bark-colour LEVEL:#rrggbb, --lod-leaf-colour LEVEL:#rrggbb, --lod-roughness LEVEL:0..1,",
        "         --lod-leaf-cards LEVEL:1..4, --lod-billboard-tint LEVEL:#rrggbb, --lod-bake-source LEVEL:own|lod0",
        "         root options: --roots on|off, --root-tap-count N, --root-tap-angle DEG, --root-tap-taper 0..1,",
        "         --root-tap-spread M, --root-tap-depth M, and the same five controls with --root-lateral-* and --root-fine-*",
        "         environment options: --environment on|off, --env-terrain flat|procedural|image, --env-heightmap FILE,",
        "         --env-height-scale M, --env-map-size M, --env-wavelength M, --env-surface soil|rock|sand|snow,",
        "         --env-rock-slope DEG, --env-snow-line 0..1, --env-sand-level 0..1, --env-slope-limit DEG,",
        "         --env-snow-shorten 0..1, --env-light on|off, --env-light-strength 0..1,",
        "         --env-sun-azimuth DEG, --env-sun-elevation DEG, --env-obstacle-bend on|off",
        "         ecosystem options: --eco on|off, --eco-elevation-min M, --eco-elevation-max M, --eco-slope-limit DEG,",
        "         --eco-moisture-min 0..1, --eco-moisture-max 0..1, --eco-moisture-map FILE, --eco-mask FILE,",
        "         --eco-exclude-circle X,Z,R (repeat), --eco-exclude-rect X,Z,W,D (repeat), --eco-spacing M (competition)",
        "         growth bake options: --growth-bake on|off, --growth-seconds S, --growth-years-per-second N",
    ]
    .join("\n")
}

/// Replace newlines so an error stays on one line.
pub fn one_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn run_cli(args: &[String]) -> Result<(), String> {
    match args[0].as_str() {
        "presets" => cmd_presets(args),
        "preset" => cmd_preset(args),
        "species" => cmd_species(args),
        "variation" => cmd_variation(args),
        "individual" => cmd_individual(args),
        "ecosystem" => cmd_ecosystem(args),
        "forest" => cmd_forest(args),
        "new" => cmd_new(args),
        "set" => cmd_set(args),
        "export" => cmd_export(args),
        "atlas" => cmd_atlas(args),
        "render" => cmd_render(args),
        "import-lods" => cmd_import_lods(args),
        "batch" => cmd_batch(&args[1..]),
        other => Err(format!("Unknown command '{other}'.")),
    }
}

/// Split arguments into positionals and `--key value` options.
struct Parsed {
    positionals: Vec<String>,
    options: Vec<(String, String)>,
}

fn parse_args(args: &[String]) -> Result<Parsed, String> {
    let mut parsed = Parsed {
        positionals: Vec::new(),
        options: Vec::new(),
    };
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if let Some(flag) = arg.strip_prefix("--") {
            if let Some((key, value)) = flag.split_once('=') {
                parsed.options.push((key.to_owned(), value.to_owned()));
                index += 1;
            } else if (flag == "forest" || flag == "library")
                && args.get(index + 1).is_none_or(|next| {
                    next.starts_with("--")
                        || !matches!(
                            next.to_ascii_lowercase().as_str(),
                            "on" | "off" | "true" | "false" | "1" | "0"
                        )
                })
            {
                // `--forest` and `--library` alone mean on; an explicit
                // on/off value also works.
                parsed.options.push((flag.to_owned(), "on".to_owned()));
                index += 1;
            } else {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| format!("The --{flag} option needs a value."))?;
                parsed.options.push((flag.to_owned(), value.clone()));
                index += 2;
            }
        } else {
            parsed.positionals.push(arg.clone());
            index += 1;
        }
    }
    Ok(parsed)
}

impl Parsed {
    fn option(&self, key: &str) -> Option<&str> {
        self.options
            .iter()
            .rev()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    fn options_all(&self, key: &str) -> Vec<&str> {
        self.options
            .iter()
            .filter(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
            .collect()
    }

    fn require(&self, key: &str) -> Result<&str, String> {
        self.option(key)
            .ok_or_else(|| format!("Missing required option --{key}."))
    }

    fn reject_unknown(&self, allowed: &[&str]) -> Result<(), String> {
        for (name, _) in &self.options {
            if !allowed.contains(&name.as_str())
                && name != "individual-capture"
                && !is_root_option(name)
                && !is_wind_option(name)
                && !is_environment_option(name)
                && !is_ecosystem_option(name)
                && !is_competition_option(name)
                && !is_soil_option(name)
                && !is_snow_option(name)
            {
                return Err(format!("Unknown option --{name}."));
            }
        }
        Ok(())
    }
}

fn cmd_presets(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(&args[1..])?;
    parsed.reject_unknown(&[])?;
    if !parsed.positionals.is_empty() {
        return Err("presets takes no arguments.".to_owned());
    }
    for preset in presets::builtin_presets() {
        println!("{:<6} {:<9} {}", preset.id, preset.name, preset.summary);
    }
    Ok(())
}

fn cmd_species(args: &[String]) -> Result<(), String> {
    let Some(action) = args.get(1).map(String::as_str) else {
        return Err(
            "species needs save or list, for example: grove species save oak.species.json --preset oak"
                .to_owned(),
        );
    };
    match action {
        "list" => cmd_species_list(&args[2..]),
        "save" => cmd_species_save(&args[2..]),
        other => Err(format!(
            "Unknown species command '{other}'. Use species save <file> or species list."
        )),
    }
}

fn cmd_species_list(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(args)?;
    parsed.reject_unknown(&["dir", "library"])?;
    if !parsed.positionals.is_empty() {
        return Err(
            "species list takes no arguments, or --dir <folder>, or --library on.".to_owned(),
        );
    }
    if let Some(value) = parsed.option("library")
        && matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "on" | "true" | "1" | "yes"
        )
    {
        print!("{}", crate::tree::library::list_text());
        return Ok(());
    }
    let extra = parsed.option("dir").map(PathBuf::from);
    println!("{}", species::list_text(extra.as_deref()));
    Ok(())
}

fn cmd_species_save(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(args)?;
    parsed.reject_unknown(&[
        "preset",
        "scene",
        "species",
        "seed",
        "name",
        "seed-mode",
        "variation-seed",
        "species-library",
        "variation-preset",
        "variation-file",
        "variation-amount",
        "crown-spread",
        "leaf-color",
        "leaf-colour",
        "mutation",
    ])?;
    let Some(path) = parsed.positionals.first() else {
        return Err(
            "species save needs an output file, for example: grove species save oak.species.json --preset oak"
                .to_owned(),
        );
    };
    if parsed.positionals.len() > 1 {
        return Err("species save takes one output file.".to_owned());
    }
    let out = PathBuf::from(path);
    let seed = match parsed.option("seed") {
        Some(value) => Some(parse_u64(value, "seed")?),
        None => None,
    };
    let sources = ["preset", "scene", "species", "species-library"]
        .iter()
        .filter(|name| parsed.option(name).is_some())
        .count();
    if sources > 1 {
        return Err(
            "Use one of --preset, --scene, --species or --species-library, not more than one."
                .to_owned(),
        );
    }
    if let Some(id) = parsed.option("species-library") {
        let options = SceneOptions::from_parsed(&parsed)?;
        let entry = crate::tree::library::find(id).ok_or_else(|| {
            format!("No library species named '{id}'. Use `grove species list --library`.")
        })?;
        let mut species = entry.species();
        let scene = library_scene(entry.id, &options)?;
        species.variation = scene.variation;
        species.set_seed_mode(scene.seed_mode, scene.params.seed);
        if let Some(name) = parsed
            .option("name")
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            species.name = name.to_owned();
        }
        species::save_species_file(&out, &species)?;
        println!(
            "Saved library species “{}” to {}.",
            species.name,
            out.display()
        );
        return Ok(());
    }
    let (fallback_name, mut params, materials) = if let Some(scene_path) = parsed.option("scene") {
        let scene = scene::load_scene(Path::new(scene_path))?;
        (scene_name(scene_path), scene.params, scene.materials)
    } else if let Some(species_path) = parsed.option("species") {
        let species = species::load_any_species_file(Path::new(species_path))?;
        (species.name.clone(), species.params(), species.materials)
    } else {
        let id = parsed.option("preset").unwrap_or("oak");
        let scene = new_scene(id, None)?;
        (scene_preset_name(id), scene.params, scene.materials)
    };
    if let Some(seed) = seed {
        params.seed = seed;
    }
    let options = SceneOptions::from_parsed(&parsed)?;
    if options.roots.is_set() {
        let mut roots = params.roots.clamped();
        options.roots.apply(&mut roots);
        params.roots = roots.clamped();
        params = params.clamped();
    }
    if options.environment.is_set() {
        let mut env = params.environment.clamped();
        options.environment.apply(&mut env);
        params.environment = env.clamped();
        params = params.clamped();
    }
    if !options.wind.zones.is_empty() {
        options.wind.apply_zones(&mut params)?;
        params = params.clamped();
    }
    let name = parsed
        .option("name")
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .unwrap_or(fallback_name);
    let variation_seed = match parsed.option("variation-seed") {
        Some(value) => Some(parse_u64(value, "variation-seed")?),
        None => None,
    };
    let seed_mode = match parsed.option("seed-mode") {
        Some(value) => SeedMode::from_id(value)
            .ok_or_else(|| format!("Cannot read --seed-mode '{value}'. Use fixed or random."))?,
        None => SeedMode::Fixed,
    };
    let mut species = SpeciesFile::from_plant(name, &params, &materials);
    species.set_seed_mode(seed_mode, params.seed);
    if let Some(seed) = variation_seed {
        species.variation.seed = seed;
    }
    species::save_species_file(&out, &species)?;
    println!(
        "Saved species “{}” ({}, seed {}) to {}.",
        species.name,
        species.form.label(),
        species.seed.value,
        out.display()
    );
    Ok(())
}

/// `grove variation list` and `grove variation save`.
/// Parse a comma or space separated tree index list such as `1,4,7`.
fn parse_tree_indices(text: &str, total: usize) -> Result<Vec<usize>, String> {
    let mut out = Vec::new();
    for part in text.split(|c: char| c == ',' || c.is_whitespace()) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let index: usize = part.parse().map_err(|_| {
            format!("Cannot read tree index '{part}'. Use whole numbers separated by commas.")
        })?;
        if index >= total {
            return Err(format!(
                "Tree index {index} is out of range: the forest has {total} trees (0 to {}).",
                total.saturating_sub(1)
            ));
        }
        if !out.contains(&index) {
            out.push(index);
        }
    }
    if out.is_empty() {
        return Err("Give at least one tree index with --trees 1,4,7.".to_owned());
    }
    Ok(out)
}

fn build_scene_for_individual(
    parsed: &Parsed,
    options: &SceneOptions,
    name: &str,
) -> Result<(SceneFile, Option<usize>), String> {
    if let Some(path) = parsed.option("scene") {
        let scene = crate::tree::scene::load_scene(Path::new(path))?;
        let tree = match parsed.option("tree") {
            Some(value) => Some(
                value
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| format!("Cannot read --tree '{value}' as a tree index."))?,
            ),
            None => None,
        };
        return Ok((scene, tree));
    }
    if let Some(path) = parsed.option("species") {
        return Ok((scene_from_species_with(Path::new(path), options)?, None));
    }
    if let Some(id) = parsed.option("species-library") {
        return Ok((library_scene(id, options)?, None));
    }
    if let Some(preset) = parsed.option("preset") {
        let mut scene = new_scene(preset, options.seed)?;
        apply_scene_options(&mut scene, options)?;
        return Ok((scene, None));
    }
    if let Some(path) = parsed
        .option("forest")
        .or_else(|| parsed.option("forest-file"))
    {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("Cannot read {path}: {error}"))?;
        let mut scene = match SceneFile::from_json(&text) {
            Ok(scene) => scene,
            Err(_) => {
                let forest = load_forest_file(Path::new(path))?;
                let mut scene = SceneFile::new(
                    crate::model::TreeParams::default(),
                    crate::model::Materials::default(),
                    crate::model::Wind::default(),
                    crate::lod::LOD_COUNT,
                    1.0,
                );
                scene.forest = forest;
                scene
            }
        };
        scene.mode = crate::tree::forest::SceneMode::Forest;
        apply_scene_options(&mut scene, options)?;
        let tree = parsed
            .option("tree")
            .map(|value| {
                value
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| format!("Cannot read --tree '{value}' as a tree index."))
            })
            .transpose()?
            .unwrap_or(0);
        let _ = name;
        return Ok((scene, Some(tree)));
    }
    Err(
        "Give a source: --scene FILE, --species FILE, --species-library ID, --preset ID or --forest FILE."
            .to_owned(),
    )
}

fn cmd_individual(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(&args[1..])?;
    let Some(action) = parsed.positionals.first().map(String::as_str) else {
        return Err(
            "individual needs an action: `grove individual list`, `grove individual save out.individual.json` or `grove individual open FILE`."
                .to_owned(),
        );
    };
    let dir = parsed
        .option("dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(crate::tree::individual::INDIVIDUAL_DIR));
    match action {
        "list" => {
            parsed.reject_unknown(&["dir"])?;
            let list = crate::tree::individual::saved_individuals(&dir);
            if list.is_empty() {
                println!(
                    "No captured individuals in {}. Capture one with `grove individual save out.individual.json ...`.",
                    dir.display()
                );
            }
            for (index, saved) in list.iter().enumerate() {
                let item = &saved.individual;
                let species = if item.species_name.trim().is_empty() {
                    "captured plant"
                } else {
                    item.species_name.as_str()
                };
                let age = item
                    .age
                    .map(|years| format!("{years:.0} yr"))
                    .unwrap_or_else(|| "stage".to_owned());
                println!(
                    "{index:>2}  {:<22} {}  seed {} · {age} · {} sculpt dabs · {}",
                    item.name,
                    species,
                    item.variation_seed,
                    item.params.sculpt.len(),
                    saved.path.display()
                );
            }
            Ok(())
        }
        "save" => {
            let Some(out) = parsed.positionals.get(1) else {
                return Err("individual save needs an output path: `grove individual save out.individual.json ...`.".to_owned());
            };
            let options = SceneOptions::from_parsed(&parsed)?;
            // An output that ends in .json is one file; anything else is a
            // library folder (like `grove variation save`): the file name is
            // derived from the individual name.
            let out_is_file = out.to_ascii_lowercase().ends_with(".json");
            let name = parsed.option("name").map(str::to_owned).unwrap_or_else(|| {
                if out_is_file {
                    Path::new(out)
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("Captured individual")
                        .trim_end_matches(".individual.json")
                        .trim_end_matches(".json")
                        .to_owned()
                } else {
                    "Captured individual".to_owned()
                }
            });
            let (scene, tree) = build_scene_for_individual(&parsed, &options, &name)?;
            let mut individual = match tree {
                Some(index) => capture_tree_from_scene(&scene, index, &name)?,
                None => individual_from_scene(&scene, &name),
            };
            individual.name = name.clone();
            // Software-renderer thumbnail beside the JSON.
            let scene_out = individual.to_scene();
            let params = scene_out.effective_params();
            let mesh = crate::tree::generator::generate_level(&params, 0, scene_out.growth);
            let image = crate::preview::render_tree_materials(
                &mesh,
                &scene_out.seasonal_materials(),
                176,
                124,
                mesh.bounds,
            );
            let out_path = if out_is_file {
                let out_path = Path::new(out);
                if let Some(parent) = out_path
                    .parent()
                    .filter(|parent| !parent.as_os_str().is_empty())
                {
                    std::fs::create_dir_all(parent)
                        .map_err(|error| format!("Cannot make {}: {error}", parent.display()))?;
                }
                let png_name = format!(
                    "{}.png",
                    out_path
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or("individual")
                        .trim_end_matches(".individual")
                );
                image
                    .save(out_path.with_file_name(&png_name))
                    .map_err(|error| format!("Cannot write thumbnail {png_name}: {error}"))?;
                individual.thumbnail = Some(png_name);
                std::fs::write(out_path, individual.to_json()?)
                    .map_err(|error| format!("Cannot write {out}: {error}"))?;
                out_path.to_path_buf()
            } else {
                crate::tree::individual::save_individual(Path::new(out), &individual, Some(&image))?
            };
            println!(
                "Saved individual “{}” to {} ({} seed, {} sculpt dabs).",
                individual.name,
                out_path.display(),
                individual.variation_seed,
                individual.params.sculpt.len()
            );
            Ok(())
        }
        "open" => {
            parsed.reject_unknown(&["dir", "out"])?;
            let Some(input) = parsed.positionals.get(1) else {
                return Err("individual open needs a file path or a name.".to_owned());
            };
            let path = if Path::new(input).is_file() {
                PathBuf::from(input)
            } else {
                let direct = crate::tree::individual::path_in(&dir, input);
                if direct.is_file() {
                    direct
                } else {
                    crate::tree::individual::saved_individuals(&dir)
                        .into_iter()
                        .find(|saved| saved.individual.name.eq_ignore_ascii_case(input.trim()))
                        .map(|saved| saved.path)
                        .ok_or_else(|| {
                            format!(
                                "No individual file '{input}' and none named '{input}' in {}.",
                                dir.display()
                            )
                        })?
                }
            };
            let individual = crate::tree::individual::load_individual(&path)?;
            let scene = individual.to_scene();
            let params = scene.effective_params();
            let mesh = crate::tree::generator::generate_level(&params, 0, scene.growth);
            if let Some(out) = parsed.option("out") {
                let text = scene.to_json()?;
                if let Some(parent) = Path::new(out)
                    .parent()
                    .filter(|parent| !parent.as_os_str().is_empty())
                {
                    std::fs::create_dir_all(parent)
                        .map_err(|error| format!("Cannot make {}: {error}", parent.display()))?;
                }
                std::fs::write(out, text)
                    .map_err(|error| format!("Cannot write {out}: {error}"))?;
                println!(
                    "Opened “{}” as {} ({} triangles).",
                    individual.name,
                    out,
                    mesh.triangle_count()
                );
            } else {
                let species = if individual.species_name.trim().is_empty() {
                    "captured plant"
                } else {
                    individual.species_name.as_str()
                };
                println!(
                    "Opened “{}”: {} · seed {} · {} · {} triangles · {} sculpt dabs · {}",
                    individual.name,
                    species,
                    individual.variation_seed,
                    individual
                        .age
                        .map(|age| format!("{age:.0} yr"))
                        .unwrap_or_else(|| format!("{:?}", individual.stage)),
                    mesh.triangle_count(),
                    individual.params.sculpt.len(),
                    path.display()
                );
            }
            Ok(())
        }
        other => Err(format!(
            "Unknown individual action '{other}'. Use list, save or open."
        )),
    }
}

/// `grove ecosystem list|save|build`.
fn cmd_ecosystem(args: &[String]) -> Result<(), String> {
    use crate::tree::ecosystem::Exclusion;
    use crate::tree::ecosystem_preset::{
        self, ECOSYSTEM_DIR, EcosystemLayer, EcosystemMix, EcosystemPreset,
    };
    let Some(action) = args.get(1).map(String::as_str) else {
        return Err("ecosystem needs list, save or build. Try `grove ecosystem list`.".to_owned());
    };
    let parsed = parse_args(&args[2..])?;
    match action {
        "list" => {
            parsed.reject_unknown(&["dir"])?;
            let dir = parsed
                .option("dir")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(ECOSYSTEM_DIR));
            let presets = ecosystem_preset::all_presets(&dir);
            for item in &presets {
                println!(
                    "{}\t{}\t{} trees/100m2\t{}\t{}",
                    item.preset.name,
                    if item.builtin { "built-in" } else { "saved" },
                    item.preset.density,
                    item.preset.mix_summary(),
                    item.path
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_default()
                );
            }
            Ok(())
        }
        "save" => {
            parsed.reject_unknown(&[
                "dir",
                "name",
                "seed",
                "from",
                "forest",
                "scene",
                "preset",
                "species",
                "density",
                "cluster-strength",
                "cluster-size",
                "spacing",
                "eco-spacing",
                "width",
                "depth",
                "eco-exclude-circle",
                "eco-exclude-rect",
            ])?;
            let Some(out) = parsed.positionals.first() else {
                return Err(
                    "ecosystem save needs an output file: `grove ecosystem save my.ecosystem.json`."
                        .to_owned(),
                );
            };
            let source_forest = parsed
                .option("forest")
                .or_else(|| parsed.option("scene"))
                .or_else(|| parsed.option("from"));
            let default_name = Path::new(out)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("ecosystem")
                .trim_end_matches(ecosystem_preset::PRESET_SUFFIX)
                .replace('_', " ");
            let mut preset = if let Some(path) = source_forest {
                let forest = if let Ok(scene) = crate::tree::scene::load_scene(Path::new(path)) {
                    scene.forest
                } else {
                    load_forest_file(Path::new(path))?
                };
                EcosystemPreset::from_forest(&default_name, &forest)
            } else if let Some(name) = parsed.option("preset") {
                ecosystem_preset::find_preset(name, Path::new(ECOSYSTEM_DIR))?
            } else {
                ecosystem_preset::builtin("Oak woodland")
                    .ok_or_else(|| "No built-in ecosystem presets.".to_owned())?
            };
            if let Some(name) = parsed.option("name") {
                preset.name = name.to_owned();
            } else if source_forest.is_some() {
                preset.name = default_name;
            }
            if let Some(value) = parsed.option("seed") {
                preset.seed = parse_u64(value, "seed")?;
            }
            if let Some(value) = parsed.option("density") {
                preset.density = parse_f32(value, "density")?;
            }
            if let Some(value) = parsed.option("cluster-strength") {
                preset.cluster_strength = parse_f32(value, "cluster-strength")?;
            }
            if let Some(value) = parsed.option("cluster-size") {
                preset.cluster_size = parse_f32(value, "cluster-size")?;
            }
            if let Some(value) = parsed.option("spacing") {
                preset.spacing = parse_f32(value, "spacing")?;
            }
            if let Some(value) = parsed.option("width") {
                preset.width = parse_f32(value, "width")?;
            }
            if let Some(value) = parsed.option("depth") {
                preset.depth = parse_f32(value, "depth")?;
            }
            if let Some(value) = parsed.option("eco-spacing") {
                preset.ecosystem.spacing = parse_f32(value, "eco-spacing")?;
            }
            for value in parsed.options_all("eco-exclude-circle") {
                let parts: Vec<f32> = value
                    .split(',')
                    .map(|part| part.trim().parse::<f32>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| {
                        format!("Cannot read --eco-exclude-circle '{value}'. Use X,Z,R.")
                    })?;
                if parts.len() != 3 {
                    return Err(format!("--eco-exclude-circle '{value}' needs X,Z,R."));
                }
                preset.ecosystem.exclusions.push(Exclusion::Circle {
                    center: [parts[0], parts[1]],
                    radius: parts[2],
                });
            }
            for value in parsed.options_all("eco-exclude-rect") {
                let parts: Vec<f32> = value
                    .split(',')
                    .map(|part| part.trim().parse::<f32>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| {
                        format!("Cannot read --eco-exclude-rect '{value}'. Use X,Z,W,D.")
                    })?;
                if parts.len() != 4 {
                    return Err(format!("--eco-exclude-rect '{value}' needs X,Z,W,D."));
                }
                preset.ecosystem.exclusions.push(Exclusion::Rect {
                    center: [parts[0], parts[1]],
                    size: [parts[2], parts[3]],
                });
            }
            let species_overrides = parsed.options_all("species");
            if !species_overrides.is_empty() {
                let mut mix = Vec::new();
                for value in species_overrides {
                    for item in value.split(',') {
                        let item = item.trim();
                        if item.is_empty() {
                            continue;
                        }
                        let mut parts = item.split(':');
                        let id = parts.next().unwrap_or("").trim();
                        if crate::tree::library::find(id).is_none() && !Path::new(id).is_file() {
                            return Err(format!(
                                "Unknown species '{id}'. Use a library id such as oak, birch or meadow_grass."
                            ));
                        }
                        let share = match parts.next() {
                            Some(text) => parse_f32(text, "species share")?,
                            None => 1.0,
                        };
                        let layer = match parts.next() {
                            Some(text) => EcosystemLayer::parse(text).ok_or_else(|| {
                                format!(
                                    "Unknown layer '{text}'. Use canopy, understory, shrub or ground."
                                )
                            })?,
                            None => EcosystemLayer::Canopy,
                        };
                        let mut entry = EcosystemMix {
                            species: id.to_owned(),
                            layer,
                            share,
                            ..EcosystemMix::default()
                        };
                        if let Some(found) = crate::tree::library::find(id) {
                            entry.name = found.name.to_owned();
                        }
                        match layer {
                            EcosystemLayer::Canopy => {}
                            EcosystemLayer::Understory => {
                                entry.scale_min = 0.45;
                                entry.scale_max = 0.75;
                            }
                            EcosystemLayer::Shrub => {
                                entry.scale_min = 0.4;
                                entry.scale_max = 0.65;
                            }
                            EcosystemLayer::Ground => {
                                entry.scale_min = 0.5;
                                entry.scale_max = 0.9;
                            }
                        }
                        mix.push(entry);
                    }
                }
                preset.mix = mix;
            }
            let preset = preset.clamped();
            let out_path = Path::new(out);
            ecosystem_preset::save_preset_to_path(out_path, &preset)?;
            println!(
                "Saved ecosystem preset “{}” to {} ({} species: {}).",
                preset.name,
                out_path.display(),
                preset.mix.len(),
                preset.mix_summary()
            );
            Ok(())
        }
        "build" => {
            parsed.reject_unknown(&["dir", "seed", "out", "name"])?;
            let Some(query) = parsed.positionals.first() else {
                return Err(
                    "ecosystem build needs a preset name or file: `grove ecosystem build \"Oak woodland\" --out forest.json`."
                        .to_owned(),
                );
            };
            let dir = parsed
                .option("dir")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(ECOSYSTEM_DIR));
            let mut preset = ecosystem_preset::find_preset(query, &dir)?;
            if let Some(name) = parsed.option("name") {
                preset.name = name.to_owned();
            }
            let seed = parsed
                .option("seed")
                .map(|value| parse_u64(value, "seed"))
                .transpose()?;
            let forest = preset.build(seed)?;
            let instances = crate::tree::forest::instances(&forest);
            if let Some(out) = parsed.option("out") {
                let mut scene = SceneFile::new(
                    TreeParams::default(),
                    crate::model::Materials::default(),
                    crate::model::Wind::default(),
                    crate::lod::LOD_COUNT,
                    1.0,
                );
                scene.mode = crate::tree::forest::SceneMode::Forest;
                scene.forest = forest.clone();
                let path = Path::new(out);
                if let Some(parent) = path
                    .parent()
                    .filter(|parent| !parent.as_os_str().is_empty())
                {
                    fs::create_dir_all(parent)
                        .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
                }
                fs::write(path, scene.to_json()?)
                    .map_err(|error| format!("Cannot write {}: {error}", path.display()))?;
                println!(
                    "Built ecosystem “{}” with seed {}: {} trees across {} species, saved to {}.",
                    preset.name,
                    forest.seed,
                    instances.len(),
                    forest.species.len(),
                    path.display()
                );
            } else {
                println!(
                    "Built ecosystem “{}” with seed {}: {} trees across {} species ({}).",
                    preset.name,
                    forest.seed,
                    instances.len(),
                    forest.species.len(),
                    preset.mix_summary()
                );
            }
            Ok(())
        }
        other => Err(format!(
            "Unknown ecosystem command '{other}'. Use ecosystem list, save or build."
        )),
    }
}

fn cmd_forest(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(&args[1..])?;
    let Some(action) = parsed.positionals.first().map(String::as_str) else {
        return Err(
            "forest needs an action: regrow, swap, delete, age or select, then a forest file."
                .to_owned(),
        );
    };
    let Some(file) = parsed.positionals.get(1) else {
        return Err(format!(
            "forest {action} needs a forest file: `grove forest {action} forest.json --trees 1,4`."
        ));
    };
    parsed.reject_unknown(&[
        "trees",
        "out",
        "species-library",
        "species-index",
        "age",
        "clear-age",
        "seed",
    ])?;
    let text =
        std::fs::read_to_string(file).map_err(|error| format!("Cannot read {file}: {error}"))?;
    // A scene keeps all its other blocks; a plain forest file is ForestParams.
    let scene_input = serde_json::from_str::<SceneFile>(&text).ok();
    let mut forest = match &scene_input {
        Some(scene) => scene.forest.clamped(),
        None => load_forest_file(Path::new(file))?,
    };
    let instances_before = crate::tree::forest::instances(&forest);
    let total = instances_before.len();
    let indices = parse_tree_indices(parsed.option("trees").unwrap_or(""), total)?;
    // Tree index lists name display positions in the forest; tree actions use
    // the stable key of that tree so later deletes never renumber it.
    let keys: Vec<u32> = indices
        .iter()
        .map(|index| instances_before[*index].index)
        .collect();
    let before_actions = forest.tree_actions.clone();
    match action {
        "regrow" => {
            for (position, key) in keys.iter().enumerate() {
                let seed_offset = match parsed.option("seed") {
                    Some(value) => {
                        parse_u64(value, "seed")?.wrapping_add(position as u64 * 1_000_003 + 1)
                    }
                    None => crate::tree::forest::next_regrow_seed(&forest, *key),
                };
                forest.tree_actions.push(crate::tree::forest::TreeAction {
                    tree: *key,
                    kind: crate::tree::forest::TreeActionKind::Regrow { seed_offset },
                });
            }
        }
        "swap" => {
            let target = if let Some(id) = parsed.option("species-library") {
                let entry = crate::tree::library::find(id).ok_or_else(|| {
                    format!("No library species named '{id}'. Use `grove species list --library`.")
                })?;
                let definition = entry.species();
                let name = definition.name.clone();
                let extra = forest
                    .tree_actions
                    .iter()
                    .filter(|action| {
                        matches!(
                            &action.kind,
                            crate::tree::forest::TreeActionKind::Swap {
                                definition: Some(_),
                                ..
                            }
                        )
                    })
                    .count();
                let first = forest.species.len().max(1) + extra;
                for (offset, key) in keys.iter().enumerate() {
                    forest.tree_actions.push(crate::tree::forest::TreeAction {
                        tree: *key,
                        kind: crate::tree::forest::TreeActionKind::Swap {
                            species: first + offset,
                            name: name.clone(),
                            definition: Some(definition.clone()),
                        },
                    });
                }
                name
            } else if let Some(value) = parsed.option("species-index") {
                let index: usize = value.trim().parse().map_err(|_| {
                    format!("Cannot read --species-index '{value}' as a whole number.")
                })?;
                let entry = forest.species.get(index).ok_or_else(|| {
                    format!(
                        "Species index {index} is out of range: the forest lists {} species.",
                        forest.species.len()
                    )
                })?;
                let name = entry.label("Current tree");
                for key in &keys {
                    forest.tree_actions.push(crate::tree::forest::TreeAction {
                        tree: *key,
                        kind: crate::tree::forest::TreeActionKind::Swap {
                            species: index,
                            name: name.clone(),
                            definition: None,
                        },
                    });
                }
                name
            } else {
                return Err(
                    "forest swap needs --species-library ID or --species-index N.".to_owned(),
                );
            };
            println!("Swap target: {target}.");
        }
        "delete" => {
            for key in &keys {
                forest.tree_actions.push(crate::tree::forest::TreeAction {
                    tree: *key,
                    kind: crate::tree::forest::TreeActionKind::Delete,
                });
            }
            forest.selected_trees.retain(|key| !keys.contains(key));
        }
        "age" => {
            let age = if parsed.option("clear-age").is_some() {
                None
            } else if let Some(value) = parsed.option("age") {
                Some(crate::tree::growth::clamp_age(
                    parse_f32(value, "age")?,
                    forest.lifespan,
                ))
            } else {
                return Err("forest age needs --age YEARS or --clear-age.".to_owned());
            };
            for key in &keys {
                forest.tree_actions.push(crate::tree::forest::TreeAction {
                    tree: *key,
                    kind: crate::tree::forest::TreeActionKind::Age { age },
                });
            }
        }
        "select" => {
            forest.selected_trees = keys.clone();
            forest.selected_trees.sort_unstable();
            forest.selected_trees.dedup();
        }
        other => {
            return Err(format!(
                "Unknown forest action '{other}'. Use regrow, swap, delete, age or select."
            ));
        }
    }
    forest = forest.clamped();
    let out = parsed.option("out").unwrap_or(file);
    if let Some(parent) = Path::new(out)
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot make {}: {error}", parent.display()))?;
    }
    if let Some(mut scene) = scene_input {
        scene.forest = forest.clone();
        std::fs::write(out, scene.to_json()?)
            .map_err(|error| format!("Cannot write {out}: {error}"))?;
    } else {
        let text = serde_json::to_string_pretty(&forest)
            .map_err(|error| format!("Cannot write forest: {error}"))?;
        std::fs::write(out, format!("{text}\n"))
            .map_err(|error| format!("Cannot write {out}: {error}"))?;
    }
    let _ = before_actions;
    let after = crate::tree::forest::instances(&forest).len();
    println!(
        "{}: {total} -> {after} trees, {} action(s) saved to {out}.",
        action,
        forest.tree_actions.len()
    );
    Ok(())
}

fn cmd_variation(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(&args[1..])?;
    let Some(action) = parsed.positionals.first().map(String::as_str) else {
        return Err(
            "variation needs an action: `grove variation list` or `grove variation save out.variation.json`."
                .to_owned(),
        );
    };
    match action {
        "list" => {
            parsed.reject_unknown(&["dir"])?;
            let dir = parsed
                .option("dir")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(crate::tree::variation_preset::VARIATION_DIR));
            let mut list = crate::tree::variation_preset::saved_presets(&dir);
            for saved in crate::tree::variation_preset::saved_presets(Path::new(
                crate::tree::variation_preset::EXAMPLE_DIR,
            )) {
                if !list
                    .iter()
                    .any(|entry| entry.preset.name == saved.preset.name)
                {
                    list.push(saved);
                }
            }
            if list.is_empty() {
                println!(
                    "No variation presets. Save one with `grove variation save out.variation.json --name NAME`."
                );
            }
            for saved in &list {
                let v = &saved.preset.variation;
                println!(
                    "{:<18} {}  seed {} · amount {:.2} · height {:.2} · crown {:.2} · leaf colour {:.2} · mutation {:.2}",
                    saved.preset.name,
                    saved.path.display(),
                    v.seed,
                    v.amount,
                    v.trunk_height,
                    v.crown_spread,
                    v.leaf_color,
                    v.mutation
                );
            }
            Ok(())
        }
        "save" => {
            parsed.reject_unknown(&[
                "name",
                "summary",
                "species",
                "scene",
                "preset",
                "species-library",
                "seed",
                "variation-seed",
                "seed-mode",
                "individual",
                "amount",
                "height",
                "radius",
                "crown-spread",
                "branch-angle",
                "branch-count",
                "foliage-size",
                "leaf-color",
                "leaf-colour",
                "lean",
                "twist",
                "mutation",
            ])?;
            let out = match parsed.positionals.get(1) {
                Some(path) => PathBuf::from(path),
                None => return Err(
                    "variation save needs an output file, for example: grove variation save my.variation.json --name \"Wide grove\""
                        .to_owned(),
                ),
            };
            let mut variation = if let Some(path) = parsed.option("species") {
                let species = species::load_any_species_file(Path::new(path))?;
                species.variation
            } else if let Some(path) = parsed.option("scene") {
                scene::load_scene(Path::new(path))?.variation
            } else if let Some(id) = parsed.option("species-library") {
                let entry = crate::tree::library::find(id).ok_or_else(|| {
                    format!("No library species named '{id}'. Use `grove species list --library`.")
                })?;
                entry.species().variation
            } else {
                let mut variation = crate::species::Variation::small();
                variation.seed = 1;
                variation
            };
            if let Some(value) = parsed.option("amount") {
                variation.amount = parse_f32(value, "amount")?;
            }
            let leaf_colour = parsed
                .option("leaf-color")
                .or_else(|| parsed.option("leaf-colour"));
            for (key, value, slot) in [
                (
                    "height",
                    parsed.option("height"),
                    &mut variation.trunk_height,
                ),
                (
                    "radius",
                    parsed.option("radius"),
                    &mut variation.trunk_radius,
                ),
                (
                    "crown-spread",
                    parsed.option("crown-spread"),
                    &mut variation.crown_spread,
                ),
                (
                    "branch-angle",
                    parsed.option("branch-angle"),
                    &mut variation.branch_angle,
                ),
                (
                    "branch-count",
                    parsed.option("branch-count"),
                    &mut variation.branch_count,
                ),
                (
                    "foliage-size",
                    parsed.option("foliage-size"),
                    &mut variation.foliage_size,
                ),
                ("leaf-color", leaf_colour, &mut variation.leaf_color),
                ("lean", parsed.option("lean"), &mut variation.lean),
                ("twist", parsed.option("twist"), &mut variation.twist),
                (
                    "mutation",
                    parsed.option("mutation"),
                    &mut variation.mutation,
                ),
            ] {
                if let Some(value) = value {
                    *slot = parse_f32(value, key)?;
                }
            }
            if let Some(seed) = parsed
                .option("variation-seed")
                .or_else(|| parsed.option("seed"))
            {
                variation.seed = parse_u64(seed, "variation-seed")?;
            }
            let name = parsed
                .option("name")
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    out.file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or("Untitled variation")
                        .replace(['_', '-'], " ")
                });
            let mut preset = crate::tree::variation_preset::VariationPreset::new(name, variation);
            if let Some(summary) = parsed.option("summary") {
                preset.summary = summary.trim().to_owned();
            }
            crate::tree::variation_preset::save_preset(&out, &preset)?;
            println!(
                "Saved variation preset “{}” (seed {}, amount {:.2}) to {}.",
                preset.name,
                preset.variation.seed,
                preset.variation.amount,
                out.display()
            );
            Ok(())
        }
        other => Err(format!(
            "Unknown variation action '{other}'. Use list or save."
        )),
    }
}

fn scene_name(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("Untitled species")
        .to_owned()
}

/// True for the root system options: `roots`, `root-{levels,spread,depth,
/// spread-angle,length-ratio,ground-depth,obstacle}` and the three generator
/// groups `root-{tap,lateral,fine}-*`.
fn is_root_option(name: &str) -> bool {
    name == "roots"
        || matches!(
            name,
            "root-levels"
                | "root-spread"
                | "root-depth"
                | "root-spread-angle"
                | "root-length-ratio"
                | "root-ground-depth"
                | "root-obstacle"
        )
        || ["root-tap-", "root-lateral-", "root-fine-"]
            .iter()
            .any(|prefix| {
                name.strip_prefix(prefix).is_some_and(|rest| {
                    matches!(rest, "count" | "angle" | "taper" | "spread" | "depth")
                })
            })
}

/// True for the wind options: the travelling gust settings `gust-strength`,
/// `gust-length`, `gust-speed` and the repeatable per-zone `wind-zone`.
fn is_wind_option(name: &str) -> bool {
    matches!(
        name,
        "gust-strength" | "gust-length" | "gust-speed" | "wind-zone"
    )
}

/// True for the environment options: `environment` and `env-*`.
fn is_environment_option(name: &str) -> bool {
    name == "environment"
        || matches!(
            name,
            "env-terrain"
                | "env-heightmap"
                | "env-height-scale"
                | "env-map-size"
                | "env-wavelength"
                | "env-surface"
                | "env-rock-slope"
                | "env-snow-line"
                | "env-sand-level"
                | "env-slope-limit"
                | "env-snow-shorten"
                | "env-light"
                | "env-light-strength"
                | "env-sun-azimuth"
                | "env-sun-elevation"
                | "env-obstacle-bend"
        )
}

/// True for the ecosystem options: `eco` and `eco-*`.
fn is_ecosystem_option(name: &str) -> bool {
    name == "eco"
        || matches!(
            name,
            "eco-elevation-min"
                | "eco-elevation-max"
                | "eco-slope-limit"
                | "eco-moisture-min"
                | "eco-moisture-max"
                | "eco-moisture-map"
                | "eco-mask"
                | "eco-exclude-circle"
                | "eco-exclude-rect"
                | "eco-spacing"
        )
}

/// True for the competition options: `competition` and `competition-*`.
fn is_competition_option(name: &str) -> bool {
    name == "competition"
        || matches!(
            name,
            "competition-strength"
                | "competition-shading"
                | "competition-die-out"
                | "competition-tolerance"
        )
}

/// True for the soil and water options: `soil` and `soil-*`.
fn is_soil_option(name: &str) -> bool {
    name == "soil"
        || matches!(
            name,
            "soil-seed"
                | "soil-scale"
                | "soil-depth-min"
                | "soil-depth-max"
                | "soil-quality-min"
                | "soil-quality-max"
                | "soil-water-min"
                | "soil-water-max"
                | "soil-depth-map"
                | "soil-quality-map"
                | "soil-water-map"
        )
}

/// True for the snow load options: `snow` and `snow-load`.
fn is_snow_option(name: &str) -> bool {
    matches!(name, "snow" | "snow-load")
}

/// Snow load overrides from the command line or MCP.
#[derive(Clone, Debug, Default)]
pub struct SnowOverrides {
    pub on: Option<bool>,
    pub load: Option<f32>,
}

impl SnowOverrides {
    pub fn is_set(&self) -> bool {
        self.on.is_some() || self.load.is_some()
    }

    pub fn apply(&self, snow: &mut crate::tree::snow::SnowLoad) {
        if let Some(value) = self.on {
            snow.on = value;
        }
        if let Some(value) = self.load {
            snow.load = value.clamp(0.0, 1.0);
        }
        *snow = snow.clamped();
    }
}

/// Soil and water field overrides from the command line or MCP.
#[derive(Clone, Debug, Default)]
pub struct SoilOverrides {
    pub on: Option<bool>,
    pub seed: Option<u64>,
    pub scale: Option<f32>,
    pub depth_min: Option<f32>,
    pub depth_max: Option<f32>,
    pub quality_min: Option<f32>,
    pub quality_max: Option<f32>,
    pub water_min: Option<f32>,
    pub water_max: Option<f32>,
    pub depth_map: Option<String>,
    pub quality_map: Option<String>,
    pub water_map: Option<String>,
}

impl SoilOverrides {
    pub fn is_set(&self) -> bool {
        self.on.is_some()
            || self.seed.is_some()
            || self.scale.is_some()
            || self.depth_min.is_some()
            || self.depth_max.is_some()
            || self.quality_min.is_some()
            || self.quality_max.is_some()
            || self.water_min.is_some()
            || self.water_max.is_some()
            || self.depth_map.is_some()
            || self.quality_map.is_some()
            || self.water_map.is_some()
    }

    pub fn apply(&self, soil: &mut crate::tree::soil::SoilWater) {
        if let Some(value) = self.on {
            soil.on = value;
        }
        if let Some(value) = self.seed {
            soil.seed = value;
        }
        if let Some(value) = self.scale {
            soil.scale = value;
        }
        if let Some(value) = self.depth_min {
            soil.depth_min = value;
        }
        if let Some(value) = self.depth_max {
            soil.depth_max = value;
        }
        if let Some(value) = self.quality_min {
            soil.quality_min = value;
        }
        if let Some(value) = self.quality_max {
            soil.quality_max = value;
        }
        if let Some(value) = self.water_min {
            soil.water_min = value;
        }
        if let Some(value) = self.water_max {
            soil.water_max = value;
        }
        if let Some(value) = &self.depth_map {
            soil.depth_map = value.clone();
        }
        if let Some(value) = &self.quality_map {
            soil.quality_map = value.clone();
        }
        if let Some(value) = &self.water_map {
            soil.water_map = value.clone();
        }
    }
}

/// Read an on/off option value.
fn parse_on_off(value: &str, name: &str) -> Result<bool, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "1" | "yes" => Ok(true),
        "off" | "false" | "0" | "no" => Ok(false),
        _ => Err(format!("Cannot read --{name} '{value}'. Use on or off.")),
    }
}

/// Competition over time overrides from the command line or MCP.
#[derive(Clone, Debug, Default)]
pub struct CompetitionOverrides {
    pub on: Option<bool>,
    pub strength: Option<f32>,
    pub shading: Option<f32>,
    pub die_out: Option<f32>,
    pub tolerance: Option<f32>,
}

impl CompetitionOverrides {
    pub fn is_set(&self) -> bool {
        self.on.is_some()
            || self.strength.is_some()
            || self.shading.is_some()
            || self.die_out.is_some()
            || self.tolerance.is_some()
    }

    pub fn apply(&self, competition: &mut crate::tree::competition::Competition) {
        if let Some(value) = self.on {
            competition.on = value;
        }
        if let Some(value) = self.strength {
            competition.strength = value;
        }
        if let Some(value) = self.shading {
            competition.shading = value;
        }
        if let Some(value) = self.die_out {
            competition.die_out = value;
        }
        if let Some(value) = self.tolerance {
            competition.tolerance = value;
        }
    }
}

/// Environment overrides from the command line or MCP: terrain, surface,
/// light and obstacle bending.
#[derive(Clone, Debug, Default)]
pub struct EnvironmentOverrides {
    pub on: Option<bool>,
    pub terrain: Option<crate::tree::environment::TerrainSource>,
    pub heightmap: Option<String>,
    pub height_scale: Option<f32>,
    pub map_size: Option<f32>,
    pub wavelength: Option<f32>,
    pub surface: Option<crate::tree::environment::SurfaceKind>,
    pub rock_slope: Option<f32>,
    pub snow_line: Option<f32>,
    pub sand_level: Option<f32>,
    pub slope_limit: Option<f32>,
    pub temperature: Option<f32>,
    pub snow_shorten: Option<f32>,
    pub light_on: Option<bool>,
    pub light_strength: Option<f32>,
    pub sun_azimuth: Option<f32>,
    pub sun_elevation: Option<f32>,
    pub obstacle_bend: Option<bool>,
}

impl EnvironmentOverrides {
    pub fn is_set(&self) -> bool {
        self.on.is_some()
            || self.terrain.is_some()
            || self.heightmap.is_some()
            || self.height_scale.is_some()
            || self.map_size.is_some()
            || self.wavelength.is_some()
            || self.surface.is_some()
            || self.rock_slope.is_some()
            || self.snow_line.is_some()
            || self.sand_level.is_some()
            || self.slope_limit.is_some()
            || self.temperature.is_some()
            || self.snow_shorten.is_some()
            || self.light_on.is_some()
            || self.light_strength.is_some()
            || self.sun_azimuth.is_some()
            || self.sun_elevation.is_some()
            || self.obstacle_bend.is_some()
    }

    pub fn apply(&self, env: &mut crate::tree::environment::Environment) {
        if let Some(value) = self.on {
            env.on = value;
        }
        if let Some(value) = self.terrain {
            env.terrain = value;
        }
        if let Some(value) = &self.heightmap {
            env.heightmap = value.clone();
        }
        if let Some(value) = self.height_scale {
            env.height_scale = value;
        }
        if let Some(value) = self.map_size {
            env.map_size = value;
        }
        if let Some(value) = self.wavelength {
            env.wavelength = value;
        }
        if let Some(value) = self.surface {
            env.surface = value;
        }
        if let Some(value) = self.rock_slope {
            env.rock_slope = value;
        }
        if let Some(value) = self.snow_line {
            env.snow_line = value;
        }
        if let Some(value) = self.sand_level {
            env.sand_level = value;
        }
        if let Some(value) = self.slope_limit {
            env.slope_limit = value;
        }
        if let Some(value) = self.temperature {
            env.temperature = value;
        }
        if let Some(value) = self.snow_shorten {
            env.snow_shorten = value;
        }
        if let Some(value) = self.light_on {
            env.light_on = value;
        }
        if let Some(value) = self.light_strength {
            env.light_strength = value;
        }
        if let Some(value) = self.sun_azimuth {
            env.sun_azimuth = value;
        }
        if let Some(value) = self.sun_elevation {
            env.sun_elevation = value;
        }
        if let Some(value) = self.obstacle_bend {
            env.obstacle_bend = value;
        }
    }
}

/// Ecosystem overrides from the command line or MCP: elevation band, slope
/// limit, moisture band and map, distribution mask, exclusions, competition.
#[derive(Clone, Debug, Default)]
pub struct EcosystemOverrides {
    pub on: Option<bool>,
    pub elevation_min: Option<f32>,
    pub elevation_max: Option<f32>,
    pub slope_limit: Option<f32>,
    pub moisture_min: Option<f32>,
    pub moisture_max: Option<f32>,
    pub moisture_map: Option<String>,
    pub mask: Option<String>,
    pub exclusions: Vec<crate::tree::ecosystem::Exclusion>,
    pub spacing: Option<f32>,
}

impl EcosystemOverrides {
    pub fn is_set(&self) -> bool {
        self.on.is_some()
            || self.elevation_min.is_some()
            || self.elevation_max.is_some()
            || self.slope_limit.is_some()
            || self.moisture_min.is_some()
            || self.moisture_max.is_some()
            || self.moisture_map.is_some()
            || self.mask.is_some()
            || !self.exclusions.is_empty()
            || self.spacing.is_some()
    }

    pub fn apply(&self, eco: &mut crate::tree::ecosystem::Ecosystem) {
        if let Some(value) = self.on {
            eco.on = value;
        }
        if let Some(value) = self.elevation_min {
            eco.elevation_min = value;
        }
        if let Some(value) = self.elevation_max {
            eco.elevation_max = value;
        }
        if let Some(value) = self.slope_limit {
            eco.slope_limit = value;
        }
        if let Some(value) = self.moisture_min {
            eco.moisture_min = value;
        }
        if let Some(value) = self.moisture_max {
            eco.moisture_max = value;
        }
        if let Some(value) = &self.moisture_map {
            eco.moisture_map = value.clone();
        }
        if let Some(value) = &self.mask {
            eco.mask = value.clone();
        }
        if !self.exclusions.is_empty() {
            eco.exclusions = self.exclusions.clone();
        }
        if let Some(value) = self.spacing {
            eco.spacing = value;
        }
    }
}

/// Read a wind zone name: trunk, leaves or branch1 to branch4.
pub fn parse_zone_name(name: &str) -> Result<(crate::tree::zones::ZoneKind, u32), String> {
    let lower = name.trim().to_ascii_lowercase();
    match lower.as_str() {
        "trunk" => Ok((crate::tree::zones::ZoneKind::Trunk, 0)),
        "leaves" | "leaf" => Ok((crate::tree::zones::ZoneKind::Leaves, 0)),
        other => {
            let rest = other
                .strip_prefix("branches")
                .or_else(|| other.strip_prefix("branch"));
            if let Some(rest) = rest {
                if let Ok(level) = rest.trim().parse::<u32>() {
                    if (1..=4).contains(&level) {
                        return Ok((crate::tree::zones::ZoneKind::Branches, level));
                    }
                }
            }
            Err(format!(
                "Unknown wind zone '{name}'. Use trunk, leaves or branch1 to branch4."
            ))
        }
    }
}

/// Wind overrides from the command line or MCP: the travelling gust settings
/// and the per-zone wind response of the trunk, branch and leaves zones.
#[derive(Clone, Debug, Default)]
pub struct WindOverrides {
    pub gust_strength: Option<f32>,
    pub gust_length: Option<f32>,
    pub gust_speed: Option<f32>,
    /// Per-zone overrides: (zone name, sway, flutter, phase in degrees).
    pub zones: Vec<(String, Option<f32>, Option<f32>, Option<f32>)>,
}

impl WindOverrides {
    pub fn is_set(&self) -> bool {
        self.gust_strength.is_some()
            || self.gust_length.is_some()
            || self.gust_speed.is_some()
            || !self.zones.is_empty()
    }

    /// Write the gust settings into `wind`.
    pub fn apply(&self, wind: &mut Wind) {
        if let Some(value) = self.gust_strength {
            wind.gust_strength = value;
        }
        if let Some(value) = self.gust_length {
            wind.gust_length = value;
        }
        if let Some(value) = self.gust_speed {
            wind.gust_speed = value;
        }
    }

    /// Write the per-zone responses into the zones of `params`.
    pub fn apply_zones(&self, params: &mut crate::model::TreeParams) -> Result<(), String> {
        for (name, sway, flutter, phase) in &self.zones {
            let (kind, level) = parse_zone_name(name)?;
            if !params.set_zone_wind(kind, level, *sway, *flutter, *phase) {
                return Err(format!("No zone named {name} exists in this tree."));
            }
        }
        Ok(())
    }
}

/// Optional overrides for one root generator from the command line or MCP.
#[derive(Clone, Debug, Default)]
pub struct RootGenOverrides {
    pub count: Option<u32>,
    pub angle: Option<f32>,
    pub taper: Option<f32>,
    pub spread: Option<f32>,
    pub depth: Option<f32>,
}

impl RootGenOverrides {
    pub fn apply(&self, spec: &mut RootGen) {
        if let Some(count) = self.count {
            spec.count = count;
        }
        if let Some(angle) = self.angle {
            spec.angle = angle;
        }
        if let Some(taper) = self.taper {
            spec.taper = taper;
        }
        if let Some(spread) = self.spread {
            spec.spread = spread;
        }
        if let Some(depth) = self.depth {
            spec.depth = depth;
        }
    }

    pub fn is_set(&self) -> bool {
        self.count.is_some()
            || self.angle.is_some()
            || self.taper.is_some()
            || self.spread.is_some()
            || self.depth.is_some()
    }
}

/// Root system overrides from the command line or MCP.
#[derive(Clone, Debug, Default)]
pub struct RootOverrides {
    pub on: Option<bool>,
    /// Branching levels beyond the tap and lateral roots.
    pub levels: Option<u32>,
    /// Reach of the root system around the trunk, in metres.
    pub spread: Option<f32>,
    /// Depth of the root system, in metres.
    pub depth: Option<f32>,
    /// Spread angle of the root tips, in degrees.
    pub spread_angle: Option<f32>,
    /// Child root length as a fraction of its parent.
    pub length_ratio: Option<f32>,
    /// Ground plane depth, in metres.
    pub ground_depth: Option<f32>,
    /// Ground obstacles the roots bend around.
    pub obstacles: Vec<crate::model::RootObstacle>,
    pub tap: RootGenOverrides,
    pub lateral: RootGenOverrides,
    pub fine: RootGenOverrides,
}

impl RootOverrides {
    pub fn is_set(&self) -> bool {
        self.on.is_some()
            || self.levels.is_some()
            || self.spread.is_some()
            || self.depth.is_some()
            || self.spread_angle.is_some()
            || self.length_ratio.is_some()
            || self.ground_depth.is_some()
            || !self.obstacles.is_empty()
            || self.tap.is_set()
            || self.lateral.is_set()
            || self.fine.is_set()
    }

    pub fn apply(&self, roots: &mut Roots) {
        if let Some(on) = self.on {
            roots.on = on;
        }
        if let Some(levels) = self.levels {
            roots.levels = levels;
        }
        if let Some(spread) = self.spread {
            roots.spread = spread;
        }
        if let Some(depth) = self.depth {
            roots.depth = depth;
        }
        if let Some(angle) = self.spread_angle {
            roots.spread_angle = angle;
        }
        if let Some(ratio) = self.length_ratio {
            roots.length_ratio = ratio;
        }
        if let Some(ground_depth) = self.ground_depth {
            roots.ground_depth = ground_depth;
        }
        if !self.obstacles.is_empty() {
            roots.obstacles = self.obstacles.clone();
        }
        self.tap.apply(&mut roots.tap);
        self.lateral.apply(&mut roots.lateral);
        self.fine.apply(&mut roots.fine);
    }
}

/// Options that pick a variation seed, an individual or a forest when a scene
/// is built from a species file or loaded from disk.
#[derive(Clone, Debug, Default)]
pub struct SceneOptions {
    /// Overrides the base seed of the plant.
    pub seed: Option<u64>,
    /// Builds the plant from the built-in species library.
    pub species_library: Option<String>,
    /// Applies a named variation preset from grove_variations or examples.
    pub variation_preset: Option<String>,
    /// Applies a variation preset from a file.
    pub variation_file: Option<String>,
    /// Overrides the variation amount (scales every range).
    pub variation_amount: Option<f32>,
    /// Overrides the crown spread range.
    pub crown_spread: Option<f32>,
    /// Overrides the leaf colour range.
    pub leaf_color: Option<f32>,
    /// Overrides the mutation amount.
    pub mutation: Option<f32>,
    /// Overrides the whole-plant variation seed.
    pub variation_seed: Option<u64>,
    /// The individual plant index. In Forest mode it is the forest offset.
    pub individual: Option<u64>,
    /// Overrides the seed mode: fixed keeps one seed, random gives each plant
    /// its own seed.
    pub seed_mode: Option<SeedMode>,
    /// True turns the scene into a forest; false keeps it single.
    pub forest: Option<bool>,
    /// Overrides the forest scatter seed.
    pub forest_seed: Option<u64>,
    /// Overrides the number of trees in the forest.
    pub forest_count: Option<u32>,
    /// Mixed-forest species entries, in order.
    pub forest_species: Vec<ForestSpecies>,
    /// A JSON file with forest settings, or a scene file with a forest block.
    pub forest_file: Option<String>,
    /// Turns on Density placement and sets trees per 100 square meters.
    pub forest_density: Option<f32>,
    /// Minimum distance between tree trunks, in meters.
    pub forest_spacing: Option<f32>,
    /// Cluster strength from 0 to 1.
    pub forest_cluster: Option<f32>,
    /// Cluster patch size in meters.
    pub forest_cluster_size: Option<f32>,
    /// Tilt away from vertical in degrees.
    pub forest_tilt: Option<f32>,
    /// LOD crossfade band as a fraction of the switch distance, 0 to 0.12.
    pub lod_fade: Option<f32>,
    /// Width of the forest area in meters.
    pub forest_width: Option<f32>,
    /// Depth of the forest area in meters.
    pub forest_depth: Option<f32>,
    /// A reusable preset file used as the base scene for new, export or render.
    pub preset_file: Option<String>,
    /// Season override: spring, summer, autumn or winter.
    pub season: Option<crate::tree::season::Season>,
    /// Season blend amount, 0 to 1.
    pub season_amount: Option<f32>,
    /// GPU season blend for previews, 0 (previous season) to 1 (settled).
    pub season_blend: Option<f32>,
    /// Seconds a season change takes to animate in the viewport.
    pub season_blend_seconds: Option<f32>,
    /// Growth stage override: seedling, sapling, young, mature or old.
    pub stage: Option<crate::tree::growth::GrowthStage>,
    /// Growth stage blend, 0 for the chosen stage to 1 for the next one.
    pub stage_blend: Option<f32>,
    /// Forest stage spread, 0 to 1.
    pub stage_spread: Option<f32>,
    /// Forest age spread range in years: `[min, max]`. Each tree gets an age
    /// from the forest seed inside the range.
    pub age_spread: Option<[f32; 2]>,
    /// Age override in years. Drives the stage and blend along the age curve.
    pub age: Option<f32>,
    /// Lifespan override in years: the age at which the plant reaches Old.
    pub max_age: Option<f32>,
    /// Growth rate override: 1 is the standard age curve.
    pub growth_rate: Option<f32>,
    /// Ground layer on or off.
    pub ground: Option<bool>,
    /// Ground layer seed.
    pub ground_seed: Option<u64>,
    /// Ground cover density, 0 to 1.
    pub ground_density: Option<f32>,
    /// Ground height multiplier, 0.2 to 2.5.
    pub ground_height: Option<f32>,
    /// Ground colour variation, 0 to 1.
    pub ground_color: Option<f32>,
    /// Ground patches, 0 to 1.
    pub ground_patches: Option<f32>,
    /// Ground clearings, 0 to 1.
    pub ground_clearings: Option<f32>,
    /// Leaf translucency, 0 to 1.
    pub leaf_translucency: Option<f32>,
    /// Leaf subsurface look, 0 to 1.
    pub subsurface: Option<f32>,
    /// Bark bump strength, 0 to 1.
    pub bark_bump: Option<f32>,
    /// Bark wetness, 0 to 1.
    pub bark_wetness: Option<f32>,
    /// Per-plant material variation, 0 to 1.
    pub material_variation: Option<f32>,
    /// Seed of the per-plant material variation.
    pub material_seed: Option<u64>,
    /// Lighting and look. When set, the scene carries it.
    pub look: Option<crate::tree::look::Look>,
    /// Ground material colour of the single-tree props (sRGB).
    pub ground_material_colour: Option<[f32; 3]>,
    /// Grass density multiplier of the single-tree ground props, 0 to 1.
    pub grass_density: Option<f32>,
    /// Rock scatter multiplier of the single-tree ground props, 0 to 1.
    pub rock_scatter: Option<f32>,
    /// A shader graph JSON file loaded for the target material.
    pub shader_graph: Option<String>,
    /// The material the shader flags change: bark, leaf or snow.
    pub shader_target: Option<crate::tree::shader::ShaderTarget>,
    /// Load a built-in shader preset: bark, leaf or snow.
    pub shader_preset: Option<crate::tree::shader::ShaderTarget>,
    /// Base colour of the shader graph, sRGB from 0 to 1.
    pub shader_colour: Option<[f32; 3]>,
    /// Output roughness of the shader graph, 0 to 1.
    pub shader_roughness: Option<f32>,
    /// Noise blend amount of the shader graph, 0 to 1.
    pub shader_noise: Option<f32>,
    /// Bake per-vertex ambient occlusion into generated geometry.
    pub bake_ao: Option<bool>,
    /// Bake bark and leaf tangent-space normal maps.
    pub bake_normal_map: Option<bool>,
    /// Side of each baked normal map, in pixels.
    pub bake_resolution: Option<u32>,
    /// Strength of both bakes, 0 to 1.
    pub bake_strength: Option<f32>,
    /// Per-LOD material overrides set by the CLI or MCP flags.
    pub lod_materials: Vec<(usize, crate::tree::lod_materials::LodMaterial)>,
    /// Procedural root system overrides.
    pub roots: RootOverrides,
    /// Wind gusts and per-zone wind response overrides.
    pub wind: WindOverrides,
    /// Environment-aware growth overrides (terrain, light, obstacles).
    pub environment: EnvironmentOverrides,
    /// Ecosystem distribution overrides (elevation, slope, moisture, mask,
    /// exclusions, competition).
    pub ecosystem: EcosystemOverrides,
    /// Competition over time overrides.
    pub competition: CompetitionOverrides,
    /// Soil and water field overrides (depth, quality, water table, maps).
    pub soil: SoilOverrides,
    /// Snow load overrides (switch and load amount).
    pub snow: SnowOverrides,
    /// Capture one forest tree by its tree index and turn it into a single
    /// plant scene, as `--individual-capture <tree index>`.
    pub individual_capture: Option<usize>,
}

impl SceneOptions {
    /// Read the variation options from parsed command line arguments.
    fn from_parsed(parsed: &Parsed) -> Result<Self, String> {
        let mut options = Self::default();
        if let Some(value) = parsed.option("seed") {
            options.seed = Some(parse_u64(value, "seed")?);
        }
        if let Some(value) = parsed.option("variation-seed") {
            options.variation_seed = Some(parse_u64(value, "variation-seed")?);
        }
        if let Some(value) = parsed.option("individual-capture") {
            let index: usize = value.trim().parse().map_err(|_| {
                format!("Cannot read --individual-capture '{value}' as a tree index.")
            })?;
            options.individual_capture = Some(index);
        }
        options.species_library = parsed.option("species-library").map(str::to_owned);
        options.variation_preset = parsed.option("variation-preset").map(str::to_owned);
        options.variation_file = parsed.option("variation-file").map(str::to_owned);
        for (key, slot) in [
            ("variation-amount", &mut options.variation_amount),
            ("crown-spread", &mut options.crown_spread),
            ("leaf-color", &mut options.leaf_color),
            ("mutation", &mut options.mutation),
        ] {
            let value = if key == "leaf-color" {
                parsed
                    .option("leaf-color")
                    .or_else(|| parsed.option("leaf-colour"))
            } else {
                parsed.option(key)
            };
            if let Some(value) = value {
                *slot = Some(parse_f32(value, key)?);
            }
        }
        if let Some(value) = parsed.option("individual") {
            options.individual = Some(parse_u64(value, "individual")?);
        }
        if let Some(value) = parsed.option("seed-mode") {
            options.seed_mode = Some(SeedMode::from_id(value).ok_or_else(|| {
                format!("Cannot read --seed-mode '{value}'. Use fixed or random.")
            })?);
        }
        if let Some(value) = parsed.option("forest") {
            options.forest = Some(match value.trim().to_ascii_lowercase().as_str() {
                "on" | "true" | "1" | "yes" => true,
                "off" | "false" | "0" | "no" => false,
                other => {
                    return Err(format!("Cannot read --forest '{other}'. Use on or off."));
                }
            });
        }
        if let Some(value) = parsed.option("forest-seed") {
            options.forest_seed = Some(parse_u64(value, "forest-seed")?);
        }
        if let Some(value) = parsed.option("forest-count") {
            let count: u32 = value
                .trim()
                .parse()
                .map_err(|_| format!("Cannot read --forest-count '{value}' as a whole number."))?;
            options.forest_count = Some(count);
        }
        for value in parsed.options_all("forest-species") {
            options.forest_species.push(parse_forest_species(value)?);
        }
        options.forest_file = parsed.option("forest-file").map(str::to_owned);
        options.forest_density = parsed
            .option("forest-density")
            .map(|value| parse_f32(value, "forest-density"))
            .transpose()?;
        options.forest_spacing = parsed
            .option("forest-spacing")
            .map(|value| parse_f32(value, "forest-spacing"))
            .transpose()?;
        options.forest_cluster = parsed
            .option("forest-cluster")
            .map(|value| parse_f32(value, "forest-cluster"))
            .transpose()?;
        options.forest_cluster_size = parsed
            .option("forest-cluster-size")
            .map(|value| parse_f32(value, "forest-cluster-size"))
            .transpose()?;
        options.forest_tilt = parsed
            .option("forest-tilt")
            .map(|value| parse_f32(value, "forest-tilt"))
            .transpose()?;
        options.lod_fade = parsed
            .option("lod-fade")
            .map(|value| parse_f32(value, "lod-fade"))
            .transpose()?;
        options.forest_width = parsed
            .option("forest-width")
            .map(|value| parse_f32(value, "forest-width"))
            .transpose()?;
        options.forest_depth = parsed
            .option("forest-depth")
            .map(|value| parse_f32(value, "forest-depth"))
            .transpose()?;
        options.preset_file = parsed.option("preset-file").map(str::to_owned);
        if let Some(value) = parsed.option("season") {
            options.season = Some(crate::tree::season::Season::parse(value).ok_or_else(|| {
                format!("Cannot read --season '{value}'. Use spring, summer, autumn or winter.")
            })?);
        }
        if let Some(value) = parsed.option("season-amount") {
            let amount = parse_f32(value, "season-amount")?;
            if !(0.0..=1.0).contains(&amount) {
                return Err(format!(
                    "Cannot read --season-amount '{value}'. Use a number from 0 to 1."
                ));
            }
            options.season_amount = Some(amount);
        }
        if let Some(value) = parsed.option("season-blend") {
            let blend = parse_f32(value, "season-blend")?;
            if !(0.0..=1.0).contains(&blend) {
                return Err(format!(
                    "Cannot read --season-blend '{value}'. Use a number from 0 to 1."
                ));
            }
            options.season_blend = Some(blend);
        }
        if let Some(value) = parsed.option("season-blend-seconds") {
            let seconds = parse_f32(value, "season-blend-seconds")?;
            if !(0.0..=10.0).contains(&seconds) {
                return Err(format!(
                    "Cannot read --season-blend-seconds '{value}'. Use a number from 0 to 10."
                ));
            }
            options.season_blend_seconds = Some(seconds);
        }
        if let Some(value) = parsed.option("stage") {
            options.stage = Some(crate::tree::growth::GrowthStage::parse(value).ok_or_else(|| {
                format!(
                    "Cannot read --stage '{value}'. Use seedling, sapling, young, mature or old."
                )
            })?);
        }
        if let Some(value) = parsed.option("stage-blend") {
            let amount = parse_f32(value, "stage-blend")?;
            if !(0.0..=1.0).contains(&amount) {
                return Err(format!(
                    "Cannot read --stage-blend '{value}'. Use a number from 0 to 1."
                ));
            }
            options.stage_blend = Some(amount);
        }
        if let Some(value) = parsed.option("stage-spread") {
            let amount = parse_f32(value, "stage-spread")?;
            if !(0.0..=1.0).contains(&amount) {
                return Err(format!(
                    "Cannot read --stage-spread '{value}'. Use a number from 0 to 1."
                ));
            }
            options.stage_spread = Some(amount);
        }
        if let Some(value) = parsed.option("age-spread") {
            let (low, high) = value.split_once(',').ok_or_else(|| {
                format!("Cannot read --age-spread '{value}'. Use MIN,MAX years, for example 5,350.")
            })?;
            let low = parse_f32(low.trim(), "age-spread")?;
            let high = parse_f32(high.trim(), "age-spread")?;
            if !low.is_finite()
                || !high.is_finite()
                || low < 0.0
                || high > crate::tree::growth::MAX_LIFESPAN
                || low > high
            {
                return Err(format!(
                    "Cannot read --age-spread '{value}'. Use two ages in years from 0 to 5000 with min <= max."
                ));
            }
            options.age_spread = Some([low, high]);
        }
        if let Some(value) = parsed.option("age") {
            let age = parse_f32(value, "age")?;
            if !age.is_finite() || age < 0.0 || age > crate::tree::growth::MAX_LIFESPAN {
                return Err(format!(
                    "Cannot read --age '{value}'. Use a number of years from 0 to 5000."
                ));
            }
            options.age = Some(age);
        }
        if let Some(value) = parsed.option("max-age") {
            let max_age = parse_f32(value, "max-age")?;
            if !max_age.is_finite()
                || !(crate::tree::growth::MIN_LIFESPAN..=crate::tree::growth::MAX_LIFESPAN)
                    .contains(&max_age)
            {
                return Err(format!(
                    "Cannot read --max-age '{value}'. Use a lifespan in years from 1 to 5000."
                ));
            }
            options.max_age = Some(max_age);
        }
        if let Some(value) = parsed.option("growth-rate") {
            let rate = parse_f32(value, "growth-rate")?;
            if !rate.is_finite()
                || !(crate::tree::growth::MIN_GROWTH_RATE..=crate::tree::growth::MAX_GROWTH_RATE)
                    .contains(&rate)
            {
                return Err(format!(
                    "Cannot read --growth-rate '{value}'. Use a rate from 0.05 to 10."
                ));
            }
            options.growth_rate = Some(rate);
        }
        if let Some(value) = parsed.option("ground") {
            options.ground = Some(match value.trim().to_ascii_lowercase().as_str() {
                "on" | "true" | "1" | "yes" => true,
                "off" | "false" | "0" | "no" => false,
                _ => {
                    return Err(format!("Cannot read --ground '{value}'. Use on or off."));
                }
            });
        }
        if let Some(value) = parsed.option("ground-seed") {
            options.ground_seed = Some(parse_u64(value, "ground-seed")?);
        }
        if let Some(value) = parsed.option("ground-density") {
            options.ground_density = Some(parse_f32(value, "ground-density")?);
        }
        if let Some(value) = parsed.option("ground-height") {
            options.ground_height = Some(parse_f32(value, "ground-height")?);
        }
        if let Some(value) = parsed
            .option("ground-color")
            .or_else(|| parsed.option("ground-colour"))
        {
            options.ground_color = Some(parse_f32(value, "ground-color")?);
        }
        if let Some(value) = parsed.option("ground-patches") {
            options.ground_patches = Some(parse_f32(value, "ground-patches")?);
        }
        if let Some(value) = parsed.option("ground-clearings") {
            options.ground_clearings = Some(parse_f32(value, "ground-clearings")?);
        }
        if let Some(value) = parsed.option("leaf-translucency") {
            options.leaf_translucency = Some(parse_f32(value, "leaf-translucency")?);
        }
        if let Some(value) = parsed.option("subsurface") {
            options.subsurface = Some(parse_f32(value, "subsurface")?);
        }
        if let Some(value) = parsed.option("bark-bump") {
            options.bark_bump = Some(parse_f32(value, "bark-bump")?);
        }
        if let Some(value) = parsed.option("bake-ao") {
            options.bake_ao = Some(parse_switch(value, "bake-ao")?);
        }
        if let Some(value) = parsed.option("bake-normal-map") {
            options.bake_normal_map = Some(parse_switch(value, "bake-normal-map")?);
        }
        if let Some(value) = parsed.option("bake-resolution") {
            options.bake_resolution =
                Some(parse_u64(value, "bake-resolution")?.clamp(64, 1024) as u32);
        }
        if let Some(value) = parsed.option("bake-strength") {
            options.bake_strength = Some(clean01(parse_f32(value, "bake-strength")?));
        }
        for value in parsed
            .options_all("lod-bark-colour")
            .into_iter()
            .chain(parsed.options_all("lod-bark-color"))
        {
            let (level, colour) = parse_lod_colour(value, "lod-bark-colour")?;
            lod_entry(&mut options.lod_materials, level).bark_color = Some(colour);
        }
        for value in parsed
            .options_all("lod-leaf-colour")
            .into_iter()
            .chain(parsed.options_all("lod-leaf-color"))
        {
            let (level, colour) = parse_lod_colour(value, "lod-leaf-colour")?;
            lod_entry(&mut options.lod_materials, level).leaf_color = Some(colour);
        }
        for value in parsed.options_all("lod-billboard-tint") {
            let (level, colour) = parse_lod_colour(value, "lod-billboard-tint")?;
            lod_entry(&mut options.lod_materials, level).billboard_tint = Some(colour);
        }
        for value in parsed.options_all("lod-roughness") {
            let (level, number) = parse_lod_number(value, "lod-roughness")?;
            lod_entry(&mut options.lod_materials, level).roughness = Some(clean01(number));
        }
        for value in parsed.options_all("lod-leaf-cards") {
            let (level, number) = parse_lod_number(value, "lod-leaf-cards")?;
            lod_entry(&mut options.lod_materials, level).leaf_cards =
                Some((number.round() as i64).clamp(1, 4) as u32);
        }
        for value in parsed.options_all("lod-bake-source") {
            let Some((level, source)) = value.split_once(':') else {
                return Err(format!(
                    "Cannot read --lod-bake-source '{value}'. Use LEVEL:own or LEVEL:lod0."
                ));
            };
            let level = level
                .trim()
                .parse::<usize>()
                .map_err(|_| format!("Cannot read LOD level '{level}'. Use 0 to 3."))?;
            if level >= crate::tree::lod_materials::LOD_MATERIAL_COUNT {
                return Err(format!("LOD level {level} is out of range; use 0 to 3."));
            }
            let source = crate::tree::lod_materials::LodBakeSource::parse(source)
                .ok_or_else(|| format!("Cannot read bake source '{source}'. Use own or lod0."))?;
            lod_entry(&mut options.lod_materials, level).bake_source = source;
        }
        if let Some(value) = parsed.option("bark-wetness") {
            options.bark_wetness = Some(parse_f32(value, "bark-wetness")?);
        }
        if let Some(value) = parsed.option("material-variation") {
            options.material_variation = Some(parse_f32(value, "material-variation")?);
        }
        if let Some(value) = parsed.option("material-seed") {
            options.material_seed = Some(parse_u64(value, "material-seed")?);
        }
        // Lighting and look. Time of day and sky presets apply first, then the
        // individual values override them.
        if let Some(value) = parsed.option("time-of-day") {
            let look = options
                .look
                .get_or_insert_with(crate::tree::look::Look::default);
            look.time_of_day = parse_f32(value, "time-of-day")?;
            look.apply_time_of_day();
        }
        if let Some(value) = parsed.option("sky-preset") {
            let preset = crate::tree::look::SkyPreset::parse(value).ok_or_else(|| {
                format!(
                    "Cannot read --sky-preset '{value}'. Use clear, golden_hour, overcast, jungle, studio or night."
                )
            })?;
            let look = options
                .look
                .get_or_insert_with(crate::tree::look::Look::default);
            look.apply_sky_preset(preset);
        }
        let mut look_number = |parsed: &Parsed,
                               key: &str,
                               apply: &mut dyn FnMut(&mut crate::tree::look::Look, f32)|
         -> Result<(), String> {
            if let Some(value) = parsed.option(key) {
                let number = parse_f32(value, key)?;
                let look = options
                    .look
                    .get_or_insert_with(crate::tree::look::Look::default);
                apply(look, number);
            }
            Ok(())
        };
        look_number(&parsed, "sun-elevation", &mut |l, v| l.sun_elevation = v)?;
        look_number(&parsed, "sun-azimuth", &mut |l, v| l.sun_azimuth = v)?;
        look_number(&parsed, "sun-intensity", &mut |l, v| l.sun_intensity = v)?;
        look_number(&parsed, "sun-softness", &mut |l, v| l.sun_softness = v)?;
        look_number(&parsed, "sky-brightness", &mut |l, v| l.sky_brightness = v)?;
        look_number(&parsed, "ambient-intensity", &mut |l, v| {
            l.ambient_intensity = v
        })?;
        look_number(&parsed, "exposure", &mut |l, v| l.exposure = v)?;
        look_number(&parsed, "contrast", &mut |l, v| l.contrast = v)?;
        look_number(&parsed, "gamma", &mut |l, v| l.gamma = v)?;
        look_number(&parsed, "saturation", &mut |l, v| l.saturation = v)?;
        look_number(&parsed, "shadow-strength", &mut |l, v| {
            l.shadow_strength = v
        })?;
        look_number(&parsed, "shadow-softness", &mut |l, v| {
            l.shadow_softness = v
        })?;
        look_number(&parsed, "fog-density", &mut |l, v| l.fog_density = v)?;
        look_number(&parsed, "fog-height", &mut |l, v| l.fog_height = v)?;
        look_number(&parsed, "fog-falloff", &mut |l, v| l.fog_falloff = v)?;
        look_number(&parsed, "fog-distance", &mut |l, v| l.fog_distance = v)?;
        look_number(&parsed, "light-shafts", &mut |l, v| l.light_shafts = v)?;
        look_number(&parsed, "light-shaft-length", &mut |l, v| {
            l.light_shaft_length = v
        })?;
        look_number(&parsed, "light-shaft-width", &mut |l, v| {
            l.light_shaft_width = v
        })?;
        for (key, apply) in [
            ("sun-colour", 0usize),
            ("sky-colour", 1),
            ("horizon-colour", 2),
            ("ambient-colour", 3),
            ("ground-bounce", 4),
            ("fog-colour", 5),
            ("light-shaft-colour", 6),
        ] {
            let value = parsed
                .option(key)
                .or_else(|| parsed.option(&key.replace("colour", "color")));
            if let Some(value) = value {
                let colour = parse_shader_colour(value)?;
                let look = options
                    .look
                    .get_or_insert_with(crate::tree::look::Look::default);
                match apply {
                    0 => look.sun_colour = colour,
                    1 => look.sky_colour = colour,
                    2 => look.horizon_colour = colour,
                    3 => look.ambient_colour = colour,
                    4 => look.ground_bounce = colour,
                    5 => look.fog_colour = colour,
                    _ => look.light_shaft_colour = colour,
                }
            }
        }
        if let Some(value) = parsed.option("backdrop") {
            let backdrop = crate::tree::look::LookBackdrop::parse(value).ok_or_else(|| {
                format!(
                    "Cannot read --backdrop '{value}'. Use sky_gradient, studio_neutral or dark_viewport."
                )
            })?;
            let look = options
                .look
                .get_or_insert_with(crate::tree::look::Look::default);
            look.backdrop = backdrop;
        }
        if let Some(value) = parsed
            .option("ground-material-colour")
            .or_else(|| parsed.option("ground-material-color"))
        {
            options.ground_material_colour = Some(parse_shader_colour(value)?);
        }
        if let Some(value) = parsed.option("grass-density") {
            options.grass_density = Some(parse_f32(value, "grass-density")?);
        }
        if let Some(value) = parsed.option("rock-scatter") {
            options.rock_scatter = Some(parse_f32(value, "rock-scatter")?);
        }
        options.shader_graph = parsed.option("shader-graph").map(str::to_owned);
        if let Some(value) = parsed.option("shader-target") {
            options.shader_target = Some(
                crate::tree::shader::ShaderTarget::parse(value).ok_or_else(|| {
                    format!("Cannot read --shader-target '{value}'. Use bark, leaf or snow.")
                })?,
            );
        }
        if let Some(value) = parsed.option("shader-preset") {
            options.shader_preset = Some(
                crate::tree::shader::ShaderTarget::parse(value).ok_or_else(|| {
                    format!("Cannot read --shader-preset '{value}'. Use bark, leaf or snow.")
                })?,
            );
        }
        if let Some(value) = parsed
            .option("shader-colour")
            .or_else(|| parsed.option("shader-color"))
        {
            options.shader_colour = Some(parse_shader_colour(value)?);
        }
        if let Some(value) = parsed.option("shader-roughness") {
            options.shader_roughness = Some(clean01(parse_f32(value, "shader-roughness")?));
        }
        if let Some(value) = parsed.option("shader-noise") {
            options.shader_noise = Some(clean01(parse_f32(value, "shader-noise")?));
        }
        if let Some(value) = parsed.option("roots") {
            options.roots.on = Some(match value.trim().to_ascii_lowercase().as_str() {
                "on" | "true" | "1" | "yes" => true,
                "off" | "false" | "0" | "no" => false,
                _ => {
                    return Err(format!("Cannot read --roots '{value}'. Use on or off."));
                }
            });
        }
        if let Some(value) = parsed.option("root-levels") {
            options.roots.levels =
                Some(value.trim().parse().map_err(|_| {
                    format!("Cannot read --root-levels '{value}' as a whole number.")
                })?);
        }
        if let Some(value) = parsed.option("root-spread") {
            options.roots.spread = Some(parse_f32(value, "root-spread")?);
        }
        if let Some(value) = parsed.option("root-depth") {
            options.roots.depth = Some(parse_f32(value, "root-depth")?);
        }
        if let Some(value) = parsed.option("root-spread-angle") {
            options.roots.spread_angle = Some(parse_f32(value, "root-spread-angle")?);
        }
        if let Some(value) = parsed.option("root-length-ratio") {
            options.roots.length_ratio = Some(parse_f32(value, "root-length-ratio")?);
        }
        if let Some(value) = parsed.option("root-ground-depth") {
            options.roots.ground_depth = Some(parse_f32(value, "root-ground-depth")?);
        }
        for value in parsed.options_all("root-obstacle") {
            let parts: Vec<&str> = value.split(',').map(str::trim).collect();
            if parts.len() != 4 {
                return Err(format!(
                    "Cannot read --root-obstacle '{value}'. Use x,z,radius,height."
                ));
            }
            options.roots.obstacles.push(crate::model::RootObstacle {
                center: [
                    parse_f32(parts[0], "root-obstacle")?,
                    parse_f32(parts[1], "root-obstacle")?,
                ],
                radius: parse_f32(parts[2], "root-obstacle")?,
                height: parse_f32(parts[3], "root-obstacle")?,
            });
        }
        for (prefix, target) in [
            ("root-tap", &mut options.roots.tap),
            ("root-lateral", &mut options.roots.lateral),
            ("root-fine", &mut options.roots.fine),
        ] {
            let key = format!("{prefix}-count");
            if let Some(value) = parsed.option(&key) {
                target.count =
                    Some(value.trim().parse().map_err(|_| {
                        format!("Cannot read --{key} '{value}' as a whole number.")
                    })?);
            }
            for (field, slot) in [
                ("angle", &mut target.angle),
                ("taper", &mut target.taper),
                ("spread", &mut target.spread),
                ("depth", &mut target.depth),
            ] {
                let key = format!("{prefix}-{field}");
                if let Some(value) = parsed.option(&key) {
                    *slot = Some(parse_f32(value, &key)?);
                }
            }
        }
        if let Some(value) = parsed.option("gust-strength") {
            options.wind.gust_strength = Some(parse_f32(value, "gust-strength")?);
        }
        if let Some(value) = parsed.option("gust-length") {
            options.wind.gust_length = Some(parse_f32(value, "gust-length")?);
        }
        if let Some(value) = parsed.option("gust-speed") {
            options.wind.gust_speed = Some(parse_f32(value, "gust-speed")?);
        }
        for value in parsed.options_all("wind-zone") {
            let parts: Vec<&str> = value.split(':').map(str::trim).collect();
            if parts.len() != 4 {
                return Err(format!(
                    "Cannot read --wind-zone '{value}'. Use zone:sway:flutter:phase, for example branch1:0.6:0.4:25."
                ));
            }
            let field = |text: &str| -> Result<Option<f32>, String> {
                if text == "-" || text.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(parse_f32(text, "wind-zone")?))
                }
            };
            options.wind.zones.push((
                parts[0].to_ascii_lowercase(),
                field(parts[1])?,
                field(parts[2])?,
                field(parts[3])?,
            ));
        }
        if let Some(value) = parsed.option("environment") {
            options.environment.on = Some(parse_on_off(value, "environment")?);
        }
        if let Some(value) = parsed.option("env-terrain") {
            options.environment.terrain = Some(
                crate::tree::environment::TerrainSource::parse(value).ok_or_else(|| {
                    format!("Cannot read --env-terrain '{value}'. Use flat, procedural or image.")
                })?,
            );
        }
        options.environment.heightmap = parsed.option("env-heightmap").map(str::to_owned);
        if let Some(value) = parsed.option("env-surface") {
            options.environment.surface = Some(
                crate::tree::environment::SurfaceKind::parse(value).ok_or_else(|| {
                    format!("Cannot read --env-surface '{value}'. Use soil, rock, sand or snow.")
                })?,
            );
        }
        for (key, slot) in [
            ("env-height-scale", &mut options.environment.height_scale),
            ("env-map-size", &mut options.environment.map_size),
            ("env-wavelength", &mut options.environment.wavelength),
            ("env-rock-slope", &mut options.environment.rock_slope),
            ("env-snow-line", &mut options.environment.snow_line),
            ("env-sand-level", &mut options.environment.sand_level),
            ("env-slope-limit", &mut options.environment.slope_limit),
            ("env-temperature", &mut options.environment.temperature),
            ("env-snow-shorten", &mut options.environment.snow_shorten),
            (
                "env-light-strength",
                &mut options.environment.light_strength,
            ),
            ("env-sun-azimuth", &mut options.environment.sun_azimuth),
            ("env-sun-elevation", &mut options.environment.sun_elevation),
        ] {
            if let Some(value) = parsed.option(key) {
                *slot = Some(parse_f32(value, key)?);
            }
        }
        if let Some(value) = parsed.option("env-light") {
            options.environment.light_on = Some(parse_on_off(value, "env-light")?);
        }
        if let Some(value) = parsed.option("env-obstacle-bend") {
            options.environment.obstacle_bend = Some(parse_on_off(value, "env-obstacle-bend")?);
        }
        if let Some(value) = parsed.option("eco") {
            options.ecosystem.on = Some(parse_on_off(value, "eco")?);
        }
        for (key, slot) in [
            ("eco-elevation-min", &mut options.ecosystem.elevation_min),
            ("eco-elevation-max", &mut options.ecosystem.elevation_max),
            ("eco-slope-limit", &mut options.ecosystem.slope_limit),
            ("eco-moisture-min", &mut options.ecosystem.moisture_min),
            ("eco-moisture-max", &mut options.ecosystem.moisture_max),
            ("eco-spacing", &mut options.ecosystem.spacing),
        ] {
            if let Some(value) = parsed.option(key) {
                *slot = Some(parse_f32(value, key)?);
            }
        }
        options.ecosystem.moisture_map = parsed.option("eco-moisture-map").map(str::to_owned);
        options.ecosystem.mask = parsed.option("eco-mask").map(str::to_owned);
        if let Some(value) = parsed.option("competition") {
            options.competition.on = Some(parse_on_off(value, "competition")?);
        }
        for (key, slot) in [
            ("competition-strength", &mut options.competition.strength),
            ("competition-shading", &mut options.competition.shading),
            ("competition-die-out", &mut options.competition.die_out),
            ("competition-tolerance", &mut options.competition.tolerance),
        ] {
            if let Some(value) = parsed.option(key) {
                *slot = Some(parse_f32(value, key)?);
            }
        }
        if let Some(value) = parsed.option("soil") {
            options.soil.on = Some(parse_on_off(value, "soil")?);
        }
        if let Some(value) = parsed.option("soil-seed") {
            options.soil.seed = Some(parse_u64(value, "soil-seed")?);
        }
        for (key, slot) in [
            ("soil-scale", &mut options.soil.scale),
            ("soil-depth-min", &mut options.soil.depth_min),
            ("soil-depth-max", &mut options.soil.depth_max),
            ("soil-quality-min", &mut options.soil.quality_min),
            ("soil-quality-max", &mut options.soil.quality_max),
            ("soil-water-min", &mut options.soil.water_min),
            ("soil-water-max", &mut options.soil.water_max),
        ] {
            if let Some(value) = parsed.option(key) {
                *slot = Some(parse_f32(value, key)?);
            }
        }
        options.soil.depth_map = parsed.option("soil-depth-map").map(str::to_owned);
        options.soil.quality_map = parsed.option("soil-quality-map").map(str::to_owned);
        options.soil.water_map = parsed.option("soil-water-map").map(str::to_owned);
        if let Some(value) = parsed.option("snow") {
            options.snow.on = Some(parse_on_off(value, "snow")?);
        }
        if let Some(value) = parsed.option("snow-load") {
            let load = parse_f32(value, "snow-load")?;
            if !(0.0..=1.0).contains(&load) {
                return Err(format!(
                    "Cannot read --snow-load '{value}'. Use a number from 0 to 1."
                ));
            }
            options.snow.load = Some(load);
        }
        for value in parsed.options_all("eco-exclude-circle") {
            let parts: Vec<&str> = value.split(',').map(str::trim).collect();
            if parts.len() != 3 {
                return Err(format!(
                    "Cannot read --eco-exclude-circle '{value}'. Use x,z,radius."
                ));
            }
            options
                .ecosystem
                .exclusions
                .push(crate::tree::ecosystem::Exclusion::Circle {
                    center: [
                        parse_f32(parts[0], "eco-exclude-circle")?,
                        parse_f32(parts[1], "eco-exclude-circle")?,
                    ],
                    radius: parse_f32(parts[2], "eco-exclude-circle")?,
                });
        }
        for value in parsed.options_all("eco-exclude-rect") {
            let parts: Vec<&str> = value.split(',').map(str::trim).collect();
            if parts.len() != 4 {
                return Err(format!(
                    "Cannot read --eco-exclude-rect '{value}'. Use x,z,width,depth."
                ));
            }
            options
                .ecosystem
                .exclusions
                .push(crate::tree::ecosystem::Exclusion::Rect {
                    center: [
                        parse_f32(parts[0], "eco-exclude-rect")?,
                        parse_f32(parts[1], "eco-exclude-rect")?,
                    ],
                    size: [
                        parse_f32(parts[2], "eco-exclude-rect")?,
                        parse_f32(parts[3], "eco-exclude-rect")?,
                    ],
                });
        }
        Ok(options)
    }
}

/// Clamp a value into 0..1 and treat NaN as 0.
fn clean01(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The per-LOD entry of a level, created when missing.
fn lod_entry(
    entries: &mut Vec<(usize, crate::tree::lod_materials::LodMaterial)>,
    level: usize,
) -> &mut crate::tree::lod_materials::LodMaterial {
    if let Some(index) = entries.iter().position(|(existing, _)| *existing == level) {
        return &mut entries[index].1;
    }
    entries.push((level, crate::tree::lod_materials::LodMaterial::default()));
    &mut entries.last_mut().expect("just pushed").1
}

/// Read a `LEVEL:COLOUR` per-LOD flag value.
fn parse_lod_colour(value: &str, flag: &str) -> Result<(usize, [f32; 3]), String> {
    let Some((level, colour)) = value.split_once(':') else {
        return Err(format!(
            "Cannot read --{flag} '{value}'. Use LEVEL:COLOUR, for example 1:#805030."
        ));
    };
    let level = level
        .trim()
        .parse::<usize>()
        .map_err(|_| format!("Cannot read LOD level '{level}'. Use 0 to 3."))?;
    if level >= crate::tree::lod_materials::LOD_MATERIAL_COUNT {
        return Err(format!("LOD level {level} is out of range; use 0 to 3."));
    }
    Ok((level, parse_shader_colour(colour.trim())?))
}

/// Read a `LEVEL:NUMBER` per-LOD flag value.
fn parse_lod_number(value: &str, flag: &str) -> Result<(usize, f32), String> {
    let Some((level, number)) = value.split_once(':') else {
        return Err(format!(
            "Cannot read --{flag} '{value}'. Use LEVEL:NUMBER, for example 1:0.4."
        ));
    };
    let level = level
        .trim()
        .parse::<usize>()
        .map_err(|_| format!("Cannot read LOD level '{level}'. Use 0 to 3."))?;
    if level >= crate::tree::lod_materials::LOD_MATERIAL_COUNT {
        return Err(format!("LOD level {level} is out of range; use 0 to 3."));
    }
    let number = parse_f32(number.trim(), flag)?;
    if !number.is_finite() {
        return Err(format!("--{flag} needs a finite number."));
    }
    Ok((level, number))
}

/// Read a CLI switch: on/off, true/false, yes/no or 1/0.
fn parse_switch(value: &str, flag: &str) -> Result<bool, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "1" | "yes" => Ok(true),
        "off" | "false" | "0" | "no" => Ok(false),
        other => Err(format!("Cannot read --{flag} '{other}'. Use on or off.")),
    }
}

/// Read a shader colour as R,G,B from 0 to 1, or as #rrggbb.
pub(crate) fn parse_shader_colour(value: &str) -> Result<[f32; 3], String> {
    let text = value.trim();
    if let Some(hex) = text.strip_prefix('#') {
        if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            let channel = |range: std::ops::Range<usize>| {
                u8::from_str_radix(&hex[range], 16).unwrap_or(0) as f32 / 255.0
            };
            return Ok([channel(0..2), channel(2..4), channel(4..6)]);
        }
        return Err(format!(
            "Cannot read --shader-colour '{value}'. Use R,G,B from 0 to 1, or #rrggbb."
        ));
    }
    let parts: Vec<&str> = text.split(',').map(str::trim).collect();
    if parts.len() == 3 {
        return Ok([
            clean01(parse_f32(parts[0], "shader-colour")?),
            clean01(parse_f32(parts[1], "shader-colour")?),
            clean01(parse_f32(parts[2], "shader-colour")?),
        ]);
    }
    Err(format!(
        "Cannot read --shader-colour '{value}'. Use R,G,B from 0 to 1, or #rrggbb."
    ))
}

/// Read a floating point option, with a clear error.
fn parse_f32(value: &str, name: &str) -> Result<f32, String> {
    value
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|number| number.is_finite())
        .ok_or_else(|| format!("Cannot read --{name} '{value}' as a number."))
}

/// Split `path:share` into a species entry. A path with no numeric suffix
/// gets share 1.0. A path that contains a colon works as long as the part
/// after the last colon is not a number.
fn parse_forest_species(value: &str) -> Result<ForestSpecies, String> {
    let text = value.trim();
    if text.is_empty() {
        return Err("--forest-species needs a species file path.".to_owned());
    }
    let (path, share) = match text.rsplit_once(':') {
        Some((path, share)) if !path.trim().is_empty() => match share.trim().parse::<f32>() {
            Ok(number) if number.is_finite() => (path.trim(), number),
            _ => (text, 1.0),
        },
        _ => (text, 1.0),
    };
    Ok(ForestSpecies::from_file(path, share))
}

/// Load forest settings from a JSON file. It may hold ForestParams directly,
/// or a scene file with a `forest` block.
pub fn load_forest_file(path: &Path) -> Result<ForestParams, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| format!("{}: cannot read forest JSON: {e}", path.display()))?;
    let target = value.get("forest").cloned().unwrap_or(value);
    let forest: ForestParams = serde_json::from_value(target)
        .map_err(|e| format!("{}: cannot read forest settings: {e}", path.display()))?;
    Ok(forest.clamped())
}

/// Apply variation and forest options to a scene in place.
/// Resolve a named variation preset: a file path, a preset in
/// `grove_variations`, or a preset shipped in `examples/variations`.
pub fn find_variation_preset(
    name: &str,
) -> Result<crate::tree::variation_preset::VariationPreset, String> {
    let trimmed = name.trim();
    if trimmed.ends_with(".json") {
        return crate::tree::variation_preset::load_preset(Path::new(trimmed));
    }
    let wanted = trimmed.to_ascii_lowercase();
    let wanted_slug = crate::tree::variation_preset::slug(trimmed);
    for dir in [
        crate::tree::variation_preset::VARIATION_DIR,
        crate::tree::variation_preset::EXAMPLE_DIR,
    ] {
        for saved in crate::tree::variation_preset::saved_presets(Path::new(dir)) {
            let preset = saved.preset;
            let slug = crate::tree::variation_preset::slug(&preset.name);
            if preset.name.eq_ignore_ascii_case(trimmed) || slug == wanted_slug || slug == wanted {
                return Ok(preset);
            }
        }
    }
    Err(format!(
        "No variation preset named '{name}'. Save one with `grove variation save`, or list them with `grove variation list`."
    ))
}

/// Copy a library or saved species into a scene.
pub fn apply_species_to_scene(scene: &mut SceneFile, species: &SpeciesFile) {
    scene.params = species.params();
    scene.materials = species.materials.clone();
    scene.variation = species.variation.clamped();
    scene.seed_mode = species.seed.mode;
    scene.season = species.season;
    scene.season_amount = species.season_amount;
    scene.forest.season = species.season;
    scene.forest.season_amount = species.season_amount;
    scene.stage = species.stage;
    scene.stage_blend = species.stage_blend;
    scene.age = species.age;
    scene.lifespan = species.lifespan;
    scene.growth_rate = species.growth_rate;
    scene.forest.stage = species.stage;
    scene.forest.stage_blend = species.stage_blend;
    scene.forest.age = species.age;
    scene.forest.lifespan = species.lifespan;
    scene.forest.growth_rate = species.growth_rate;
}

/// Build a scene from a built-in species library id and the command options.
pub fn library_scene(id: &str, options: &SceneOptions) -> Result<SceneFile, String> {
    let species = crate::tree::library::build_species(id).ok_or_else(|| {
        format!("No library species named '{id}'. Use `grove species list --library`.")
    })?;
    let params = species.params();
    let mut scene = SceneFile::new(
        params,
        species.materials.clone(),
        Wind::default(),
        LOD_COUNT,
        1.0,
    );
    apply_species_to_scene(&mut scene, &species);
    scene.species_id = Some(id.to_owned());
    scene.species_name = species.name.clone();
    apply_scene_options(&mut scene, options)?;
    Ok(scene)
}

pub fn apply_scene_options(scene: &mut SceneFile, options: &SceneOptions) -> Result<(), String> {
    if let Some(id) = &options.species_library {
        let species = crate::tree::library::build_species(id).ok_or_else(|| {
            format!("No library species named '{id}'. Use `grove species list --library`.")
        })?;
        scene.species_id = Some(id.clone());
        scene.species_name = species.name.clone();
        apply_species_to_scene(scene, &species);
    }
    if let Some(name) = &options.variation_preset {
        let preset = find_variation_preset(name)?;
        scene.variation = preset.variation.clamped();
        scene.variation_preset = Some(preset.name);
    }
    if let Some(path) = &options.variation_file {
        let preset = crate::tree::variation_preset::load_preset(Path::new(path))?;
        scene.variation = preset.variation.clamped();
        scene.variation_preset = Some(preset.name);
    }
    if let Some(amount) = options.variation_amount {
        scene.variation.amount = amount;
    }
    if let Some(spread) = options.crown_spread {
        scene.variation.crown_spread = spread;
    }
    if let Some(colour) = options.leaf_color {
        scene.variation.leaf_color = colour;
    }
    if let Some(mutation) = options.mutation {
        scene.variation.mutation = mutation;
    }
    scene.variation = scene.variation.clamped();
    if let Some(seed) = options.seed {
        scene.params.seed = seed;
    }
    if let Some(seed) = options.variation_seed {
        scene.variation.seed = seed;
    }
    if let Some(index) = options.individual {
        scene.variation_index = index;
    }
    if let Some(mode) = options.seed_mode {
        scene.seed_mode = mode;
    }
    if let Some(forest) = options.forest {
        scene.mode = if forest {
            SceneMode::Forest
        } else {
            SceneMode::SingleTree
        };
    }
    if let Some(seed) = options.forest_seed {
        scene.forest.seed = seed;
    }
    if let Some(count) = options.forest_count {
        scene.forest.count = count;
    }
    if let Some(path) = &options.forest_file {
        let loaded = load_forest_file(Path::new(path))?;
        scene.forest = loaded;
        scene.mode = SceneMode::Forest;
    }
    if !options.forest_species.is_empty() {
        scene.forest.species = options.forest_species.clone();
        scene.mode = SceneMode::Forest;
    }
    if let Some(density) = options.forest_density {
        scene.forest.placement = crate::tree::forest::ScatterMode::Density;
        scene.forest.density = density;
        scene.mode = if options.forest == Some(false) {
            SceneMode::SingleTree
        } else {
            SceneMode::Forest
        };
    }
    if let Some(spacing) = options.forest_spacing {
        scene.forest.spacing = spacing;
        if options.forest != Some(false) {
            scene.mode = SceneMode::Forest;
        }
    }
    if let Some(cluster) = options.forest_cluster {
        scene.forest.cluster_strength = cluster;
        if options.forest != Some(false) {
            scene.mode = SceneMode::Forest;
        }
    }
    if let Some(size) = options.forest_cluster_size {
        scene.forest.cluster_size = size;
        if options.forest != Some(false) {
            scene.mode = SceneMode::Forest;
        }
    }
    if let Some(tilt) = options.forest_tilt {
        scene.forest.tilt_degrees = tilt;
        if options.forest != Some(false) {
            scene.mode = SceneMode::Forest;
        }
    }
    if let Some(fade) = options.lod_fade {
        if !fade.is_finite() || !(0.0..=crate::tree::forest::LOD_FADE_MAX).contains(&fade) {
            return Err(format!(
                "--lod-fade {fade} is out of range. Use 0 to {}.",
                crate::tree::forest::LOD_FADE_MAX
            ));
        }
        scene.forest.lod_fade = fade;
        if options.forest != Some(false) {
            scene.mode = SceneMode::Forest;
        }
    }
    if let Some(width) = options.forest_width {
        scene.forest.width = width;
    }
    if let Some(depth) = options.forest_depth {
        scene.forest.depth = depth;
    }
    if let Some(season) = options.season {
        scene.season = season;
        scene.forest.season = season;
    }
    if let Some(amount) = options.season_amount {
        scene.season_amount = amount.clamp(0.0, 1.0);
        scene.forest.season_amount = amount.clamp(0.0, 1.0);
    }
    if let Some(blend) = options.season_blend {
        scene.season_blend = blend.clamp(0.0, 1.0);
    }
    if let Some(seconds) = options.season_blend_seconds {
        scene.season_blend_seconds = seconds.clamp(0.0, 10.0);
    }
    if let Some(stage) = options.stage {
        scene.stage = stage;
        scene.forest.stage = stage;
    }
    if let Some(blend) = options.stage_blend {
        scene.stage_blend = blend.clamp(0.0, 1.0);
        scene.forest.stage_blend = blend.clamp(0.0, 1.0);
    }
    if let Some(spread) = options.stage_spread {
        scene.stage_spread = spread.clamp(0.0, 1.0);
        scene.forest.stage_spread = spread.clamp(0.0, 1.0);
        if options.forest != Some(false) {
            scene.mode = SceneMode::Forest;
        }
    }
    if let Some([low, high]) = options.age_spread {
        scene.forest.age_spread = Some([low.min(high), low.max(high)]);
        if options.forest != Some(false) {
            scene.mode = SceneMode::Forest;
        }
    }
    // An explicit stage takes the tree off the age curve. The age, when
    // given, drives the stage and blend for both the tree and the forest.
    if options.stage.is_some() || options.stage_blend.is_some() {
        scene.age = None;
        scene.forest.age = None;
    }
    if let Some(max_age) = options.max_age {
        let lifespan = crate::tree::growth::clamp_lifespan(max_age);
        scene.lifespan = lifespan;
        scene.forest.lifespan = lifespan;
    }
    if let Some(rate) = options.growth_rate {
        let rate = crate::tree::growth::clamp_growth_rate(rate);
        scene.growth_rate = rate;
        scene.forest.growth_rate = rate;
    }
    if let Some(age) = options.age {
        scene.age = Some(age);
        scene.forest.age = Some(age);
    }
    if let Some(on) = options.ground {
        scene.forest.ground_layer.on = on;
        if on && options.forest != Some(false) {
            scene.mode = SceneMode::Forest;
        }
    }
    let ground_touched = options.ground_seed.is_some()
        || options.ground_density.is_some()
        || options.ground_height.is_some()
        || options.ground_color.is_some()
        || options.ground_patches.is_some()
        || options.ground_clearings.is_some();
    if let Some(seed) = options.ground_seed {
        scene.forest.ground_layer.seed = seed;
    }
    if let Some(density) = options.ground_density {
        scene.forest.ground_layer.density = density;
    }
    if let Some(height) = options.ground_height {
        scene.forest.ground_layer.height = height;
    }
    if let Some(color) = options.ground_color {
        scene.forest.ground_layer.color_variation = color;
    }
    if let Some(patches) = options.ground_patches {
        scene.forest.ground_layer.patches = patches;
    }
    if let Some(clearings) = options.ground_clearings {
        scene.forest.ground_layer.clearings = clearings;
    }
    if ground_touched && options.forest != Some(false) {
        scene.mode = SceneMode::Forest;
        scene.forest.ground_layer.on = true;
    }
    if let Some(look) = &options.look {
        scene.look = look.clamped();
    }
    if let Some(colour) = options.ground_material_colour {
        scene.ground_props.ground_color = colour.map(|c| c.clamp(0.0, 2.0));
    }
    if let Some(value) = options.grass_density {
        scene.ground_props.grass_density = value.clamp(0.0, 1.0);
    }
    if let Some(value) = options.rock_scatter {
        scene.ground_props.rock_scatter = value.clamp(0.0, 1.0);
    }
    if let Some(value) = options.leaf_translucency {
        scene.materials.leaf_translucency = value.clamp(0.0, 1.0);
    }
    if let Some(value) = options.subsurface {
        scene.materials.subsurface = value.clamp(0.0, 1.0);
    }
    if let Some(value) = options.bark_bump {
        scene.materials.bark_bump = value.clamp(0.0, 1.0);
    }
    if let Some(value) = options.bake_ao {
        scene.materials.bakes.ao = value;
    }
    if let Some(value) = options.bake_normal_map {
        scene.materials.bakes.normal_map = value;
    }
    if let Some(value) = options.bake_resolution {
        scene.materials.bakes.resolution = value.clamp(64, 1024);
    }
    if let Some(value) = options.bake_strength {
        scene.materials.bakes.strength = value.clamp(0.0, 1.0);
    }
    for (level, entry) in &options.lod_materials {
        if *level >= crate::tree::lod_materials::LOD_MATERIAL_COUNT {
            continue;
        }
        let target = scene.materials.lod_material_mut(*level);
        if entry.bark_color.is_some() {
            target.bark_color = entry.bark_color;
        }
        if entry.leaf_color.is_some() {
            target.leaf_color = entry.leaf_color;
        }
        if entry.roughness.is_some() {
            target.roughness = entry.roughness;
        }
        if entry.leaf_cards.is_some() {
            target.leaf_cards = entry.leaf_cards;
        }
        if entry.billboard_tint.is_some() {
            target.billboard_tint = entry.billboard_tint;
        }
        if entry.bake_source != crate::tree::lod_materials::LodBakeSource::Own {
            target.bake_source = entry.bake_source;
        }
    }
    scene.materials.clamp_lod_materials();
    if let Some(value) = options.bark_wetness {
        scene.materials.bark_wetness = value.clamp(0.0, 1.0);
    }
    if let Some(value) = options.material_variation {
        scene.materials.material_variation = value.clamp(0.0, 1.0);
    }
    if let Some(value) = options.material_seed {
        scene.materials.material_seed = value;
    }
    // Node shader graphs: a preset, a graph file, then value tweaks on the
    // target graph. The target defaults to bark for a file or a tweak and to
    // the preset's own material for a preset.
    let shader_target = options
        .shader_target
        .unwrap_or(crate::tree::shader::ShaderTarget::Bark);
    if let Some(preset) = options.shader_preset {
        let target = options.shader_target.unwrap_or(preset);
        scene
            .materials
            .shaders
            .set(target, crate::tree::shader::ShaderGraph::preset(target));
    }
    if let Some(path) = &options.shader_graph {
        let graph = crate::tree::shader::ShaderGraph::load(Path::new(path))?;
        if graph.target != shader_target {
            return Err(format!(
                "Shader graph {path} is for {}, but --shader-target is {}. Set --shader-target {} or leave it off for bark.",
                graph.target.id(),
                shader_target.id(),
                graph.target.id()
            ));
        }
        scene.materials.shaders.set(shader_target, graph);
    }
    if options.shader_colour.is_some()
        || options.shader_roughness.is_some()
        || options.shader_noise.is_some()
    {
        let mut graph = scene
            .materials
            .shaders
            .get(shader_target)
            .cloned()
            .unwrap_or_else(|| {
                crate::tree::shader::ShaderGraph::from_values(shader_target, None, None, None)
            });
        graph.set_values(
            options.shader_colour,
            options.shader_roughness,
            options.shader_noise,
        );
        scene.materials.shaders.set(shader_target, graph);
    }
    if options.environment.is_set() {
        // The environment applies to the plant and to the forest ground.
        let mut env = scene.params.environment.clamped();
        options.environment.apply(&mut env);
        scene.params.environment = env.clamped();
        let mut forest_env = scene.forest.environment.clamped();
        options.environment.apply(&mut forest_env);
        scene.forest.environment = forest_env.clamped();
    }
    if options.ecosystem.is_set() {
        let mut eco = scene.forest.ecosystem.clamped();
        options.ecosystem.apply(&mut eco);
        scene.forest.ecosystem = eco.clamped();
        if options.forest != Some(false) {
            scene.mode = SceneMode::Forest;
        }
    }
    if options.competition.is_set() {
        let mut competition = scene.forest.competition.clamped();
        options.competition.apply(&mut competition);
        scene.forest.competition = competition.clamped();
        if options.forest != Some(false) {
            scene.mode = SceneMode::Forest;
        }
    }
    if options.soil.is_set() {
        let mut soil = scene.forest.soil.clamped();
        options.soil.apply(&mut soil);
        scene.forest.soil = soil.clamped();
        if options.forest != Some(false) {
            scene.mode = SceneMode::Forest;
        }
    }
    if options.snow.is_set() {
        let mut snow = scene.params.snow.clamped();
        options.snow.apply(&mut snow);
        scene.params.snow = snow;
        // Turning the load on without an explicit season selects winter when
        // the current season carries no snow, as the panel does.
        if snow.on
            && options.season.is_none()
            && options.season_amount.is_none()
            && scene.season.look().snow <= 0.0
        {
            scene.season = crate::tree::season::Season::Winter;
            scene.forest.season = crate::tree::season::Season::Winter;
        }
    }
    if options.roots.is_set() {
        let mut roots = scene.params.roots.clamped();
        options.roots.apply(&mut roots);
        scene.params.roots = roots.clamped();
    }
    if options.wind.is_set() {
        let mut wind = scene.wind.clamped();
        options.wind.apply(&mut wind);
        scene.wind = wind.clamped();
    }
    if !options.wind.zones.is_empty() {
        options.wind.apply_zones(&mut scene.params)?;
    }
    scene.params = scene.params.clamped();
    scene.variation = scene.variation.clamped();
    scene.forest = scene.forest.clamped();
    if scene.mode.is_forest() {
        // A forest file can carry its own season and growth stage; keep the
        // scene's top-level values in step with it.
        if options.season.is_none() {
            scene.season = scene.forest.season;
            scene.season_amount = scene.forest.season_amount;
        }
        if options.stage.is_none() {
            scene.stage = scene.forest.stage;
        }
        if options.stage_blend.is_none() {
            scene.stage_blend = scene.forest.stage_blend;
        }
        if options.stage_spread.is_none() {
            scene.stage_spread = scene.forest.stage_spread;
        }
        if options.age.is_none() {
            scene.age = scene.forest.age;
        }
        if options.max_age.is_none() {
            scene.lifespan = scene.forest.lifespan;
            scene.growth_rate = scene.forest.growth_rate;
        }
    }
    scene.season_amount = if scene.season_amount.is_finite() {
        scene.season_amount.clamp(0.0, 1.0)
    } else {
        1.0
    };
    scene.stage_blend = if scene.stage_blend.is_finite() {
        scene.stage_blend.clamp(0.0, 1.0)
    } else {
        0.0
    };
    scene.stage_spread = if scene.stage_spread.is_finite() {
        scene.stage_spread.clamp(0.0, 1.0)
    } else {
        0.0
    };
    scene.lifespan = crate::tree::growth::clamp_lifespan(scene.lifespan);
    scene.growth_rate = crate::tree::growth::clamp_growth_rate(scene.growth_rate);
    scene.age = scene
        .age
        .map(|age| crate::tree::growth::clamp_age(age, scene.lifespan));
    scene.forest.lifespan = crate::tree::growth::clamp_lifespan(scene.forest.lifespan);
    scene.forest.growth_rate = crate::tree::growth::clamp_growth_rate(scene.forest.growth_rate);
    scene.forest.age = scene
        .forest
        .age
        .map(|age| crate::tree::growth::clamp_age(age, scene.forest.lifespan));
    if !scene.mode.is_forest() {
        // One tree: the forest settings follow the scene.
        scene.forest.lifespan = scene.lifespan;
        scene.forest.growth_rate = scene.growth_rate;
        scene.forest.age = scene.age;
    }
    if let Some(age) = scene.age {
        let (stage, blend) =
            crate::tree::growth::age_to_stage(age, scene.lifespan, scene.growth_rate);
        scene.stage = stage;
        scene.stage_blend = blend;
        scene.forest.age = Some(age);
        scene.forest.stage = stage;
        scene.forest.stage_blend = blend;
    } else if let Some(age) = scene.forest.age {
        let (stage, blend) =
            crate::tree::growth::age_to_stage(age, scene.forest.lifespan, scene.forest.growth_rate);
        scene.forest.stage = stage;
        scene.forest.stage_blend = blend;
    }
    if let Some(index) = options.individual_capture {
        if !scene.mode.is_forest() {
            return Err(
                "--individual-capture needs a forest scene: add --forest or --forest-file."
                    .to_owned(),
            );
        }
        let name = format!("Tree {}", index + 1);
        let individual = capture_tree_from_scene(scene, index, &name)?;
        *scene = individual.to_scene();
    }
    Ok(())
}

/// Capture one tree of a forest scene as an individual, with the varied
/// generator values, resolved stage and materials the forest uses.
pub fn capture_tree_from_scene(
    scene: &SceneFile,
    index: usize,
    name: &str,
) -> Result<crate::tree::individual::IndividualFile, String> {
    let forest = scene.forest.clamped();
    let variation = crate::tree::forest::ForestVariation {
        variation: scene.variation.clamped(),
        seed_mode: scene.seed_mode,
        individual_offset: scene.variation_index,
    };
    let camera = crate::tree::forest::ForestCamera::new(
        glam::Vec3::new(0.0, 20.0, forest.width.max(forest.depth).max(10.0) * 1.5),
        45.0,
        &scene.params,
        scene.lod_count,
    );
    let built = crate::tree::forest::ForestScene::build_with_variation_and_materials(
        &scene.params,
        &scene.materials,
        &forest,
        &variation,
        scene.growth,
        &camera,
        &[],
    );
    let total = built.len();
    built.capture_tree(index, name).ok_or_else(|| {
        format!(
            "Tree index {index} is out of range: the forest has {total} trees (0 to {}).",
            total.saturating_sub(1)
        )
    })
}

/// Capture a single-plant scene as an individual.
pub fn individual_from_scene(
    scene: &SceneFile,
    name: &str,
) -> crate::tree::individual::IndividualFile {
    let base = scene.individual_params();
    let (stage, stage_blend) = scene.effective_stage();
    let species_id = scene
        .species_id
        .clone()
        .or_else(|| crate::tree::individual::species_id_for_name(&scene.species_name))
        .or_else(|| {
            crate::tree::individual::species_id_for_name(
                &scene.variation_preset.clone().unwrap_or_default(),
            )
        });
    crate::tree::individual::IndividualFile::capture(
        name,
        species_id,
        scene.species_name.clone(),
        scene.variation.seed,
        scene.age,
        scene.lifespan,
        scene.growth_rate,
        stage,
        stage_blend,
        scene.growth,
        base,
        scene.seasonal_materials(),
    )
}

/// Build a scene from a species file. The same plant the app shows, ready for
/// export or render.
pub fn scene_from_species(path: &Path, seed: Option<u64>) -> Result<SceneFile, String> {
    scene_from_species_with(
        path,
        &SceneOptions {
            seed,
            ..SceneOptions::default()
        },
    )
}

/// Build a scene from a species file with a variation seed, individual index
/// or forest options.
pub fn scene_from_species_with(path: &Path, options: &SceneOptions) -> Result<SceneFile, String> {
    let species = species::load_any_species_file(path)?;
    let params = species.params();
    let mut scene = SceneFile::new(
        params,
        species.materials.clone(),
        Wind::default(),
        LOD_COUNT,
        1.0,
    );
    apply_species_to_scene(&mut scene, &species);
    scene.species_name = species.name.clone();
    scene.species_id = crate::tree::individual::species_id_for_name(&species.name);
    apply_scene_options(&mut scene, options)?;
    Ok(scene)
}

fn species_scene(parsed: &Parsed, command: &str) -> Result<SceneFile, String> {
    let options = SceneOptions::from_parsed(parsed)?;
    let mut scene = if let Some(path) = parsed.option("preset-file") {
        if parsed.positionals.first().is_some()
            || parsed.option("species").is_some()
            || parsed.option("preset").is_some()
        {
            return Err(format!(
                "{command}: use --preset-file alone, not with a scene file, --species or --preset."
            ));
        }
        let preset = crate::reuse::load_setup_file(Path::new(path))?;
        let mut scene = preset.to_scene()?;
        apply_scene_options(&mut scene, &options)?;
        scene
    } else {
        match (parsed.positionals.first(), parsed.option("species")) {
            (Some(_), Some(_)) => {
                return Err(format!(
                    "{command}: use either a scene file or --species, not both."
                ));
            }
            (None, Some(species_path)) => {
                scene_from_species_with(Path::new(species_path), &options)?
            }
            (Some(path), None) => {
                let mut scene = scene::load_scene(Path::new(path))?;
                apply_scene_options(&mut scene, &options)?;
                scene
            }
            (None, None) => {
                if let Some(id) = parsed.option("species-library") {
                    library_scene(id, &options)?
                } else if let Some(preset) = parsed.option("preset") {
                    let mut scene = new_scene(preset, None)?;
                    apply_scene_options(&mut scene, &options)?;
                    scene
                } else {
                    return Err(format!(
                        "{command} needs a scene file, --preset-file or --species <file>, for example: grove {command} --species examples/species/meadow_oak.species.json"
                    ));
                }
            }
        }
    };
    let _ = &mut scene;
    Ok(scene)
}

fn cmd_new(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(&args[1..])?;
    parsed.reject_unknown(&[
        "preset",
        "seed",
        "out",
        "species",
        "variation-seed",
        "species-library",
        "variation-preset",
        "variation-file",
        "variation-amount",
        "crown-spread",
        "leaf-color",
        "leaf-colour",
        "mutation",
        "individual",
        "seed-mode",
        "forest",
        "forest-seed",
        "forest-count",
        "forest-species",
        "forest-file",
        "forest-density",
        "forest-spacing",
        "forest-cluster",
        "forest-cluster-size",
        "forest-tilt",
        "lod-fade",
        "forest-width",
        "forest-depth",
        "preset-file",
        "season",
        "season-amount",
        "season-blend",
        "season-blend-seconds",
        "stage",
        "stage-blend",
        "stage-spread",
        "age-spread",
        "age",
        "max-age",
        "growth-rate",
        "ground",
        "ground-seed",
        "ground-density",
        "ground-height",
        "ground-color",
        "ground-colour",
        "ground-patches",
        "ground-clearings",
        "leaf-translucency",
        "subsurface",
        "bark-bump",
        "bark-wetness",
        "material-variation",
        "material-seed",
        "time-of-day",
        "sun-elevation",
        "sun-azimuth",
        "sun-intensity",
        "sun-colour",
        "sun-color",
        "sun-softness",
        "sky-preset",
        "sky-colour",
        "sky-color",
        "horizon-colour",
        "horizon-color",
        "sky-brightness",
        "backdrop",
        "ambient-intensity",
        "ambient-colour",
        "ambient-color",
        "ground-bounce",
        "exposure",
        "contrast",
        "gamma",
        "saturation",
        "shadow-strength",
        "shadow-softness",
        "fog-density",
        "fog-height",
        "fog-falloff",
        "fog-distance",
        "light-shafts",
        "light-shaft-length",
        "light-shaft-width",
        "light-shaft-colour",
        "fog-colour",
        "fog-color",
        "ground-material-colour",
        "ground-material-color",
        "grass-density",
        "rock-scatter",
        "shader-graph",
        "shader-target",
        "shader-preset",
        "shader-colour",
        "shader-color",
        "shader-roughness",
        "shader-noise",
        "bake-ao",
        "bake-normal-map",
        "bake-resolution",
        "bake-strength",
        "lod-bark-colour",
        "lod-bark-color",
        "lod-leaf-colour",
        "lod-leaf-color",
        "lod-roughness",
        "lod-leaf-cards",
        "lod-billboard-tint",
        "lod-bake-source",
    ])?;
    if !parsed.positionals.is_empty() {
        return Err(
            "new takes options only, for example: grove new --preset oak --seed 42 --out tree.json"
                .to_owned(),
        );
    }
    let options = SceneOptions::from_parsed(&parsed)?;
    let seed = options.seed;
    let out = PathBuf::from(parsed.require("out")?);
    let (label, scene) = if let Some(preset_path) = parsed.option("preset-file") {
        if parsed.option("preset").is_some() || parsed.option("species").is_some() {
            return Err("new: use --preset-file alone, not with --preset or --species.".to_owned());
        }
        let preset = crate::reuse::load_setup_file(Path::new(preset_path))?;
        let mut scene = preset.to_scene()?;
        apply_scene_options(&mut scene, &options)?;
        (preset.name, scene)
    } else if let Some(species_path) = parsed.option("species") {
        if parsed.option("preset").is_some() {
            return Err("new: use either --preset or --species, not both.".to_owned());
        }
        let species = species::load_any_species_file(Path::new(species_path))?;
        let label = species.name.clone();
        (
            label,
            scene_from_species_with(Path::new(species_path), &options)?,
        )
    } else if let Some(id) = parsed.option("species-library") {
        let entry = crate::tree::library::find(id).ok_or_else(|| {
            format!("No library species named '{id}'. Use `grove species list --library`.")
        })?;
        if parsed.option("preset").is_some() {
            return Err("new: use either --preset or --species-library, not both.".to_owned());
        }
        let scene = library_scene(entry.id, &options)?;
        (entry.name.to_owned(), scene)
    } else {
        let preset = parsed.require("preset")?;
        let mut scene = new_scene(preset, seed)?;
        apply_scene_options(&mut scene, &options)?;
        (scene_preset_name(preset), scene)
    };
    save_to(&out, &scene)?;
    println!(
        "Created {} {} (seed {}) and saved {}.",
        label,
        scene.params.form.label().to_lowercase(),
        scene.params.seed,
        out.display()
    );
    Ok(())
}

fn cmd_set(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(&args[1..])?;
    parsed.reject_unknown(&[])?;
    let Some(path) = parsed.positionals.first() else {
        return Err("set needs a scene file and at least one key=value pair.".to_owned());
    };
    let assignments = &parsed.positionals[1..];
    if assignments.is_empty() {
        return Err(
            "set needs at least one key=value pair, for example trunk.height=12.".to_owned(),
        );
    }
    let path = PathBuf::from(path);
    let mut scene = scene::load_scene(&path)?;
    let changed = set_assignments(&mut scene, assignments)?;
    scene::save_scene(&path, &scene)?;
    println!(
        "Set {} in {} and saved.",
        changed.join(", "),
        path.display()
    );
    Ok(())
}

fn cmd_export(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(&args[1..])?;
    parsed.reject_unknown(&[
        "format",
        "out",
        "species",
        "wind-bake",
        "wind-seconds",
        "wind-fps",
        "growth-bake",
        "growth-seconds",
        "growth-years-per-second",
        "atlas",
        "atlas-size",
        "atlas-padding",
        "billboard-views",
        "billboard-atlas",
        "billboard-size",
        "billboard-atlas-size",
        "preset",
        "seed",
        "variation-seed",
        "species-library",
        "variation-preset",
        "variation-file",
        "variation-amount",
        "crown-spread",
        "leaf-color",
        "leaf-colour",
        "mutation",
        "individual",
        "seed-mode",
        "forest",
        "forest-seed",
        "forest-count",
        "forest-species",
        "forest-file",
        "forest-density",
        "forest-spacing",
        "forest-cluster",
        "forest-cluster-size",
        "forest-tilt",
        "lod-fade",
        "forest-width",
        "forest-depth",
        "preset-file",
        "season",
        "season-amount",
        "season-blend",
        "season-blend-seconds",
        "stage",
        "stage-blend",
        "stage-spread",
        "age-spread",
        "age",
        "max-age",
        "growth-rate",
        "ground",
        "ground-seed",
        "ground-density",
        "ground-height",
        "ground-color",
        "ground-colour",
        "ground-patches",
        "ground-clearings",
        "leaf-translucency",
        "subsurface",
        "bark-bump",
        "bark-wetness",
        "material-variation",
        "material-seed",
        "time-of-day",
        "sun-elevation",
        "sun-azimuth",
        "sun-intensity",
        "sun-colour",
        "sun-color",
        "sun-softness",
        "sky-preset",
        "sky-colour",
        "sky-color",
        "horizon-colour",
        "horizon-color",
        "sky-brightness",
        "backdrop",
        "ambient-intensity",
        "ambient-colour",
        "ambient-color",
        "ground-bounce",
        "exposure",
        "contrast",
        "gamma",
        "saturation",
        "shadow-strength",
        "shadow-softness",
        "fog-density",
        "fog-height",
        "fog-falloff",
        "fog-distance",
        "light-shafts",
        "light-shaft-length",
        "light-shaft-width",
        "light-shaft-colour",
        "fog-colour",
        "fog-color",
        "ground-material-colour",
        "ground-material-color",
        "grass-density",
        "rock-scatter",
        "shader-graph",
        "shader-target",
        "shader-preset",
        "shader-colour",
        "shader-color",
        "shader-roughness",
        "shader-noise",
        "bake-ao",
        "bake-normal-map",
        "bake-resolution",
        "bake-strength",
        "lod-bark-colour",
        "lod-bark-color",
        "lod-leaf-colour",
        "lod-leaf-color",
        "lod-roughness",
        "lod-leaf-cards",
        "lod-billboard-tint",
        "lod-bake-source",
    ])?;
    let format = parsed.require("format")?;
    let out = PathBuf::from(parsed.require("out")?);
    let mut bake = crate::export::wind_bake::WindBake::default();
    let mut billboard = crate::billboard::BillboardSettings::default();
    let mut billboard_chosen = false;
    if let Some(value) = parsed.option("billboard-views") {
        let views = value
            .trim()
            .parse::<u32>()
            .map_err(|_| format!("Cannot read --billboard-views '{value}' as a whole number."))?;
        if !crate::billboard::VIEW_COUNTS.contains(&views) {
            return Err(format!("--billboard-views must be 1, 4 or 8, not {views}."));
        }
        billboard.views = views;
        billboard_chosen = true;
    }
    let atlas_option = parsed
        .option("billboard-atlas")
        .or_else(|| parsed.option("billboard-size"))
        .or_else(|| parsed.option("billboard-atlas-size"));
    if let Some(value) = atlas_option {
        let size = value
            .trim()
            .parse::<u32>()
            .map_err(|_| format!("Cannot read --billboard-atlas '{value}' as a whole number."))?;
        if !crate::billboard::ATLAS_SIZES.contains(&size) {
            return Err(format!(
                "--billboard-atlas must be 512, 1024 or 2048, not {size}."
            ));
        }
        billboard.atlas_size = size;
        billboard_chosen = true;
    }
    if let Some(value) = parsed.option("wind-bake") {
        bake.enabled = match value.trim().to_ascii_lowercase().as_str() {
            "on" | "true" | "1" => true,
            "off" | "false" | "0" => false,
            other => {
                return Err(format!("Cannot read --wind-bake '{other}'. Use on or off."));
            }
        };
    }
    if let Some(value) = parsed.option("wind-seconds") {
        bake.seconds = value
            .trim()
            .parse::<f32>()
            .map_err(|_| format!("Cannot read --wind-seconds '{value}' as a number."))?;
    }
    if let Some(value) = parsed.option("wind-fps") {
        bake.fps = value
            .trim()
            .parse::<u32>()
            .map_err(|_| format!("Cannot read --wind-fps '{value}' as a whole number."))?;
    }
    let mut growth = crate::export::growth_bake::GrowthBake::default();
    if let Some(value) = parsed.option("growth-bake") {
        growth.enabled = match value.trim().to_ascii_lowercase().as_str() {
            "on" | "true" | "1" => true,
            "off" | "false" | "0" => false,
            other => {
                return Err(format!(
                    "Cannot read --growth-bake '{other}'. Use on or off."
                ));
            }
        };
    }
    if let Some(value) = parsed.option("growth-seconds") {
        growth.seconds = value
            .trim()
            .parse::<f32>()
            .map_err(|_| format!("Cannot read --growth-seconds '{value}' as a number."))?;
    }
    if let Some(value) = parsed.option("growth-years-per-second") {
        let rate = value
            .trim()
            .parse::<f32>()
            .map_err(|_| format!("Cannot read --growth-years-per-second '{value}' as a number."))?;
        if !rate.is_finite()
            || !(crate::export::growth_bake::MIN_YEARS_PER_SECOND
                ..=crate::export::growth_bake::MAX_YEARS_PER_SECOND)
                .contains(&rate)
        {
            return Err(format!(
                "Cannot read --growth-years-per-second '{value}'. Use a pace from 0.05 to 5000 years per second."
            ));
        }
        growth.years_per_second = Some(rate);
    }
    let scene = species_scene(&parsed, "export")?;
    let atlas = if let Some(value) = parsed.option("atlas") {
        match value.trim().to_ascii_lowercase().as_str() {
            "on" | "true" | "1" | "yes" => Some(atlas_options(&parsed)?),
            "off" | "false" | "0" | "no" => None,
            other => {
                return Err(format!("Cannot read --atlas '{other}'. Use on or off."));
            }
        }
    } else {
        None
    };
    let summary = export_scene_with_bakes(
        &scene,
        format,
        &out,
        &bake,
        &growth,
        billboard,
        billboard_chosen,
        atlas,
    )?;
    println!("{summary}");
    Ok(())
}

/// Read the atlas size and padding options shared by `export --atlas on`
/// and `grove atlas`.
fn atlas_options(parsed: &Parsed) -> Result<crate::export::atlas::AtlasOptions, String> {
    let mut options = crate::export::atlas::AtlasOptions::default();
    if let Some(value) = parsed.option("atlas-size") {
        let size = value
            .trim()
            .parse::<u32>()
            .map_err(|_| format!("Cannot read --atlas-size '{value}' as a whole number."))?;
        if !(128..=8192).contains(&size) {
            return Err(format!("--atlas-size must be 128 to 8192, not {size}."));
        }
        options.max_size = size;
    }
    if let Some(value) = parsed.option("atlas-padding") {
        let padding = value
            .trim()
            .parse::<u32>()
            .map_err(|_| format!("Cannot read --atlas-padding '{value}' as a whole number."))?;
        if padding > 64 {
            return Err(format!("--atlas-padding must be 0 to 64, not {padding}."));
        }
        options.padding = padding;
    }
    Ok(options.clamped())
}

/// Bake the bark and leaf textures of a forest into one atlas per type and
/// write the baked forest, the atlas images and `atlas.json` to a folder.
fn cmd_atlas(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(&args[1..])?;
    parsed.reject_unknown(&[
        "out",
        "format",
        "atlas-size",
        "atlas-padding",
        "species",
        "preset",
        "seed",
        "variation-seed",
        "species-library",
        "variation-preset",
        "variation-file",
        "variation-amount",
        "crown-spread",
        "leaf-color",
        "leaf-colour",
        "mutation",
        "individual",
        "seed-mode",
        "forest",
        "forest-seed",
        "forest-count",
        "forest-species",
        "forest-file",
        "forest-density",
        "forest-spacing",
        "forest-cluster",
        "forest-cluster-size",
        "forest-tilt",
        "lod-fade",
        "forest-width",
        "forest-depth",
        "preset-file",
        "season",
        "season-amount",
        "season-blend",
        "season-blend-seconds",
        "stage",
        "stage-blend",
        "stage-spread",
        "age-spread",
        "age",
        "max-age",
        "growth-rate",
        "ground",
        "ground-seed",
        "ground-density",
        "ground-height",
        "ground-color",
        "ground-colour",
        "ground-patches",
        "ground-clearings",
        "leaf-translucency",
        "subsurface",
        "bark-bump",
        "bark-wetness",
        "material-variation",
        "material-seed",
        "time-of-day",
        "sun-elevation",
        "sun-azimuth",
        "sun-intensity",
        "sun-colour",
        "sun-color",
        "sun-softness",
        "sky-preset",
        "sky-colour",
        "sky-color",
        "horizon-colour",
        "horizon-color",
        "sky-brightness",
        "backdrop",
        "ambient-intensity",
        "ambient-colour",
        "ambient-color",
        "ground-bounce",
        "exposure",
        "contrast",
        "gamma",
        "saturation",
        "shadow-strength",
        "shadow-softness",
        "fog-density",
        "fog-height",
        "fog-falloff",
        "fog-distance",
        "light-shafts",
        "light-shaft-length",
        "light-shaft-width",
        "light-shaft-colour",
        "fog-colour",
        "fog-color",
        "ground-material-colour",
        "ground-material-color",
        "grass-density",
        "rock-scatter",
        "shader-graph",
        "shader-target",
        "shader-preset",
        "shader-colour",
        "shader-color",
        "shader-roughness",
        "shader-noise",
        "bake-ao",
        "bake-normal-map",
        "bake-resolution",
        "bake-strength",
        "lod-bark-colour",
        "lod-bark-color",
        "lod-leaf-colour",
        "lod-leaf-color",
        "lod-roughness",
        "lod-leaf-cards",
        "lod-billboard-tint",
        "lod-bake-source",
    ])?;
    let out = PathBuf::from(parsed.require("out")?);
    let format = parsed.option("format").unwrap_or("glb");
    let format = crate::export::atlas::AtlasFormat::parse(format)?;
    let options = atlas_options(&parsed)?;
    let scene = species_scene(&parsed, "atlas")?;
    let summary = bake_atlas_scene(&scene, &out, format, options)?;
    println!("{summary}");
    Ok(())
}

/// Bake the atlas of a scene and write the baked forest into `out`.
pub fn bake_atlas_scene(
    scene: &SceneFile,
    out: &Path,
    format: crate::export::atlas::AtlasFormat,
    options: crate::export::atlas::AtlasOptions,
) -> Result<String, String> {
    if !scene.mode.is_forest() {
        return Err(
            "Atlas bake needs a forest. Turn on Forest mode with --forest, or save a forest scene, then run atlas again."
                .to_owned(),
        );
    }
    let trees = ForestScene::build_export_at_with_variation_and_materials(
        &scene.params,
        &scene.materials,
        &scene.forest,
        &scene.forest_variation(),
        scene.growth,
        0,
    );
    let mut baked = export::atlas::bake_forest_atlas(&trees.trees, options)?;
    baked.forest = scene.forest.clamped();
    let files = export::atlas::write_baked_forest(out, "forest", &baked, format)?;
    Ok(format!(
        "{} Wrote {} ({:.1} MB) in {}.",
        baked.summary(),
        files.names.join(", "),
        files.bytes as f64 / (1024.0 * 1024.0),
        out.display()
    ))
}

fn cmd_render(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(&args[1..])?;
    parsed.reject_unknown(&[
        "out",
        "size",
        "mode",
        "species",
        "preset",
        "seed",
        "variation-seed",
        "species-library",
        "variation-preset",
        "variation-file",
        "variation-amount",
        "crown-spread",
        "leaf-color",
        "leaf-colour",
        "mutation",
        "individual",
        "seed-mode",
        "forest",
        "forest-seed",
        "forest-count",
        "forest-species",
        "forest-file",
        "forest-density",
        "forest-spacing",
        "forest-cluster",
        "forest-cluster-size",
        "forest-tilt",
        "lod-fade",
        "forest-width",
        "forest-depth",
        "preset-file",
        "season",
        "season-amount",
        "season-blend",
        "season-blend-seconds",
        "stage",
        "stage-blend",
        "stage-spread",
        "age-spread",
        "age",
        "max-age",
        "growth-rate",
        "ground",
        "ground-seed",
        "ground-density",
        "ground-height",
        "ground-color",
        "ground-colour",
        "ground-patches",
        "ground-clearings",
        "leaf-translucency",
        "subsurface",
        "bark-bump",
        "bark-wetness",
        "material-variation",
        "material-seed",
        "time-of-day",
        "sun-elevation",
        "sun-azimuth",
        "sun-intensity",
        "sun-colour",
        "sun-color",
        "sun-softness",
        "sky-preset",
        "sky-colour",
        "sky-color",
        "horizon-colour",
        "horizon-color",
        "sky-brightness",
        "backdrop",
        "ambient-intensity",
        "ambient-colour",
        "ambient-color",
        "ground-bounce",
        "exposure",
        "contrast",
        "gamma",
        "saturation",
        "shadow-strength",
        "shadow-softness",
        "fog-density",
        "fog-height",
        "fog-falloff",
        "fog-distance",
        "light-shafts",
        "light-shaft-length",
        "light-shaft-width",
        "light-shaft-colour",
        "fog-colour",
        "fog-color",
        "ground-material-colour",
        "ground-material-color",
        "grass-density",
        "rock-scatter",
        "shader-graph",
        "shader-target",
        "shader-preset",
        "shader-colour",
        "shader-color",
        "shader-roughness",
        "shader-noise",
        "bake-ao",
        "bake-normal-map",
        "bake-resolution",
        "bake-strength",
        "lod-bark-colour",
        "lod-bark-color",
        "lod-leaf-colour",
        "lod-leaf-color",
        "lod-roughness",
        "lod-leaf-cards",
        "lod-billboard-tint",
        "lod-bake-source",
    ])?;
    let out = PathBuf::from(parsed.require("out")?);
    let size = parsed.option("size").unwrap_or("1280x800");
    let (width, height) = parse_size(size)?;
    let mode = parsed.option("mode").unwrap_or("lit");
    let scene = species_scene(&parsed, "render")?;
    let summary = render_scene(&scene, &out, width, height, mode)?;
    println!("{summary}");
    Ok(())
}

fn cmd_preset(args: &[String]) -> Result<(), String> {
    let sub = args.get(1).map(String::as_str).unwrap_or("list");
    match sub {
        "list" => {
            let parsed = parse_args(&args[2..])?;
            parsed.reject_unknown(&["dir"])?;
            if !parsed.positionals.is_empty() {
                return Err("preset list takes options only, for example: grove preset list --dir grove_presets".to_owned());
            }
            let mut lines = Vec::new();
            for preset in crate::reuse::builtin_setups() {
                lines.push(format!(
                    "built-in\t{}\t{}\t{}",
                    preset.kind.label().to_lowercase(),
                    preset.name,
                    preset.summary()
                ));
            }
            let dir = parsed
                .option("dir")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(crate::reuse::PRESET_DIR));
            for saved in crate::reuse::saved_setups(&dir) {
                lines.push(format!(
                    "saved\t{}\t{}\t{}",
                    saved.preset.kind.label().to_lowercase(),
                    saved.preset.name,
                    saved.path.display()
                ));
            }
            println!("{}", lines.join("\n"));
            Ok(())
        }
        "save" => {
            let parsed = parse_args(&args[2..])?;
            parsed.reject_unknown(&[
                "name",
                "kind",
                "scene",
                "species",
                "preset",
                "preset-file",
                "seed",
                "variation-seed",
                "species-library",
                "variation-preset",
                "variation-file",
                "variation-amount",
                "crown-spread",
                "leaf-color",
                "leaf-colour",
                "mutation",
                "individual",
                "seed-mode",
                "forest",
                "forest-seed",
                "forest-count",
                "forest-species",
                "forest-file",
                "forest-density",
                "forest-spacing",
                "forest-cluster",
                "forest-cluster-size",
                "forest-tilt",
                "lod-fade",
                "forest-width",
                "forest-depth",
            ])?;
            let out = match parsed.positionals.first() {
                Some(path) => PathBuf::from(path),
                None => return Err("preset save needs an output file, for example: grove preset save woodland.preset.json --kind forest --forest-species oak.species.json:60 --forest-species birch.species.json:40".to_owned()),
            };
            if parsed.positionals.len() > 1 {
                return Err("preset save takes one output file.".to_owned());
            }
            let options = SceneOptions::from_parsed(&parsed)?;
            let mut scene = if let Some(path) = parsed.option("preset-file") {
                if parsed.option("scene").is_some()
                    || parsed.option("species").is_some()
                    || parsed.option("preset").is_some()
                {
                    return Err("preset save: use --preset-file alone, not with --scene, --species or --preset.".to_owned());
                }
                let preset = crate::reuse::load_setup_file(Path::new(path))?;
                preset.to_scene()?
            } else if let Some(path) = parsed.option("scene") {
                scene::load_scene(Path::new(path))?
            } else if let Some(species_path) = parsed.option("species") {
                scene_from_species_with(Path::new(species_path), &options)?
            } else if let Some(id) = parsed.option("preset") {
                new_scene(id, options.seed)?
            } else {
                new_scene("oak", options.seed)?
            };
            apply_scene_options(&mut scene, &options)?;
            let kind = match parsed
                .option("kind")
                .map(str::to_ascii_lowercase)
                .as_deref()
            {
                Some("plant") => crate::reuse::PresetKind::Plant,
                Some("forest") => crate::reuse::PresetKind::Forest,
                Some("project") => crate::reuse::PresetKind::Project,
                Some(other) => {
                    return Err(format!(
                        "Cannot read --kind '{other}'. Use plant, forest or project."
                    ));
                }
                None => {
                    if scene.mode.is_forest() {
                        crate::reuse::PresetKind::Forest
                    } else {
                        crate::reuse::PresetKind::Plant
                    }
                }
            };
            if kind == crate::reuse::PresetKind::Forest && !scene.mode.is_forest() {
                scene.mode = SceneMode::Forest;
            }
            let name = parsed.option("name").map(str::to_owned).unwrap_or_else(|| {
                let stem = out
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("preset")
                    .trim_end_matches(".preset.json")
                    .trim_end_matches(".json");
                stem.to_owned()
            });
            let camera = crate::camera::OrbitCamera::default();
            let preset = crate::reuse::preset_from_scene(kind, &name, &scene, &camera);
            crate::reuse::write_setup_file(&out, &preset)?;
            println!(
                "Saved {} preset “{}” to {} ({} species).",
                kind.label().to_lowercase(),
                preset.name,
                out.display(),
                preset.species.len()
            );
            Ok(())
        }
        other => Err(format!(
            "Unknown preset command '{other}'. Use preset save or preset list."
        )),
    }
}

/// `grove batch <manifest>`: build and export every job in a JSON manifest
/// with no window. Progress lines and the summary are printed by `batch::run`.
fn cmd_batch(args: &[String]) -> Result<(), String> {
    let mut manifest: Option<&str> = None;
    for arg in args {
        if arg.starts_with("--") {
            return Err(format!(
                "Unknown option '{arg}' for batch. Use: grove batch <manifest>"
            ));
        }
        if manifest.is_some() {
            return Err("batch takes one manifest file, for example: grove batch examples/batch/manifest.json".to_owned());
        }
        manifest = Some(arg.as_str());
    }
    let Some(path) = manifest else {
        return Err(
            "batch needs a manifest file, for example: grove batch examples/batch/manifest.json"
                .to_owned(),
        );
    };
    let summary = crate::batch::run(Path::new(path))?;
    if summary.failed > 0 {
        return Err(format!(
            "{} of {} batch jobs failed.",
            summary.failed, summary.total
        ));
    }
    Ok(())
}

fn cmd_import_lods(args: &[String]) -> Result<(), String> {
    let parsed = parse_args(&args[1..])?;
    parsed.reject_unknown(&["engine", "out"])?;
    let Some(path) = parsed.positionals.first() else {
        return Err(
            "import-lods needs a lod.json file, for example: grove import-lods lod.json --engine unity --out GroveLodGroup.cs"
                .to_owned(),
        );
    };
    if parsed.positionals.len() > 1 {
        return Err("import-lods takes one lod.json file.".to_owned());
    }
    let engine = parsed.require("engine")?;
    let out = PathBuf::from(parsed.require("out")?);
    let summary = crate::importer::write_script(Path::new(path), engine, &out)?;
    println!("{summary}");
    Ok(())
}

/// Build a new scene from a built-in preset and an optional seed.
pub fn new_scene(preset_id: &str, seed: Option<u64>) -> Result<SceneFile, String> {
    let preset = presets::find_builtin(preset_id.trim()).ok_or_else(|| {
        format!(
            "No preset named '{}'. Use oak, pine, birch, palm, bush, grass, fern or dead.",
            preset_id.trim()
        )
    })?;
    let mut params = preset.params.clone();
    if let Some(seed) = seed {
        params.seed = seed;
    }
    // The preset brings its shape, its colours and its natural surface look
    // (leaf translucency, bark relief and the small plant colour shift).
    let mut materials = Materials::default();
    preset.apply(&mut params, &mut materials);
    let mut scene = SceneFile::new(params, materials, Wind::default(), LOD_COUNT, 1.0);
    // The preset brings its species lifespan and growth rate.
    scene.lifespan = crate::tree::growth::clamp_lifespan(preset.lifespan);
    scene.growth_rate = crate::tree::growth::clamp_growth_rate(preset.growth_rate);
    scene.forest.lifespan = scene.lifespan;
    scene.forest.growth_rate = scene.growth_rate;
    Ok(scene)
}

/// Save a scene, creating the folder that holds it when needed.
pub fn save_to(path: &Path, scene: &SceneFile) -> Result<(), String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
    }
    scene::save_scene(path, scene)
}

fn scene_preset_name(id: &str) -> String {
    presets::find_builtin(id)
        .map(|preset| preset.name.to_owned())
        .unwrap_or_else(|| id.to_owned())
}

/// Apply `key=value` pairs and return the display names that changed.
pub fn set_assignments(
    scene: &mut SceneFile,
    assignments: &[String],
) -> Result<Vec<String>, String> {
    let mut params = scene.params.clone();
    let mut changed = Vec::with_capacity(assignments.len());
    for assignment in assignments {
        let Some((key, value)) = assignment.split_once('=') else {
            return Err(format!(
                "Cannot read '{assignment}'. Use key=value, for example trunk.height=12."
            ));
        };
        changed.push(set_param(&mut params, key, value)?);
    }
    scene.params = params.clamped();
    Ok(changed)
}

/// Change one parameter by name and return `key = value`.
pub fn set_param(params: &mut TreeParams, key: &str, value: &str) -> Result<String, String> {
    let key = key.trim();
    let value = value.trim();
    let field = alias(key);
    let number = |name: &str| -> Result<f32, String> {
        value
            .parse::<f32>()
            .map_err(|_| format!("Cannot set {name}: '{value}' is not a number."))
    };
    let whole = |name: &str| -> Result<u32, String> {
        value
            .parse::<u32>()
            .map_err(|_| format!("Cannot set {name}: '{value}' is not a whole number."))
    };
    let flag = |name: &str| -> Result<bool, String> {
        match value.to_ascii_lowercase().as_str() {
            "true" | "on" | "1" | "yes" => Ok(true),
            "false" | "off" | "0" | "no" => Ok(false),
            _ => Err(format!(
                "Cannot set {name}: '{value}' is not true or false."
            )),
        }
    };
    match field.as_str() {
        "form" | "plant_form" => {
            params.form = match value.to_ascii_lowercase().as_str() {
                "tree" => PlantForm::Tree,
                "grass" => PlantForm::Grass,
                "fern" => PlantForm::Fern,
                "bush" => PlantForm::Bush,
                "palm" => PlantForm::Palm,
                _ => {
                    return Err(format!(
                        "Cannot set {key}: use tree, grass, fern, bush or palm."
                    ));
                }
            };
        }
        "seed" => {
            params.seed = value
                .parse::<u64>()
                .map_err(|_| format!("Cannot set {key}: '{value}' is not a whole number."))?;
        }
        "trunk_height" => params.trunk_height = number(key)?,
        "base_radius" => params.base_radius = number(key)?,
        "taper" => params.taper = number(key)?,
        "curve" => params.curve = number(key)?,
        "lean_degrees" => params.lean_degrees = number(key)?,
        "stems" => params.stems = whole(key)?,
        "branch_count" => params.branch_count = whole(key)?,
        "branch_start" => params.branch_start = number(key)?,
        "split_angle" => params.split_angle = number(key)?,
        "spread" => params.spread = number(key)?,
        "children_per_split" => params.children_per_split = whole(key)?,
        "length_ratio" => params.length_ratio = number(key)?,
        "levels" => params.levels = whole(key)?,
        "crown_taper" => params.crown_taper = number(key)?,
        "branch_droop" => params.branch_droop = number(key)?,
        "gnarl" => params.gnarl = number(key)?,
        "leaf_density" => params.leaf_density = number(key)?,
        "leaf_size" => params.leaf_size = number(key)?,
        "leaf_aspect" => params.leaf_aspect = number(key)?,
        "leaf_cards" => params.leaf_cards = whole(key)?,
        "leaf_fold_degrees" => params.leaf_fold_degrees = number(key)?,
        "leaf_card_width" => params.leaf_card_width = number(key)?,
        "leaf_card_height" => params.leaf_card_height = number(key)?,
        "leaf_back_spacing" => params.leaf_back_spacing = number(key)?,
        "leaf_thickness" => params.leaf_thickness = number(key)?,
        "leaf_stem" => params.leaf_stem = number(key)?,
        "leaf_roll_degrees" => params.leaf_roll_degrees = number(key)?,
        "leaf_pitch_degrees" => params.leaf_pitch_degrees = number(key)?,
        "leaf_scale_variation" => params.leaf_scale_variation = number(key)?,
        "leaf_tint_amount" => params.leaf_tint_amount = number(key)?,
        "leaf_count_per_meter" => params.leaf_count_per_meter = number(key)?,
        "leaf_offset" => params.leaf_offset = number(key)?,
        "leaf_spread" => params.leaf_spread = number(key)?,
        "radial_segments" => params.radial_segments = whole(key)?,
        "segments_per_branch" => params.segments_per_branch = whole(key)?,
        "leaf_mesh" => params.leaf_mesh = flag(key)?,
        "billboard_planes" => params.billboard_planes = whole(key)?,
        "cast_shadow" => params.cast_shadow = flag(key)?,
        "leaf_kind" => {
            params.leaf_kind = match value.to_ascii_lowercase().as_str() {
                "cards" | "card" => LeafKind::Cards,
                "crossed" | "cross" => LeafKind::Crossed,
                "mesh" => LeafKind::Mesh,
                _ => return Err(format!("Cannot set {key}: use cards, crossed or mesh.")),
            };
        }
        "habit_gravity_droop" | "gravity_droop" => params.habit.gravity_droop = number(key)?,
        "habit_wind_sweep" | "wind_sweep" => params.habit.wind_sweep = number(key)?,
        "habit_wind_direction" | "wind_direction" => params.habit.wind_direction = number(key)?,
        "habit_clip" | "clip_form" => {
            params.habit.clip = crate::tree::habit::ClipForm::parse(value).ok_or_else(|| {
                format!("Cannot set {key}: use none, pollard, hedge, ball, cone or cube.")
            })?;
        }
        "habit_clip_height" | "clip_height" => params.habit.clip_height = number(key)?,
        "habit_clip_radius" | "clip_radius" => params.habit.clip_radius = number(key)?,
        "leaf_shape_kind" => {
            params.leaf_shape_kind = match value.to_ascii_lowercase().as_str() {
                "oval" => LeafShapeKind::Oval,
                "heart" => LeafShapeKind::Heart,
                "maple" => LeafShapeKind::Maple,
                "needle" => LeafShapeKind::Needle,
                "fan" => LeafShapeKind::Fan,
                "oak" => LeafShapeKind::Oak,
                "sawtooth" | "toothed" => LeafShapeKind::Sawtooth,
                "lance" | "willow" => LeafShapeKind::Lance,
                "broad" | "banana" => LeafShapeKind::Broad,
                "split" | "monstera" => LeafShapeKind::Split,
                "frond" | "fern" => LeafShapeKind::Frond,
                "palm" | "palmette" => LeafShapeKind::Palm,
                _ => {
                    return Err(format!(
                        "Cannot set {key}: use oval, heart, maple, needle, fan, oak, lance, sawtooth, broad, split, frond or palm."
                    ));
                }
            };
        }
        "leaf_form" => {
            params.leaf_form = match value.to_ascii_lowercase().as_str() {
                "flat" => LeafForm::Flat,
                "folded" => LeafForm::Folded,
                _ => return Err(format!("Cannot set {key}: use flat or folded.")),
            };
        }
        "leaf_placement" => {
            params.leaf_placement = match value.to_ascii_lowercase().as_str() {
                "card" | "cards" => LeafPlacement::Card,
                "mesh" | "meshes" => LeafPlacement::Mesh,
                "mixed" | "mix" => LeafPlacement::Mixed,
                _ => return Err(format!("Cannot set {key}: use card, mesh or mixed.")),
            };
        }
        _ => {
            return Err(format!(
                "Unknown parameter '{key}'. Use names such as seed, trunk.height, spread or leaf.size."
            ));
        }
    }
    // Keep the value inside the slider ranges.
    let clamped = params.clamped();
    let display = if value.is_empty() {
        field.to_owned()
    } else {
        format!("{key}={value}")
    };
    *params = clamped;
    Ok(display)
}

/// Map a friendly name to a parameter field. Unknown names pass through so
/// raw field names work too.
fn alias(key: &str) -> String {
    let lower = key.to_ascii_lowercase();
    let mapped = match lower.as_str() {
        "plant.form" | "form" => "form",
        "trunk.height" => "trunk_height",
        "trunk.radius" | "trunk.base_radius" => "base_radius",
        "trunk.taper" => "taper",
        "trunk.curve" | "trunk.bend" => "curve",
        "trunk.lean" | "trunk.lean_degrees" => "lean_degrees",
        "trunk.stems" => "stems",
        "branch.count" | "branches" => "branch_count",
        "branch.start" => "branch_start",
        "branch.angle" | "branch.split_angle" => "split_angle",
        "crown.spread" => "spread",
        "crown.taper" => "crown_taper",
        "branch.children" => "children_per_split",
        "branch.length" => "length_ratio",
        "branch.levels" | "branch_levels" => "levels",
        "branch.droop" => "branch_droop",
        "branch.gnarl" => "gnarl",
        "leaf.density" => "leaf_density",
        "leaf.size" => "leaf_size",
        "leaf.aspect" => "leaf_aspect",
        "leaf.cards" => "leaf_cards",
        "leaf.fold" | "leaf.fold_degrees" => "leaf_fold_degrees",
        "leaf.kind" => "leaf_kind",
        "leaf.shape" | "leaf_shape" => "leaf_shape_kind",
        "leaf.form" => "leaf_form",
        "leaf.placement" => "leaf_placement",
        "leaf.spread" => "leaf_spread",
        "leaf.count" => "leaf_count_per_meter",
        "leaf.offset" => "leaf_offset",
        "leaf.stem" => "leaf_stem",
        "leaf.thickness" => "leaf_thickness",
        "leaf.scale_variation" => "leaf_scale_variation",
        "leaf.tint" | "leaf.tint_amount" => "leaf_tint_amount",
        "leaf.mesh" => "leaf_mesh",
        "mesh.radial_segments" | "mesh.sides" => "radial_segments",
        "mesh.segments" => "segments_per_branch",
        "lod.billboard_planes" | "billboard.planes" => "billboard_planes",
        "lod.cast_shadow" | "cast_shadow" => "cast_shadow",
        "branch_droop" => "branch_droop",
        "force.droop" | "habit.droop" | "habit.gravity_droop" => "habit_gravity_droop",
        "force.wind" | "habit.wind" | "habit.wind_sweep" | "wind.sweep" => "habit_wind_sweep",
        "habit.wind_direction" | "habit.direction" | "wind.direction" => "habit_wind_direction",
        "habit.clip" | "habit.form" | "clip" => "habit_clip",
        "habit.height" | "habit.clip_height" | "clip.height" => "habit_clip_height",
        "habit.radius" | "habit.clip_radius" | "clip.radius" => "habit_clip_radius",
        _ => return lower,
    };
    mapped.to_owned()
}

/// The parameters of a scene as pretty JSON text.
pub fn params_text(scene: &SceneFile) -> Result<String, String> {
    serde_json::to_string_pretty(&scene.params)
        .map_err(|e| format!("Cannot write the parameters as JSON: {e}"))
}

/// One template for the tree mesh at the scene's growth.
pub fn tree_for(scene: &SceneFile) -> crate::mesh::TreeMesh {
    let params = scene.effective_params();
    let mut tree =
        generator::generate_level_with_materials(&params, 0, scene.growth, &scene.materials);
    generator::bake_tree(&mut tree, &scene.materials);
    tree
}

/// Lines about the Bakes group for an export summary.
fn bake_report_note(
    materials: &crate::model::Materials,
    tree: Option<&crate::mesh::TreeMesh>,
) -> String {
    let settings = materials.bakes.clamped();
    if !settings.any_enabled() {
        return String::new();
    }
    let mut report = crate::tree::bake::BakeReport::default();
    if settings.ao {
        report.ao_vertices = tree
            .map(|tree| {
                tree.bark.positions.len() + tree.roots.positions.len() + tree.leaves.positions.len()
            })
            .unwrap_or(0);
    }
    if settings.normal_map {
        report.normal_map = true;
        report.resolution = settings.resolution;
    }
    let lines = report.lines();
    if lines.is_empty() {
        String::new()
    } else {
        format!("\n{}", lines.join("\n"))
    }
}

/// Export a scene with the same writers the window uses. Returns one plain
/// result line.
/// The node shader export report as lines to add after an export summary.
fn shader_report_note(materials: &crate::model::Materials) -> String {
    let lines = materials.shader_report_lines();
    if lines.is_empty() {
        String::new()
    } else {
        format!("\n{}", lines.join("\n"))
    }
}

pub fn export_scene(scene: &SceneFile, format: &str, out: &Path) -> Result<String, String> {
    export_scene_with(
        scene,
        format,
        out,
        &crate::export::wind_bake::WindBake::default(),
    )
}

/// Export a scene with the optional wind bake for glTF.
pub fn export_scene_with(
    scene: &SceneFile,
    format: &str,
    out: &Path,
    bake: &crate::export::wind_bake::WindBake,
) -> Result<String, String> {
    export_scene_with_billboard(
        scene,
        format,
        out,
        bake,
        crate::billboard::BillboardSettings::default(),
        false,
    )
}

/// The same, with billboard view count and atlas size. A LOD set gets a
/// billboard when `include_billboard` is true.
pub fn export_scene_with_billboard(
    scene: &SceneFile,
    format: &str,
    out: &Path,
    bake: &crate::export::wind_bake::WindBake,
    billboard_settings: crate::billboard::BillboardSettings,
    include_billboard: bool,
) -> Result<String, String> {
    export_scene_with_atlas(
        scene,
        format,
        out,
        bake,
        billboard_settings,
        include_billboard,
        None,
    )
}

/// Export a scene, optionally baking every forest texture into one bark and
/// one leaf atlas. With `atlas` None the export writes the same files as
/// before.
#[allow(clippy::too_many_arguments)]
pub fn export_scene_with_atlas(
    scene: &SceneFile,
    format: &str,
    out: &Path,
    bake: &crate::export::wind_bake::WindBake,
    billboard_settings: crate::billboard::BillboardSettings,
    include_billboard: bool,
    atlas: Option<crate::export::atlas::AtlasOptions>,
) -> Result<String, String> {
    export_scene_with_bakes(
        scene,
        format,
        out,
        bake,
        &crate::export::growth_bake::GrowthBake::default(),
        billboard_settings,
        include_billboard,
        atlas,
    )
}

/// Export a scene with the optional wind and growth bakes for glTF.
#[allow(clippy::too_many_arguments)]
pub fn export_scene_with_bakes(
    scene: &SceneFile,
    format: &str,
    out: &Path,
    bake: &crate::export::wind_bake::WindBake,
    growth: &crate::export::growth_bake::GrowthBake,
    billboard_settings: crate::billboard::BillboardSettings,
    include_billboard: bool,
    atlas: Option<crate::export::atlas::AtlasOptions>,
) -> Result<String, String> {
    let format = format.trim().to_ascii_lowercase();
    if (bake.enabled || growth.enabled) && !matches!(format.as_str(), "glb" | "gltf") {
        return Err(
            "Wind and growth bake work only with glTF exports (--format glb or gltf).".to_owned(),
        );
    }
    let parent = out.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(options) = atlas {
        if !matches!(format.as_str(), "glb" | "gltf" | "obj") {
            return Err("Atlas export works only with --format glb or obj.".to_owned());
        }
        if !scene.mode.is_forest() {
            return Err(
                "Atlas bake needs a forest. Turn on Forest mode with --forest, or run grove atlas on a forest scene."
                    .to_owned(),
            );
        }
        let trees = ForestScene::build_export_at_with_variation_and_materials(
            &scene.params,
            &scene.materials,
            &scene.forest,
            &scene.forest_variation(),
            scene.growth,
            0,
        );
        let mut baked = export::atlas::bake_forest_atlas(&trees.trees, options)?;
        baked.forest = scene.forest.clamped();
        let folder = parent
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let stem = out
            .file_stem()
            .and_then(|stem| stem.to_str())
            .filter(|stem| !stem.is_empty())
            .unwrap_or("forest");
        let kind = if format == "obj" {
            export::atlas::AtlasFormat::Obj
        } else {
            export::atlas::AtlasFormat::Glb
        };
        let files = export::atlas::write_baked_forest(&folder, stem, &baked, kind)?;
        return Ok(format!(
            "{} Wrote {} ({:.1} MB) in {}.{}",
            baked.summary(),
            files.names.join(", "),
            files.bytes as f64 / (1024.0 * 1024.0),
            folder.display(),
            shader_report_note(&scene.materials)
        ));
    }
    if scene.mode.is_forest() && matches!(format.as_str(), "glb" | "gltf" | "obj") {
        if bake.enabled && matches!(format.as_str(), "glb" | "gltf") {
            return Err(
                "Wind bake works on the single tree glTF export, not the forest export.".to_owned(),
            );
        }
        if let Some(parent) = parent {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
        }
        // A streaming forest exports tile by tile: only one tile's meshes are
        // alive at once, and forest.json streams the same tile order.
        if format == "glb" && scene.forest.streaming.on && !growth.enabled && !bake.enabled {
            let report = export::export_forest_glb_streaming(
                out,
                &scene.params,
                &scene.materials,
                &scene.forest,
            )?;
            let folder = out
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            let json_path = folder.join("forest.json");
            let (json_bytes, _) = export::export_forest_json_streaming_with(
                &json_path,
                &scene.params,
                &scene.materials,
                &scene.forest,
            )?;
            let shader = shader_report_note(&scene.materials);
            return Ok(format!(
                "Exported {} as a streaming forest glTF ({} trees in {} stream tiles, {} at peak, {} nodes, {} bytes, forest.json {} bytes).{shader}",
                out.display(),
                report.trees,
                report.tiles,
                report.peak_trees,
                report.trees,
                report.bytes,
                json_bytes
            ));
        }
        let trees = ForestScene::build_export_at_with_variation_and_materials(
            &scene.params,
            &scene.materials,
            &scene.forest,
            &scene.forest_variation(),
            scene.growth,
            0,
        );
        let json_bytes = export::export_forest_json_beside_with(out, &scene.forest, &trees.trees)?;
        let shader = shader_report_note(&scene.materials);
        let summary = if format == "obj" {
            export::export_forest_obj(out, &trees.trees, &scene.materials)?;
            format!(
                "Exported {} as a forest OBJ ({} trees, {} triangles, {} bytes, forest.json {} bytes).",
                out.display(),
                trees.len(),
                trees.triangles,
                file_size(out),
                json_bytes
            )
        } else {
            let ground = crate::tree::ground::layer(&scene.forest);
            let growth_age = crate::export::growth_bake::GrowthAge {
                lifespan: scene.lifespan,
                growth_rate: scene.growth_rate,
                end_age: scene.age,
                years_per_second: growth.years_per_second,
            };
            let bytes = export::export_forest_glb_with_ground_and_growth(
                out,
                &trees.trees,
                &scene.materials,
                Some(&ground),
                &growth,
                &growth_age,
                scene.params.seed,
            )?;
            let ground_note = if ground.is_empty() {
                String::new()
            } else {
                format!("{} ground plants, ", ground.len())
            };
            format!(
                "Exported {} as a forest glTF ({} trees, {}{} triangles, {} bytes, forest.json {} bytes).",
                out.display(),
                trees.len(),
                ground_note,
                trees.triangles,
                bytes,
                json_bytes
            )
        };
        return Ok(format!("{summary}{shader}"));
    }
    if scene.mode.is_forest() {
        return Err(
            "Forest export supports --format glb or obj. Use lod or billboard on a single tree."
                .to_owned(),
        );
    }
    // From here on every export of a single tree sees the season and growth
    // stage applied, so the model, the LODs and the billboard all match the
    // app viewport.
    // The growth clip follows the scene's own age curve; staging clears the
    // scene age, so read the lifespan, rate and end age first.
    let growth_age = crate::export::growth_bake::GrowthAge {
        lifespan: scene.lifespan,
        growth_rate: scene.growth_rate,
        end_age: scene.age,
        years_per_second: growth.years_per_second,
    };
    let staged_scene = scene.stage_applied();
    let scene = &staged_scene;
    match format.as_str() {
        "glb" | "gltf" => {
            if let Some(parent) = parent {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
            }
            let tree = tree_for(scene);
            let props = crate::tree::props::scene_props(&scene.ground_props, &scene.params, &tree);
            export::export_gltf_scene_with_animations_and_age(
                out,
                &tree,
                props.as_ref(),
                &scene.materials,
                &scene.wind,
                bake,
                scene.params.seed,
                growth,
                &growth_age,
            )?;
            let bytes = file_size(out);
            Ok(format!(
                "Exported {} as glTF ({} triangles, {} bytes).{}{}",
                out.display(),
                tree.triangle_count(),
                bytes,
                shader_report_note(&scene.materials),
                bake_report_note(&scene.materials, Some(&tree))
            ))
        }
        "obj" => {
            if let Some(parent) = parent {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
            }
            let tree = tree_for(scene);
            let props = crate::tree::props::scene_props(&scene.ground_props, &scene.params, &tree);
            export::export_obj_scene(out, &tree, props.as_ref(), &scene.materials)?;
            let bytes = file_size(out);
            Ok(format!(
                "Exported {} as OBJ ({} triangles, {} bytes).{}{}",
                out.display(),
                tree.triangle_count(),
                bytes,
                shader_report_note(&scene.materials),
                bake_report_note(&scene.materials, Some(&tree))
            ))
        }
        "lod" => {
            // A folder path writes the set inside it. A file path such as
            // `oak.glb` writes the set beside it with `oak` as the stem.
            let extension = out
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase());
            let (directory, stem) = if matches!(extension.as_deref(), Some("glb" | "gltf")) {
                let directory = out
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| PathBuf::from("."));
                let stem = out
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("tree")
                    .to_owned();
                (directory, stem)
            } else {
                let stem = out
                    .file_name()
                    .and_then(|s| s.to_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or("tree")
                    .to_owned();
                (out.to_path_buf(), stem)
            };
            let lods = generator::generate_lods_with_materials(
                &scene.effective_params(),
                scene.lod_count,
                scene.growth,
                &scene.materials,
            );
            let billboard = if include_billboard {
                Some(billboard::bake_with_settings(
                    &lods[0],
                    &scene.materials,
                    scene.individual_params().billboard_planes,
                    billboard_settings,
                )?)
            } else {
                None
            };
            let manifest = export::export_lod_set(
                &directory,
                &stem,
                &lods,
                &scene.materials,
                billboard.as_ref(),
            )?;
            let manifest_path = directory.join("lod.json");
            Ok(format!(
                "Exported LOD set ({}) to {} with {}; manifest {}.{}{}",
                manifest.lods.len(),
                directory.display(),
                manifest
                    .lods
                    .iter()
                    .map(|entry| entry.file.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                manifest_path.display(),
                shader_report_note(&scene.materials),
                bake_report_note(&scene.materials, lods.first())
            ))
        }
        "billboard" => {
            if let Some(parent) = parent {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
            }
            let tree = tree_for(scene);
            let billboard = billboard::bake_with_settings(
                &tree,
                &scene.materials,
                scene.individual_params().billboard_planes,
                billboard_settings,
            )?;
            export::billboard::export_billboard(out, &billboard)?;
            let bytes = file_size(out);
            Ok(format!(
                "Exported billboard {} ({} triangles, {} views, {}x{} texture, {} bytes).",
                out.display(),
                billboard.triangle_count(),
                billboard.views,
                billboard.texture_size().0,
                billboard.texture_size().1,
                bytes
            ))
        }
        other => Err(format!(
            "Unknown export format '{other}'. Use glb, obj, lod or billboard."
        )),
    }
}

fn file_size(path: &Path) -> u64 {
    fs::metadata(path).map(|meta| meta.len()).unwrap_or(0)
}

/// Parse `1280x800` into width and height.
pub fn parse_size(text: &str) -> Result<(u32, u32), String> {
    let lower = text.trim().to_ascii_lowercase();
    let Some((width, height)) = lower.split_once('x') else {
        return Err(format!(
            "Cannot read size '{text}'. Use WIDTHxHEIGHT, for example 1280x800."
        ));
    };
    let width: u32 = width.trim().parse().map_err(|_| {
        format!("Cannot read size '{text}'. Use WIDTHxHEIGHT, for example 1280x800.")
    })?;
    let height: u32 = height.trim().parse().map_err(|_| {
        format!("Cannot read size '{text}'. Use WIDTHxHEIGHT, for example 1280x800.")
    })?;
    if width < 16 || height < 16 || width > 8192 || height > 8192 {
        return Err(format!(
            "Size {width}x{height} is out of range. Use 16 to 8192 for each side."
        ));
    }
    Ok((width, height))
}

fn parse_u64(text: &str, name: &str) -> Result<u64, String> {
    text.trim()
        .parse::<u64>()
        .map_err(|_| format!("Cannot set {name}: '{text}' is not a whole number."))
}

/// Draw a preview frame with the software renderer. No window and no GPU.
pub fn render_scene(
    scene: &SceneFile,
    out: &Path,
    width: u32,
    height: u32,
    mode: &str,
) -> Result<String, String> {
    if !mode.trim().eq_ignore_ascii_case("lit") {
        return Err(format!("Unknown render mode '{}'. Use lit.", mode.trim()));
    }
    // A preview at the season blend shows the mid-transition mix (the CPU
    // reference of the GPU blend). Exports never call this, so they always
    // write the settled season.
    let preview = scene.preview_scene();
    let scene = &preview;
    if let Some(parent) = out.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
    }
    if scene.mode.is_forest() {
        return render_forest_preview(scene, out, width, height);
    }
    let tree = tree_for(scene);
    if !tree.bounds.is_valid() {
        return Err("The tree has no bounds, so it cannot be rendered.".to_owned());
    }
    let materials = scene.seasonal_materials();
    let props = crate::tree::props::scene_props(&scene.ground_props, &scene.params, &tree);
    let image = preview::render_scene_materials_look(
        &tree,
        props.as_ref(),
        &materials,
        &scene.look,
        width as usize,
        height as usize,
        tree.bounds,
    );
    image
        .save(out)
        .map_err(|e| format!("Cannot save {}: {e}", out.display()))?;
    Ok(format!(
        "Rendered {}x{} lit preview to {} ({} triangles, {} bytes).",
        width,
        height,
        out.display(),
        tree.triangle_count(),
        file_size(out)
    ))
}

/// Render a whole forest headless with the software renderer. Every tree is
/// built at LOD0 with the same species, density, cluster and variation rules
/// the export uses, then drawn into one frame.
fn render_forest_preview(
    scene: &SceneFile,
    out: &Path,
    width: u32,
    height: u32,
) -> Result<String, String> {
    let built = ForestScene::build_export_at_with_variation_and_materials(
        &scene.params,
        &scene.materials,
        &scene.forest,
        &scene.forest_variation(),
        scene.growth,
        0,
    );
    if built.is_empty() {
        return Err("The forest holds no tree, so it cannot be rendered.".to_owned());
    }
    let soup = forest_soup(&built, scene);
    let bounds = built.bounds();
    let size = bounds.size();
    let target = glam::Vec3::new(
        bounds.center().x,
        bounds.min.y + size.y * 0.38,
        bounds.center().z,
    );
    let span = size.x.max(size.z).max(size.y * 1.6).max(4.0);
    let distance = span * 0.95;
    let direction = glam::Vec3::new(0.42, 0.48, 1.0).normalize();
    let camera = preview::SoupCamera {
        eye: target + direction * distance,
        target,
        fov_degrees: 42.0,
    };
    let image = preview::render_soup(&soup, None, width as usize, height as usize, &camera);
    image
        .save(out)
        .map_err(|e| format!("Cannot save {}: {e}", out.display()))?;
    Ok(format!(
        "Rendered {}x{} lit forest preview to {} ({} trees, {} triangles, {} bytes).",
        width,
        height,
        out.display(),
        built.len(),
        built.triangles,
        file_size(out)
    ))
}

/// Convert a built forest into one triangle list with per-tree species tint.
fn forest_soup(scene: &ForestScene, _document: &SceneFile) -> Vec<preview::SoupTriangle> {
    let mut out = Vec::with_capacity(scene.triangles + 128);
    let mut world = crate::mesh::TreeMesh::default();
    let ground = scene.bounds();
    // A simple ground quad gives the trees a floor and a horizon.
    if ground.is_valid() {
        let color = [0.22 * 0.55, 0.24 * 0.55, 0.20 * 0.55];
        let y = ground.min.y - 0.02;
        let margin = 4.0;
        let corners = [
            glam::Vec3::new(ground.min.x - margin, y, ground.min.z - margin),
            glam::Vec3::new(ground.max.x + margin, y, ground.min.z - margin),
            glam::Vec3::new(ground.max.x + margin, y, ground.max.z + margin),
            glam::Vec3::new(ground.min.x - margin, y, ground.max.z + margin),
        ];
        for triangle in [[0, 1, 2], [0, 2, 3]] {
            out.push(preview::SoupTriangle {
                points: triangle.map(|slot| corners[slot]),
                uvs: None,
                color,
                lit: true,
            });
        }
    }
    let mut cache = std::collections::HashMap::new();
    let height_span = (ground.max.y - ground.min.y).max(1e-4);
    for (index, tree) in scene.trees.iter().enumerate() {
        let Some(mesh) = scene.posed_tree(index) else {
            continue;
        };
        crate::tree::forest::compose(
            std::slice::from_ref(tree),
            std::slice::from_ref(mesh),
            &mut world,
        );
        let bark = tree.materials.tinted_bark();
        let leaves = tree.materials.tinted_leaves();
        let bump = tree.materials.bark_bump.clamp(0.0, 1.0);
        let wet = tree.materials.bark_wetness.clamp(0.0, 1.0);
        let translucency = tree.materials.leaf_translucency.clamp(0.0, 1.0);
        let subsurface = tree.materials.subsurface.clamp(0.0, 1.0);
        let snow_amount = tree.materials.effective_snow();
        let snow_colour = tree.materials.snow_colour();
        for (data, base, leaf) in [(&world.bark, bark, false), (&world.leaves, leaves, true)] {
            let graph = if leaf {
                tree.materials.shaders.leaf.as_ref()
            } else {
                tree.materials.shaders.bark.as_ref()
            };
            for (triangle_index, triangle) in data.indices.chunks_exact(3).enumerate() {
                let mut points = [glam::Vec3::ZERO; 3];
                let mut tint = [0.0f32; 3];
                let mut normal_y = 0.0f32;
                let mut visible = true;
                for slot in 0..3 {
                    let vertex = triangle[slot] as usize;
                    match data.positions.get(vertex) {
                        Some(position) => points[slot] = glam::Vec3::from_array(*position),
                        None => visible = false,
                    }
                    let color = data.colors.get(vertex).copied().unwrap_or([1.0; 3]);
                    for channel in 0..3 {
                        tint[channel] += color[channel] / 3.0;
                    }
                    normal_y += data.normals.get(vertex).map(|n| n[1]).unwrap_or(0.0) / 3.0;
                }
                if !visible {
                    continue;
                }
                let mut base = base;
                let mut translucency = translucency;
                if let Some(graph) = graph {
                    let shaded = crate::tree::shader::evaluate_triangle(
                        graph,
                        base,
                        &data.positions,
                        &data.normals,
                        &data.uvs,
                        triangle,
                        ground.min.y,
                        height_span,
                        snow_amount,
                        &mut cache,
                    );
                    base = shaded.base_color;
                    if leaf {
                        translucency = shaded.translucency.clamp(0.0, 1.0);
                    }
                }
                let mut color = [base[0] * tint[0], base[1] * tint[1], base[2] * tint[2]];
                if leaf {
                    let gain = 1.0 + translucency * 0.38 + subsurface * 0.12;
                    let warmth = [
                        1.0 + translucency * 0.16,
                        1.0 + translucency * 0.20,
                        1.0 - translucency * 0.08,
                    ];
                    for channel in 0..3 {
                        color[channel] = (color[channel] * gain * warmth[channel]).clamp(0.0, 1.0);
                    }
                } else {
                    let ridge = ((triangle_index * 37 + 11) % 17) as f32 / 16.0;
                    for channel in 0..3 {
                        let sheen = [0.07, 0.09, 0.11][channel] * wet * (0.35 + 0.65 * ridge);
                        color[channel] = (color[channel]
                            * (1.0 - wet * 0.22)
                            * (1.0 + bump * 0.45 * (ridge - 0.5))
                            + sheen)
                            .clamp(0.0, 1.0);
                    }
                }
                let cover = crate::tree::season::snow_cover(normal_y, snow_amount);
                if cover > 0.0 {
                    for channel in 0..3 {
                        color[channel] =
                            color[channel] + (snow_colour[channel] - color[channel]) * cover;
                    }
                }
                out.push(preview::SoupTriangle {
                    points,
                    uvs: None,
                    color,
                    lit: true,
                });
            }
        }
    }
    out
}
