//! The `import-lods` tool reads a real `lod.json` written by Grove's exporter
//! and embeds the exact thresholds and file names in the engine scripts.

use grove::billboard::bake;
use grove::export::export_lod_set;
use grove::generator::generate_lods;
use grove::importer::{parse_lod_manifest, read_lod_manifest, unity_script, unreal_script};
use grove::model::Materials;
use grove::presets;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn export_real_lod_set(dir: &std::path::Path) -> PathBuf {
    let entry = presets::find_builtin("oak").expect("the oak preset");
    let lods = generate_lods(&entry.params, 4);
    let materials = Materials {
        bark_color: entry.bark_color,
        leaf_color: entry.leaf_color,
        ..Default::default()
    };
    let billboard = bake(&lods[0], &materials).expect("bake the billboard");
    export_lod_set(dir, "tree", &lods, &materials, Some(&billboard))
        .expect("export the LOD set with a billboard");
    dir.join("lod.json")
}

#[test]
fn real_lod_json_produces_unity_and_unreal_scripts_with_exact_values() {
    let dir = tempfile::tempdir().expect("temp dir");
    let manifest_path = export_real_lod_set(dir.path());
    let manifest = read_lod_manifest(&manifest_path).expect("read the real lod.json");

    assert_eq!(manifest.lods.len(), 5, "four LODs and the billboard");
    assert_eq!(
        manifest.unity_thresholds(),
        vec![0.6, 0.3, 0.15, 0.075, 0.0],
        "Unity stores the height where each level switches to the next"
    );

    let unity = unity_script(&manifest);
    for (index, entry) in manifest.lods.iter().enumerate() {
        assert!(
            unity.contains(&format!("\"{}\"", entry.file)),
            "Unity script must list {}",
            entry.file
        );
        assert_eq!(
            entry.file,
            format!("tree_LOD{index}.glb").replace("tree_LOD4", "tree_billboard")
        );
    }
    for threshold in ["0.6f", "0.3f", "0.15f", "0.075f", "0.0f"] {
        assert!(
            unity.contains(threshold),
            "Unity script must contain threshold {threshold}"
        );
    }
    assert!(
        unity.contains("private static readonly float[] GroveScreenSizes = { 1.0f, 0.6f, 0.3f, 0.15f, 0.075f };"),
        "Unity script must embed the manifest screen sizes"
    );
    assert!(
        unity.contains(
            "private static readonly bool[] GroveBillboards = { false, false, false, false, true };"
        ),
        "the last entry must be marked as the billboard"
    );
    assert!(unity.contains("group.SetLODs(lods);"));
    assert!(unity.contains("Tools/Grove/Build LOD Group (tree)"));

    let unreal = unreal_script(&manifest);
    for entry in &manifest.lods {
        assert!(
            unreal.contains(&format!("\"{}\"", entry.file)),
            "Unreal script must list {}",
            entry.file
        );
    }
    assert!(
        unreal.contains("GROVE_SCREEN_SIZES = [1.0, 0.6, 0.3, 0.15, 0.075]"),
        "Unreal script must use the manifest screen sizes directly"
    );
    assert!(
        unreal.contains("GROVE_BILLBOARDS = [False, False, False, False, True]"),
        "the last entry must be marked as the billboard"
    );
    assert!(unreal.contains("subsystem.import_lod(base_mesh, lod_index, source)"));
    assert!(unreal.contains("subsystem.set_lod_screen_sizes(base_mesh, GROVE_SCREEN_SIZES)"));
    let source = manifest.source_dir.display().to_string();
    assert!(
        unreal.contains(&format!(
            "GROVE_SOURCE_DIR = \"{}\"",
            source.replace('\\', "\\\\")
        )),
        "Unreal script must remember where the exported GLBs live"
    );

    for script in [&unity, &unreal] {
        assert!(!script.contains("TODO"), "no placeholder may be written");
        assert!(
            !script.contains("PLACEHOLDER"),
            "no placeholder may be written"
        );
        assert!(
            !script.contains('@'),
            "every template token must be replaced"
        );
    }
}

