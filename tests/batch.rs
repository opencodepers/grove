//! Batch mode proof: `grove batch <manifest>` builds and exports many plants
//! or a population with no window, runs in parallel, prints progress and a
//! summary, and names the job that failed.

use grove::batch::{BatchJob, BatchManifest, SpeciesField};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn grove(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_grove"))
        .args(args)
        .output()
        .expect("run grove")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn species_file(name: &str) -> String {
    repo()
        .join("examples/species")
        .join(name)
        .display()
        .to_string()
}

fn write_manifest(dir: &Path, manifest: &BatchManifest) -> PathBuf {
    let path = dir.join("manifest.json");
    let text = serde_json::to_string_pretty(manifest).expect("manifest JSON");
    std::fs::write(&path, text).expect("write manifest");
    path
}

fn species_job(name: &str, species: &str, out: &str) -> BatchJob {
    BatchJob {
        kind: "species".to_owned(),
        name: Some(name.to_owned()),
        species: Some(SpeciesField::One(species.to_owned())),
        format: Some("gltf".to_owned()),
        out: Some(out.to_owned()),
        ..BatchJob::default()
    }
}

fn assert_gltf(path: &Path) {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    let value: serde_json::Value = serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("parse {} as JSON: {error}", path.display()));
    assert!(
        value.get("asset").is_some(),
        "{} has no glTF asset block",
        path.display()
    );
    assert!(
        value["asset"].get("version").is_some(),
        "{} has no glTF asset version",
        path.display()
    );
    assert!(
        value
            .get("meshes")
            .and_then(|meshes| meshes.as_array())
            .is_some_and(|meshes| !meshes.is_empty()),
        "{} has no meshes",
        path.display()
    );
}

#[test]
fn sample_manifest_has_three_species_jobs_to_gltf() {
    let manifest_path = repo().join("examples/batch/manifest.json");
    let text = std::fs::read_to_string(&manifest_path).expect("read sample manifest");
    let manifest: BatchManifest = serde_json::from_str(&text).expect("parse sample manifest");
    assert_eq!(manifest.version, 1);
    assert_eq!(manifest.jobs.len(), 3, "sample manifest needs three jobs");
    let base = manifest_path.parent().expect("manifest folder");
    for job in &manifest.jobs {
        assert_eq!(job.kind, "species", "sample jobs are species jobs");
        assert_eq!(job.format.as_deref(), Some("gltf"));
        let Some(SpeciesField::One(species)) = &job.species else {
            panic!("sample job has no species file: {job:?}");
        };
        let species_path = base.join(species);
        assert!(
            species_path.is_file(),
            "sample species file is missing: {}",
            species_path.display()
        );
        assert!(
            job.out.as_deref().is_some_and(|out| out.ends_with(".gltf")),
            "sample output is not glTF: {job:?}"
        );
    }
    let population_path = repo().join("examples/batch/population.json");
    let population_text =
        std::fs::read_to_string(&population_path).expect("read population sample manifest");
    let population: BatchManifest =
        serde_json::from_str(&population_text).expect("parse population sample manifest");
    assert_eq!(population.jobs.len(), 1);
    assert_eq!(population.jobs[0].kind, "population");
    assert!(
        population.jobs[0]
            .species
            .as_ref()
            .is_some_and(|field| matches!(field, SpeciesField::Many(list) if list.len() >= 2)),
        "population sample needs a species list"
    );
}

#[test]
fn batch_builds_three_species_to_gltf() {
    let dir = tempfile::tempdir().expect("temp dir");
    let manifest = BatchManifest {
        version: 1,
        jobs: vec![
            species_job(
                "Oak job",
                &species_file("meadow_oak.species.json"),
                "out/oak.gltf",
            ),
            species_job(
                "Grass job",
                &species_file("meadow_grass.species.json"),
                "out/grass.gltf",
            ),
            species_job(
                "Palm job",
                &species_file("island_palm.species.json"),
                "out/palm.gltf",
            ),
        ],
    };
    let manifest_path = write_manifest(dir.path(), &manifest);
    let output = grove(&["batch", manifest_path.to_str().expect("manifest path")]);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(output.status.success(), "batch failed: {err}\n{out}");
    for name in ["Oak job", "Grass job", "Palm job"] {
        assert!(out.contains(name), "progress does not name {name}: {out}");
    }
    assert!(
        out.contains("[1/3]") && out.contains("[3/3]"),
        "progress lines missing: {out}"
    );
    assert!(
        out.contains("Batch complete: 3 of 3 jobs succeeded"),
        "summary missing: {out}"
    );
    for file in ["oak.gltf", "grass.gltf", "palm.gltf"] {
        let path = dir.path().join("out").join(file);
        assert!(path.is_file(), "{} was not written", path.display());
        assert!(
            std::fs::metadata(&path).expect("size").len() > 512,
            "{} is too small",
            path.display()
        );
        assert_gltf(&path);
    }
}

