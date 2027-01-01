//! MCP server: JSON-RPC 2.0 over stdio, one message per line.
//!
//! The server has no port and no network. It keeps one scene in memory and
//! calls the same functions as the command line.

use crate::agent;
use crate::scene::{self, SceneFile};
use crate::species::{self, SeedMode, SpeciesFile};
use crate::tree::forest::ForestSpecies;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

struct Server {
    scene: Option<SceneFile>,
    scene_path: Option<PathBuf>,
}

/// Run the server on stdin and stdout until stdin closes. Returns 0.
pub fn serve_stdio() -> i32 {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut server = Server {
        scene: None,
        scene_path: None,
    };
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(_) => break,
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(response) = server.handle_line(line) {
            if writeln!(out, "{response}").is_err() || out.flush().is_err() {
                break;
            }
        }
    }
    0
}

impl Server {
    fn handle_line(&mut self, line: &str) -> Option<String> {
        let message: Value = match serde_json::from_str(line) {
            Ok(value) => value,
            Err(error) => {
                return Some(error_response(
                    Value::Null,
                    -32700,
                    &format!("Parse error: {error}"),
                ));
            }
        };
        let id = message.get("id").cloned();
        let method = message.get("method").and_then(Value::as_str).unwrap_or("");
        let params = message.get("params").cloned().unwrap_or(Value::Null);

        // A message with no id is a notification and gets no reply.
        let id = id?;
        let response = match method {
            "initialize" => {
                let version = params
                    .get("protocolVersion")
                    .and_then(Value::as_str)
                    .unwrap_or("2025-06-18");
                json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": {} },
                    "serverInfo": {
                        "name": "grove",
                        "version": env!("CARGO_PKG_VERSION"),
                    },
                    "instructions": "Grove procedural tree and plant generator. Call list_presets or list_species, then new_tree (with a preset or a species file), set_param, export and render_preview. Use save_species and load_species to reuse a plant."
                })
            }
            "ping" => json!({}),
            "tools/list" => json!({ "tools": tool_list() }),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                match self.call_tool(name, &args) {
                    Ok(text) => json!({
                        "content": [{ "type": "text", "text": text }],
                        "isError": false,
                    }),
                    Err(error) => json!({
                        "content": [{ "type": "text", "text": agent::one_line(&error) }],
                        "isError": true,
                    }),
                }
            }
            other => {
                return Some(error_response(
                    id,
                    -32601,
                    &format!("Method not found: {other}"),
                ));
            }
        };
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": response }).to_string())
    }

    fn call_tool(&mut self, name: &str, args: &Value) -> Result<String, String> {
        match name {
            "list_presets" => Ok(preset_text()),
            "preset_list" | "list_setup_presets" => {
                let dir = optional_str(args, "dir")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from(crate::reuse::PRESET_DIR));
                let mut lines = Vec::new();
                for preset in crate::reuse::builtin_setups() {
                    lines.push(format!(
                        "built-in\t{}\t{}\t{}",
                        preset.kind.label().to_lowercase(),
                        preset.name,
                        preset.summary()
                    ));
                }
                for saved in crate::reuse::saved_setups(&dir) {
                    lines.push(format!(
                        "saved\t{}\t{}\t{}",
                        saved.preset.kind.label().to_lowercase(),
                        saved.preset.name,
                        saved.path.display()
                    ));
                }
                Ok(lines.join("\n"))
            }
            "preset_save" | "save_preset" => {
                let out = PathBuf::from(require_str(args, "out")?);
                let options = scene_options(args)?;
                let mut scene = if let Some(path) = &options.preset_file {
                    crate::reuse::load_setup_file(Path::new(path))?.to_scene()?
                } else if let Some(scene) = self.scene.clone() {
                    scene
                } else {
                    agent::new_scene("oak", None)?
                };
                if options.preset_file.is_none() {
                    agent::apply_scene_options(&mut scene, &options)?;
                }
                let kind = match optional_str(args, "kind")
                    .map(|value| value.to_ascii_lowercase())
                    .as_deref()
                {
                    Some("plant") => crate::reuse::PresetKind::Plant,
                    Some("forest") => crate::reuse::PresetKind::Forest,
                    Some("project") => crate::reuse::PresetKind::Project,
                    Some(other) => {
                        return Err(format!(
                            "kind must be plant, forest or project, not {other}."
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
                    scene.mode = crate::tree::forest::SceneMode::Forest;
                }
                let name = optional_str(args, "name").unwrap_or_else(|| {
                    out.file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or("preset")
                        .trim_end_matches(".preset.json")
                        .trim_end_matches(".json")
                        .to_owned()
                });
                let camera = crate::camera::OrbitCamera::default();
                let preset = crate::reuse::preset_from_scene(kind, &name, &scene, &camera);
                crate::reuse::write_setup_file(&out, &preset)?;
                self.scene = Some(scene);
                Ok(format!(
                    "Saved {} preset “{}” to {} ({} species).",
                    kind.label().to_lowercase(),
                    preset.name,
                    out.display(),
                    preset.species.len()
                ))
            }
            "list_species" => {
                let extra = optional_str(args, "dir").map(PathBuf::from);
                Ok(species::list_text(extra.as_deref()))
            }
            "save_species" => {
                let scene = self.scene.as_ref().ok_or_else(|| {
                    "No tree in memory. Call new_tree, load_scene or load_species first.".to_owned()
                })?;
                let out = match optional_str(args, "out").or_else(|| optional_str(args, "path")) {
                    Some(text) => PathBuf::from(text),
                    None => self
                        .scene_path
                        .clone()
                        .ok_or_else(|| "Missing argument: out.".to_owned())?,
                };
                let fallback = self
                    .scene_path
                    .as_ref()
                    .and_then(|path| path.file_stem())
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("Untitled species")
                    .trim_end_matches(".species")
                    .to_owned();
                let name = optional_str(args, "name").unwrap_or(fallback);
                let mut params = scene.params.clone();
                if let Some(seed) = optional_u64(args, "seed")? {
                    params.seed = seed;
                }
                let mut file = SpeciesFile::from_plant(name.clone(), &params, &scene.materials);
                if let Some(mode) =
                    optional_str(args, "seed_mode").or_else(|| optional_str(args, "seed-mode"))
                {
                    let mode = SeedMode::from_id(&mode)
                        .ok_or_else(|| format!("seed_mode must be fixed or random, not {mode}."))?;
                    file.set_seed_mode(mode, params.seed);
                }
                if let Some(seed) = optional_u64(args, "variation_seed")
                    .map_err(|e| format!("{e} (variation_seed)"))?
                    .or(optional_u64(args, "variation-seed")
                        .map_err(|e| format!("{e} (variation-seed)"))?)
                {
                    file.variation.seed = seed;
                }
                species::save_species_file(&out, &file)?;
                Ok(format!(
                    "Saved species “{}” ({}, seed {}) to {}.",
                    file.name,
                    file.form.label(),
                    file.seed.value,
                    out.display()
                ))
            }
            "load_species" => {
                let path = PathBuf::from(require_str(args, "path")?);
                let file = species::load_any_species_file(&path)?;
                let options = scene_options(args)?;
                let scene = agent::scene_from_species_with(&path, &options)?;
                let text = format!(
                    "Loaded species “{}” ({}, seed {}) from {}.",
                    file.name,
                    file.form.label(),
                    scene.params.seed,
                    path.display()
                );
                self.scene = Some(scene);
                self.scene_path = Some(path);
                Ok(text)
            }
            "new_tree" => {
                let species_path = optional_str(args, "species");
                let species_library = optional_str(args, "species_library");
                let preset = optional_str(args, "preset");
                if species_path.is_some() && preset.is_some() {
                    return Err("Use either preset or species, not both.".to_owned());
                }
                if species_library.is_some()
                    && (species_path.is_some()
                        || preset.is_some()
                        || optional_str(args, "preset_file").is_some())
                {
                    return Err(
                        "Use species_library alone, not with preset, preset_file or species."
                            .to_owned(),
                    );
                }
                let options = scene_options(args)?;
                let seed = options.seed;
                let (label, scene) = if let Some(id) = species_library {
                    let scene = agent::library_scene(&id, &options)?;
                    let label = if scene.species_name.trim().is_empty() {
                        id.clone()
                    } else {
                        scene.species_name.clone()
                    };
                    (label, scene)
                } else if let Some(preset_path) = &options.preset_file {
                    if species_path.is_some() || preset.is_some() {
                        return Err("Use preset_file alone, not with preset or species.".to_owned());
                    }
                    let preset = crate::reuse::load_setup_file(Path::new(preset_path))?;
                    let mut scene = preset.to_scene()?;
                    agent::apply_scene_options(&mut scene, &options)?;
                    (preset.name, scene)
                } else if let Some(species_path) = species_path {
                    let file = species::load_any_species_file(Path::new(&species_path))?;
                    let scene = agent::scene_from_species_with(Path::new(&species_path), &options)?;
                    (file.name, scene)
                } else {
                    let preset = preset.ok_or_else(|| "Missing argument: preset.".to_owned())?;
                    let mut scene = agent::new_scene(&preset, seed)?;
                    agent::apply_scene_options(&mut scene, &options)?;
                    (preset, scene)
                };
                let kind = if scene.mode == crate::tree::forest::SceneMode::Forest {
                    format!("forest of {} trees", scene.forest.count)
                } else {
                    scene.params.form.label().to_lowercase()
                };
                let mut text = format!(
                    "Created {} {} with seed {}.",
                    label, kind, scene.params.seed
                );
                if let Some(out) = optional_str(args, "out") {
                    let path = PathBuf::from(out);
                    agent::save_to(&path, &scene)?;
                    text.push_str(&format!(" Saved to {}.", path.display()));
                    self.scene_path = Some(path);
                } else {
                    self.scene_path = None;
                }
                self.scene = Some(scene);
                Ok(text)
            }
            "set_param" => {
                let key = require_str(args, "key")?;
                let value = match args.get("value") {
                    Some(Value::String(text)) => text.clone(),
                    Some(Value::Number(number)) => number.to_string(),
                    Some(Value::Bool(flag)) => flag.to_string(),
                    Some(_) => {
                        return Err("The value must be a number, true/false or text.".to_owned());
                    }
                    None => return Err("Missing argument: value.".to_owned()),
                };
                let path = optional_str(args, "path").map(PathBuf::from);
                let target = match &path {
                    Some(path) => {
                        let scene = scene::load_scene(path)?;
                        self.scene = Some(scene);
                        self.scene_path = Some(path.clone());
                        self.scene.as_mut()
                    }
                    None => self.scene.as_mut(),
                }
                .ok_or_else(|| {
                    "No tree in memory. Call new_tree or load_scene first.".to_owned()
                })?;
                let changed = agent::set_param(&mut target.params, &key, &value)?;
                target.params = target.params.clamped();
                if let Some(path) = &path {
                    scene::save_scene(path, target)?;
                    Ok(format!("Set {changed} and saved {}.", path.display()))
                } else {
                    Ok(format!("Set {changed}."))
                }
            }
            "get_params" => {
                let text = if let Some(path) = optional_str(args, "path") {
                    agent::params_text(&scene::load_scene(Path::new(&path))?)?
                } else {
                    let scene = self.scene.as_ref().ok_or_else(|| {
                        "No tree in memory. Call new_tree or load_scene first.".to_owned()
                    })?;
                    agent::params_text(scene)?
                };
                Ok(text)
            }
            "export" => {
                let format = require_str(args, "format")?;
                let out = PathBuf::from(require_str(args, "out")?);
                let mut wind_bake = crate::export::wind_bake::WindBake::default();
                if let Some(flag) = bake_flag(args, "wind_bake")? {
                    wind_bake.enabled = flag;
                }
                if let Some(value) = optional_f32(args, "wind_seconds")? {
                    wind_bake.seconds = value;
                }
                if let Some(value) = optional_u64(args, "wind_fps")? {
                    wind_bake.fps = value.min(u32::MAX as u64) as u32;
                }
                let mut growth_bake = crate::export::growth_bake::GrowthBake::default();
                if let Some(flag) = bake_flag(args, "growth_bake")? {
                    growth_bake.enabled = flag;
                }
                if let Some(value) = optional_f32(args, "growth_seconds")? {
                    growth_bake.seconds = value;
                }
                if let Some(value) = optional_f32(args, "growth_years_per_second")? {
                    if value <= 0.0 {
                        return Err(
                            "growth_years_per_second must be more than 0 years per second."
                                .to_owned(),
                        );
                    }
                    growth_bake.years_per_second = Some(value);
                }
                let scene = self.scene_for(args)?;
                agent::export_scene_with_bakes(
                    scene,
                    &format,
                    &out,
                    &wind_bake,
                    &growth_bake,
                    crate::billboard::BillboardSettings::default(),
                    false,
                    None,
                )
            }
            "render_preview" => {
                let out = PathBuf::from(require_str(args, "out")?);
                let size = optional_str(args, "size").unwrap_or_else(|| "1280x800".to_owned());
                let (width, height) = agent::parse_size(&size)?;
                let mode = optional_str(args, "mode").unwrap_or_else(|| "lit".to_owned());
                let scene = self.scene_for(args)?;
                agent::render_scene(scene, &out, width, height, &mode)
            }
            "load_scene" => {
                let path = PathBuf::from(require_str(args, "path")?);
                let scene = scene::load_scene(&path)?;
                let text = format!(
                    "Loaded {}: {} tree with seed {}, trunk height {:.2} m.",
                    path.display(),
                    "current",
                    scene.params.seed,
                    scene.params.trunk_height
                );
                self.scene = Some(scene);
                self.scene_path = Some(path);
                Ok(text)
            }
            "save_scene" => {
                let scene = self.scene.as_ref().ok_or_else(|| {
                    "No tree in memory. Call new_tree or load_scene first.".to_owned()
                })?;
                let out = match optional_str(args, "out").or_else(|| optional_str(args, "path")) {
                    Some(text) => PathBuf::from(text),
                    None => self
                        .scene_path
                        .clone()
                        .ok_or_else(|| "Missing argument: out.".to_owned())?,
                };
                agent::save_to(&out, scene)?;
                self.scene_path = Some(out.clone());
                Ok(format!("Saved {}.", out.display()))
            }
            "list_individuals" => {
                let dir = optional_str(args, "dir")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from(crate::tree::individual::INDIVIDUAL_DIR));
                let list = crate::tree::individual::saved_individuals(&dir);
                let mut lines = Vec::new();
                for (index, saved) in list.iter().enumerate() {
                    let item = &saved.individual;
                    lines.push(format!(
                        "{index}\t{}\t{}\tseed {}\t{}\t{}",
                        item.name,
                        item.species_name,
                        item.variation_seed,
                        item.age
                            .map(|age| format!("{age:.0} yr"))
                            .unwrap_or_else(|| format!("{:?}", item.stage)),
                        saved.path.display()
                    ));
                }
                if lines.is_empty() {
                    Ok(format!("No captured individuals in {}.", dir.display()))
                } else {
                    Ok(lines.join("\n"))
                }
            }
            "list_ecosystems" => {
                let dir = optional_str(args, "dir")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from(crate::tree::ecosystem_preset::ECOSYSTEM_DIR));
                let list = crate::tree::ecosystem_preset::all_presets(&dir);
                let lines: Vec<String> = list
                    .iter()
                    .map(|item| {
                        format!(
                            "{}\t{}\t{}\t{}",
                            item.preset.name,
                            if item.builtin { "built-in" } else { "saved" },
                            item.preset.description,
                            item.preset.mix_summary()
                        )
                    })
                    .collect();
                Ok(lines.join("\n"))
            }
            "save_ecosystem" => {
                let dir = optional_str(args, "dir")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from(crate::tree::ecosystem_preset::ECOSYSTEM_DIR));
                let mut preset = if let Some(name) = optional_str(args, "preset") {
                    crate::tree::ecosystem_preset::find_preset(&name, &dir)?
                } else if let Some(scene) = &self.scene {
                    let name =
                        optional_str(args, "name").unwrap_or_else(|| "Custom ecosystem".to_owned());
                    crate::tree::ecosystem_preset::EcosystemPreset::from_forest(
                        &name,
                        &scene.forest,
                    )
                } else {
                    crate::tree::ecosystem_preset::builtin("Oak woodland")
                        .ok_or_else(|| "No built-in ecosystem presets.".to_owned())?
                };
                if let Some(name) = optional_str(args, "name") {
                    preset.name = name;
                }
                if let Some(seed) = optional_u64(args, "seed")? {
                    preset.seed = seed;
                }
                let saved = if let Some(out) = optional_str(args, "out") {
                    let path = PathBuf::from(out);
                    crate::tree::ecosystem_preset::save_preset_to_path(&path, &preset)?;
                    path
                } else {
                    crate::tree::ecosystem_preset::save_preset(&dir, &preset)?
                };
                Ok(format!(
                    "Saved ecosystem preset “{}” to {} ({} species: {}).",
                    preset.name,
                    saved.display(),
                    preset.mix.len(),
                    preset.mix_summary()
                ))
            }
            "build_ecosystem" => {
                let query = optional_str(args, "preset")
                    .or_else(|| optional_str(args, "name"))
                    .ok_or_else(|| "Missing argument: preset.".to_owned())?;
                let dir = optional_str(args, "dir")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from(crate::tree::ecosystem_preset::ECOSYSTEM_DIR));
                let preset = crate::tree::ecosystem_preset::find_preset(&query, &dir)?;
                let seed = optional_u64(args, "seed")?;
                let forest = preset.build(seed)?;
                let count = crate::tree::forest::instances(&forest).len();
                let mut scene = SceneFile::new(
                    crate::model::TreeParams::default(),
                    crate::model::Materials::default(),
                    crate::model::Wind::default(),
                    crate::lod::LOD_COUNT,
                    1.0,
                );
                scene.mode = crate::tree::forest::SceneMode::Forest;
                scene.forest = forest.clone();
                let out = if let Some(out) =
                    optional_str(args, "out").or_else(|| optional_str(args, "path"))
                {
                    let path = PathBuf::from(out);
                    agent::save_to(&path, &scene)?;
                    self.scene_path = Some(path.clone());
                    format!(", saved to {}", path.display())
                } else {
                    String::new()
                };
                self.scene = Some(scene);
                Ok(format!(
                    "Built ecosystem “{}” with seed {}: {} trees across {} species ({}){}.",
                    preset.name,
                    forest.seed,
                    count,
                    forest.species.len(),
                    preset.mix_summary(),
                    out
                ))
            }
            "save_individual" | "capture_individual" => {
                let name =
                    optional_str(args, "name").unwrap_or_else(|| "Captured individual".to_owned());
                let dir = optional_str(args, "dir")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from(crate::tree::individual::INDIVIDUAL_DIR));
                let scene = self.scene.as_ref().ok_or_else(|| {
                    "No tree in memory. Call new_tree or load_scene first.".to_owned()
                })?;
                let individual = match optional_u64(args, "tree")? {
                    Some(index) => {
                        if !scene.mode.is_forest() {
                            return Err(
                                "The tree in memory is not a forest. Add a forest or omit tree."
                                    .to_owned(),
                            );
                        }
                        agent::capture_tree_from_scene(scene, index as usize, &name)?
                    }
                    None => agent::individual_from_scene(scene, &name),
                };
                let opened = individual.to_scene();
                let params = opened.effective_params();
                let mesh = crate::tree::generator::generate_level(&params, 0, opened.growth);
                let thumb = crate::preview::render_tree_materials(
                    &mesh,
                    &opened.seasonal_materials(),
                    176,
                    124,
                    mesh.bounds,
                );
                let path =
                    crate::tree::individual::save_individual(&dir, &individual, Some(&thumb))?;
                Ok(format!(
                    "Saved individual “{}” to {} ({} seed, {} sculpt dabs).",
                    individual.name,
                    path.display(),
                    individual.variation_seed,
                    individual.params.sculpt.len()
                ))
            }
            "open_individual" => {
                let (path, _) = resolve_individual(args)?;
                let individual = crate::tree::individual::load_individual(&path)?;
                let text = format!(
                    "Opened “{}”: {} · seed {} · {} sculpt dabs · {}",
                    individual.name,
                    if individual.species_name.trim().is_empty() {
                        "captured plant"
                    } else {
                        individual.species_name.as_str()
                    },
                    individual.variation_seed,
                    individual.params.sculpt.len(),
                    path.display()
                );
                self.scene = Some(individual.to_scene());
                self.scene_path = None;
                Ok(text)
            }
            "rename_individual" => {
                let new_name =
                    require_str(args, "new_name").or_else(|_| require_str(args, "newName"))?;
                let (path, _) = resolve_individual(args)?;
                let (new_path, individual) =
                    crate::tree::individual::rename_individual(&path, &new_name)?;
                Ok(format!(
                    "Renamed to “{}”: {}",
                    individual.name,
                    new_path.display()
                ))
            }
            "delete_individual" => {
                let (path, _) = resolve_individual(args)?;
                crate::tree::individual::delete_individual(&path)?;
                Ok(format!("Deleted {}.", path.display()))
            }
            "select_trees" => {
                let scene = self.scene.as_mut().ok_or_else(|| {
                    "No tree in memory. Call new_tree or load_scene first.".to_owned()
                })?;
                let keys = tree_keys_arg(args, &scene.forest)?;
                scene.forest.selected_trees = keys.clone();
                Ok(format!("Selected {} tree(s): {keys:?}.", keys.len()))
            }
            "regrow_trees" => {
                let scene = self.scene.as_mut().ok_or_else(|| {
                    "No tree in memory. Call new_tree or load_scene first.".to_owned()
                })?;
                let keys = tree_keys_arg(args, &scene.forest)?;
                let seed = optional_u64(args, "seed")?;
                for (position, key) in keys.iter().enumerate() {
                    let seed_offset = match seed {
                        Some(seed) => seed.wrapping_add(position as u64 * 1_000_003 + 1),
                        None => crate::tree::forest::next_regrow_seed(&scene.forest, *key),
                    };
                    scene
                        .forest
                        .tree_actions
                        .push(crate::tree::forest::TreeAction {
                            tree: *key,
                            kind: crate::tree::forest::TreeActionKind::Regrow { seed_offset },
                        });
                }
                Ok(format!(
                    "Regrew {} tree(s) with new seeds. Only those trees change.",
                    keys.len()
                ))
            }
            "swap_trees" => {
                let scene = self.scene.as_mut().ok_or_else(|| {
                    "No tree in memory. Call new_tree or load_scene first.".to_owned()
                })?;
                let keys = tree_keys_arg(args, &scene.forest)?;
                if let Some(id) = optional_str(args, "species_library")
                    .or_else(|| optional_str(args, "speciesLibrary"))
                {
                    let entry = crate::tree::library::find(&id).ok_or_else(|| {
                        format!("No library species named '{id}'. Use list_species.")
                    })?;
                    let definition = entry.species();
                    let name = definition.name.clone();
                    let extra = scene
                        .forest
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
                    let first = scene.forest.species.len().max(1) + extra;
                    for (offset, key) in keys.iter().enumerate() {
                        scene
                            .forest
                            .tree_actions
                            .push(crate::tree::forest::TreeAction {
                                tree: *key,
                                kind: crate::tree::forest::TreeActionKind::Swap {
                                    species: first + offset,
                                    name: name.clone(),
                                    definition: Some(definition.clone()),
                                },
                            });
                    }
                    Ok(format!("Swapped {} tree(s) to {name}.", keys.len()))
                } else if let Some(index) = optional_u64(args, "species_index")
                    .ok()
                    .flatten()
                    .or_else(|| optional_u64(args, "speciesIndex").ok().flatten())
                    .map(|value| value as usize)
                    .or_else(|| {
                        optional_string_or_number(args, "species").map(|value| value as usize)
                    })
                {
                    let entry = scene.forest.species.get(index).ok_or_else(|| {
                        format!(
                            "Species index {index} is out of range: the forest lists {} species.",
                            scene.forest.species.len()
                        )
                    })?;
                    let name = entry.label("Current tree");
                    for key in &keys {
                        scene
                            .forest
                            .tree_actions
                            .push(crate::tree::forest::TreeAction {
                                tree: *key,
                                kind: crate::tree::forest::TreeActionKind::Swap {
                                    species: index,
                                    name: name.clone(),
                                    definition: None,
                                },
                            });
                    }
                    Ok(format!("Swapped {} tree(s) to {name}.", keys.len()))
                } else {
                    Err("swap_trees needs species_library or species_index.".to_owned())
                }
            }
            "delete_trees" => {
                let scene = self.scene.as_mut().ok_or_else(|| {
                    "No tree in memory. Call new_tree or load_scene first.".to_owned()
                })?;
                let keys = tree_keys_arg(args, &scene.forest)?;
                for key in &keys {
                    scene
                        .forest
                        .tree_actions
                        .push(crate::tree::forest::TreeAction {
                            tree: *key,
                            kind: crate::tree::forest::TreeActionKind::Delete,
                        });
                }
                scene
                    .forest
                    .selected_trees
                    .retain(|key| !keys.contains(key));
                let left = crate::tree::forest::instances(&scene.forest).len();
                Ok(format!("Deleted {} tree(s); {left} remain.", keys.len()))
            }
            "age_trees" => {
                let scene = self.scene.as_mut().ok_or_else(|| {
                    "No tree in memory. Call new_tree or load_scene first.".to_owned()
                })?;
                let keys = tree_keys_arg(args, &scene.forest)?;
                let age = match args.get("age") {
                    None | Some(Value::Null) => None,
                    Some(_) => Some(crate::tree::growth::clamp_age(
                        optional_f32(args, "age")?.ok_or_else(|| "Cannot read age.".to_owned())?,
                        scene.forest.lifespan,
                    )),
                };
                for key in &keys {
                    scene
                        .forest
                        .tree_actions
                        .push(crate::tree::forest::TreeAction {
                            tree: *key,
                            kind: crate::tree::forest::TreeActionKind::Age { age },
                        });
                }
                Ok(match age {
                    Some(age) => format!("Set {} tree(s) to age {age:.1} years.", keys.len()),
                    None => format!("Cleared the age override on {} tree(s).", keys.len()),
                })
            }
            other => Err(format!(
                "Unknown tool '{other}'. Use list_presets, list_species, new_tree, set_param, get_params, export, render_preview, load_scene, save_scene, load_species, save_species, list_individuals, save_individual, open_individual, rename_individual, delete_individual, list_ecosystems, save_ecosystem, build_ecosystem, select_trees, regrow_trees, swap_trees, delete_trees or age_trees."
            )),
        }
    }

    /// The scene named by an optional `path` or `species` argument, or the one
    /// in memory.
    fn scene_for(&mut self, args: &Value) -> Result<&SceneFile, String> {
        let options = scene_options(args)?;
        if let Some(preset_path) = &options.preset_file {
            let preset = crate::reuse::load_setup_file(Path::new(preset_path))?;
            let mut scene = preset.to_scene()?;
            agent::apply_scene_options(&mut scene, &options)?;
            self.scene_path = Some(PathBuf::from(preset_path));
            self.scene = Some(scene);
            return Ok(self.scene.as_ref().expect("scene just set"));
        }
        if let Some(species_path) = optional_str(args, "species") {
            let path = PathBuf::from(&species_path);
            let scene = agent::scene_from_species_with(&path, &options)?;
            self.scene_path = Some(path);
            self.scene = Some(scene);
            return Ok(self.scene.as_ref().expect("scene just set"));
        }
        if let Some(path) = optional_str(args, "path").or_else(|| optional_str(args, "scene")) {
            let mut scene = scene::load_scene(Path::new(&path))?;
            agent::apply_scene_options(&mut scene, &options)?;
            self.scene_path = Some(PathBuf::from(path));
            self.scene = Some(scene);
            return Ok(self.scene.as_ref().expect("scene just set"));
        }
        let scene = self
            .scene
            .as_mut()
            .ok_or_else(|| "No tree in memory. Call new_tree or load_scene first.".to_owned())?;
        agent::apply_scene_options(scene, &options)?;
        Ok(scene)
    }
}