#[test]
fn cli_writes_plain_scripts_from_real_lod_json() {
    let dir = tempfile::tempdir().expect("temp dir");
    let manifest_path = export_real_lod_set(dir.path());
    let unity_out = dir.path().join("unity/GroveLodGroup.cs");
    let unreal_out = dir.path().join("unreal/grove_import_lods.py");

    let run = |engine: &str, out: &std::path::Path| {
        let output = Command::new(env!("CARGO_BIN_EXE_grove"))
            .arg("import-lods")
            .arg(&manifest_path)
            .arg("--engine")
            .arg(engine)
            .arg("--out")
            .arg(out)
            .output()
            .expect("run grove import-lods");
        assert!(
            output.status.success(),
            "import-lods {engine} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    };

    let unity_line = run("unity", &unity_out);
    assert_eq!(
        unity_line,
        format!(
            "Wrote Unity importer for 5 LODs (tree) to {}.",
            unity_out.display()
        )
    );
    let unreal_line = run("unreal", &unreal_out);
    assert_eq!(
        unreal_line,
        format!(
            "Wrote Unreal importer for 5 LODs (tree) to {}.",
            unreal_out.display()
        )
    );

    let unity = fs::read_to_string(&unity_out).expect("read Unity script");
    let unreal = fs::read_to_string(&unreal_out).expect("read Unreal script");
    for text in [&unity, &unreal] {
        for file in [
            "tree_LOD0.glb",
            "tree_LOD1.glb",
            "tree_LOD2.glb",
            "tree_LOD3.glb",
            "tree_billboard.glb",
        ] {
            assert!(
                text.contains(file),
                "{file} must be in the generated script"
            );
        }
        assert!(!text.contains('@'), "every template token must be replaced");
    }
    let unity_manifest = read_lod_manifest(&manifest_path).expect("read manifest");
    let triangles: Vec<String> = unity_manifest
        .lods
        .iter()
        .map(|entry| entry.triangles.to_string())
        .collect();
    for count in triangles {
        assert!(
            unity.contains(&format!("{count} triangles")),
            "Unity script should record the real triangle count {count}"
        );
        assert!(
            unreal.contains(&format!("{count} triangles")),
            "Unreal script should record the real triangle count {count}"
        );
    }
}

#[test]
fn missing_or_bad_fields_report_what_to_fix() {
    let dir = tempfile::tempdir().expect("temp dir");
    let parse = |text: &str| parse_lod_manifest(text, dir.path().to_path_buf());

    let missing_size = parse(r#"{"version":1,"lods":[{"file":"tree_LOD0.glb","triangles":10}]}"#)
        .expect_err("missing screen_size must fail");
    assert!(missing_size.contains("screen_size"), "{missing_size}");
    assert!(missing_size.contains("LOD 0"), "{missing_size}");

    let missing_file = parse(r#"{"version":1,"lods":[{"triangles":10,"screen_size":1.0}]}"#)
        .expect_err("missing file must fail");
    assert!(missing_file.contains("file"), "{missing_file}");

    let wrong_order = parse(
        r#"{"version":1,"lods":[{"file":"a_LOD0.glb","screen_size":0.5},{"file":"a_LOD1.glb","screen_size":0.8}]}"#,
    )
    .expect_err("increasing screen sizes must fail");
    assert!(wrong_order.contains("smaller than"), "{wrong_order}");

    let path_escape = parse(r#"{"version":1,"lods":[{"file":"../a_LOD0.glb","screen_size":1.0}]}"#)
        .expect_err("a path outside the folder must fail");
    assert!(path_escape.contains("plain file name"), "{path_escape}");

    // Missing optional fields are tolerated.
    let minimal = parse(
        r#"{"lods":[{"file":"oak_LOD0.glb","screen_size":1.0},{"file":"oak_LOD1.glb","screen_size":0.6}]}"#,
    )
    .expect("minimal manifest");
    assert_eq!(minimal.lods.len(), 2);
    assert_eq!(minimal.lods[0].triangles, 0);
    assert!(!minimal.lods[1].billboard);
    assert_eq!(minimal.unity_thresholds(), vec![0.6, 0.0]);
    assert!(unity_script(&minimal).contains("triangle count not listed"));
    assert!(unreal_script(&minimal).contains("GROVE_SCREEN_SIZES = [1.0, 0.6]"));

    let wrong_version =
        parse(r#"{"version":2,"lods":[{"file":"oak_LOD0.glb","screen_size":1.0}]}"#)
            .expect_err("unknown version must fail");
    assert!(wrong_version.contains("version"), "{wrong_version}");
}
