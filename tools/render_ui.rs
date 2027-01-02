//! Development tool: draw the real Grove interface with no window and write a
//! PNG. The same `ui::build` function the window uses runs here.
//!
//! Run with:
//! `cargo run --release --bin render_ui -- light docs/images/ui/light.png`
//! `cargo run --release --bin render_ui -- dark docs/images/ui/dark.png`
//! Options: `--preset pine`, `--lod 2`, `--theme dark`, `--size 1280x720`,
//! `--page "Material Sets"`, `--tab cutouts`, `--menu file`.

use grove::theme::ThemeMode;
use grove::ui_render::{self, RenderOptions};
use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print_help();
        return Ok(());
    }
    let (options, output) = parse(&args)?;
    let rendered = ui_render::render(&options)?;
    if let Some(parent) = Path::new(&output)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    }
    rendered
        .image
        .save(&output)
        .map_err(|error| format!("Cannot save {output}: {error}"))?;
    println!(
        "{}x{} {} from {} saved to {}",
        options.width,
        options.height,
        match options.theme {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        },
        rendered.adapter,
        output
    );
    Ok(())
}

fn print_help() {
    println!(
        "render_ui [light|dark] [output.png] [--preset NAME] [--lod N] [--theme light|dark]\n\
         \x20         [--size WxH] [--texture PATH] [--file PATH] [--page NAME]\n\
         \x20         [--tab NAME] [--menu file] [--ao] [--back-own] [--rules]\n\
         \x20         [--spacing M] [--wind] [--wind-time SECONDS] [--gust] [--forest]\n\
         \x20         [--forest-demo] [--species FILE] [--species-window]\n\
         \x20         [--species-browser] [--species-search TEXT] [--species-group NAME] [--species-family NAME]\n\
         \x20         [--variation-row] [--variation-window] [--individual N] [--seed-mode fixed|random]\n\
         \x20         [--forest-species FILE[:SHARE]] [--forest-cluster F] [--forest-cluster-size M]\n\
         \x20         [--forest-tilt DEG] [--forest-density N] [--forest-spacing M]\n\
         \x20         [--preset-library] [--library-preset NAME]\n\
         \x20         [--atlas-preview] [--export-folder DIR]\n\
         \x20         [--season NAME] [--season-amount F] [--season-window]\n\
         \x20         [--stage NAME] [--stage-blend F] [--stage-spread F] [--age-spread LOW HIGH]\n\
         \x20         [--growth-window] [--props-open] [--ecosystem-preset NAME]\n\
         \x20         [--live-growth-window] [--live-edit-age YEARS]\n\
         \x20         [--density dense|comfortable] [--workbench] [--settings-screen]\n\
         \x20         [--settings-demo] [--use-settings] [--reset-settings]\n\
         \x20         [--settings-category appearance|colour|shape|spacing|components]\n\
         \x20         [--settings-search TEXT] [--settings-collapse] [--type PERCENT]\n\
         Draws the real Grove interface with no window. Defaults: oak, 3 LODs, wind on,\n\
         a leaf texture and a scene path. Presets: oak, pine, birch, palm, bush, grass, fern, dead.\n\
         Pages: Materials, Material Sets, Meshes, Leaf, Masks, Displacements, Rules.\n\
         Tabs: Settings, Cutouts, Meshes, UV Areas.\n\
         --type scales the whole UI (125 is 125 percent, like browser zoom);\n\
         --settings-category, --settings-search and --settings-collapse open the\n\
         Settings screen on that state."
    );
}