/// Read a shader colour from R,G,B text, #rrggbb or a three-number array.
fn optional_shader_colour(args: &Value, key: &str) -> Result<Option<[f32; 3]>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => agent::parse_shader_colour(text)
            .map(Some)
            .map_err(|e| format!("{e} ({key})")),
        Some(Value::Array(items)) if items.len() == 3 => {
            let mut out = [0.0f32; 3];
            for (index, item) in items.iter().enumerate() {
                out[index] = item
                    .as_f64()
                    .ok_or_else(|| format!("{key} channels must be numbers."))?
                    as f32;
            }
            Ok(Some(out.map(|c| c.clamp(0.0, 1.0))))
        }
        Some(_) => Err(format!("{key} must be R,G,B text, #rrggbb or [r,g,b].")),
    }
}

/// Read a list of tree indices (`trees` as "1,4" text or an array) and map
/// each display index to the stable tree key of the forest.
fn tree_keys_arg(
    args: &Value,
    forest: &crate::tree::forest::ForestParams,
) -> Result<Vec<u32>, String> {
    let instances = crate::tree::forest::instances(forest);
    let mut positions = Vec::new();
    match args.get("trees").or_else(|| args.get("indices")) {
        Some(Value::String(text)) => {
            for part in text.split(|c: char| c == ',' || c.is_whitespace()) {
                if part.trim().is_empty() {
                    continue;
                }
                positions.push(part.trim().parse::<usize>().map_err(|_| {
                    format!(
                        "Cannot read tree index '{part}'. Use whole numbers separated by commas."
                    )
                })?);
            }
        }
        Some(Value::Array(items)) => {
            for item in items {
                let index = item
                    .as_u64()
                    .ok_or_else(|| "Tree indices must be whole numbers.".to_owned())?;
                positions.push(index as usize);
            }
        }
        _ => {
            return Err(
                "Missing argument: trees. Give indices such as \"1,4,7\" or [1,4,7].".to_owned(),
            );
        }
    }
    if positions.is_empty() {
        return Err("Give at least one tree index in trees.".to_owned());
    }
    let mut keys = Vec::new();
    for position in positions {
        let instance = instances.get(position).ok_or_else(|| {
            format!(
                "Tree index {position} is out of range: the forest has {} trees (0 to {}).",
                instances.len(),
                instances.len().saturating_sub(1)
            )
        })?;
        if !keys.contains(&instance.index) {
            keys.push(instance.index);
        }
    }
    Ok(keys)
}

fn optional_string_or_number(args: &Value, key: &str) -> Option<u64> {
    match args.get(key) {
        Some(Value::Number(number)) => number.as_u64(),
        Some(Value::String(text)) => text.trim().parse().ok(),
        _ => None,
    }
}

