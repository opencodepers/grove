//! Batch mode: build and export many plants, scenes or a population from one
//! JSON manifest, with no window.
//!
//! Jobs run in parallel on scoped worker threads. Each job is independent, so
//! the output files depend only on the manifest and never on the job order.
//! Progress lines print as jobs finish, and every failure names its job.

use crate::agent;
use crate::presets;
use crate::scene::{self, SceneFile};
use crate::species::{self, SeedMode, SpeciesFile};
use crate::tree::forest::{ForestParams, ForestSpecies, SceneMode};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Instant;

/// Version written into batch manifests.
pub const BATCH_VERSION: u32 = 1;

/// One batch manifest.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct BatchManifest {
    pub version: u32,
    pub jobs: Vec<BatchJob>,
}

impl Default for BatchManifest {
    fn default() -> Self {
        Self {
            version: BATCH_VERSION,
            jobs: Vec::new(),
        }
    }
}

/// A species inside a population job: either a path or a preset id, or an
/// object with a share and a path or preset.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum PopulationSpecies {
    Name(String),
    Entry {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        species: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        preset: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        share: Option<f32>,
    },
}

/// The `species` field: a path or preset for a species job, or a list for a
/// population job.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum SpeciesField {
    One(String),
    Many(Vec<PopulationSpecies>),
}

/// One job in a manifest. Fields that do not apply to the job kind are
/// ignored, so a manifest stays simple and hand-editable.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct BatchJob {
    /// `species`, `scene` or `population`.
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Species file path (species job) or species list (population job).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species: Option<SpeciesField>,
    /// Built-in preset id for a species job or a population entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variation_seed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub individual: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<f32>,
}

/// What one batch run did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatchSummary {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub elapsed_ms: u128,
}

impl BatchSummary {
    /// The one-line summary printed at the end of a run.
    pub fn line(&self) -> String {
        if self.failed == 0 {
            format!(
                "Batch complete: {} of {} jobs succeeded in {} ms.",
                self.succeeded, self.total, self.elapsed_ms
            )
        } else {
            format!(
                "Batch finished with errors: {} succeeded, {} failed of {} jobs in {} ms.",
                self.succeeded, self.failed, self.total, self.elapsed_ms
            )
        }
    }
}

/// One finished job, sent back to the main thread for ordered printing.
struct JobResult {
    name: String,
    outcome: Result<String, String>,
}

/// Read `manifest`, print one progress line per job as it finishes, print the
/// summary, and return it. `Err` is only for a manifest that cannot be read or
/// parsed; job failures are counted in the summary.
pub fn run(manifest_path: &Path) -> Result<BatchSummary, String> {
    let text = fs::read_to_string(manifest_path)
        .map_err(|error| format!("Cannot read manifest {}: {error}", manifest_path.display()))?;
    let manifest: BatchManifest = serde_json::from_str(&text)
        .map_err(|error| format!("Cannot read manifest {}: {error}", manifest_path.display()))?;
    if manifest.version == 0 || manifest.version > BATCH_VERSION {
        return Err(format!(
            "Manifest {} has version {}; this build reads version {}.",
            manifest_path.display(),
            manifest.version,
            BATCH_VERSION
        ));
    }
    if manifest.jobs.is_empty() {
        return Err(format!("Manifest {} has no jobs.", manifest_path.display()));
    }
    let base_dir = manifest_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let total = manifest.jobs.len();
    let started = Instant::now();
    let threads = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1)
        .clamp(1, total);
    let next = AtomicUsize::new(0);
    let (sender, receiver) = mpsc::channel::<JobResult>();
    let jobs = &manifest.jobs;
    let base = &base_dir;
    let summary = std::thread::scope(|scope| {
        for _ in 0..threads {
            let sender = sender.clone();
            let next = &next;
            scope.spawn(move || {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(index) else {
                        break;
                    };
                    let name = job_name(job, index);
                    let outcome = run_job(job, base, index);
                    if sender
                        .send(JobResult {
                            name: name.clone(),
                            outcome,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            });
        }
        drop(sender);
        let mut summary = BatchSummary {
            total,
            ..BatchSummary::default()
        };
        let mut done = 0usize;
        while let Ok(result) = receiver.recv() {
            done += 1;
            match &result.outcome {
                Ok(message) => {
                    summary.succeeded += 1;
                    println!("[{done}/{total}] ok {} -> {}", result.name, message);
                }
                Err(error) => {
                    summary.failed += 1;
                    println!(
                        "[{done}/{total}] failed {}: {}",
                        result.name,
                        one_line(error)
                    );
                }
            }
        }
        summary.elapsed_ms = started.elapsed().as_millis();
        println!("{}", summary.line());
        summary
    });
    Ok(summary)
}

/// The display name of a job: its name, else its output stem, else its kind
/// and one-based number.
fn job_name(job: &BatchJob, index: usize) -> String {
    if let Some(name) = job.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
        return name.to_owned();
    }
    if let Some(out) = job.out.as_deref() {
        if let Some(stem) = Path::new(out)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .filter(|stem| !stem.is_empty())
        {
            return stem.to_owned();
        }
    }
    match job.species.as_ref() {
        Some(SpeciesField::One(value)) => value.clone(),
        _ => format!("{} job {}", job.kind.trim(), index + 1),
    }
}