#[test]
fn batch_failure_names_the_failing_job_and_keeps_good_jobs() {
    let dir = tempfile::tempdir().expect("temp dir");
    let manifest = BatchManifest {
        version: 1,
        jobs: vec![
            species_job(
                "Good grass",
                &species_file("meadow_grass.species.json"),
                "out/good.gltf",
            ),
            species_job("Missing oak", "does_not_exist.species.json", "out/bad.gltf"),
        ],
    };
    let manifest_path = write_manifest(dir.path(), &manifest);
    let output = grove(&["batch", manifest_path.to_str().expect("manifest path")]);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(!output.status.success(), "batch must fail when a job fails");
    assert!(
        out.contains("failed Missing oak:"),
        "failure line must name the job: {out}"
    );
    assert!(
        out.contains("ok Good grass"),
        "the good job must still run: {out}"
    );
    assert!(
        out.contains("1 succeeded, 1 failed of 2 jobs"),
        "summary must count both results: {out}"
    );
    assert!(
        err.contains("1 of 2 batch jobs failed"),
        "stderr must explain the exit code: {err}"
    );
    assert!(
        dir.path().join("out/good.gltf").is_file(),
        "good job output was not written"
    );
    assert!(
        !dir.path().join("out/bad.gltf").exists(),
        "bad job must not write output"
    );
}

#[test]
fn batch_unknown_job_kind_names_the_job_and_keeps_going() {
    let dir = tempfile::tempdir().expect("temp dir");
    let manifest = BatchManifest {
        version: 1,
        jobs: vec![
            BatchJob {
                kind: "teleport".to_owned(),
                name: Some("Strange job".to_owned()),
                out: Some("out/strange.gltf".to_owned()),
                ..BatchJob::default()
            },
            species_job(
                "Good grass",
                &species_file("meadow_grass.species.json"),
                "out/good.gltf",
            ),
        ],
    };
    let manifest_path = write_manifest(dir.path(), &manifest);
    let output = grove(&["batch", manifest_path.to_str().expect("manifest path")]);
    let out = stdout(&output);
    assert!(!output.status.success());
    assert!(
        out.contains("failed Strange job:") && out.contains("unknown job kind 'teleport'"),
        "unknown kind error must name the job and the kind: {out}"
    );
    assert!(
        out.contains("ok Good grass"),
        "good job must still run: {out}"
    );
}

#[test]
fn batch_population_exports_a_forest_model_and_forest_json() {
    let dir = tempfile::tempdir().expect("temp dir");
    let manifest = BatchManifest {
        version: 1,
        jobs: vec![BatchJob {
            kind: "population".to_owned(),
            name: Some("Small grove".to_owned()),
            species: Some(SpeciesField::Many(vec![
                grove::batch::PopulationSpecies::Entry {
                    species: Some(species_file("meadow_grass.species.json")),
                    preset: None,
                    name: None,
                    share: Some(2.0),
                },
                grove::batch::PopulationSpecies::Entry {
                    species: None,
                    preset: Some("fern".to_owned()),
                    name: None,
                    share: Some(1.0),
                },
            ])),
            seed: Some(5),
            count: Some(4),
            width: Some(14.0),
            depth: Some(14.0),
            format: Some("glb".to_owned()),
            out: Some("out/grove.glb".to_owned()),
            ..BatchJob::default()
        }],
    };
    let manifest_path = write_manifest(dir.path(), &manifest);
    let output = grove(&["batch", manifest_path.to_str().expect("manifest path")]);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(
        output.status.success(),
        "population batch failed: {err}\n{out}"
    );
    assert!(
        out.contains("ok Small grove"),
        "progress missing job name: {out}"
    );
    assert!(
        out.contains("Batch complete: 1 of 1 jobs succeeded"),
        "summary missing: {out}"
    );
    let model = dir.path().join("out/grove.glb");
    assert!(model.is_file(), "population model was not written");
    let bytes = std::fs::read(&model).expect("read model");
    assert!(bytes.len() > 512, "population model is too small");
    assert_eq!(&bytes[..4], b"glTF", "population model is not a GLB");
    let forest = dir.path().join("out/forest.json");
    assert!(
        forest.is_file(),
        "forest.json was not written beside the model"
    );
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&forest).expect("read forest.json"))
            .expect("parse forest.json");
    let trees = json["trees"]
        .as_array()
        .expect("forest.json has no trees list");
    assert_eq!(trees.len(), 4, "population count was not kept");
}

#[test]
fn batch_species_job_can_use_a_built_in_preset_and_seed_mode() {
    let dir = tempfile::tempdir().expect("temp dir");
    let manifest = BatchManifest {
        version: 1,
        jobs: vec![BatchJob {
            kind: "species".to_owned(),
            name: Some("Seeded grass".to_owned()),
            preset: Some("grass".to_owned()),
            seed: Some(21),
            variation_seed: Some(9),
            individual: Some(2),
            seed_mode: Some("random".to_owned()),
            format: Some("gltf".to_owned()),
            out: Some("out/seeded_grass.gltf".to_owned()),
            ..BatchJob::default()
        }],
    };
    let manifest_path = write_manifest(dir.path(), &manifest);
    let output = grove(&["batch", manifest_path.to_str().expect("manifest path")]);
    assert!(
        output.status.success(),
        "preset batch failed: {}\n{}",
        stderr(&output),
        stdout(&output)
    );
    let path = dir.path().join("out/seeded_grass.gltf");
    assert!(path.is_file(), "preset output was not written");
    assert_gltf(&path);
}