fn resolve_individual(args: &Value) -> Result<(PathBuf, PathBuf), String> {
    let dir = optional_str(args, "dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(crate::tree::individual::INDIVIDUAL_DIR));
    let raw = optional_str(args, "path")
        .or_else(|| optional_str(args, "name"))
        .ok_or_else(|| "Missing argument: name or path.".to_owned())?;
    let direct = PathBuf::from(&raw);
    if direct.is_file() {
        return Ok((direct, dir));
    }
    let by_slug = crate::tree::individual::path_in(&dir, &raw);
    if by_slug.is_file() {
        return Ok((by_slug, dir));
    }
    if let Some(saved) = crate::tree::individual::saved_individuals(&dir)
        .into_iter()
        .find(|saved| saved.individual.name.eq_ignore_ascii_case(raw.trim()))
    {
        return Ok((saved.path, dir));
    }
    Err(format!(
        "No individual file '{raw}' and none named '{raw}' in {}.",
        dir.display()
    ))
}

fn scene_options(args: &Value) -> Result<agent::SceneOptions, String> {
    let mut options = agent::SceneOptions {
        wind: Default::default(),
        environment: Default::default(),
        ecosystem: Default::default(),
        competition: Default::default(),
        soil: Default::default(),
        snow: Default::default(),
        individual_capture: None,
        seed: optional_u64(args, "seed")?,
        species_library: optional_str(args, "species_library")
            .or(optional_str(args, "speciesLibrary")),
        variation_preset: optional_str(args, "variation_preset")
            .or(optional_str(args, "variationPreset")),
        variation_file: optional_str(args, "variation_file")
            .or(optional_str(args, "variationFile")),
        variation_amount: optional_f32(args, "variation_amount")?
            .or(optional_f32(args, "variationAmount")?),
        crown_spread: optional_f32(args, "crown_spread")?.or(optional_f32(args, "crownSpread")?),
        leaf_color: optional_f32(args, "leaf_color")?.or(optional_f32(args, "leafColor")?),
        mutation: optional_f32(args, "mutation")?,
        variation_seed: optional_u64(args, "variation_seed")
            .map_err(|e| format!("{e} (variation_seed)"))?
            .or(optional_u64(args, "variationSeed").map_err(|e| format!("{e} (variationSeed)"))?),
        individual: optional_u64(args, "individual")?,
        seed_mode: None,
        forest: None,
        forest_seed: optional_u64(args, "forest_seed")
            .map_err(|e| format!("{e} (forest_seed)"))?
            .or(optional_u64(args, "forestSeed").map_err(|e| format!("{e} (forestSeed)"))?),
        forest_count: None,
        forest_species: Vec::new(),
        forest_file: None,
        forest_density: None,
        forest_spacing: None,
        forest_cluster: None,
        forest_cluster_size: None,
        forest_tilt: None,
        lod_fade: None,
        forest_width: None,
        forest_depth: None,
        preset_file: None,
        season: None,
        season_amount: None,
        season_blend: None,
        season_blend_seconds: None,
        stage: None,
        stage_blend: None,
        stage_spread: None,
        age_spread: None,
        age: None,
        max_age: None,
        growth_rate: None,
        ground: None,
        ground_seed: None,
        ground_density: None,
        ground_height: None,
        ground_color: None,
        ground_patches: None,
        ground_clearings: None,
        leaf_translucency: None,
        subsurface: None,
        bark_bump: None,
        bark_wetness: None,
        material_variation: None,
        material_seed: None,
        look: None,
        ground_material_colour: None,
        grass_density: None,
        rock_scatter: None,
        shader_graph: None,
        shader_target: None,
        shader_preset: None,
        shader_colour: None,
        shader_roughness: None,
        shader_noise: None,
        bake_ao: None,
        bake_normal_map: None,
        bake_resolution: None,
        bake_strength: None,
        lod_materials: Vec::new(),
        roots: Default::default(),
    };
    if let Some(value) = optional_str(args, "season") {
        options.season = Some(crate::tree::season::Season::parse(&value).ok_or_else(|| {
            format!("Unknown season '{value}'. Use spring, summer, autumn or winter.")
        })?);
    }
    options.season_amount =
        optional_f32(args, "season_amount")?.or(optional_f32(args, "seasonAmount")?);
    options.season_blend =
        optional_f32(args, "season_blend")?.or(optional_f32(args, "seasonBlend")?);
    options.season_blend_seconds =
        optional_f32(args, "season_blend_seconds")?.or(optional_f32(args, "seasonBlendSeconds")?);
    if let Some(value) = optional_str(args, "stage") {
        options.stage = Some(
            crate::tree::growth::GrowthStage::parse(&value).ok_or_else(|| {
                format!("Unknown stage '{value}'. Use seedling, sapling, young, mature or old.")
            })?,
        );
    }
    options.stage_blend = optional_f32(args, "stage_blend")?.or(optional_f32(args, "stageBlend")?);
    options.stage_spread =
        optional_f32(args, "stage_spread")?.or(optional_f32(args, "stageSpread")?);
    options.age_spread =
        optional_f32_pair(args, "age_spread")?.or(optional_f32_pair(args, "ageSpread")?);
    options.age = optional_f32(args, "age")?;
    options.max_age = optional_f32(args, "max_age")?.or(optional_f32(args, "maxAge")?);
    options.growth_rate = optional_f32(args, "growth_rate")?.or(optional_f32(args, "growthRate")?);
    if let Some(value) = args.get("ground") {
        options.ground = Some(match value {
            Value::Bool(flag) => *flag,
            Value::Number(number) => number.as_u64().is_some_and(|n| n != 0),
            Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
                "on" | "true" | "1" | "yes" => true,
                "off" | "false" | "0" | "no" => false,
                other => return Err(format!("ground must be true or false, not {other}.")),
            },
            Value::Null => false,
            _ => return Err("ground must be true or false.".to_owned()),
        });
    }
    options.ground_seed = optional_u64(args, "ground_seed")
        .map_err(|e| format!("{e} (ground_seed)"))?
        .or(optional_u64(args, "groundSeed").map_err(|e| format!("{e} (groundSeed)"))?);
    options.ground_density =
        optional_f32(args, "ground_density")?.or(optional_f32(args, "groundDensity")?);
    options.ground_height =
        optional_f32(args, "ground_height")?.or(optional_f32(args, "groundHeight")?);
    options.ground_color =
        optional_f32(args, "ground_color")?.or(optional_f32(args, "groundColor")?);
    options.ground_patches =
        optional_f32(args, "ground_patches")?.or(optional_f32(args, "groundPatches")?);
    options.ground_clearings =
        optional_f32(args, "ground_clearings")?.or(optional_f32(args, "groundClearings")?);
    options.leaf_translucency =
        optional_f32(args, "leaf_translucency")?.or(optional_f32(args, "leafTranslucency")?);
    options.subsurface = optional_f32(args, "subsurface")?;
    options.bark_bump = optional_f32(args, "bark_bump")?.or(optional_f32(args, "barkBump")?);
    options.bark_wetness =
        optional_f32(args, "bark_wetness")?.or(optional_f32(args, "barkWetness")?);
    options.material_variation =
        optional_f32(args, "material_variation")?.or(optional_f32(args, "materialVariation")?);
    options.material_seed =
        optional_u64(args, "material_seed").map_err(|e| format!("{e} (material_seed)"))?;
    if options.material_seed.is_none() {
        options.material_seed =
            optional_u64(args, "materialSeed").map_err(|e| format!("{e} (materialSeed)"))?;
    }
    // Lighting and look: the same values as the CLI flags, snake_case or
    // camelCase. Time of day and sky presets apply first, then the values.
    {
        let mut look = crate::tree::look::Look::default();
        let mut look_set = false;
        if let Some(value) = optional_f32(args, "time_of_day")?.or(optional_f32(args, "timeOfDay")?)
        {
            look.time_of_day = value;
            look.apply_time_of_day();
            look_set = true;
        }
        if let Some(value) = optional_str(args, "sky_preset")
            .or_else(|| optional_str(args, "skyPreset"))
            .or_else(|| optional_str(args, "sky-preset"))
        {
            look.apply_sky_preset(crate::tree::look::SkyPreset::parse(&value).ok_or_else(
                || {
                    format!(
                        "Unknown sky_preset '{value}'. Use clear, golden_hour, overcast, jungle, studio or night."
                    )
                },
            )?);
            look_set = true;
        }
        if let Some(value) = optional_str(args, "backdrop") {
            look.backdrop = crate::tree::look::LookBackdrop::parse(&value).ok_or_else(|| {
                format!(
                    "Unknown backdrop '{value}'. Use sky_gradient, studio_neutral or dark_viewport."
                )
            })?;
            look_set = true;
        }
        macro_rules! look_num {
            ($field:ident, $snake:literal, $camel:literal) => {
                if let Some(value) = optional_f32(args, $snake)?.or(optional_f32(args, $camel)?) {
                    look.$field = value;
                    look_set = true;
                }
            };
        }
        look_num!(sun_elevation, "sun_elevation", "sunElevation");
        look_num!(sun_azimuth, "sun_azimuth", "sunAzimuth");
        look_num!(sun_intensity, "sun_intensity", "sunIntensity");
        look_num!(sun_softness, "sun_softness", "sunSoftness");
        look_num!(sky_brightness, "sky_brightness", "skyBrightness");
        look_num!(ambient_intensity, "ambient_intensity", "ambientIntensity");
        look_num!(exposure, "exposure", "exposure");
        look_num!(contrast, "contrast", "contrast");
        look_num!(gamma, "gamma", "gamma");
        look_num!(saturation, "saturation", "saturation");
        look_num!(shadow_strength, "shadow_strength", "shadowStrength");
        look_num!(shadow_softness, "shadow_softness", "shadowSoftness");
        look_num!(fog_density, "fog_density", "fogDensity");
        look_num!(fog_height, "fog_height", "fogHeight");
        look_num!(fog_falloff, "fog_falloff", "fogFalloff");
        look_num!(fog_distance, "fog_distance", "fogDistance");
        look_num!(light_shafts, "light_shafts", "lightShafts");
        look_num!(light_shaft_length, "light_shaft_length", "lightShaftLength");
        look_num!(light_shaft_width, "light_shaft_width", "lightShaftWidth");
        macro_rules! look_colour {
            ($field:ident, $snake:literal, $camel:literal) => {
                for key in [$snake, $camel] {
                    if let Some(colour) = optional_shader_colour(args, key)? {
                        look.$field = colour;
                        look_set = true;
                    }
                }
            };
        }
        look_colour!(sun_colour, "sun_colour", "sunColour");
        look_colour!(sun_colour, "sun_color", "sunColor");
        look_colour!(sky_colour, "sky_colour", "skyColour");
        look_colour!(sky_colour, "sky_color", "skyColor");
        look_colour!(horizon_colour, "horizon_colour", "horizonColour");
        look_colour!(horizon_colour, "horizon_color", "horizonColor");
        look_colour!(light_shaft_colour, "light_shaft_colour", "lightShaftColour");
        look_colour!(light_shaft_colour, "light_shaft_color", "lightShaftColor");
        look_colour!(ambient_colour, "ambient_colour", "ambientColour");
        look_colour!(ambient_colour, "ambient_color", "ambientColor");
        look_colour!(ground_bounce, "ground_bounce", "groundBounce");
        look_colour!(fog_colour, "fog_colour", "fogColour");
        look_colour!(fog_colour, "fog_color", "fogColor");
        if look_set {
            options.look = Some(look);
        }
        if let Some(colour) = optional_shader_colour(args, "ground_material_colour")?
            .or(optional_shader_colour(args, "groundMaterialColour")?)
            .or(optional_shader_colour(args, "ground_material_color")?)
            .or(optional_shader_colour(args, "groundMaterialColor")?)
        {
            options.ground_material_colour = Some(colour);
        }
        options.grass_density =
            optional_f32(args, "grass_density")?.or(optional_f32(args, "grassDensity")?);
        options.rock_scatter =
            optional_f32(args, "rock_scatter")?.or(optional_f32(args, "rockScatter")?);
    }
    // Node shader graph options: a preset, a graph file, a target material and
    // value tweaks, the same names as the CLI flags in snake_case or camelCase.
    options.shader_graph = optional_str(args, "shader_graph")
        .or_else(|| optional_str(args, "shaderGraph"))
        .or_else(|| optional_str(args, "shader-graph"));
    if let Some(value) = optional_str(args, "shader_target")
        .or_else(|| optional_str(args, "shaderTarget"))
        .or_else(|| optional_str(args, "shader-target"))
    {
        options.shader_target = Some(
            crate::tree::shader::ShaderTarget::parse(&value).ok_or_else(|| {
                format!("Unknown shader_target '{value}'. Use bark, leaf or snow.")
            })?,
        );
    }
    if let Some(value) = optional_str(args, "shader_preset")
        .or_else(|| optional_str(args, "shaderPreset"))
        .or_else(|| optional_str(args, "shader-preset"))
    {
        options.shader_preset = Some(
            crate::tree::shader::ShaderTarget::parse(&value).ok_or_else(|| {
                format!("Unknown shader_preset '{value}'. Use bark, leaf or snow.")
            })?,
        );
    }
    for key in [
        "shader_colour",
        "shader_color",
        "shaderColour",
        "shaderColor",
    ] {
        if let Some(colour) = optional_shader_colour(args, key)? {
            options.shader_colour = Some(colour);
        }
    }
    options.shader_roughness =
        optional_f32(args, "shader_roughness")?.or(optional_f32(args, "shaderRoughness")?);
    options.shader_noise =
        optional_f32(args, "shader_noise")?.or(optional_f32(args, "shaderNoise")?);
    for key in ["bake_ao", "bakeAo"] {
        if let Some(flag) = optional_bool(args, key)? {
            options.bake_ao = Some(flag);
        }
    }
    for key in [
        "bake_normal_map",
        "bakeNormalMap",
        "bake_normals",
        "bakeNormals",
    ] {
        if let Some(flag) = optional_bool(args, key)? {
            options.bake_normal_map = Some(flag);
        }
    }
    if let Some(value) =
        optional_f32(args, "bake_resolution")?.or(optional_f32(args, "bakeResolution")?)
    {
        options.bake_resolution = Some(value.clamp(64.0, 1024.0) as u32);
    }
    options.bake_strength =
        optional_f32(args, "bake_strength")?.or(optional_f32(args, "bakeStrength")?);
    if let Some(value) = args
        .get("lod_materials")
        .or_else(|| args.get("lodMaterials"))
        .filter(|value| !value.is_null())
    {
        options.lod_materials = parse_lod_materials_arg(value)?;
    }
    if let Some(value) = args.get("roots") {
        options.roots.on = Some(match value {
            Value::Bool(flag) => *flag,
            Value::Number(number) => number.as_u64().is_some_and(|n| n != 0),
            Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
                "on" | "true" | "1" | "yes" => true,
                "off" | "false" | "0" | "no" => false,
                other => return Err(format!("roots must be true or false, not {other}.")),
            },
            Value::Null => false,
            _ => return Err("roots must be true or false.".to_owned()),
        });
    }
    if let Some(levels) = optional_u64(args, "root_levels")? {
        options.roots.levels = Some(levels.min(u32::MAX as u64) as u32);
    }
    options.roots.spread = optional_f32(args, "root_spread")?;
    options.roots.depth = optional_f32(args, "root_depth")?;
    options.roots.spread_angle = optional_f32(args, "root_spread_angle")?;
    options.roots.length_ratio = optional_f32(args, "root_length_ratio")?;
    options.roots.ground_depth = optional_f32(args, "root_ground_depth")?;
    if let Some(value) = args.get("root_obstacles") {
        let items = value
            .as_array()
            .ok_or_else(|| "root_obstacles must be a list of objects.".to_owned())?;
        for item in items {
            let center = item.get("center").and_then(Value::as_array);
            let x = center
                .and_then(|c| c.first())
                .and_then(Value::as_f64)
                .or_else(|| item.get("x").and_then(Value::as_f64))
                .ok_or_else(|| "Each root obstacle needs a center [x, z].".to_owned())?;
            let z = center
                .and_then(|c| c.get(1))
                .and_then(Value::as_f64)
                .or_else(|| item.get("z").and_then(Value::as_f64))
                .ok_or_else(|| "Each root obstacle needs a center [x, z].".to_owned())?;
            let radius = item
                .get("radius")
                .and_then(Value::as_f64)
                .ok_or_else(|| "Each root obstacle needs a radius.".to_owned())?;
            let height = item.get("height").and_then(Value::as_f64).unwrap_or(1.0);
            options.roots.obstacles.push(crate::model::RootObstacle {
                center: [x as f32, z as f32],
                radius: radius as f32,
                height: height as f32,
            });
        }
    }
    for (prefix, target) in [
        ("root_tap", &mut options.roots.tap),
        ("root_lateral", &mut options.roots.lateral),
        ("root_fine", &mut options.roots.fine),
    ] {
        let key = format!("{prefix}_count");
        if let Some(count) = optional_u64(args, &key)? {
            target.count = Some(count.min(u32::MAX as u64) as u32);
        }
        for (field, slot) in [
            ("angle", &mut target.angle),
            ("taper", &mut target.taper),
            ("spread", &mut target.spread),
            ("depth", &mut target.depth),
        ] {
            let key = format!("{prefix}_{field}");
            if let Some(value) = optional_f32(args, &key)? {
                *slot = Some(value);
            }
        }
    }
    options.wind.gust_strength = optional_f32(args, "gust_strength")?;
    options.wind.gust_length = optional_f32(args, "gust_length")?;
    options.wind.gust_speed = optional_f32(args, "gust_speed")?;
    if let Some(value) = args.get("wind_zones") {
        let items = value
            .as_array()
            .ok_or_else(|| "wind_zones must be a list of objects.".to_owned())?;
        for item in items {
            let zone = item.get("zone").and_then(Value::as_str).ok_or_else(|| {
                "Each wind_zones entry needs a zone name: trunk, leaves or branch1 to branch4."
                    .to_owned()
            })?;
            options.wind.zones.push((
                zone.to_ascii_lowercase(),
                optional_f32(item, "sway")?,
                optional_f32(item, "flutter")?,
                optional_f32(item, "phase")?,
            ));
        }
    }
    // Environment-aware growth: terrain, surface, light and obstacles.
    for key in ["environment", "env_on"] {
        if let Some(value) = args.get(key) {
            options.environment.on = Some(mcp_flag(value, key)?);
        }
    }
    if let Some(value) =
        optional_str(args, "env_terrain").or_else(|| optional_str(args, "envTerrain"))
    {
        options.environment.terrain = Some(
            crate::tree::environment::TerrainSource::parse(&value).ok_or_else(|| {
                format!("env_terrain must be flat, procedural or image, not {value}.")
            })?,
        );
    }
    options.environment.heightmap =
        optional_str(args, "env_heightmap").or_else(|| optional_str(args, "envHeightmap"));
    if let Some(value) =
        optional_str(args, "env_surface").or_else(|| optional_str(args, "envSurface"))
    {
        options.environment.surface = Some(
            crate::tree::environment::SurfaceKind::parse(&value).ok_or_else(|| {
                format!("env_surface must be soil, rock, sand or snow, not {value}.")
            })?,
        );
    }
    for (keys, slot) in [
        (
            ["env_height_scale", "envHeightScale"],
            &mut options.environment.height_scale,
        ),
        (
            ["env_map_size", "envMapSize"],
            &mut options.environment.map_size,
        ),
        (
            ["env_wavelength", "envWavelength"],
            &mut options.environment.wavelength,
        ),
        (
            ["env_rock_slope", "envRockSlope"],
            &mut options.environment.rock_slope,
        ),
        (
            ["env_snow_line", "envSnowLine"],
            &mut options.environment.snow_line,
        ),
        (
            ["env_sand_level", "envSandLevel"],
            &mut options.environment.sand_level,
        ),
        (
            ["env_slope_limit", "envSlopeLimit"],
            &mut options.environment.slope_limit,
        ),
        (
            ["env_temperature", "envTemperature"],
            &mut options.environment.temperature,
        ),
        (
            ["env_snow_shorten", "envSnowShorten"],
            &mut options.environment.snow_shorten,
        ),
        (
            ["env_light_strength", "envLightStrength"],
            &mut options.environment.light_strength,
        ),
        (
            ["env_sun_azimuth", "envSunAzimuth"],
            &mut options.environment.sun_azimuth,
        ),
        (
            ["env_sun_elevation", "envSunElevation"],
            &mut options.environment.sun_elevation,
        ),
    ] {
        if let Some(value) = optional_f32(args, keys[0])?.or(optional_f32(args, keys[1])?) {
            *slot = Some(value);
        }
    }
    if let Some(value) = args.get("env_light").or_else(|| args.get("envLight")) {
        options.environment.light_on = Some(mcp_flag(value, "env_light")?);
    }
    if let Some(value) = args
        .get("env_obstacle_bend")
        .or_else(|| args.get("envObstacleBend"))
    {
        options.environment.obstacle_bend = Some(mcp_flag(value, "env_obstacle_bend")?);
    }
    // Ecosystem distribution: elevation band, slope limit, moisture, mask,
    // exclusions and competition spacing.
    for key in ["eco", "ecosystem"] {
        if let Some(value) = args.get(key) {
            options.ecosystem.on = Some(mcp_flag(value, key)?);
        }
    }
    for (keys, slot) in [
        (
            ["eco_elevation_min", "ecoElevationMin"],
            &mut options.ecosystem.elevation_min,
        ),
        (
            ["eco_elevation_max", "ecoElevationMax"],
            &mut options.ecosystem.elevation_max,
        ),
        (
            ["eco_slope_limit", "ecoSlopeLimit"],
            &mut options.ecosystem.slope_limit,
        ),
        (
            ["eco_moisture_min", "ecoMoistureMin"],
            &mut options.ecosystem.moisture_min,
        ),
        (
            ["eco_moisture_max", "ecoMoistureMax"],
            &mut options.ecosystem.moisture_max,
        ),
        (
            ["eco_spacing", "ecoSpacing"],
            &mut options.ecosystem.spacing,
        ),
    ] {
        if let Some(value) = optional_f32(args, keys[0])?.or(optional_f32(args, keys[1])?) {
            *slot = Some(value);
        }
    }
    options.ecosystem.moisture_map =
        optional_str(args, "eco_moisture_map").or_else(|| optional_str(args, "ecoMoistureMap"));
    options.ecosystem.mask =
        optional_str(args, "eco_mask").or_else(|| optional_str(args, "ecoMask"));
    // Competition over time: same-layer shade, slower growth and die-out.
    for key in ["competition", "competition_on", "competitionOn"] {
        if let Some(value) = args.get(key) {
            options.competition.on = Some(mcp_flag(value, key)?);
        }
    }
    for (keys, slot) in [
        (
            ["competition_strength", "competitionStrength"],
            &mut options.competition.strength,
        ),
        (
            ["competition_shading", "competitionShading"],
            &mut options.competition.shading,
        ),
        (
            ["competition_die_out", "competitionDieOut"],
            &mut options.competition.die_out,
        ),
        (
            ["competition_tolerance", "competitionTolerance"],
            &mut options.competition.tolerance,
        ),
    ] {
        if let Some(value) = optional_f32(args, keys[0])?.or(optional_f32(args, keys[1])?) {
            *slot = Some(value);
        }
    }
    // Soil and water fields under the forest.
    for key in ["soil", "soil_on", "soilOn"] {
        if let Some(value) = args.get(key) {
            options.soil.on = Some(mcp_flag(value, key)?);
        }
    }
    if let Some(value) = optional_u64(args, "soil_seed")?.or(optional_u64(args, "soilSeed")?) {
        options.soil.seed = Some(value);
    }
    for (keys, slot) in [
        (["soil_scale", "soilScale"], &mut options.soil.scale),
        (
            ["soil_depth_min", "soilDepthMin"],
            &mut options.soil.depth_min,
        ),
        (
            ["soil_depth_max", "soilDepthMax"],
            &mut options.soil.depth_max,
        ),
        (
            ["soil_quality_min", "soilQualityMin"],
            &mut options.soil.quality_min,
        ),
        (
            ["soil_quality_max", "soilQualityMax"],
            &mut options.soil.quality_max,
        ),
        (
            ["soil_water_min", "soilWaterMin"],
            &mut options.soil.water_min,
        ),
        (
            ["soil_water_max", "soilWaterMax"],
            &mut options.soil.water_max,
        ),
    ] {
        if let Some(value) = optional_f32(args, keys[0])?.or(optional_f32(args, keys[1])?) {
            *slot = Some(value);
        }
    }
    options.soil.depth_map =
        optional_str(args, "soil_depth_map").or_else(|| optional_str(args, "soilDepthMap"));
    options.soil.quality_map =
        optional_str(args, "soil_quality_map").or_else(|| optional_str(args, "soilQualityMap"));
    options.soil.water_map =
        optional_str(args, "soil_water_map").or_else(|| optional_str(args, "soilWaterMap"));
    // Snow load: switch and load amount.
    for key in ["snow", "snow_on", "snowOn"] {
        if let Some(value) = args.get(key) {
            options.snow.on = Some(mcp_flag(value, key)?);
        }
    }
    if let Some(value) = optional_f32(args, "snow_load")?.or(optional_f32(args, "snowLoad")?) {
        options.snow.load = Some(value.clamp(0.0, 1.0));
    }
    for key in ["eco_exclusions", "ecoExclusions", "exclusions"] {
        if let Some(value) = args.get(key) {
            let items = value
                .as_array()
                .ok_or_else(|| "eco_exclusions must be a list of areas.".to_owned())?;
            for item in items {
                let center = item.get("center").and_then(Value::as_array);
                let x = center
                    .and_then(|c| c.first())
                    .and_then(Value::as_f64)
                    .or_else(|| item.get("x").and_then(Value::as_f64))
                    .ok_or_else(|| "Each exclusion needs a center [x, z].".to_owned())?;
                let z = center
                    .and_then(|c| c.get(1))
                    .and_then(Value::as_f64)
                    .or_else(|| item.get("z").and_then(Value::as_f64))
                    .ok_or_else(|| "Each exclusion needs a center [x, z].".to_owned())?;
                let shape = item
                    .get("shape")
                    .or_else(|| item.get("kind"))
                    .and_then(Value::as_str)
                    .unwrap_or(if item.get("radius").is_some() {
                        "circle"
                    } else {
                        "rect"
                    });
                if shape == "circle" {
                    let radius = item
                        .get("radius")
                        .and_then(Value::as_f64)
                        .ok_or_else(|| "A circle exclusion needs a radius.".to_owned())?;
                    options
                        .ecosystem
                        .exclusions
                        .push(crate::tree::ecosystem::Exclusion::Circle {
                            center: [x as f32, z as f32],
                            radius: radius as f32,
                        });
                } else {
                    let size = item.get("size").and_then(Value::as_array);
                    let width = size
                        .and_then(|s| s.first())
                        .and_then(Value::as_f64)
                        .or_else(|| item.get("width").and_then(Value::as_f64))
                        .ok_or_else(|| {
                            "A rect exclusion needs a size [width, depth].".to_owned()
                        })?;
                    let depth = size
                        .and_then(|s| s.get(1))
                        .and_then(Value::as_f64)
                        .or_else(|| item.get("depth").and_then(Value::as_f64))
                        .ok_or_else(|| {
                            "A rect exclusion needs a size [width, depth].".to_owned()
                        })?;
                    options
                        .ecosystem
                        .exclusions
                        .push(crate::tree::ecosystem::Exclusion::Rect {
                            center: [x as f32, z as f32],
                            size: [width as f32, depth as f32],
                        });
                }
            }
            break;
        }
    }
    if options.variation_seed.is_none() {
        options.variation_seed =
            optional_u64(args, "variation-seed").map_err(|e| format!("{e} (variation-seed)"))?;
    }
    if let Some(value) = optional_str(args, "seed_mode").or_else(|| optional_str(args, "seed-mode"))
    {
        options.seed_mode = Some(
            SeedMode::from_id(&value)
                .ok_or_else(|| format!("seed_mode must be fixed or random, not {value}."))?,
        );
    }
    if let Some(value) = args.get("forest") {
        options.forest = Some(match value {
            Value::Bool(flag) => *flag,
            Value::Number(number) => number.as_u64().is_some_and(|n| n != 0),
            Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
                "on" | "true" | "1" | "yes" => true,
                "off" | "false" | "0" | "no" => false,
                other => return Err(format!("forest must be true or false, not {other}.")),
            },
            Value::Null => false,
            _ => return Err("forest must be true or false.".to_owned()),
        });
    }
    if let Some(value) = optional_u64(args, "forest_count")
        .map_err(|e| format!("{e} (forest_count)"))?
        .or(optional_u64(args, "forestCount").map_err(|e| format!("{e} (forestCount)"))?)
    {
        options.forest_count = Some(value.min(255_000_000u64) as u32);
    }
    for key in ["forest_species", "forestSpecies", "species_list"] {
        if let Some(value) = args.get(key) {
            options.forest_species = parse_forest_species_list(value)?;
            if !options.forest_species.is_empty() {
                options.forest = Some(true);
            }
            break;
        }
    }
    options.forest_file =
        optional_str(args, "forest_file").or_else(|| optional_str(args, "forestFile"));
    if let Some(path) = &options.forest_file {
        options.forest = Some(true);
        let _ = path;
    }
    options.forest_density =
        optional_f32(args, "forest_density")?.or(optional_f32(args, "forestDensity")?);
    options.forest_spacing =
        optional_f32(args, "forest_spacing")?.or(optional_f32(args, "forestSpacing")?);
    options.forest_cluster =
        optional_f32(args, "forest_cluster")?.or(optional_f32(args, "forestCluster")?);
    options.forest_cluster_size =
        optional_f32(args, "forest_cluster_size")?.or(optional_f32(args, "forestClusterSize")?);
    options.forest_tilt = optional_f32(args, "forest_tilt")?.or(optional_f32(args, "forestTilt")?);
    options.lod_fade = optional_f32(args, "lod_fade")?.or(optional_f32(args, "lodFade")?);
    options.forest_width =
        optional_f32(args, "forest_width")?.or(optional_f32(args, "forestWidth")?);
    options.forest_depth =
        optional_f32(args, "forest_depth")?.or(optional_f32(args, "forestDepth")?);
    options.preset_file =
        optional_str(args, "preset_file").or_else(|| optional_str(args, "presetFile"));
    Ok(options)
}