fn one_line(error: &str) -> String {
    error
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Resolve a path inside a manifest relative to the manifest folder.
fn resolve(base: &Path, value: &str) -> PathBuf {
    let path = Path::new(value.trim());
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    }
}

fn seed_mode(value: Option<&str>) -> Result<Option<SeedMode>, String> {
    match value {
        None => Ok(None),
        Some(text) => SeedMode::from_id(text)
            .map(Some)
            .ok_or_else(|| format!("cannot read seed_mode '{text}' (use fixed or random)")),
    }
}

fn format_of(job: &BatchJob, default: &str) -> Result<String, String> {
    let format = job
        .format
        .as_deref()
        .map(str::trim)
        .filter(|f| !f.is_empty())
        .unwrap_or(default)
        .to_ascii_lowercase();
    match format.as_str() {
        "glb" | "gltf" | "obj" => Ok(format),
        other => Err(format!(
            "cannot read format '{other}' (use glb, gltf or obj)"
        )),
    }
}

fn out_path(job: &BatchJob, base: &Path) -> Result<PathBuf, String> {
    let out = job
        .out
        .as_deref()
        .map(str::trim)
        .filter(|out| !out.is_empty())
        .ok_or_else(|| "the job has no \"out\" path".to_owned())?;
    Ok(resolve(base, out))
}

/// Run one job; `Ok` is the output path shown after `->`.
fn run_job(job: &BatchJob, base: &Path, _index: usize) -> Result<String, String> {
    let kind = job.kind.trim().to_ascii_lowercase();
    match kind.as_str() {
        "species" => run_species(job, base),
        "scene" => run_scene_job(job, base),
        "population" => run_population(job, base),
        "" => Err("the job has no \"kind\" (use species, scene or population)".to_owned()),
        other => Err(format!(
            "unknown job kind '{other}' (use species, scene or population)"
        )),
    }
}

/// Build and export one plant from a species file or a built-in preset.
fn run_species(job: &BatchJob, base: &Path) -> Result<String, String> {
    let format = format_of(job, "gltf")?;
    let out = out_path(job, base)?;
    let mode = seed_mode(job.seed_mode.as_deref())?;
    let scene = match (&job.species, &job.preset) {
        (Some(SpeciesField::One(path)), None) => {
            let raw = path.clone();
            let path = resolve(base, &raw);
            let options = agent::SceneOptions {
                seed: job.seed,
                variation_seed: job.variation_seed,
                individual: job.individual,
                seed_mode: mode,
                ..agent::SceneOptions::default()
            };
            if path.is_file() {
                agent::scene_from_species_with(&path, &options)?
            } else if crate::tree::library::find(raw.trim()).is_some() {
                // A species library id (the value `--species-library` takes)
                // works wherever a species file path works.
                agent::library_scene(raw.trim(), &options)?
            } else {
                return Err(format!(
                    "species file {} does not exist and '{}' is not a species library id",
                    path.display(),
                    raw.trim()
                ));
            }
        }
        (None, Some(preset)) => {
            let mut scene = agent::new_scene(preset, job.seed)?;
            if let Some(seed) = job.variation_seed {
                scene.variation.seed = seed;
            }
            if let Some(index) = job.individual {
                scene.variation_index = index;
            }
            if let Some(mode) = mode {
                scene.seed_mode = mode;
            }
            scene
        }
        (Some(SpeciesField::One(_)), Some(_)) => {
            return Err("use one of \"species\" or \"preset\", not both".to_owned());
        }
        (Some(SpeciesField::Many(_)), _) => {
            return Err(
                "a species job takes one species path or library id; use a population job for a list".to_owned(),
            );
        }
        (None, None) => {
            return Err(
                "a species job needs a \"species\" file path, species library id or a \"preset\" id".to_owned(),
            );
        }
    };
    create_parent(&out)?;
    agent::export_scene(&scene, &format, &out)?;
    Ok(out.display().to_string())
}

/// Load a scene file and export it.
fn run_scene_job(job: &BatchJob, base: &Path) -> Result<String, String> {
    let format = format_of(job, "gltf")?;
    let out = out_path(job, base)?;
    let scene_path = job
        .scene
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .ok_or_else(|| "a scene job needs a \"scene\" file path".to_owned())?;
    let scene_file = resolve(base, scene_path);
    let scene = scene::load_scene(&scene_file)?;
    create_parent(&out)?;
    agent::export_scene(&scene, &format, &out)?;
    Ok(out.display().to_string())
}