fn parse(args: &[String]) -> Result<(RenderOptions, String), String> {
    let mut options = RenderOptions::default();
    let mut output = "ui.png".to_owned();
    let mut positional = Vec::new();
    let mut index = 0;
    let mut settings_demo = false;
    let mut use_settings = false;
    let mut reset_settings = false;
    while index < args.len() {
        match args[index].as_str() {
            "--forest" => {
                options.forest = true;
            }
            "--forest-demo" => {
                options.forest = true;
                options.forest_demo = true;
            }
            "--species" => {
                index += 1;
                options.species = Some(
                    args.get(index)
                        .ok_or("--species needs a file path")?
                        .to_owned(),
                );
            }
            "--species-window" => {
                options.species_window = true;
            }
            "--species-browser" => {
                options.species_browser = true;
            }
            "--species-search" => {
                index += 1;
                options.species_search = Some(
                    args.get(index)
                        .ok_or("--species-search needs a text query")?
                        .to_owned(),
                );
            }
            "--species-group" => {
                index += 1;
                options.species_group = Some(
                    args.get(index)
                        .ok_or("--species-group needs a group name")?
                        .to_owned(),
                );
            }
            "--species-family" => {
                index += 1;
                options.species_family = Some(
                    args.get(index)
                        .ok_or("--species-family needs a family name")?
                        .to_owned(),
                );
            }
            "--species-library" => {
                index += 1;
                options.species_library = Some(
                    args.get(index)
                        .ok_or("--species-library needs an id")?
                        .to_owned(),
                );
            }
            "--branch-tool" => {
                options.branch_tool = true;
            }
            "--branch-pick" => {
                index += 1;
                let text = args
                    .get(index)
                    .ok_or("--branch-pick needs TARGET:ID, such as branch:2 or leaf:12")?;
                let (target, id) = text
                    .split_once(':')
                    .ok_or("--branch-pick needs TARGET:ID, such as branch:2 or leaf:12")?;
                let target = if target.to_ascii_lowercase().starts_with("leaf") {
                    grove::tree::overrides::OverrideTarget::LeafCluster
                } else {
                    grove::tree::overrides::OverrideTarget::Branch
                };
                let branch: u32 = id
                    .parse()
                    .map_err(|_| format!("--branch-pick id must be a number: {id}"))?;
                options.branch_pick = Some((target, branch));
            }
            "--branch-hide" => {
                options.branch_hide = true;
            }
            "--branch-offset" => {
                index += 1;
                let text = args
                    .get(index)
                    .ok_or("--branch-offset needs X,Y,Z in metres")?;
                let values: Vec<f32> = text
                    .split(',')
                    .map(|part| part.trim().parse::<f32>())
                    .collect::<Result<_, _>>()
                    .map_err(|_| format!("--branch-offset needs three numbers: {text}"))?;
                let offset: [f32; 3] = values
                    .try_into()
                    .map_err(|_| format!("--branch-offset needs three numbers: {text}"))?;
                options.branch_offset = Some(offset);
            }
            "--branch-scale" => {
                index += 1;
                let text = args.get(index).ok_or("--branch-scale needs a number")?;
                options.branch_scale = Some(
                    text.parse()
                        .map_err(|_| format!("--branch-scale needs a number: {text}"))?,
                );
            }
            "--branch-leaf" => {
                index += 1;
                options.branch_leaf_shape = Some(
                    args.get(index)
                        .ok_or("--branch-leaf needs a leaf shape, such as maple")?
                        .to_owned(),
                );
            }
            "--leaf-editor" => {
                options.leaf_editor = true;
            }
            "--plant-arch" => {
                options.plant_arch = true;
            }
            "--plant-arch-tab" => {
                index += 1;
                options.plant_arch_tab = Some(
                    args.get(index)
                        .ok_or("--plant-arch-tab needs graph, organs, species or engines")?
                        .to_owned(),
                );
            }
            "--organ-demo" => {
                options.organ_demo = true;
            }
            "--custom-species-demo" => {
                options.custom_species_demo = true;
            }
            "--mixed-forest-demo" => {
                options.mixed_forest_demo = true;
            }
            "--authoring" => {
                options.authoring = true;
            }
            "--authoring-tab" => {
                index += 1;
                options.authoring_tab = Some(
                    args.get(index)
                        .ok_or(
                            "--authoring-tab needs studio, designer, graph, organs or ecosystem",
                        )?
                        .to_owned(),
                );
            }
            "--authoring-demo" => {
                options.authoring_demo = true;
            }
            "--leaf-preset" => {
                index += 1;
                options.leaf_preset = Some(
                    args.get(index)
                        .ok_or("--leaf-preset needs a leaf shape, such as maple")?
                        .to_owned(),
                );
            }
            "--leaf-drawn" => {
                options.leaf_drawn = true;
            }
            "--leaf-texture" => {
                index += 1;
                options.leaf_texture = Some(
                    args.get(index)
                        .ok_or("--leaf-texture needs a texture: species, classic, veined, gold or frost")?
                        .to_owned(),
                );
            }
            "--leaf-apply" => {
                options.leaf_apply = true;
            }
            "--leaf-demo-library" => {
                options.leaf_demo_library = true;
            }
            "--sculpt" => {
                options.sculpt = true;
            }
            "--sculpt-mode" => {
                index += 1;
                options.sculpt_mode = Some(
                    args.get(index)
                        .ok_or("--sculpt-mode needs a brush name")?
                        .to_owned(),
                );
            }
            "--variation-preset" => {
                index += 1;
                options.variation_preset = Some(
                    args.get(index)
                        .ok_or("--variation-preset needs a name")?
                        .to_owned(),
                );
            }
            "--preset-library" => {
                options.preset_library = true;
            }
            "--atlas-preview" => {
                options.atlas_preview = true;
            }
            "--season" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or("--season needs spring, summer, autumn or winter")?;
                options.season = Some(
                    grove::tree::season::Season::parse(value)
                        .ok_or_else(|| format!("Unknown season {value}"))?,
                );
            }
            "--season-amount" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or("--season-amount needs a number from 0 to 1")?;
                let amount: f32 = value
                    .parse()
                    .map_err(|_| format!("Cannot read --season-amount {value}"))?;
                if !(0.0..=1.0).contains(&amount) {
                    return Err(format!("--season-amount {value} is outside 0 to 1"));
                }
                options.season_amount = Some(amount);
            }
            "--season-window" => {
                options.season_window = true;
            }
            "--stage" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or("--stage needs seedling, sapling, young, mature or old")?;
                options.stage = Some(
                    grove::tree::growth::GrowthStage::parse(value)
                        .ok_or_else(|| format!("Unknown stage {value}"))?,
                );
            }
            "--stage-blend" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or("--stage-blend needs a number from 0 to 1")?;
                let amount: f32 = value
                    .parse()
                    .map_err(|_| format!("Cannot read --stage-blend {value}"))?;
                if !(0.0..=1.0).contains(&amount) {
                    return Err(format!("--stage-blend {value} is outside 0 to 1"));
                }
                options.stage_blend = Some(amount);
            }
            "--stage-spread" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or("--stage-spread needs a number from 0 to 1")?;
                let amount: f32 = value
                    .parse()
                    .map_err(|_| format!("Cannot read --stage-spread {value}"))?;
                if !(0.0..=1.0).contains(&amount) {
                    return Err(format!("--stage-spread {value} is outside 0 to 1"));
                }
                options.stage_spread = Some(amount);
            }
            "--age-spread" => {
                index += 1;
                let low = args
                    .get(index)
                    .ok_or("--age-spread needs two ages in years: LOW HIGH")?;
                let high = args
                    .get(index + 1)
                    .ok_or("--age-spread needs two ages in years: LOW HIGH")?;
                let low: f32 = low
                    .parse()
                    .map_err(|_| format!("Cannot read --age-spread {low}"))?;
                let high: f32 = high
                    .parse()
                    .map_err(|_| format!("Cannot read --age-spread {high}"))?;
                if !(0.0..=500.0).contains(&low) || !(0.0..=500.0).contains(&high) {
                    return Err(format!(
                        "--age-spread {low} {high} is outside 0 to 500 years"
                    ));
                }
                options.age_spread = Some([low, high]);
                index += 1;
            }
            "--props-open" => {
                options.props_open = true;
            }
            "--growth-window" => {
                options.growth_window = true;
            }
            "--individuals-window" => {
                options.individuals_window = true;
            }
            "--ecosystem-preset" => {
                index += 1;
                options.ecosystem_preset = Some(
                    args.get(index)
                        .ok_or("--ecosystem-preset needs a preset name")?
                        .to_owned(),
                );
            }
            "--live-growth-window" => {
                options.live_growth_window = true;
            }
            "--live-edit-age" => {
                index += 1;
                let value = args.get(index).ok_or("--live-edit-age needs years")?;
                options.live_edit_age = Some(
                    value
                        .parse::<f32>()
                        .map_err(|_| format!("{value} is not an age in years"))?,
                );
            }
            "--seed-individuals" => {
                ui_render::seed_demo_individuals()?;
            }
            "--forest-select" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or("--forest-select needs keys like 1,3")?;
                options.forest_select = value
                    .split(',')
                    .filter(|part| !part.trim().is_empty())
                    .map(|part| {
                        part.trim()
                            .parse::<u32>()
                            .map_err(|_| format!("Cannot read tree key {part}"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
            }
            "--forest-action" => {
                index += 1;
                options.forest_action = Some(
                    args.get(index)
                        .ok_or("--forest-action needs regrow, swap, delete or age")?
                        .to_owned(),
                );
            }
            "--forest-env-edit" => {
                options.forest_env_edit = true;
            }
            "--growth-age" => {
                index += 1;
                let value = args.get(index).ok_or("--growth-age needs years")?;
                options.growth_edit_age = Some(
                    value
                        .parse::<f32>()
                        .map_err(|_| format!("Cannot read --growth-age {value}"))?,
                );
            }
            "--export-folder" => {
                index += 1;
                options.export_folder = Some(
                    args.get(index)
                        .ok_or("--export-folder needs a folder")?
                        .to_owned(),
                );
            }
            "--library-preset" => {
                index += 1;
                options.library_preset = Some(
                    args.get(index)
                        .ok_or("--library-preset needs a preset name")?
                        .to_owned(),
                );
            }
            "--forest-species" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or("--forest-species needs a file path, optionally :share")?;
                let (path, share) = match value.rsplit_once(':') {
                    Some((path, share)) if !path.trim().is_empty() => {
                        match share.trim().parse::<f32>() {
                            Ok(number) if number.is_finite() => (path.trim(), number),
                            _ => (value.as_str(), 1.0),
                        }
                    }
                    _ => (value.as_str(), 1.0),
                };
                options
                    .forest_species
                    .push(grove::tree::forest::ForestSpecies::from_file(path, share));
            }
            "--forest-cluster"
            | "--forest-cluster-size"
            | "--forest-tilt"
            | "--forest-density"
            | "--forest-spacing"
            | "--forest-width"
            | "--forest-depth" => {
                let key = args[index].clone();
                index += 1;
                let value = args.get(index).ok_or(format!("{key} needs a number"))?;
                let number = value
                    .parse::<f32>()
                    .map_err(|_| format!("{value} is not a number"))?;
                match key.as_str() {
                    "--forest-cluster" => options.forest_cluster = Some(number),
                    "--forest-cluster-size" => options.forest_cluster_size = Some(number),
                    "--forest-tilt" => options.forest_tilt = Some(number),
                    "--forest-density" => options.forest_density = Some(number),
                    "--forest-spacing" => options.forest_spacing = Some(number),
                    "--forest-width" => options.forest_width = Some(number),
                    "--forest-depth" => options.forest_depth = Some(number),
                    _ => {}
                }
            }
            "--variation-row" => {
                options.variation_row = true;
            }
            "--variation-window" => {
                options.variation_window = true;
            }
            "--individual" => {
                index += 1;
                let value = args.get(index).ok_or("--individual needs a number")?;
                options.variation_index = value
                    .parse::<u64>()
                    .map_err(|_| format!("{value} is not a whole number"))?;
            }
            "--seed-mode" => {
                index += 1;
                let value = args.get(index).ok_or("--seed-mode needs fixed or random")?;
                options.seed_mode = Some(
                    grove::species::SeedMode::from_id(value)
                        .ok_or_else(|| format!("{value} is not fixed or random"))?,
                );
            }
            "--preset" => {
                index += 1;
                options.preset = args
                    .get(index)
                    .ok_or("--preset needs a name")?
                    .to_ascii_lowercase();
            }
            "--lod" => {
                index += 1;
                let value = args.get(index).ok_or("--lod needs a number from 1 to 4")?;
                options.lod = value
                    .parse::<u32>()
                    .map_err(|_| format!("{value} is not a LOD count"))?
                    .clamp(1, 4);
            }
            "--theme" => {
                index += 1;
                options.theme = parse_theme(args.get(index).ok_or("--theme needs light or dark")?)?;
            }
            "--density" => {
                index += 1;
                options.density = Some(parse_density(
                    args.get(index)
                        .ok_or("--density needs dense or comfortable")?,
                )?);
            }
            "--workbench" => options.workbench = true,
            "--settings-screen" => options.settings_screen = true,
            "--settings-category" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or("--settings-category needs a category name")?;
                options.settings_category = Some(
                    grove::ui::settings_screen::SettingsCategory::from_label(value).ok_or_else(
                        || {
                            format!(
                                "Unknown settings category {value}. Use appearance, colour, shape, spacing or components."
                            )
                        },
                    )?,
                );
                options.settings_screen = true;
            }
            "--settings-search" => {
                index += 1;
                options.settings_search = args
                    .get(index)
                    .ok_or("--settings-search needs text")?
                    .clone();
                options.settings_screen = true;
            }
            "--settings-collapse" => {
                options.settings_collapse = true;
                options.settings_screen = true;
            }
            "--type" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or("--type needs a percent, for example 125")?;
                let percent: f32 = value
                    .parse()
                    .map_err(|_| format!("{value} is not a type percent"))?;
                if !(50.0..=300.0).contains(&percent) {
                    return Err(format!("--type {value} is outside 50 to 300"));
                }
                options.type_scale = Some(percent / 100.0);
            }
            "--settings-demo" => settings_demo = true,
            "--use-settings" => use_settings = true,
            "--reset-settings" => reset_settings = true,
            "--size" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or("--size needs WxH, for example 1280x720")?;
                let (width, height) = value
                    .split_once('x')
                    .ok_or_else(|| format!("{value} is not WxH"))?;
                options.width = width
                    .parse::<u32>()
                    .map_err(|_| format!("{width} is not a width"))?
                    .clamp(1, 8192);
                options.height = height
                    .parse::<u32>()
                    .map_err(|_| format!("{height} is not a height"))?
                    .clamp(1, 8192);
            }
            "--texture" => {
                index += 1;
                options.texture = Some(args.get(index).ok_or("--texture needs a path")?.to_owned());
            }
            "--file" => {
                index += 1;
                options.file_path = args.get(index).ok_or("--file needs a path")?.to_owned();
            }
            "--page" => {
                index += 1;
                options.page = Some(
                    args.get(index)
                        .ok_or("--page needs a page name")?
                        .to_owned(),
                );
            }
            "--tab" => {
                index += 1;
                options.material_tab =
                    Some(args.get(index).ok_or("--tab needs a tab name")?.to_owned());
            }
            "--scroll" => {
                index += 1;
                let value = args.get(index).ok_or("--scroll needs a number")?;
                options.scroll = value
                    .parse::<f32>()
                    .map_err(|_| format!("{value} is not a scroll offset"))?;
            }
            "--menu" => {
                index += 1;
                let value = args.get(index).ok_or("--menu needs file")?;
                if value.eq_ignore_ascii_case("file") {
                    options.file_menu = true;
                } else {
                    return Err(format!("{value} is not a menu. Use file."));
                }
            }
            "--wind" => options.wind_panel = true,
            "--wind-time" => {
                index += 1;
                let value = args.get(index).ok_or("--wind-time needs seconds")?;
                options.wind_time = value
                    .parse::<f32>()
                    .map_err(|_| format!("{value} is not a time"))?;
            }
            "--gust" => {
                options.wind_time = options.wind_time.max(1.1);
                options.gust = true;
            }
            "--ao" => options.ao = true,
            "--back-own" => options.back_own = true,
            "--gravity" => options.gravity = true,
            "--settings" => options.settings = true,
            "--zone" => {
                index += 1;
                let value = args.get(index).ok_or("--zone needs a number")?;
                options.zone = value
                    .parse::<usize>()
                    .map_err(|_| format!("{value} is not a zone number"))?;
            }
            "--properties" => {
                index += 1;
                let value = args.get(index).ok_or("--properties needs a number")?;
                options.properties_scroll = value
                    .parse::<f32>()
                    .map_err(|_| format!("{value} is not a scroll offset"))?;
            }
            "--prune" => {
                index += 1;
                let value = args.get(index).ok_or("--prune needs a height")?;
                options.prune_height = value
                    .parse::<f32>()
                    .map_err(|_| format!("{value} is not a height"))?;
            }
            "--habit-droop" => {
                index += 1;
                let value = args.get(index).ok_or("--habit-droop needs a number")?;
                options.habit_droop = value
                    .parse::<f32>()
                    .map_err(|_| format!("{value} is not a number"))?;
            }
            "--habit-wind" => {
                index += 1;
                let value = args.get(index).ok_or("--habit-wind needs a number")?;
                options.habit_wind = value
                    .parse::<f32>()
                    .map_err(|_| format!("{value} is not a number"))?;
            }
            "--habit-wind-dir" => {
                index += 1;
                let value = args.get(index).ok_or("--habit-wind-dir needs degrees")?;
                options.habit_wind_direction = value
                    .parse::<f32>()
                    .map_err(|_| format!("{value} is not a number"))?;
            }
            "--habit-clip" => {
                index += 1;
                let value = args.get(index).ok_or("--habit-clip needs a form")?;
                options.habit_clip = Some(value.clone());
            }
            "--habit-height" => {
                index += 1;
                let value = args.get(index).ok_or("--habit-height needs metres")?;
                options.habit_height = Some(
                    value
                        .parse::<f32>()
                        .map_err(|_| format!("{value} is not a number"))?,
                );
            }
            "--habit-radius" => {
                index += 1;
                let value = args.get(index).ok_or("--habit-radius needs metres")?;
                options.habit_radius = Some(
                    value
                        .parse::<f32>()
                        .map_err(|_| format!("{value} is not a number"))?,
                );
            }
            "--rules" => options.demo_rules = true,
            "--spacing" => {
                index += 1;
                let value = args.get(index).ok_or("--spacing needs a number")?;
                let spacing = value
                    .parse::<f32>()
                    .map_err(|_| format!("{value} is not a spacing"))?;
                options.back_spacing = Some(spacing);
            }
            other if other.starts_with("--") => {
                return Err(format!("Unknown option {other}. Try --help."));
            }
            other => positional.push(other.to_owned()),
        }
        index += 1;
    }

    if let Some(first) = positional.first() {
        if first.eq_ignore_ascii_case("light") || first.eq_ignore_ascii_case("dark") {
            options.theme = parse_theme(first)?;
        } else {
            output = first.clone();
        }
    }
    if let Some(second) = positional.get(1) {
        output = second.clone();
    }
    // The settings flags run after the positional theme, so `--settings-demo`
    // stores the theme the command line asked for.
    if settings_demo {
        let mut settings = grove::settings::Settings::demo();
        settings.set_mode(options.theme);
        settings.set_density(options.density.unwrap_or(grove::ui::tokens::Density::Dense));
        grove::settings::save(&settings)
            .map_err(|error| format!("Cannot write the settings: {error}"))?;
        options.settings_doc = Some(settings);
    }
    if use_settings || reset_settings {
        let mut settings = grove::settings::load();
        if reset_settings {
            settings.reset_all();
            grove::settings::save(&settings)
                .map_err(|error| format!("Cannot write the settings: {error}"))?;
        }
        options.theme = settings.mode();
        options.density = Some(settings.density());
        options.settings_doc = Some(settings);
    }
    Ok((options, output))
}

fn parse_density(value: &str) -> Result<grove::ui::tokens::Density, String> {
    match value.to_ascii_lowercase().as_str() {
        "dense" => Ok(grove::ui::tokens::Density::Dense),
        "comfortable" => Ok(grove::ui::tokens::Density::Comfortable),
        other => Err(format!("{other} is not dense or comfortable")),
    }
}

fn parse_theme(value: &str) -> Result<ThemeMode, String> {
    match value.to_ascii_lowercase().as_str() {
        "light" => Ok(ThemeMode::Light),
        "dark" => Ok(ThemeMode::Dark),
        other => Err(format!("{other} is not light or dark")),
    }
}