/// Read an on/off value from MCP arguments.
fn mcp_flag(value: &Value, key: &str) -> Result<bool, String> {
    match value {
        Value::Bool(flag) => Ok(*flag),
        Value::Number(number) => Ok(number.as_u64().is_some_and(|n| n != 0)),
        Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
            "on" | "true" | "1" | "yes" => Ok(true),
            "off" | "false" | "0" | "no" => Ok(false),
            other => Err(format!("{key} must be true or false, not {other}.")),
        },
        Value::Null => Ok(false),
        _ => Err(format!("{key} must be true or false.")),
    }
}

/// A bake switch given either as a JSON bool or as on/off text.
fn bake_flag(args: &Value, key: &str) -> Result<Option<bool>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(flag)) => Ok(Some(*flag)),
        Some(Value::String(text)) => match text.trim().to_ascii_lowercase().as_str() {
            "on" | "true" | "1" => Ok(Some(true)),
            "off" | "false" | "0" => Ok(Some(false)),
            other => Err(format!(
                "Argument {key} must be true or false, not '{other}'."
            )),
        },
        Some(_) => Err(format!("Argument {key} must be true or false.")),
    }
}

fn optional_f32_pair(args: &Value, key: &str) -> Result<Option<[f32; 2]>, String> {
    let bad = || format!("Argument {key} must be two numbers [min, max] in years.");
    let pair = match args.get(key) {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Array(_)) => args.get(key).cloned().unwrap_or(Value::Null),
        Some(Value::String(text)) => {
            let (low, high) = text.split_once(',').ok_or_else(bad)?;
            let low = low.trim().parse::<f32>().map_err(|_| bad())?;
            let high = high.trim().parse::<f32>().map_err(|_| bad())?;
            Value::Array(vec![Value::from(low), Value::from(high)])
        }
        Some(_) => return Err(bad()),
    };
    let Value::Array(items) = pair else {
        return Err(bad());
    };
    if items.len() != 2 {
        return Err(bad());
    }
    let mut out = [0.0f32; 2];
    for (index, item) in items.iter().enumerate() {
        let Some(number) = item.as_f64().filter(|value| value.is_finite()) else {
            return Err(bad());
        };
        out[index] = number as f32;
    }
    Ok(Some(out))
}

/// Parse per-LOD material overrides from an MCP argument: an object keyed by
/// LOD level, or an array of entries with a `level` field.
fn parse_lod_materials_arg(
    value: &Value,
) -> Result<Vec<(usize, crate::tree::lod_materials::LodMaterial)>, String> {
    let entries: Vec<(usize, &Value)> = match value {
        Value::Object(map) => map
            .iter()
            .map(|(key, entry)| {
                let level = key
                    .trim()
                    .trim_start_matches("lod")
                    .parse::<usize>()
                    .map_err(|_| format!("LOD material key '{key}' must be a level 0 to 3."))?;
                Ok((level, entry))
            })
            .collect::<Result<Vec<_>, String>>()?,
        Value::Array(list) => list
            .iter()
            .map(|entry| {
                let level = entry
                    .get("level")
                    .and_then(|level| {
                        level
                            .as_u64()
                            .or_else(|| level.as_str().and_then(|text| text.parse().ok()))
                    })
                    .ok_or_else(|| {
                        "Each lod_materials array entry needs a level 0 to 3.".to_owned()
                    })? as usize;
                Ok((level, entry))
            })
            .collect::<Result<Vec<_>, String>>()?,
        _ => return Err("lod_materials must be an object keyed by level or an array.".to_owned()),
    };
    let mut out: Vec<(usize, crate::tree::lod_materials::LodMaterial)> = Vec::new();
    let colour = |entry: &Value, key: &str| -> Result<Option<[f32; 3]>, String> {
        let Some(value) = entry.get(key).filter(|value| !value.is_null()) else {
            return Ok(None);
        };
        match value {
            Value::String(text) => agent::parse_shader_colour(text).map(Some),
            Value::Array(list) if list.len() == 3 => {
                let mut rgb = [0.0f32; 3];
                for (slot, channel) in rgb.iter_mut().enumerate() {
                    *channel = list[slot]
                        .as_f64()
                        .map(|v| v as f32)
                        .ok_or_else(|| format!("lod_materials {key} needs three numbers."))?;
                }
                Ok(Some(rgb))
            }
            _ => Err(format!("lod_materials {key} must be R,G,B or #rrggbb.")),
        }
    };
    for (level, entry) in entries {
        if level >= crate::tree::lod_materials::LOD_MATERIAL_COUNT {
            return Err(format!("LOD level {level} is out of range; use 0 to 3."));
        }
        let mut parsed = crate::tree::lod_materials::LodMaterial::default();
        parsed.bark_color = match colour(entry, "bark_color")? {
            Some(value) => Some(value),
            None => colour(entry, "barkColor")?,
        };
        parsed.leaf_color = match colour(entry, "leaf_color")? {
            Some(value) => Some(value),
            None => colour(entry, "leafColor")?,
        };
        parsed.billboard_tint = match colour(entry, "billboard_tint")? {
            Some(value) => Some(value),
            None => colour(entry, "billboardTint")?,
        };
        parsed.roughness = optional_f32(entry, "roughness")?;
        if let Some(cards) =
            optional_f32(entry, "leaf_cards")?.or(optional_f32(entry, "leafCards")?)
        {
            parsed.leaf_cards = Some(cards.round().clamp(1.0, 4.0) as u32);
        }
        if let Some(source) =
            optional_str(entry, "bake_source").or_else(|| optional_str(entry, "bakeSource"))
        {
            parsed.bake_source = crate::tree::lod_materials::LodBakeSource::parse(&source)
                .ok_or_else(|| format!("Unknown bake_source '{source}'. Use own or lod0."))?;
        }
        parsed = parsed.clamped();
        out.push((level, parsed));
    }
    Ok(out)
}

fn optional_bool(args: &Value, key: &str) -> Result<Option<bool>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(flag)) => Ok(Some(*flag)),
        Some(Value::Number(number)) => number
            .as_f64()
            .map(|value| Some(value != 0.0))
            .ok_or_else(|| format!("Argument {key} must be true or false.")),
        Some(Value::String(text)) => match text.trim().to_ascii_lowercase().as_str() {
            "on" | "true" | "1" | "yes" => Ok(Some(true)),
            "off" | "false" | "0" | "no" => Ok(Some(false)),
            _ => Err(format!("Argument {key} must be true or false.")),
        },
        Some(_) => Err(format!("Argument {key} must be true or false.")),
    }
}

fn optional_f32(args: &Value, key: &str) -> Result<Option<f32>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => number
            .as_f64()
            .filter(|value| value.is_finite())
            .map(|value| Some(value as f32))
            .ok_or_else(|| format!("Argument {key} must be a number.")),
        Some(Value::String(text)) => text
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|value| value.is_finite())
            .map(Some)
            .ok_or_else(|| format!("Argument {key} must be a number.")),
        Some(_) => Err(format!("Argument {key} must be a number.")),
    }
}

