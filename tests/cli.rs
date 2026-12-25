//! Command line tests: one test for each console command, on a temp folder.

use grove::presets;
use grove::scene::load_scene;
use std::path::Path;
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

fn make_scene(dir: &Path, preset: &str, seed: &str) -> std::path::PathBuf {
    let path = dir.join("tree.json");
    let output = grove(&[
        "new",
        "--preset",
        preset,
        "--seed",
        seed,
        "--out",
        path.to_str().expect("path"),
    ]);
    assert!(output.status.success(), "new failed: {}", stderr(&output));
    path
}

#[test]
fn form_presets_load_and_bake_headless() {
    let dir = tempfile::tempdir().expect("temp dir");
    for id in ["grass", "fern", "bush", "palm"] {
        let scene = dir.path().join(format!("{id}.json"));
        let output = grove(&[
            "new",
            "--preset",
            id,
            "--seed",
            "77",
            "--out",
            scene.to_str().expect("scene path"),
        ]);
        assert!(
            output.status.success(),
            "{id}: new failed: {}",
            stderr(&output)
        );
        let loaded = load_scene(&scene).unwrap_or_else(|e| panic!("{id}: load scene: {e}"));
        assert_eq!(
            loaded.params.form.id(),
            id,
            "{id}: scene preset did not select the form"
        );
        for format in ["glb", "obj"] {
            let out = dir.path().join(format!("{id}.{format}"));
            let output = grove(&[
                "export",
                scene.to_str().expect("scene path"),
                "--format",
                format,
                "--out",
                out.to_str().expect("export path"),
            ]);
            assert!(
                output.status.success(),
                "{id}: {format} export failed: {}",
                stderr(&output)
            );
            assert!(out.exists(), "{id}: {format} file missing");
            assert!(
                std::fs::metadata(&out).expect("file size").len() > 256,
                "{id}: {format} file is too small"
            );
        }
        let png = dir.path().join(format!("{id}.png"));
        let output = grove(&[
            "render",
            scene.to_str().expect("scene path"),
            "--out",
            png.to_str().expect("png path"),
            "--size",
            "320x200",
        ]);
        assert!(
            output.status.success(),
            "{id}: render failed: {}",
            stderr(&output)
        );
        let image = image::open(&png).expect("preview PNG").to_rgba8();
        assert_eq!(image.dimensions(), (320, 200), "{id}: preview size");
    }
}

#[test]
fn presets_lists_the_eight_presets() {
    let output = grove(&["presets"]);
    assert!(
        output.status.success(),
        "presets failed: {}",
        stderr(&output)
    );
    let text = stdout(&output);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 8, "expected eight preset lines, got:\n{text}");
    for preset in presets::builtin_presets() {
        let line = lines
            .iter()
            .find(|line| line.starts_with(preset.id))
            .unwrap_or_else(|| panic!("missing preset {}", preset.id));
        assert!(
            line.contains(preset.summary),
            "{} line has no description: {line}",
            preset.id
        );
    }
}

#[test]
fn new_writes_a_scene_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("oak.json");
    let output = grove(&[
        "new",
        "--preset",
        "oak",
        "--seed",
        "42",
        "--out",
        path.to_str().expect("path"),
    ]);
    assert!(output.status.success(), "new failed: {}", stderr(&output));
    assert!(stdout(&output).contains("Created"));
    let scene = load_scene(&path).expect("load the scene new wrote");
    let oak = presets::find_builtin("oak").expect("oak preset");
    assert_eq!(scene.params.seed, 42);
    assert_eq!(scene.params.trunk_height, oak.params.clamped().trunk_height);
    assert_eq!(scene.materials.bark_color, oak.bark_color);
    assert_eq!(scene.materials.leaf_color, oak.leaf_color);
}

#[test]
fn set_changes_parameters_and_saves() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = make_scene(dir.path(), "oak", "42");
    let output = grove(&[
        "set",
        path.to_str().expect("path"),
        "trunk.height=12",
        "seed=7",
        "spread=0.6",
    ]);
    assert!(output.status.success(), "set failed: {}", stderr(&output));
    let scene = load_scene(&path).expect("reload the scene set saved");
    assert_eq!(scene.params.trunk_height, 12.0);
    assert_eq!(scene.params.seed, 7);
    assert!((scene.params.spread - 0.6).abs() < 1e-6);
}

#[test]
fn export_writes_glb_obj_lod_and_billboard() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = make_scene(dir.path(), "oak", "42");
    let scene = path.to_str().expect("scene path");

    let glb = dir.path().join("oak.glb");
    let output = grove(&[
        "export",
        scene,
        "--format",
        "glb",
        "--out",
        glb.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "glb export failed: {}",
        stderr(&output)
    );
    assert!(std::fs::read(&glb).expect("read glb").starts_with(b"glTF"));

    let obj = dir.path().join("oak.obj");
    let output = grove(&[
        "export",
        scene,
        "--format",
        "obj",
        "--out",
        obj.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "obj export failed: {}",
        stderr(&output)
    );
    assert!(obj.exists());
    assert!(dir.path().join("oak.mtl").exists());

    let lod_dir = dir.path().join("lods");
    let output = grove(&[
        "export",
        scene,
        "--format",
        "lod",
        "--out",
        lod_dir.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "lod export failed: {}",
        stderr(&output)
    );
    assert!(lod_dir.join("lod.json").exists());
    assert!(lod_dir.join("lods_LOD0.glb").exists());

    let billboard = dir.path().join("oak_billboard.glb");
    let output = grove(&[
        "export",
        scene,
        "--format",
        "billboard",
        "--out",
        billboard.to_str().expect("path"),
    ]);
    assert!(
        output.status.success(),
        "billboard export failed: {}",
        stderr(&output)
    );
    assert!(
        std::fs::read(&billboard)
            .expect("read billboard")
            .starts_with(b"glTF")
    );
}

#[test]
fn render_writes_a_preview_png() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = make_scene(dir.path(), "oak", "42");
    let png = dir.path().join("oak.png");
    let output = grove(&[
        "render",
        path.to_str().expect("path"),
        "--out",
        png.to_str().expect("path"),
        "--size",
        "320x200",
        "--mode",
        "lit",
    ]);
    assert!(
        output.status.success(),
        "render failed: {}",
        stderr(&output)
    );
    assert!(stdout(&output).contains("Rendered 320x200 lit preview"));
    let image = image::open(&png).expect("open the rendered PNG");
    assert_eq!(image.width(), 320);
    assert_eq!(image.height(), 200);
}

#[test]
fn a_bad_command_exits_non_zero_with_one_clear_line() {
    let dir = tempfile::tempdir().expect("temp dir");
    let output = grove(&[
        "new",
        "--preset",
        "not-a-tree",
        "--out",
        dir.path().join("x.json").to_str().expect("path"),
    ]);
    assert!(!output.status.success(), "bad preset must fail");
    let error = stderr(&output);
    assert_eq!(
        error.lines().count(),
        1,
        "error must be one line: {error:?}"
    );
    assert!(error.starts_with("Error: "), "error line: {error:?}");
    assert!(error.contains("not-a-tree"), "error line: {error:?}");
}