/// Build and export a forest population from a species list.
fn run_population(job: &BatchJob, base: &Path) -> Result<String, String> {
    let format = format_of(job, "glb")?;
    let out = out_path(job, base)?;
    let list = match &job.species {
        Some(SpeciesField::Many(list)) => list,
        Some(SpeciesField::One(single)) => {
            return Err(format!(
                "a population job needs a \"species\" list, not the single value '{single}'"
            ));
        }
        None => {
            return Err("a population job needs a \"species\" list".to_owned());
        }
    };
    if list.is_empty() {
        return Err("the population species list is empty".to_owned());
    }
    let mode = seed_mode(job.seed_mode.as_deref())?;
    let seed = job.seed.unwrap_or(1);
    let mut entries = Vec::with_capacity(list.len());
    let mut base_scene: Option<SceneFile> = None;
    for entry in list {
        let (path, preset, name, share) = match entry {
            PopulationSpecies::Name(value) => (Some(value.clone()), None, None, 1.0),
            PopulationSpecies::Entry {
                species,
                preset,
                name,
                share,
            } => (
                species.clone(),
                preset.clone(),
                name.clone(),
                share.unwrap_or(1.0).max(0.0),
            ),
        };
        let species_entry = match (path, preset) {
            (Some(path), None) => {
                let resolved = resolve(base, &path);
                // A species file path, or a species library id (the value
                // `--species-library` takes).
                let (file, embedded) = if resolved.is_file() {
                    (species::load_any_species_file(&resolved)?, false)
                } else if let Some(entry) = crate::tree::library::find(path.trim()) {
                    (entry.species(), true)
                } else {
                    return Err(format!(
                        "population species {} is not a file and '{}' is not a species library id",
                        resolved.display(),
                        path.trim()
                    ));
                };
                if base_scene.is_none() {
                    let mut scene = SceneFile::new(
                        file.params(),
                        file.materials.clone(),
                        crate::model::Wind::default(),
                        crate::lod::LOD_COUNT,
                        1.0,
                    );
                    scene.variation = file.variation;
                    scene.seed_mode = file.seed.mode;
                    scene.season = file.season;
                    scene.season_amount = file.season_amount;
                    scene.forest.season = file.season;
                    scene.forest.season_amount = file.season_amount;
                    base_scene = Some(scene);
                }
                let entry = if embedded {
                    let mut definition = file.clone();
                    if let Some(name) = name {
                        definition.name = name;
                    }
                    ForestSpecies::from_definition(definition, share)
                } else {
                    let mut entry =
                        ForestSpecies::from_file(&resolved.display().to_string(), share);
                    if let Some(name) = name {
                        entry.name = name;
                    }
                    entry
                };
                entry
            }
            (None, Some(preset)) => {
                let scene = agent::new_scene(&preset, Some(seed))?;
                if base_scene.is_none() {
                    base_scene = Some(scene.clone());
                }
                let species_name = name.unwrap_or_else(|| {
                    presets::find_builtin(&preset)
                        .map(|preset| preset.name.to_owned())
                        .unwrap_or_else(|| preset.clone())
                });
                let definition =
                    SpeciesFile::from_plant(species_name, &scene.params, &scene.materials);
                ForestSpecies::from_definition(definition, share)
            }
            (Some(_), Some(_)) => {
                return Err(
                    "a population species entry cannot have both \"species\" and \"preset\""
                        .to_owned(),
                );
            }
            (None, None) => {
                return Err("a population species entry needs \"species\" or \"preset\"".to_owned());
            }
        };
        entries.push(species_entry);
    }
    let mut scene = base_scene.ok_or_else(|| "the population has no species".to_owned())?;
    scene.mode = SceneMode::Forest;
    scene.forest = ForestParams {
        count: job.count.unwrap_or(12).clamp(2, 5000),
        width: job.width.unwrap_or(20.0).clamp(4.0, 400.0),
        depth: job.depth.unwrap_or(20.0).clamp(4.0, 400.0),
        seed,
        species: entries,
        ..ForestParams::default()
    };
    if let Some(seed) = job.variation_seed {
        scene.variation.seed = seed;
    }
    if let Some(index) = job.individual {
        scene.variation_index = index;
    }
    if let Some(mode) = mode {
        scene.seed_mode = mode;
    }
    create_parent(&out)?;
    agent::export_scene(&scene, &format, &out)?;
    Ok(out.display().to_string())
}

fn create_parent(out: &Path) -> Result<(), String> {
    if let Some(parent) = out.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|error| format!("Cannot create {}: {error}", parent.display()))?;
    }
    Ok(())
}