fn parse_forest_species_list(value: &Value) -> Result<Vec<ForestSpecies>, String> {
    let entries: Vec<&Value> = match value {
        Value::Array(list) => list.iter().collect(),
        Value::String(_) | Value::Object(_) => vec![value],
        Value::Null => Vec::new(),
        _ => {
            return Err(
                "forest_species must be a list of species files or {species, share} objects."
                    .to_owned(),
            );
        }
    };
    let mut out = Vec::with_capacity(entries.len());
    for entry in entries {
        match entry {
            Value::String(text) => {
                let text = text.trim();
                if text.is_empty() {
                    continue;
                }
                let (path, share) = match text.rsplit_once(':') {
                    Some((path, share)) if !path.trim().is_empty() => {
                        match share.trim().parse::<f32>() {
                            Ok(number) if number.is_finite() => (path.trim(), number),
                            _ => (text, 1.0),
                        }
                    }
                    _ => (text, 1.0),
                };
                out.push(ForestSpecies::from_file(path, share));
            }
            Value::Object(map) => {
                let path = map
                    .get("species")
                    .or_else(|| map.get("path"))
                    .or_else(|| map.get("file"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned();
                let share = map
                    .get("share")
                    .or_else(|| map.get("weight"))
                    .and_then(Value::as_f64)
                    .unwrap_or(1.0) as f32;
                let mut species = ForestSpecies::from_file(&path, share);
                if let Some(name) = map.get("name").and_then(Value::as_str) {
                    species.name = name.to_owned();
                }
                if let Some(value) = map.get("scale_min").and_then(Value::as_f64) {
                    species.scale_min = value as f32;
                }
                if let Some(value) = map.get("scale_max").and_then(Value::as_f64) {
                    species.scale_max = value as f32;
                }
                if let Some(value) = map.get("lod").and_then(Value::as_u64) {
                    species.lod = value.min(u32::MAX as u64) as u32;
                }
                if let Some(value) = map.get("billboards").and_then(Value::as_bool) {
                    species.billboards = value;
                }
                if let Some(tint) = map.get("tint").and_then(Value::as_array) {
                    for (slot, value) in tint.iter().take(3).enumerate() {
                        if let Some(number) = value.as_f64() {
                            species.tint[slot] = number as f32;
                        }
                    }
                }
                out.push(species);
            }
            _ => {
                return Err(
                    "Each forest_species entry must be a file path or a {species, share} object."
                        .to_owned(),
                );
            }
        }
    }
    Ok(out)
}

fn preset_text() -> String {
    crate::presets::builtin_presets()
        .iter()
        .map(|preset| format!("{} ({}) - {}", preset.id, preset.name, preset.summary))
        .collect::<Vec<_>>()
        .join("\n")
}

fn string_arg(description: &str) -> Value {
    json!({ "type": "string", "description": description })
}

fn tool_list() -> Vec<Value> {
    vec![
        json!({
            "name": "preset_list",
            "description": "List built-in reusable presets and saved presets in the library folder.",
            "inputSchema": {
                "type": "object",
                "properties": { "dir": string_arg("Optional preset folder to scan.") },
            },
        }),
        json!({
            "name": "preset_save",
            "description": "Save the plant, forest or project in memory as a reusable preset file. Supports the same forest and seed options as new_tree.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "out": string_arg("Preset file path to write, such as woodland.preset.json."),
                    "name": string_arg("Display name of the preset."),
                    "kind": string_arg("Preset kind: plant, forest or project."),
                    "preset_file": string_arg("Optional base preset file to load first."),
                    "seed": { "type": "integer", "description": "Base seed." },
                    "forest_species": { "type": "array", "description": "Species list with shares.", "items": {} },
                    "forest_density": { "type": "number", "description": "Trees per 100 square meters." },
                    "forest_spacing": { "type": "number", "description": "Minimum trunk spacing." },
                    "forest_cluster": { "type": "number", "description": "Cluster strength." },
                    "forest_cluster_size": { "type": "number", "description": "Cluster patch size." },
                    "ground": { "type": "boolean", "description": "Grow the ground layer under the forest." },
                    "ground_seed": { "type": "integer", "description": "Ground layer seed." },
                    "ground_density": { "type": "number", "description": "Ground cover density from 0 to 1." },
                    "ground_height": { "type": "number", "description": "Ground height multiplier from 0.2 to 2.5." },
                    "ground_color": { "type": "number", "description": "Ground colour variation from 0 to 1." },
                    "ground_patches": { "type": "number", "description": "Ground patches from 0 to 1." },
                    "ground_clearings": { "type": "number", "description": "Ground clearings from 0 to 1." },
                    "leaf_translucency": { "type": "number", "description": "Leaf translucency from 0 to 1." },
                    "time_of_day": { "type": "number", "description": "Time of day in hours (0 to 24); drives sun, sky and ambient together." },
                    "sun_elevation": { "type": "number", "description": "Sun elevation above the horizon, in degrees (-10 to 90)." },
                    "sun_azimuth": { "type": "number", "description": "Sun azimuth around the plant, in degrees (0 to 360)." },
                    "sun_intensity": { "type": "number", "description": "Sun strength multiplier (0 to 4)." },
                    "sun_colour": { "type": "string", "description": "Sun light colour: R,G,B from 0 to 1, or #rrggbb." },
                    "sun_softness": { "type": "number", "description": "Sun softness from 0 to 1." },
                    "sky_preset": { "type": "string", "description": "Sky preset: clear, golden_hour, overcast, jungle, studio or night." },
                    "sky_colour": { "type": "string", "description": "Sky zenith colour: R,G,B or #rrggbb." },
                    "horizon_colour": { "type": "string", "description": "Sky horizon colour: R,G,B or #rrggbb." },
                    "sky_brightness": { "type": "number", "description": "Sky brightness multiplier (0.2 to 2)." },
                    "backdrop": { "type": "string", "description": "Backdrop: sky_gradient, studio_neutral or dark_viewport." },
                    "ambient_intensity": { "type": "number", "description": "Ambient and fill light strength (0 to 2)." },
                    "ambient_colour": { "type": "string", "description": "Ambient and fill light colour: R,G,B or #rrggbb." },
                    "ground_bounce": { "type": "string", "description": "Ground bounce light colour: R,G,B or #rrggbb." },
                    "exposure": { "type": "number", "description": "Exposure in stops (-3 to 3)." },
                    "contrast": { "type": "number", "description": "Contrast around mid grey (0.5 to 1.8)." },
                    "gamma": { "type": "number", "description": "Display gamma (0.6 to 1.6)." },
                    "saturation": { "type": "number", "description": "Saturation (0 to 2)." },
                    "shadow_strength": { "type": "number", "description": "Ground shadow strength (0 to 1)." },
                    "shadow_softness": { "type": "number", "description": "Ground shadow softness (0 to 1)." },
                    "fog_density": { "type": "number", "description": "Height fog density at the base height, per metre (0 to 0.15)." },
                    "fog_height": { "type": "number", "description": "Fog base height in metres (-50 to 200)." },
                    "fog_falloff": { "type": "number", "description": "Fog height falloff in metres (0.5 to 200)." },
                    "fog_distance": { "type": "number", "description": "Fog layer reach from the camera in metres (5 to 500)." },
                    "light_shafts": { "type": "number", "description": "Volumetric sun shafts through the canopy (0 to 1): beams in the air and a sun glow. Off by default; the Jungle sky preset turns them on." },
                    "light_shaft_length": { "type": "number", "description": "Light shaft beam length in metres (2 to 80)." },
                    "light_shaft_width": { "type": "number", "description": "Light shaft beam width in metres (0.2 to 6)." },
                    "light_shaft_colour": { "type": "string", "description": "Light shaft beam colour: R,G,B or #rrggbb." },
                    "fog_colour": { "type": "string", "description": "Fog colour: R,G,B or #rrggbb." },
                    "ground_material_colour": { "type": "string", "description": "Colour of the ground under the single-tree props: R,G,B or #rrggbb." },
                    "grass_density": { "type": "number", "description": "Ground prop grass density multiplier, 0 to 1." },
                    "rock_scatter": { "type": "number", "description": "Ground prop rock scatter multiplier, 0 to 1." },
                    "subsurface": { "type": "number", "description": "Leaf subsurface look from 0 to 1." },
                    "bark_bump": { "type": "number", "description": "Bark bump strength from 0 to 1." },
                    "bark_wetness": { "type": "number", "description": "Bark wetness from 0 to 1." },
                    "bake_ao": { "type": "boolean", "description": "Bake per-vertex ambient occlusion into the generated tree and plant geometry." },
                    "bake_normal_map": { "type": "boolean", "description": "Bake bark and leaf tangent-space normal maps, written next to the export and referenced by the materials." },
                    "bake_resolution": { "type": "integer", "description": "Side of each baked normal map in pixels, 64 to 1024." },
                    "bake_strength": { "type": "number", "description": "Strength of both bakes from 0 to 1." },
                    "lod_materials": { "type": "object", "description": "Per-LOD material overrides, keyed by LOD level 0 to 3. Each entry takes bark_color, leaf_color, roughness, leaf_cards, billboard_tint and bake_source (own or lod0)." },
                    "material_variation": { "type": "number", "description": "Per-plant material variation from 0 to 1." },
                    "material_seed": { "type": "integer", "description": "Seed of the material variation." },
                    "shader_graph": string_arg("Path to a shader graph JSON file to load for the target material."),
                    "shader_target": string_arg("Target material for the shader flags: bark, leaf or snow. Default bark."),
                    "shader_preset": string_arg("Load a built-in shader preset: bark, leaf or snow."),
                    "shader_colour": string_arg("Base colour of the shader graph: R,G,B from 0 to 1, or #rrggbb."),
                    "shader_roughness": { "type": "number", "description": "Output roughness of the shader graph from 0 to 1." },
                    "shader_noise": { "type": "number", "description": "Noise blend amount of the shader graph from 0 to 1." },
                    "roots": { "type": "boolean", "description": "Grow the procedural root system under the trunk." },
                    "root_levels": { "type": "integer", "description": "Root branching levels from 0 to 3." },
                    "environment": { "type": "boolean", "description": "Turn environment-aware growth on or off (terrain, light, obstacles)." },
                    "env_terrain": { "type": "string", "enum": ["flat", "procedural", "image"], "description": "Terrain height source for environment-aware growth." },
                    "env_heightmap": { "type": "string", "description": "Heightmap image path for env_terrain image." },
                    "env_height_scale": { "type": "number", "description": "Terrain elevation range in metres either side of zero." },
                    "env_map_size": { "type": "number", "description": "World size an image map covers, in metres." },
                    "env_surface": { "type": "string", "enum": ["soil", "rock", "sand", "snow"], "description": "Plain ground surface type." },
                    "env_rock_slope": { "type": "number", "description": "Slope in degrees where ground turns to rock." },
                    "env_snow_line": { "type": "number", "description": "Height fraction where soil turns to snow." },
                    "env_sand_level": { "type": "number", "description": "Height fraction below which soil turns to sand; 0 is off." },
                    "env_slope_limit": { "type": "number", "description": "Slope in degrees where growth slows and stops." },
                    "env_temperature": { "type": "number", "description": "Air temperature at the site in degrees Celsius; 15 is neutral, cold and hot sites grow slower." },
                    "env_snow_shorten": { "type": "number", "description": "How much a snow surface shortens the season, 0 to 1." },
                    "env_light": { "type": "boolean", "description": "Turn light-aware growth on or off." },
                    "env_light_strength": { "type": "number", "description": "Light response strength, 0 to 1." },
                    "env_sun_azimuth": { "type": "number", "description": "Sun compass direction in degrees." },
                    "env_sun_elevation": { "type": "number", "description": "Sun height above the horizon in degrees." },
                    "env_obstacle_bend": { "type": "boolean", "description": "Bend the trunk and branches around the root obstacle list." },
                    "eco": { "type": "boolean", "description": "Turn ecosystem distribution on or off." },
                    "eco_elevation_min": { "type": "number", "description": "Lowest ground elevation a tree may stand on, in metres." },
                    "eco_elevation_max": { "type": "number", "description": "Highest ground elevation a tree may stand on, in metres." },
                    "eco_slope_limit": { "type": "number", "description": "Steepest ground slope a tree may stand on, in degrees." },
                    "eco_moisture_min": { "type": "number", "description": "Lowest ground moisture, 0 to 1." },
                    "eco_moisture_max": { "type": "number", "description": "Highest ground moisture, 0 to 1." },
                    "eco_moisture_map": { "type": "string", "description": "Moisture map image path." },
                    "eco_mask": { "type": "string", "description": "Distribution mask image path; white allows trees." },
                    "eco_exclusions": { "type": "array", "description": "Exclusion areas: objects with shape circle (center, radius) or rect (center, size)." },
                    "eco_spacing": { "type": "number", "description": "Competition spacing floor in metres: closer trees thin out." },
                    "root_spread": { "type": "number", "description": "Root system spread around the trunk in metres." },
                    "root_depth": { "type": "number", "description": "Root system depth in metres." },
                    "root_spread_angle": { "type": "number", "description": "Root spread angle in degrees." },
                    "root_length_ratio": { "type": "number", "description": "Child root length as a fraction of its parent." },
                    "root_ground_depth": { "type": "number", "description": "Ground plane depth the roots stop at, in metres." },
                    "root_obstacles": { "type": "array", "description": "Ground obstacles the roots bend around: objects with center [x, z], radius and height.", "items": { "type": "object" } },
                    "gust_strength": { "type": "number", "description": "Travelling gust strength, 0 to 1." },
                    "gust_length": { "type": "number", "description": "Travelling gust length along the wind in metres." },
                    "gust_speed": { "type": "number", "description": "Travelling gust speed over the ground in metres per second." },
                    "wind_zones": { "type": "array", "description": "Per-zone wind response: objects with zone (trunk, leaves or branch1 to branch4), sway 0 to 1, flutter 0 to 1 and phase in degrees.", "items": { "type": "object" } },
                    "root_tap_count": { "type": "integer", "description": "Tap root count from 0 to 2." },
                    "root_tap_angle": { "type": "number", "description": "Tap root angle in degrees." },
                    "root_tap_taper": { "type": "number", "description": "Tap root tip radius as a fraction of the base radius." },
                    "root_tap_spread": { "type": "number", "description": "Tap root reach in metres." },
                    "root_tap_depth": { "type": "number", "description": "Tap root depth in metres." },
                    "root_lateral_count": { "type": "integer", "description": "Lateral root count from 0 to 16." },
                    "root_lateral_angle": { "type": "number", "description": "Lateral root angle in degrees." },
                    "root_lateral_taper": { "type": "number", "description": "Lateral root taper." },
                    "root_lateral_spread": { "type": "number", "description": "Lateral root reach in metres." },
                    "root_lateral_depth": { "type": "number", "description": "Lateral root depth in metres." },
                    "root_fine_count": { "type": "integer", "description": "Fine roots per parent root from 0 to 6." },
                    "root_fine_angle": { "type": "number", "description": "Fine root angle in degrees." },
                    "root_fine_taper": { "type": "number", "description": "Fine root taper." },
                    "root_fine_spread": { "type": "number", "description": "Fine root reach in metres." },
                    "root_fine_depth": { "type": "number", "description": "Fine root depth in metres." },
                },
                "required": ["out"],
            },
        }),
        json!({
            "name": "list_presets",
            "description": "List the eight built-in plant presets with a one-line description.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
        }),
        json!({
            "name": "list_species",
            "description": "List the eight built-in presets and the saved species files. Optional dir reads one folder.",
            "inputSchema": {
                "type": "object",
                "properties": { "dir": string_arg("Optional species folder to scan.") },
            },
        }),
        json!({
            "name": "save_species",
            "description": "Save the plant in memory as a reusable species file. Optional name and seed override the current plant.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "out": string_arg("Species file path to write, such as my_oak.species.json."),
                    "name": string_arg("Optional display name for the species."),
                    "seed": { "type": "integer", "description": "Optional base seed to store." },
                    "seed_mode": string_arg("Seed mode: fixed keeps one seed, random gives each individual its own."),
                    "variation_seed": { "type": "integer", "description": "Optional whole-plant variation seed." },
                },
                "required": ["out"],
            },
        }),
        json!({
            "name": "load_species",
            "description": "Load a species file into memory as the current plant and return a short summary.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": string_arg("Species file path to load."),
                    "variation_seed": { "type": "integer", "description": "Optional variation seed override." },
                    "individual": { "type": "integer", "description": "Optional individual index to show." },
                    "seed_mode": string_arg("Optional seed mode: fixed or random."),
                },
                "required": ["path"],
            },
        }),
        json!({
            "name": "new_tree",
            "description": "Make a new plant from a preset or a species file and keep it in memory. Optional out saves it as a scene file.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "preset": string_arg("Preset id: oak, pine, birch, palm, bush, grass, fern or dead."),
                    "species": string_arg("Species file path. Use this instead of preset."),
                    "preset_file": string_arg("Reusable preset file to build from: plant, forest or project."),
                    "seed": { "type": "integer", "description": "Base seed for the plant shape." },
                    "variation_seed": { "type": "integer", "description": "Whole-plant variation seed override." },
                    "individual": { "type": "integer", "description": "Individual index to build, starting at 0." },
                    "seed_mode": string_arg("Seed mode: fixed or random per plant."),
                    "forest": { "type": "boolean", "description": "Build a forest instead of a single plant." },
                    "forest_seed": { "type": "integer", "description": "Forest scatter seed." },
                    "forest_count": { "type": "integer", "description": "Number of trees in the forest." },
                    "forest_species": { "type": "array", "description": "Mixed forest species: file paths like 'oak.species.json:60' or objects with species, share, scale_min, scale_max, lod, billboards and tint.", "items": {} },
                    "forest_file": string_arg("Optional forest JSON file with species, density and cluster settings."),
                    "forest_density": { "type": "number", "description": "Trees per 100 square meters when placement is density." },
                    "forest_spacing": { "type": "number", "description": "Minimum trunk spacing in meters." },
                    "forest_cluster": { "type": "number", "description": "Cluster strength from 0 to 1; 0 keeps the even spread." },
                    "forest_cluster_size": { "type": "number", "description": "Cluster patch size in meters." },
                    "forest_tilt": { "type": "number", "description": "Natural tilt away from vertical in degrees." },
                    "lod_fade": { "type": "number", "description": "LOD crossfade band as a fraction of the switch distance, 0 to 0.12; 0 switches hard." },
                    "competition": { "type": "boolean", "description": "Competition over time: close same-layer trees shade each other, the smaller one grows slower and can die out. Off by default." },
                    "competition_strength": { "type": "number", "description": "How strongly shade slows the smaller tree, 0 to 1." },
                    "competition_shading": { "type": "number", "description": "How strongly close same-layer neighbours shade each other, 0 to 1." },
                    "competition_die_out": { "type": "number", "description": "Shade a tree can take before it dies out, 0 to 1. 1 turns die-out off." },
                    "competition_tolerance": { "type": "number", "description": "Default species shade tolerance, 0 (intolerant) to 1 (tolerant)." },
                    "soil": { "type": "boolean", "description": "Soil and water fields under the forest: depth, quality and water table shape growth, height and leaf density. Off by default." },
                    "soil_seed": { "type": "integer", "description": "Seed of the procedural soil field." },
                    "soil_scale": { "type": "number", "description": "Feature size of the procedural soil field, 4 to 200 metres." },
                    "soil_depth_min": { "type": "number", "description": "Shallowest soil depth in metres, 0.05 to 3." },
                    "soil_depth_max": { "type": "number", "description": "Deepest soil depth in metres, 0.05 to 3." },
                    "soil_quality_min": { "type": "number", "description": "Poorest soil quality, 0 to 1." },
                    "soil_quality_max": { "type": "number", "description": "Richest soil quality, 0 to 1." },
                    "soil_water_min": { "type": "number", "description": "Shallowest water table in metres below ground, 0 to 5." },
                    "soil_water_max": { "type": "number", "description": "Deepest water table in metres below ground, 0 to 5." },
                    "soil_depth_map": { "type": "string", "description": "Greyscale image path for soil depth. Empty uses the seeded field." },
                    "soil_quality_map": { "type": "string", "description": "Greyscale image path for soil quality. Empty uses the seeded field." },
                    "soil_water_map": { "type": "string", "description": "Greyscale image path for the water table. Empty uses the seeded field." },
                    "snow": { "type": "boolean", "description": "Snow load: snow gathers on upward-facing branches and leaf cards and bends them down. Weight is the season's snow amount times snow_load; 0 in summer. Off by default." },
                    "snow_load": { "type": "number", "description": "Snow load amount, 0 to 1. 0 keeps the old shape; 1 uses the full season snow." },
                    "season": string_arg("Optional season: spring, summer, autumn or winter."),
                    "season_amount": { "type": "number", "description": "Season blend from 0 (previous season) to 1 (selected season), default 1." },
                    "season_blend": { "type": "number", "description": "GPU season blend for previews, 0 (previous season) to 1 (settled season), default 1. Exports write the settled season." },
                    "season_blend_seconds": { "type": "number", "description": "Seconds a season change takes to animate in the viewport, 0 to 10, default 1.5." },
                    "stage": string_arg("Optional growth stage: seedling, sapling, young, mature or old."),
                    "stage_blend": { "type": "number", "description": "Growth stage blend from 0 (selected stage) to 1 (next older stage), default 0." },
                    "age": { "type": "number", "description": "Age in years, 0 to the lifespan. Drives the stage and blend along the age curve: fast when young, slow when old." },
                    "max_age": { "type": "number", "description": "Lifespan in years, 1 to 5000: the age at which the plant reaches Old. Default 400." },
                    "growth_rate": { "type": "number", "description": "Growth rate from 0.05 to 10, default 1. Higher reaches every stage earlier in life." },
                    "stage_spread": { "type": "number", "description": "Forest stage spread from 0 to 1. Each tree gets a stage from the forest seed; 0 keeps one age." },
                    "age_spread": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "Forest age spread [min, max] in years. Each tree gets an age from the forest seed inside the range, so a stand mixes ages; turns Forest mode on." },
                    "ground": { "type": "boolean", "description": "Grow the ground layer of grasses, flowers, moss, ferns and bushes under the forest." },
                    "ground_seed": { "type": "integer", "description": "Ground layer seed. The same seed and settings give the same ground." },
                    "ground_density": { "type": "number", "description": "Ground cover density from 0 to 1." },
                    "ground_height": { "type": "number", "description": "Ground height multiplier from 0.2 to 2.5." },
                    "ground_color": { "type": "number", "description": "Per-plant ground colour variation from 0 to 1." },
                    "ground_patches": { "type": "number", "description": "Ground patches of one kind, from 0 to 1." },
                    "ground_clearings": { "type": "number", "description": "Bare clearings in the ground layer, from 0 to 1." },
                    "leaf_translucency": { "type": "number", "description": "Leaf translucency from 0 to 1." },
                    "time_of_day": { "type": "number", "description": "Time of day in hours (0 to 24); drives sun, sky and ambient together." },
                    "sun_elevation": { "type": "number", "description": "Sun elevation above the horizon, in degrees (-10 to 90)." },
                    "sun_azimuth": { "type": "number", "description": "Sun azimuth around the plant, in degrees (0 to 360)." },
                    "sun_intensity": { "type": "number", "description": "Sun strength multiplier (0 to 4)." },
                    "sun_colour": { "type": "string", "description": "Sun light colour: R,G,B from 0 to 1, or #rrggbb." },
                    "sun_softness": { "type": "number", "description": "Sun softness from 0 to 1." },
                    "sky_preset": { "type": "string", "description": "Sky preset: clear, golden_hour, overcast, jungle, studio or night." },
                    "sky_colour": { "type": "string", "description": "Sky zenith colour: R,G,B or #rrggbb." },
                    "horizon_colour": { "type": "string", "description": "Sky horizon colour: R,G,B or #rrggbb." },
                    "sky_brightness": { "type": "number", "description": "Sky brightness multiplier (0.2 to 2)." },
                    "backdrop": { "type": "string", "description": "Backdrop: sky_gradient, studio_neutral or dark_viewport." },
                    "ambient_intensity": { "type": "number", "description": "Ambient and fill light strength (0 to 2)." },
                    "ambient_colour": { "type": "string", "description": "Ambient and fill light colour: R,G,B or #rrggbb." },
                    "ground_bounce": { "type": "string", "description": "Ground bounce light colour: R,G,B or #rrggbb." },
                    "exposure": { "type": "number", "description": "Exposure in stops (-3 to 3)." },
                    "contrast": { "type": "number", "description": "Contrast around mid grey (0.5 to 1.8)." },
                    "gamma": { "type": "number", "description": "Display gamma (0.6 to 1.6)." },
                    "saturation": { "type": "number", "description": "Saturation (0 to 2)." },
                    "shadow_strength": { "type": "number", "description": "Ground shadow strength (0 to 1)." },
                    "shadow_softness": { "type": "number", "description": "Ground shadow softness (0 to 1)." },
                    "fog_density": { "type": "number", "description": "Height fog density at the base height, per metre (0 to 0.15)." },
                    "fog_height": { "type": "number", "description": "Fog base height in metres (-50 to 200)." },
                    "fog_falloff": { "type": "number", "description": "Fog height falloff in metres (0.5 to 200)." },
                    "fog_distance": { "type": "number", "description": "Fog layer reach from the camera in metres (5 to 500)." },
                    "light_shafts": { "type": "number", "description": "Volumetric sun shafts through the canopy (0 to 1): beams in the air and a sun glow. Off by default; the Jungle sky preset turns them on." },
                    "light_shaft_length": { "type": "number", "description": "Light shaft beam length in metres (2 to 80)." },
                    "light_shaft_width": { "type": "number", "description": "Light shaft beam width in metres (0.2 to 6)." },
                    "light_shaft_colour": { "type": "string", "description": "Light shaft beam colour: R,G,B or #rrggbb." },
                    "fog_colour": { "type": "string", "description": "Fog colour: R,G,B or #rrggbb." },
                    "ground_material_colour": { "type": "string", "description": "Colour of the ground under the single-tree props: R,G,B or #rrggbb." },
                    "grass_density": { "type": "number", "description": "Ground prop grass density multiplier, 0 to 1." },
                    "rock_scatter": { "type": "number", "description": "Ground prop rock scatter multiplier, 0 to 1." },
                    "subsurface": { "type": "number", "description": "Leaf subsurface look from 0 to 1." },
                    "bark_bump": { "type": "number", "description": "Bark bump strength from 0 to 1." },
                    "bark_wetness": { "type": "number", "description": "Bark wetness from 0 to 1." },
                    "bake_ao": { "type": "boolean", "description": "Bake per-vertex ambient occlusion into the generated tree and plant geometry." },
                    "bake_normal_map": { "type": "boolean", "description": "Bake bark and leaf tangent-space normal maps, written next to the export and referenced by the materials." },
                    "bake_resolution": { "type": "integer", "description": "Side of each baked normal map in pixels, 64 to 1024." },
                    "bake_strength": { "type": "number", "description": "Strength of both bakes from 0 to 1." },
                    "lod_materials": { "type": "object", "description": "Per-LOD material overrides, keyed by LOD level 0 to 3. Each entry takes bark_color, leaf_color, roughness, leaf_cards, billboard_tint and bake_source (own or lod0)." },
                    "material_variation": { "type": "number", "description": "Per-plant material colour variation from 0 to 1." },
                    "material_seed": { "type": "integer", "description": "Seed of the per-plant material variation." },
                    "shader_graph": string_arg("Path to a shader graph JSON file to load for the target material."),
                    "shader_target": string_arg("Target material for the shader flags: bark, leaf or snow. Default bark."),
                    "shader_preset": string_arg("Load a built-in shader preset: bark, leaf or snow."),
                    "shader_colour": string_arg("Base colour of the shader graph: R,G,B from 0 to 1, or #rrggbb."),
                    "shader_roughness": { "type": "number", "description": "Output roughness of the shader graph from 0 to 1." },
                    "shader_noise": { "type": "number", "description": "Noise blend amount of the shader graph from 0 to 1." },
                    "roots": { "type": "boolean", "description": "Grow the procedural root system under the trunk." },
                    "root_levels": { "type": "integer", "description": "Root branching levels from 0 to 3." },
                    "environment": { "type": "boolean", "description": "Turn environment-aware growth on or off (terrain, light, obstacles)." },
                    "env_terrain": { "type": "string", "enum": ["flat", "procedural", "image"], "description": "Terrain height source for environment-aware growth." },
                    "env_heightmap": { "type": "string", "description": "Heightmap image path for env_terrain image." },
                    "env_height_scale": { "type": "number", "description": "Terrain elevation range in metres either side of zero." },
                    "env_map_size": { "type": "number", "description": "World size an image map covers, in metres." },
                    "env_surface": { "type": "string", "enum": ["soil", "rock", "sand", "snow"], "description": "Plain ground surface type." },
                    "env_rock_slope": { "type": "number", "description": "Slope in degrees where ground turns to rock." },
                    "env_snow_line": { "type": "number", "description": "Height fraction where soil turns to snow." },
                    "env_sand_level": { "type": "number", "description": "Height fraction below which soil turns to sand; 0 is off." },
                    "env_slope_limit": { "type": "number", "description": "Slope in degrees where growth slows and stops." },
                    "env_temperature": { "type": "number", "description": "Air temperature at the site in degrees Celsius; 15 is neutral, cold and hot sites grow slower." },
                    "env_snow_shorten": { "type": "number", "description": "How much a snow surface shortens the season, 0 to 1." },
                    "env_light": { "type": "boolean", "description": "Turn light-aware growth on or off." },
                    "env_light_strength": { "type": "number", "description": "Light response strength, 0 to 1." },
                    "env_sun_azimuth": { "type": "number", "description": "Sun compass direction in degrees." },
                    "env_sun_elevation": { "type": "number", "description": "Sun height above the horizon in degrees." },
                    "env_obstacle_bend": { "type": "boolean", "description": "Bend the trunk and branches around the root obstacle list." },
                    "eco": { "type": "boolean", "description": "Turn ecosystem distribution on or off." },
                    "eco_elevation_min": { "type": "number", "description": "Lowest ground elevation a tree may stand on, in metres." },
                    "eco_elevation_max": { "type": "number", "description": "Highest ground elevation a tree may stand on, in metres." },
                    "eco_slope_limit": { "type": "number", "description": "Steepest ground slope a tree may stand on, in degrees." },
                    "eco_moisture_min": { "type": "number", "description": "Lowest ground moisture, 0 to 1." },
                    "eco_moisture_max": { "type": "number", "description": "Highest ground moisture, 0 to 1." },
                    "eco_moisture_map": { "type": "string", "description": "Moisture map image path." },
                    "eco_mask": { "type": "string", "description": "Distribution mask image path; white allows trees." },
                    "eco_exclusions": { "type": "array", "description": "Exclusion areas: objects with shape circle (center, radius) or rect (center, size)." },
                    "eco_spacing": { "type": "number", "description": "Competition spacing floor in metres: closer trees thin out." },
                    "root_spread": { "type": "number", "description": "Root system spread around the trunk in metres." },
                    "root_depth": { "type": "number", "description": "Root system depth in metres." },
                    "root_spread_angle": { "type": "number", "description": "Root spread angle in degrees." },
                    "root_length_ratio": { "type": "number", "description": "Child root length as a fraction of its parent." },
                    "root_ground_depth": { "type": "number", "description": "Ground plane depth the roots stop at, in metres." },
                    "root_obstacles": { "type": "array", "description": "Ground obstacles the roots bend around: objects with center [x, z], radius and height.", "items": { "type": "object" } },
                    "gust_strength": { "type": "number", "description": "Travelling gust strength, 0 to 1." },
                    "gust_length": { "type": "number", "description": "Travelling gust length along the wind in metres." },
                    "gust_speed": { "type": "number", "description": "Travelling gust speed over the ground in metres per second." },
                    "wind_zones": { "type": "array", "description": "Per-zone wind response: objects with zone (trunk, leaves or branch1 to branch4), sway 0 to 1, flutter 0 to 1 and phase in degrees.", "items": { "type": "object" } },
                    "root_tap_count": { "type": "integer", "description": "Tap root count from 0 to 2." },
                    "root_tap_angle": { "type": "number", "description": "Tap root angle in degrees." },
                    "root_tap_taper": { "type": "number", "description": "Tap root tip radius as a fraction of the base radius." },
                    "root_tap_spread": { "type": "number", "description": "Tap root reach in metres." },
                    "root_tap_depth": { "type": "number", "description": "Tap root depth in metres." },
                    "root_lateral_count": { "type": "integer", "description": "Lateral root count from 0 to 16." },
                    "root_lateral_angle": { "type": "number", "description": "Lateral root angle in degrees." },
                    "root_lateral_taper": { "type": "number", "description": "Lateral root taper." },
                    "root_lateral_spread": { "type": "number", "description": "Lateral root reach in metres." },
                    "root_lateral_depth": { "type": "number", "description": "Lateral root depth in metres." },
                    "root_fine_count": { "type": "integer", "description": "Fine roots per parent root from 0 to 6." },
                    "root_fine_angle": { "type": "number", "description": "Fine root angle in degrees." },
                    "root_fine_taper": { "type": "number", "description": "Fine root taper." },
                    "root_fine_spread": { "type": "number", "description": "Fine root reach in metres." },
                    "root_fine_depth": { "type": "number", "description": "Fine root depth in metres." },
                    "out": string_arg("Optional scene file path to write, such as tree.json."),
                },
            },
        }),
        json!({
            "name": "set_param",
            "description": "Change one tree parameter, such as trunk.height=12 or spread=0.6. With path, edits that scene file; otherwise edits the tree in memory.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "key": string_arg("Parameter name, such as trunk.height, spread, seed or leaf.size."),
                    "value": { "description": "New value: number, true/false or a named option." },
                    "path": string_arg("Optional scene file to edit and save."),
                },
                "required": ["key", "value"],
            },
        }),
        json!({
            "name": "get_params",
            "description": "Return the tree parameters as JSON. With path, reads that scene file.",
            "inputSchema": {
                "type": "object",
                "properties": { "path": string_arg("Optional scene file to read.") },
            },
        }),
        json!({
            "name": "export",
            "description": "Export the tree in memory (or the scene at path) with the app's own writers. Formats: glb, obj, lod, billboard.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "format": string_arg("One of glb, obj, lod, billboard."),
                    "out": string_arg("Output file path, or a folder for lod."),
                    "wind_bake": { "type": "boolean", "description": "Bake the looping wind clip into a glb or gltf export." },
                    "wind_seconds": { "type": "number", "description": "Wind clip length in seconds, 0.5 to 10." },
                    "wind_fps": { "type": "integer", "description": "Wind clip keys per second, 5 to 60." },
                    "growth_bake": { "type": "boolean", "description": "Bake the seedling-to-full-size growth clip into a glb or gltf export." },
                    "growth_seconds": { "type": "number", "description": "Growth clip length in seconds, 0.5 to 10." },
                    "growth_years_per_second": { "type": "number", "description": "Years of life each second of the growth clip covers, 0.05 to 5000. Omit to spread the whole life over the clip." },
                    "path": string_arg("Optional scene file to export instead of the tree in memory."),
                    "species": string_arg("Optional species file to export instead of the tree in memory."),
                    "variation_seed": { "type": "integer", "description": "Optional variation seed override." },
                    "individual": { "type": "integer", "description": "Optional individual index, or forest offset." },
                    "seed_mode": string_arg("Optional seed mode: fixed or random."),
                    "forest": { "type": "boolean", "description": "Export a forest with per-tree variation." },
                    "forest_seed": { "type": "integer", "description": "Optional forest scatter seed." },
                    "forest_count": { "type": "integer", "description": "Optional forest tree count." },
                    "forest_species": { "type": "array", "description": "Mixed forest species: file paths like 'oak.species.json:60' or objects with species, share, scale_min, scale_max, lod, billboards and tint.", "items": {} },
                    "forest_file": string_arg("Optional forest JSON file with species, density and cluster settings."),
                    "forest_density": { "type": "number", "description": "Trees per 100 square meters when placement is density." },
                    "forest_spacing": { "type": "number", "description": "Minimum trunk spacing in meters." },
                    "forest_cluster": { "type": "number", "description": "Cluster strength from 0 to 1; 0 keeps the even spread." },
                    "forest_cluster_size": { "type": "number", "description": "Cluster patch size in meters." },
                    "forest_tilt": { "type": "number", "description": "Natural tilt away from vertical in degrees." },
                    "lod_fade": { "type": "number", "description": "LOD crossfade band as a fraction of the switch distance, 0 to 0.12; 0 switches hard." },
                    "competition": { "type": "boolean", "description": "Competition over time: close same-layer trees shade each other, the smaller one grows slower and can die out. Off by default." },
                    "competition_strength": { "type": "number", "description": "How strongly shade slows the smaller tree, 0 to 1." },
                    "competition_shading": { "type": "number", "description": "How strongly close same-layer neighbours shade each other, 0 to 1." },
                    "competition_die_out": { "type": "number", "description": "Shade a tree can take before it dies out, 0 to 1. 1 turns die-out off." },
                    "competition_tolerance": { "type": "number", "description": "Default species shade tolerance, 0 (intolerant) to 1 (tolerant)." },
                    "soil": { "type": "boolean", "description": "Soil and water fields under the forest: depth, quality and water table shape growth, height and leaf density. Off by default." },
                    "soil_seed": { "type": "integer", "description": "Seed of the procedural soil field." },
                    "soil_scale": { "type": "number", "description": "Feature size of the procedural soil field, 4 to 200 metres." },
                    "soil_depth_min": { "type": "number", "description": "Shallowest soil depth in metres, 0.05 to 3." },
                    "soil_depth_max": { "type": "number", "description": "Deepest soil depth in metres, 0.05 to 3." },
                    "soil_quality_min": { "type": "number", "description": "Poorest soil quality, 0 to 1." },
                    "soil_quality_max": { "type": "number", "description": "Richest soil quality, 0 to 1." },
                    "soil_water_min": { "type": "number", "description": "Shallowest water table in metres below ground, 0 to 5." },
                    "soil_water_max": { "type": "number", "description": "Deepest water table in metres below ground, 0 to 5." },
                    "soil_depth_map": { "type": "string", "description": "Greyscale image path for soil depth. Empty uses the seeded field." },
                    "soil_quality_map": { "type": "string", "description": "Greyscale image path for soil quality. Empty uses the seeded field." },
                    "soil_water_map": { "type": "string", "description": "Greyscale image path for the water table. Empty uses the seeded field." },
                    "snow": { "type": "boolean", "description": "Snow load: snow gathers on upward-facing branches and leaf cards and bends them down. Weight is the season's snow amount times snow_load; 0 in summer. Off by default." },
                    "snow_load": { "type": "number", "description": "Snow load amount, 0 to 1. 0 keeps the old shape; 1 uses the full season snow." },
                    "season": string_arg("Optional season: spring, summer, autumn or winter."),
                    "season_amount": { "type": "number", "description": "Season blend from 0 (previous season) to 1 (selected season), default 1." },
                    "season_blend": { "type": "number", "description": "GPU season blend for previews, 0 (previous season) to 1 (settled season), default 1. Exports write the settled season." },
                    "season_blend_seconds": { "type": "number", "description": "Seconds a season change takes to animate in the viewport, 0 to 10, default 1.5." },
                    "stage": string_arg("Optional growth stage: seedling, sapling, young, mature or old."),
                    "stage_blend": { "type": "number", "description": "Growth stage blend from 0 (selected stage) to 1 (next older stage), default 0." },
                    "age": { "type": "number", "description": "Age in years, 0 to the lifespan. Drives the stage and blend along the age curve: fast when young, slow when old." },
                    "max_age": { "type": "number", "description": "Lifespan in years, 1 to 5000: the age at which the plant reaches Old. Default 400." },
                    "growth_rate": { "type": "number", "description": "Growth rate from 0.05 to 10, default 1. Higher reaches every stage earlier in life." },
                    "stage_spread": { "type": "number", "description": "Forest stage spread from 0 to 1. Each tree gets a stage from the forest seed; 0 keeps one age." },
                    "age_spread": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "Forest age spread [min, max] in years. Each tree gets an age from the forest seed inside the range, so a stand mixes ages; turns Forest mode on." },
                    "ground": { "type": "boolean", "description": "Grow the ground layer of grasses, flowers, moss, ferns and bushes under the forest." },
                    "ground_seed": { "type": "integer", "description": "Ground layer seed. The same seed and settings give the same ground." },
                    "ground_density": { "type": "number", "description": "Ground cover density from 0 to 1." },
                    "ground_height": { "type": "number", "description": "Ground height multiplier from 0.2 to 2.5." },
                    "ground_color": { "type": "number", "description": "Per-plant ground colour variation from 0 to 1." },
                    "ground_patches": { "type": "number", "description": "Ground patches of one kind, from 0 to 1." },
                    "ground_clearings": { "type": "number", "description": "Bare clearings in the ground layer, from 0 to 1." },
                    "leaf_translucency": { "type": "number", "description": "Leaf translucency from 0 to 1." },
                    "time_of_day": { "type": "number", "description": "Time of day in hours (0 to 24); drives sun, sky and ambient together." },
                    "sun_elevation": { "type": "number", "description": "Sun elevation above the horizon, in degrees (-10 to 90)." },
                    "sun_azimuth": { "type": "number", "description": "Sun azimuth around the plant, in degrees (0 to 360)." },
                    "sun_intensity": { "type": "number", "description": "Sun strength multiplier (0 to 4)." },
                    "sun_colour": { "type": "string", "description": "Sun light colour: R,G,B from 0 to 1, or #rrggbb." },
                    "sun_softness": { "type": "number", "description": "Sun softness from 0 to 1." },
                    "sky_preset": { "type": "string", "description": "Sky preset: clear, golden_hour, overcast, jungle, studio or night." },
                    "sky_colour": { "type": "string", "description": "Sky zenith colour: R,G,B or #rrggbb." },
                    "horizon_colour": { "type": "string", "description": "Sky horizon colour: R,G,B or #rrggbb." },
                    "sky_brightness": { "type": "number", "description": "Sky brightness multiplier (0.2 to 2)." },
                    "backdrop": { "type": "string", "description": "Backdrop: sky_gradient, studio_neutral or dark_viewport." },
                    "ambient_intensity": { "type": "number", "description": "Ambient and fill light strength (0 to 2)." },
                    "ambient_colour": { "type": "string", "description": "Ambient and fill light colour: R,G,B or #rrggbb." },
                    "ground_bounce": { "type": "string", "description": "Ground bounce light colour: R,G,B or #rrggbb." },
                    "exposure": { "type": "number", "description": "Exposure in stops (-3 to 3)." },
                    "contrast": { "type": "number", "description": "Contrast around mid grey (0.5 to 1.8)." },
                    "gamma": { "type": "number", "description": "Display gamma (0.6 to 1.6)." },
                    "saturation": { "type": "number", "description": "Saturation (0 to 2)." },
                    "shadow_strength": { "type": "number", "description": "Ground shadow strength (0 to 1)." },
                    "shadow_softness": { "type": "number", "description": "Ground shadow softness (0 to 1)." },
                    "fog_density": { "type": "number", "description": "Height fog density at the base height, per metre (0 to 0.15)." },
                    "fog_height": { "type": "number", "description": "Fog base height in metres (-50 to 200)." },
                    "fog_falloff": { "type": "number", "description": "Fog height falloff in metres (0.5 to 200)." },
                    "fog_distance": { "type": "number", "description": "Fog layer reach from the camera in metres (5 to 500)." },
                    "light_shafts": { "type": "number", "description": "Volumetric sun shafts through the canopy (0 to 1): beams in the air and a sun glow. Off by default; the Jungle sky preset turns them on." },
                    "light_shaft_length": { "type": "number", "description": "Light shaft beam length in metres (2 to 80)." },
                    "light_shaft_width": { "type": "number", "description": "Light shaft beam width in metres (0.2 to 6)." },
                    "light_shaft_colour": { "type": "string", "description": "Light shaft beam colour: R,G,B or #rrggbb." },
                    "fog_colour": { "type": "string", "description": "Fog colour: R,G,B or #rrggbb." },
                    "ground_material_colour": { "type": "string", "description": "Colour of the ground under the single-tree props: R,G,B or #rrggbb." },
                    "grass_density": { "type": "number", "description": "Ground prop grass density multiplier, 0 to 1." },
                    "rock_scatter": { "type": "number", "description": "Ground prop rock scatter multiplier, 0 to 1." },
                    "subsurface": { "type": "number", "description": "Leaf subsurface look from 0 to 1." },
                    "bark_bump": { "type": "number", "description": "Bark bump strength from 0 to 1." },
                    "bark_wetness": { "type": "number", "description": "Bark wetness from 0 to 1." },
                    "bake_ao": { "type": "boolean", "description": "Bake per-vertex ambient occlusion into the generated tree and plant geometry." },
                    "bake_normal_map": { "type": "boolean", "description": "Bake bark and leaf tangent-space normal maps, written next to the export and referenced by the materials." },
                    "bake_resolution": { "type": "integer", "description": "Side of each baked normal map in pixels, 64 to 1024." },
                    "bake_strength": { "type": "number", "description": "Strength of both bakes from 0 to 1." },
                    "lod_materials": { "type": "object", "description": "Per-LOD material overrides, keyed by LOD level 0 to 3. Each entry takes bark_color, leaf_color, roughness, leaf_cards, billboard_tint and bake_source (own or lod0)." },
                    "material_variation": { "type": "number", "description": "Per-plant material colour variation from 0 to 1." },
                    "material_seed": { "type": "integer", "description": "Seed of the per-plant material variation." },
                    "shader_graph": string_arg("Path to a shader graph JSON file to load for the target material."),
                    "shader_target": string_arg("Target material for the shader flags: bark, leaf or snow. Default bark."),
                    "shader_preset": string_arg("Load a built-in shader preset: bark, leaf or snow."),
                    "shader_colour": string_arg("Base colour of the shader graph: R,G,B from 0 to 1, or #rrggbb."),
                    "shader_roughness": { "type": "number", "description": "Output roughness of the shader graph from 0 to 1." },
                    "shader_noise": { "type": "number", "description": "Noise blend amount of the shader graph from 0 to 1." },
                    "roots": { "type": "boolean", "description": "Grow the procedural root system under the trunk." },
                    "root_levels": { "type": "integer", "description": "Root branching levels from 0 to 3." },
                    "environment": { "type": "boolean", "description": "Turn environment-aware growth on or off (terrain, light, obstacles)." },
                    "env_terrain": { "type": "string", "enum": ["flat", "procedural", "image"], "description": "Terrain height source for environment-aware growth." },
                    "env_heightmap": { "type": "string", "description": "Heightmap image path for env_terrain image." },
                    "env_height_scale": { "type": "number", "description": "Terrain elevation range in metres either side of zero." },
                    "env_map_size": { "type": "number", "description": "World size an image map covers, in metres." },
                    "env_surface": { "type": "string", "enum": ["soil", "rock", "sand", "snow"], "description": "Plain ground surface type." },
                    "env_rock_slope": { "type": "number", "description": "Slope in degrees where ground turns to rock." },
                    "env_snow_line": { "type": "number", "description": "Height fraction where soil turns to snow." },
                    "env_sand_level": { "type": "number", "description": "Height fraction below which soil turns to sand; 0 is off." },
                    "env_slope_limit": { "type": "number", "description": "Slope in degrees where growth slows and stops." },
                    "env_temperature": { "type": "number", "description": "Air temperature at the site in degrees Celsius; 15 is neutral, cold and hot sites grow slower." },
                    "env_snow_shorten": { "type": "number", "description": "How much a snow surface shortens the season, 0 to 1." },
                    "env_light": { "type": "boolean", "description": "Turn light-aware growth on or off." },
                    "env_light_strength": { "type": "number", "description": "Light response strength, 0 to 1." },
                    "env_sun_azimuth": { "type": "number", "description": "Sun compass direction in degrees." },
                    "env_sun_elevation": { "type": "number", "description": "Sun height above the horizon in degrees." },
                    "env_obstacle_bend": { "type": "boolean", "description": "Bend the trunk and branches around the root obstacle list." },
                    "eco": { "type": "boolean", "description": "Turn ecosystem distribution on or off." },
                    "eco_elevation_min": { "type": "number", "description": "Lowest ground elevation a tree may stand on, in metres." },
                    "eco_elevation_max": { "type": "number", "description": "Highest ground elevation a tree may stand on, in metres." },
                    "eco_slope_limit": { "type": "number", "description": "Steepest ground slope a tree may stand on, in degrees." },
                    "eco_moisture_min": { "type": "number", "description": "Lowest ground moisture, 0 to 1." },
                    "eco_moisture_max": { "type": "number", "description": "Highest ground moisture, 0 to 1." },
                    "eco_moisture_map": { "type": "string", "description": "Moisture map image path." },
                    "eco_mask": { "type": "string", "description": "Distribution mask image path; white allows trees." },
                    "eco_exclusions": { "type": "array", "description": "Exclusion areas: objects with shape circle (center, radius) or rect (center, size)." },
                    "eco_spacing": { "type": "number", "description": "Competition spacing floor in metres: closer trees thin out." },
                    "root_spread": { "type": "number", "description": "Root system spread around the trunk in metres." },
                    "root_depth": { "type": "number", "description": "Root system depth in metres." },
                    "root_spread_angle": { "type": "number", "description": "Root spread angle in degrees." },
                    "root_length_ratio": { "type": "number", "description": "Child root length as a fraction of its parent." },
                    "root_ground_depth": { "type": "number", "description": "Ground plane depth the roots stop at, in metres." },
                    "root_obstacles": { "type": "array", "description": "Ground obstacles the roots bend around: objects with center [x, z], radius and height.", "items": { "type": "object" } },
                    "gust_strength": { "type": "number", "description": "Travelling gust strength, 0 to 1." },
                    "gust_length": { "type": "number", "description": "Travelling gust length along the wind in metres." },
                    "gust_speed": { "type": "number", "description": "Travelling gust speed over the ground in metres per second." },
                    "wind_zones": { "type": "array", "description": "Per-zone wind response: objects with zone (trunk, leaves or branch1 to branch4), sway 0 to 1, flutter 0 to 1 and phase in degrees.", "items": { "type": "object" } },
                    "root_tap_count": { "type": "integer", "description": "Tap root count from 0 to 2." },
                    "root_tap_angle": { "type": "number", "description": "Tap root angle in degrees." },
                    "root_tap_taper": { "type": "number", "description": "Tap root tip radius as a fraction of the base radius." },
                    "root_tap_spread": { "type": "number", "description": "Tap root reach in metres." },
                    "root_tap_depth": { "type": "number", "description": "Tap root depth in metres." },
                    "root_lateral_count": { "type": "integer", "description": "Lateral root count from 0 to 16." },
                    "root_lateral_angle": { "type": "number", "description": "Lateral root angle in degrees." },
                    "root_lateral_taper": { "type": "number", "description": "Lateral root taper." },
                    "root_lateral_spread": { "type": "number", "description": "Lateral root reach in metres." },
                    "root_lateral_depth": { "type": "number", "description": "Lateral root depth in metres." },
                    "root_fine_count": { "type": "integer", "description": "Fine roots per parent root from 0 to 6." },
                    "root_fine_angle": { "type": "number", "description": "Fine root angle in degrees." },
                    "root_fine_taper": { "type": "number", "description": "Fine root taper." },
                    "root_fine_spread": { "type": "number", "description": "Fine root reach in metres." },
                    "root_fine_depth": { "type": "number", "description": "Fine root depth in metres." },
                    "preset_file": string_arg("Optional reusable preset file to export. Use preset_file alone."),
                },
                "required": ["format", "out"],
            },
        }),
        json!({
            "name": "render_preview",
            "description": "Draw a preview PNG with no window or GPU and return the file path.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "out": string_arg("Output PNG path."),
                    "size": string_arg("Frame size as WIDTHxHEIGHT, default 1280x800."),
                    "mode": string_arg("Render mode, default lit."),
                    "path": string_arg("Optional scene file to render instead of the tree in memory."),
                    "species": string_arg("Optional species file to render instead of the tree in memory."),
                    "preset_file": string_arg("Optional reusable preset file to render. Use preset_file alone."),
                    "variation_seed": { "type": "integer", "description": "Optional variation seed override." },
                    "individual": { "type": "integer", "description": "Optional individual index to render." },
                    "seed_mode": string_arg("Optional seed mode: fixed or random."),
                    "forest": { "type": "boolean", "description": "Render a forest preview instead of a single plant." },
                    "forest_seed": { "type": "integer", "description": "Optional forest scatter seed." },
                    "forest_count": { "type": "integer", "description": "Optional forest tree count." },
                    "forest_species": { "type": "array", "description": "Mixed forest species: file paths or {species, share} objects.", "items": {} },
                    "forest_file": string_arg("Optional forest JSON file with species, density and cluster settings."),
                    "forest_density": { "type": "number", "description": "Trees per 100 square meters when placement is density." },
                    "forest_spacing": { "type": "number", "description": "Minimum trunk spacing in meters." },
                    "forest_cluster": { "type": "number", "description": "Cluster strength from 0 to 1." },
                    "forest_cluster_size": { "type": "number", "description": "Cluster patch size in meters." },
                    "forest_tilt": { "type": "number", "description": "Natural tilt away from vertical in degrees." },
                    "lod_fade": { "type": "number", "description": "LOD crossfade band as a fraction of the switch distance, 0 to 0.12; 0 switches hard." },
                    "competition": { "type": "boolean", "description": "Competition over time: close same-layer trees shade each other, the smaller one grows slower and can die out. Off by default." },
                    "competition_strength": { "type": "number", "description": "How strongly shade slows the smaller tree, 0 to 1." },
                    "competition_shading": { "type": "number", "description": "How strongly close same-layer neighbours shade each other, 0 to 1." },
                    "competition_die_out": { "type": "number", "description": "Shade a tree can take before it dies out, 0 to 1. 1 turns die-out off." },
                    "competition_tolerance": { "type": "number", "description": "Default species shade tolerance, 0 (intolerant) to 1 (tolerant)." },
                    "soil": { "type": "boolean", "description": "Soil and water fields under the forest: depth, quality and water table shape growth, height and leaf density. Off by default." },
                    "soil_seed": { "type": "integer", "description": "Seed of the procedural soil field." },
                    "soil_scale": { "type": "number", "description": "Feature size of the procedural soil field, 4 to 200 metres." },
                    "soil_depth_min": { "type": "number", "description": "Shallowest soil depth in metres, 0.05 to 3." },
                    "soil_depth_max": { "type": "number", "description": "Deepest soil depth in metres, 0.05 to 3." },
                    "soil_quality_min": { "type": "number", "description": "Poorest soil quality, 0 to 1." },
                    "soil_quality_max": { "type": "number", "description": "Richest soil quality, 0 to 1." },
                    "soil_water_min": { "type": "number", "description": "Shallowest water table in metres below ground, 0 to 5." },
                    "soil_water_max": { "type": "number", "description": "Deepest water table in metres below ground, 0 to 5." },
                    "soil_depth_map": { "type": "string", "description": "Greyscale image path for soil depth. Empty uses the seeded field." },
                    "soil_quality_map": { "type": "string", "description": "Greyscale image path for soil quality. Empty uses the seeded field." },
                    "soil_water_map": { "type": "string", "description": "Greyscale image path for the water table. Empty uses the seeded field." },
                    "snow": { "type": "boolean", "description": "Snow load: snow gathers on upward-facing branches and leaf cards and bends them down. Weight is the season's snow amount times snow_load; 0 in summer. Off by default." },
                    "snow_load": { "type": "number", "description": "Snow load amount, 0 to 1. 0 keeps the old shape; 1 uses the full season snow." },
                    "season": string_arg("Optional season: spring, summer, autumn or winter."),
                    "season_amount": { "type": "number", "description": "Season blend from 0 (previous season) to 1 (selected season), default 1." },
                    "season_blend": { "type": "number", "description": "GPU season blend for previews, 0 (previous season) to 1 (settled season), default 1. Exports write the settled season." },
                    "season_blend_seconds": { "type": "number", "description": "Seconds a season change takes to animate in the viewport, 0 to 10, default 1.5." },
                    "stage": string_arg("Optional growth stage: seedling, sapling, young, mature or old."),
                    "stage_blend": { "type": "number", "description": "Growth stage blend from 0 (selected stage) to 1 (next older stage), default 0." },
                    "age": { "type": "number", "description": "Age in years, 0 to the lifespan. Drives the stage and blend along the age curve: fast when young, slow when old." },
                    "max_age": { "type": "number", "description": "Lifespan in years, 1 to 5000: the age at which the plant reaches Old. Default 400." },
                    "growth_rate": { "type": "number", "description": "Growth rate from 0.05 to 10, default 1. Higher reaches every stage earlier in life." },
                    "stage_spread": { "type": "number", "description": "Forest stage spread from 0 to 1. Each tree gets a stage from the forest seed; 0 keeps one age." },
                    "age_spread": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "Forest age spread [min, max] in years. Each tree gets an age from the forest seed inside the range, so a stand mixes ages; turns Forest mode on." },
                    "ground": { "type": "boolean", "description": "Grow the ground layer of grasses, flowers, moss, ferns and bushes under the forest." },
                    "ground_seed": { "type": "integer", "description": "Ground layer seed. The same seed and settings give the same ground." },
                    "ground_density": { "type": "number", "description": "Ground cover density from 0 to 1." },
                    "ground_height": { "type": "number", "description": "Ground height multiplier from 0.2 to 2.5." },
                    "ground_color": { "type": "number", "description": "Per-plant ground colour variation from 0 to 1." },
                    "ground_patches": { "type": "number", "description": "Ground patches of one kind, from 0 to 1." },
                    "ground_clearings": { "type": "number", "description": "Bare clearings in the ground layer, from 0 to 1." },
                    "leaf_translucency": { "type": "number", "description": "Leaf translucency from 0 to 1." },
                    "time_of_day": { "type": "number", "description": "Time of day in hours (0 to 24); drives sun, sky and ambient together." },
                    "sun_elevation": { "type": "number", "description": "Sun elevation above the horizon, in degrees (-10 to 90)." },
                    "sun_azimuth": { "type": "number", "description": "Sun azimuth around the plant, in degrees (0 to 360)." },
                    "sun_intensity": { "type": "number", "description": "Sun strength multiplier (0 to 4)." },
                    "sun_colour": { "type": "string", "description": "Sun light colour: R,G,B from 0 to 1, or #rrggbb." },
                    "sun_softness": { "type": "number", "description": "Sun softness from 0 to 1." },
                    "sky_preset": { "type": "string", "description": "Sky preset: clear, golden_hour, overcast, jungle, studio or night." },
                    "sky_colour": { "type": "string", "description": "Sky zenith colour: R,G,B or #rrggbb." },
                    "horizon_colour": { "type": "string", "description": "Sky horizon colour: R,G,B or #rrggbb." },
                    "sky_brightness": { "type": "number", "description": "Sky brightness multiplier (0.2 to 2)." },
                    "backdrop": { "type": "string", "description": "Backdrop: sky_gradient, studio_neutral or dark_viewport." },
                    "ambient_intensity": { "type": "number", "description": "Ambient and fill light strength (0 to 2)." },
                    "ambient_colour": { "type": "string", "description": "Ambient and fill light colour: R,G,B or #rrggbb." },
                    "ground_bounce": { "type": "string", "description": "Ground bounce light colour: R,G,B or #rrggbb." },
                    "exposure": { "type": "number", "description": "Exposure in stops (-3 to 3)." },
                    "contrast": { "type": "number", "description": "Contrast around mid grey (0.5 to 1.8)." },
                    "gamma": { "type": "number", "description": "Display gamma (0.6 to 1.6)." },
                    "saturation": { "type": "number", "description": "Saturation (0 to 2)." },
                    "shadow_strength": { "type": "number", "description": "Ground shadow strength (0 to 1)." },
                    "shadow_softness": { "type": "number", "description": "Ground shadow softness (0 to 1)." },
                    "fog_density": { "type": "number", "description": "Height fog density at the base height, per metre (0 to 0.15)." },
                    "fog_height": { "type": "number", "description": "Fog base height in metres (-50 to 200)." },
                    "fog_falloff": { "type": "number", "description": "Fog height falloff in metres (0.5 to 200)." },
                    "fog_distance": { "type": "number", "description": "Fog layer reach from the camera in metres (5 to 500)." },
                    "light_shafts": { "type": "number", "description": "Volumetric sun shafts through the canopy (0 to 1): beams in the air and a sun glow. Off by default; the Jungle sky preset turns them on." },
                    "light_shaft_length": { "type": "number", "description": "Light shaft beam length in metres (2 to 80)." },
                    "light_shaft_width": { "type": "number", "description": "Light shaft beam width in metres (0.2 to 6)." },
                    "light_shaft_colour": { "type": "string", "description": "Light shaft beam colour: R,G,B or #rrggbb." },
                    "fog_colour": { "type": "string", "description": "Fog colour: R,G,B or #rrggbb." },
                    "ground_material_colour": { "type": "string", "description": "Colour of the ground under the single-tree props: R,G,B or #rrggbb." },
                    "grass_density": { "type": "number", "description": "Ground prop grass density multiplier, 0 to 1." },
                    "rock_scatter": { "type": "number", "description": "Ground prop rock scatter multiplier, 0 to 1." },
                    "subsurface": { "type": "number", "description": "Leaf subsurface look from 0 to 1." },
                    "bark_bump": { "type": "number", "description": "Bark bump strength from 0 to 1." },
                    "bark_wetness": { "type": "number", "description": "Bark wetness from 0 to 1." },
                    "bake_ao": { "type": "boolean", "description": "Bake per-vertex ambient occlusion into the generated tree and plant geometry." },
                    "bake_normal_map": { "type": "boolean", "description": "Bake bark and leaf tangent-space normal maps, written next to the export and referenced by the materials." },
                    "bake_resolution": { "type": "integer", "description": "Side of each baked normal map in pixels, 64 to 1024." },
                    "bake_strength": { "type": "number", "description": "Strength of both bakes from 0 to 1." },
                    "lod_materials": { "type": "object", "description": "Per-LOD material overrides, keyed by LOD level 0 to 3. Each entry takes bark_color, leaf_color, roughness, leaf_cards, billboard_tint and bake_source (own or lod0)." },
                    "material_variation": { "type": "number", "description": "Per-plant material colour variation from 0 to 1." },
                    "material_seed": { "type": "integer", "description": "Seed of the per-plant material variation." },
                    "shader_graph": string_arg("Path to a shader graph JSON file to load for the target material."),
                    "shader_target": string_arg("Target material for the shader flags: bark, leaf or snow. Default bark."),
                    "shader_preset": string_arg("Load a built-in shader preset: bark, leaf or snow."),
                    "shader_colour": string_arg("Base colour of the shader graph: R,G,B from 0 to 1, or #rrggbb."),
                    "shader_roughness": { "type": "number", "description": "Output roughness of the shader graph from 0 to 1." },
                    "shader_noise": { "type": "number", "description": "Noise blend amount of the shader graph from 0 to 1." },
                    "roots": { "type": "boolean", "description": "Grow the procedural root system under the trunk." },
                    "root_levels": { "type": "integer", "description": "Root branching levels from 0 to 3." },
                    "environment": { "type": "boolean", "description": "Turn environment-aware growth on or off (terrain, light, obstacles)." },
                    "env_terrain": { "type": "string", "enum": ["flat", "procedural", "image"], "description": "Terrain height source for environment-aware growth." },
                    "env_heightmap": { "type": "string", "description": "Heightmap image path for env_terrain image." },
                    "env_height_scale": { "type": "number", "description": "Terrain elevation range in metres either side of zero." },
                    "env_map_size": { "type": "number", "description": "World size an image map covers, in metres." },
                    "env_surface": { "type": "string", "enum": ["soil", "rock", "sand", "snow"], "description": "Plain ground surface type." },
                    "env_rock_slope": { "type": "number", "description": "Slope in degrees where ground turns to rock." },
                    "env_snow_line": { "type": "number", "description": "Height fraction where soil turns to snow." },
                    "env_sand_level": { "type": "number", "description": "Height fraction below which soil turns to sand; 0 is off." },
                    "env_slope_limit": { "type": "number", "description": "Slope in degrees where growth slows and stops." },
                    "env_temperature": { "type": "number", "description": "Air temperature at the site in degrees Celsius; 15 is neutral, cold and hot sites grow slower." },
                    "env_snow_shorten": { "type": "number", "description": "How much a snow surface shortens the season, 0 to 1." },
                    "env_light": { "type": "boolean", "description": "Turn light-aware growth on or off." },
                    "env_light_strength": { "type": "number", "description": "Light response strength, 0 to 1." },
                    "env_sun_azimuth": { "type": "number", "description": "Sun compass direction in degrees." },
                    "env_sun_elevation": { "type": "number", "description": "Sun height above the horizon in degrees." },
                    "env_obstacle_bend": { "type": "boolean", "description": "Bend the trunk and branches around the root obstacle list." },
                    "eco": { "type": "boolean", "description": "Turn ecosystem distribution on or off." },
                    "eco_elevation_min": { "type": "number", "description": "Lowest ground elevation a tree may stand on, in metres." },
                    "eco_elevation_max": { "type": "number", "description": "Highest ground elevation a tree may stand on, in metres." },
                    "eco_slope_limit": { "type": "number", "description": "Steepest ground slope a tree may stand on, in degrees." },
                    "eco_moisture_min": { "type": "number", "description": "Lowest ground moisture, 0 to 1." },
                    "eco_moisture_max": { "type": "number", "description": "Highest ground moisture, 0 to 1." },
                    "eco_moisture_map": { "type": "string", "description": "Moisture map image path." },
                    "eco_mask": { "type": "string", "description": "Distribution mask image path; white allows trees." },
                    "eco_exclusions": { "type": "array", "description": "Exclusion areas: objects with shape circle (center, radius) or rect (center, size)." },
                    "eco_spacing": { "type": "number", "description": "Competition spacing floor in metres: closer trees thin out." },
                    "root_spread": { "type": "number", "description": "Root system spread around the trunk in metres." },
                    "root_depth": { "type": "number", "description": "Root system depth in metres." },
                    "root_spread_angle": { "type": "number", "description": "Root spread angle in degrees." },
                    "root_length_ratio": { "type": "number", "description": "Child root length as a fraction of its parent." },
                    "root_ground_depth": { "type": "number", "description": "Ground plane depth the roots stop at, in metres." },
                    "root_obstacles": { "type": "array", "description": "Ground obstacles the roots bend around: objects with center [x, z], radius and height.", "items": { "type": "object" } },
                    "gust_strength": { "type": "number", "description": "Travelling gust strength, 0 to 1." },
                    "gust_length": { "type": "number", "description": "Travelling gust length along the wind in metres." },
                    "gust_speed": { "type": "number", "description": "Travelling gust speed over the ground in metres per second." },
                    "wind_zones": { "type": "array", "description": "Per-zone wind response: objects with zone (trunk, leaves or branch1 to branch4), sway 0 to 1, flutter 0 to 1 and phase in degrees.", "items": { "type": "object" } },
                    "root_tap_count": { "type": "integer", "description": "Tap root count from 0 to 2." },
                    "root_tap_angle": { "type": "number", "description": "Tap root angle in degrees." },
                    "root_tap_taper": { "type": "number", "description": "Tap root tip radius as a fraction of the base radius." },
                    "root_tap_spread": { "type": "number", "description": "Tap root reach in metres." },
                    "root_tap_depth": { "type": "number", "description": "Tap root depth in metres." },
                    "root_lateral_count": { "type": "integer", "description": "Lateral root count from 0 to 16." },
                    "root_lateral_angle": { "type": "number", "description": "Lateral root angle in degrees." },
                    "root_lateral_taper": { "type": "number", "description": "Lateral root taper." },
                    "root_lateral_spread": { "type": "number", "description": "Lateral root reach in metres." },
                    "root_lateral_depth": { "type": "number", "description": "Lateral root depth in metres." },
                    "root_fine_count": { "type": "integer", "description": "Fine roots per parent root from 0 to 6." },
                    "root_fine_angle": { "type": "number", "description": "Fine root angle in degrees." },
                    "root_fine_taper": { "type": "number", "description": "Fine root taper." },
                    "root_fine_spread": { "type": "number", "description": "Fine root reach in metres." },
                    "root_fine_depth": { "type": "number", "description": "Fine root depth in metres." },
                },
                "required": ["out"],
            },
        }),
        json!({
            "name": "load_scene",
            "description": "Load a scene file into memory and return a short summary.",
            "inputSchema": {
                "type": "object",
                "properties": { "path": string_arg("Scene file path to load.") },
                "required": ["path"],
            },
        }),
        json!({
            "name": "save_scene",
            "description": "Save the tree in memory to a scene file and return the path.",
            "inputSchema": {
                "type": "object",
                "properties": { "out": string_arg("Scene file path to write.") },
            },
        }),
        json!({
            "name": "list_individuals",
            "description": "List captured individuals in grove_individuals/ (or dir).",
            "inputSchema": {
                "type": "object",
                "properties": { "dir": string_arg("Folder with individual files. Defaults to grove_individuals.") },
            },
        }),
        json!({
            "name": "list_ecosystems",
            "description": "List built-in and saved multi-species ecosystem presets (Oak woodland, Hedgerow, Birch stand, Meadow edge, Conifer slope).",
            "inputSchema": {
                "type": "object",
                "properties": { "dir": string_arg("Folder with saved ecosystem presets. Defaults to grove_ecosystems.") },
            },
        }),
        json!({
            "name": "save_ecosystem",
            "description": "Save an ecosystem preset (from a built-in, or from the forest in memory) to grove_ecosystems/ or an exact out path.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": string_arg("Preset display name."),
                    "preset": string_arg("Start from this built-in or saved preset."),
                    "seed": { "type": "integer", "description": "Optional scatter seed override." },
                    "dir": string_arg("Folder for saved presets. Defaults to grove_ecosystems."),
                    "out": string_arg("Exact output file path."),
                },
            },
        }),
        json!({
            "name": "build_ecosystem",
            "description": "Build a complete multi-species forest from an ecosystem preset into the scene in memory, optionally saving the scene to out.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "preset": string_arg("Preset name, slug or file path."),
                    "seed": { "type": "integer", "description": "Optional scatter seed override." },
                    "dir": string_arg("Folder with saved presets. Defaults to grove_ecosystems."),
                    "out": string_arg("Optional scene file to save."),
                },
                "required": ["preset"],
            },
        }),
        json!({
            "name": "save_individual",
            "description": "Capture the plant in memory, or one tree of the forest in memory by tree index, as a named individual with a software-rendered thumbnail in grove_individuals/.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": string_arg("Name of the captured individual."),
                    "tree": { "type": "integer", "description": "Tree index in the forest in memory. Omit to capture the single plant." },
                    "dir": string_arg("Folder for individual files. Defaults to grove_individuals."),
                },
            },
        }),
        json!({
            "name": "open_individual",
            "description": "Open a captured individual as a new plant in memory.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": string_arg("Individual name in the library."),
                    "path": string_arg("Individual file path, instead of name."),
                    "dir": string_arg("Folder with individual files. Defaults to grove_individuals."),
                },
            },
        }),
        json!({
            "name": "rename_individual",
            "description": "Rename a captured individual in the library.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": string_arg("Current individual name."),
                    "new_name": string_arg("New individual name."),
                    "dir": string_arg("Folder with individual files. Defaults to grove_individuals."),
                },
                "required": ["name", "new_name"],
            },
        }),
        json!({
            "name": "delete_individual",
            "description": "Delete a captured individual and its thumbnail.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": string_arg("Individual name."),
                    "path": string_arg("Individual file path, instead of name."),
                    "dir": string_arg("Folder with individual files. Defaults to grove_individuals."),
                },
            },
        }),
        json!({
            "name": "select_trees",
            "description": "Select forest trees in memory by display index list; the selection saves with the scene.",
            "inputSchema": {
                "type": "object",
                "properties": { "trees": { "description": "Tree indices such as \"1,4,7\" or [1,4,7]." } },
                "required": ["trees"],
            },
        }),
        json!({
            "name": "regrow_trees",
            "description": "Regrow the listed trees with new seeds without touching other trees.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "trees": { "description": "Tree indices such as \"1,4,7\" or [1,4,7]." },
                    "seed": { "type": "integer", "description": "Optional base seed for the new trees." },
                },
                "required": ["trees"],
            },
        }),
        json!({
            "name": "swap_trees",
            "description": "Swap the listed trees to another species, by species library id or forest species index.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "trees": { "description": "Tree indices such as \"1,4,7\" or [1,4,7]." },
                    "species_library": string_arg("Species library id, such as oak or birch."),
                    "species_index": { "type": "integer", "description": "Index in the forest species list." },
                },
                "required": ["trees"],
            },
        }),
        json!({
            "name": "delete_trees",
            "description": "Delete the listed trees without touching other trees.",
            "inputSchema": {
                "type": "object",
                "properties": { "trees": { "description": "Tree indices such as \"1,4,7\" or [1,4,7]." } },
                "required": ["trees"],
            },
        }),
        json!({
            "name": "age_trees",
            "description": "Set or clear the age override on the listed trees.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "trees": { "description": "Tree indices such as \"1,4,7\" or [1,4,7]." },
                    "age": { "type": ["number", "null"], "description": "Age in years, or null to clear the override." },
                },
                "required": ["trees"],
            },
        }),
    ]
}

fn require_str(args: &Value, key: &str) -> Result<String, String> {
    optional_str(args, key).ok_or_else(|| format!("Missing argument: {key}."))
}

fn optional_str(args: &Value, key: &str) -> Option<String> {
    match args.get(key) {
        Some(Value::String(text)) if !text.trim().is_empty() => Some(text.clone()),
        Some(Value::Number(number)) => Some(number.to_string()),
        _ => None,
    }
}

fn optional_u64(args: &Value, key: &str) -> Result<Option<u64>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) => number
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("Argument {key} must be a whole number.")),
        Some(Value::String(text)) => text
            .trim()
            .parse::<u64>()
            .map(Some)
            .map_err(|_| format!("Argument {key} must be a whole number.")),
        Some(_) => Err(format!("Argument {key} must be a whole number.")),
    }
}

fn error_response(id: Value, code: i64, message: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    })
    .to_string()
}
