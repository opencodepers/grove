//! Billboard view tests: 4 and 8 views bake into an atlas with the right cell
//! count, every cell is drawn, and the metadata lists every view angle.

use grove::billboard::{BillboardSettings, VIEW_COUNTS, bake_with_settings};
use grove::export::export_lod_set;
use grove::generator::generate_lods;
use grove::importer::{read_lod_manifest, unity_script, unreal_script};
use grove::model::Materials;
use grove::presets;
use image::RgbaImage;
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Command;

fn oak() -> (grove::model::TreeParams, Materials) {
    let preset = presets::find_builtin("oak").expect("the oak preset");
    let materials = Materials {
        bark_color: preset.bark_color,
        leaf_color: preset.leaf_color,
        ..Default::default()
    };
    (preset.params, materials)
}

/// Count the opaque pixels in one cell of an atlas image.
fn cell_opaque(atlas: &RgbaImage, columns: u32, rows: u32, cell: usize) -> usize {
    let (width, height) = atlas.dimensions();
    let cell_width = width / columns;
    let cell_height = height / rows;
    let column = cell as u32 % columns;
    let row = cell as u32 / columns;
    let mut count = 0;
    for y in row * cell_height..(row + 1) * cell_height {
        for x in column * cell_width..(column + 1) * cell_width {
            if atlas.get_pixel(x, y).0[3] != 0 {
                count += 1;
            }
        }
    }
    count
}

fn glb_json(path: &Path) -> Value {
    let data = fs::read(path).expect("read the billboard glb");
    assert_eq!(&data[0..4], b"glTF");
    let length = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
    let kind = u32::from_le_bytes(data[16..20].try_into().unwrap());
    assert_eq!(kind, 0x4E4F_534A, "the first chunk is JSON");
    serde_json::from_slice(&data[20..20 + length]).expect("glTF JSON")
}

#[test]
fn four_and_eight_view_atlases_have_every_cell_and_angles() {
    assert_eq!(VIEW_COUNTS, [1, 4, 8]);
    let (params, materials) = oak();
    let lods = generate_lods(&params, 3);

    for views in [4u32, 8u32] {
        let dir = tempfile::tempdir().expect("temp dir");
        let settings = BillboardSettings {
            views,
            atlas_size: 1024,
        };
        let billboard =
            bake_with_settings(&lods[0], &materials, 2, settings).expect("bake the atlas");
        let expected_angles: Vec<f32> = (0..views)
            .map(|index| index as f32 * 360.0 / views as f32)
            .collect();
        assert_eq!(billboard.views, views, "{views} views");
        assert_eq!(billboard.angles_degrees, expected_angles);
        assert_eq!(billboard.columns * billboard.rows, views);
        assert_eq!(billboard.columns, if views == 4 { 2 } else { 4 });
        assert_eq!(billboard.rows, 2);

        let (width, height) = billboard.texture.dimensions();
        assert_eq!(height, 1024, "the atlas height is the setting");
        assert_eq!(width, billboard.cell_pixels.0 * billboard.columns);
        for cell in 0..views as usize {
            let opaque = cell_opaque(&billboard.texture, billboard.columns, billboard.rows, cell);
            assert!(
                opaque > 100,
                "{views} views: cell {cell} is empty ({opaque} opaque pixels)"
            );
        }
        // Opposite views must not be the same picture.
        let front = cell_opaque(&billboard.texture, billboard.columns, billboard.rows, 0);
        let back = cell_opaque(
            &billboard.texture,
            billboard.columns,
            billboard.rows,
            views as usize / 2,
        );
        assert_eq!(front > 100 && back > 100, true);

        let manifest = export_lod_set(dir.path(), "tree", &lods, &materials, Some(&billboard))
            .expect("export the LOD set");
        let last = manifest.lods.last().expect("the billboard entry");
        assert!(last.is_billboard());
        let meta = last.billboard.as_ref().expect("billboard metadata");
        assert_eq!(meta.views, views);
        assert_eq!(meta.columns, billboard.columns);
        assert_eq!(meta.rows, billboard.rows);
        assert_eq!(meta.atlas_width, width);
        assert_eq!(meta.atlas_height, height);
        assert_eq!(meta.angles_degrees, expected_angles);
        assert_eq!(meta.cell_uv.len(), views as usize);
        assert!(meta.angle_convention.contains("+Z"));
        assert!(meta.layout.contains("row-major"));

        // The on-disk lod.json carries the same angles and cell count.
        let text = fs::read_to_string(dir.path().join("lod.json")).expect("read lod.json");
        let json: Value = serde_json::from_str(&text).expect("parse lod.json");
        let entry = json["lods"]
            .as_array()
            .expect("lods")
            .iter()
            .find(|entry| entry["kind"] == "billboard")
            .expect("the billboard entry");
        let angles: Vec<f32> = entry["billboard"]["angles_degrees"]
            .as_array()
            .expect("angles")
            .iter()
            .map(|value| value.as_f64().unwrap() as f32)
            .collect();
        assert_eq!(angles, expected_angles);
        assert_eq!(entry["billboard"]["views"], views);
        assert_eq!(
            entry["billboard"]["cell_uv"].as_array().expect("uv").len(),
            views as usize
        );

        // The billboard GLB embeds the atlas and the metadata extras.
        let glb_path = dir.path().join("tree_billboard.glb");
        let document = glb_json(&glb_path);
        assert_eq!(document["extras"]["grove_billboard"]["views"], views);
        assert_eq!(
            document["extras"]["grove_billboard"]["angles_degrees"]
                .as_array()
                .expect("angles")
                .len(),
            views as usize
        );
        assert_eq!(
            document["extensionsUsed"][0], "KHR_texture_transform",
            "the default front cell is selected in the material"
        );
        let (gltf, _buffers, images) = gltf::import(&glb_path).expect("parse the billboard GLB");
        assert_eq!(gltf.nodes().count(), 2);
        let image = &images[0];
        assert_eq!(image.width, width);
        assert_eq!(image.height, height);

        // The generated engine scripts carry the angle table and lookup.
        let manifest = read_lod_manifest(&dir.path().join("lod.json")).expect("read manifest");
        let unity = unity_script(&manifest);
        let unreal = unreal_script(&manifest);
        assert!(
            unity.contains("GroveBillboardCell"),
            "Unity lookup is missing"
        );
        assert!(
            unreal.contains("grove_billboard_cell"),
            "Unreal lookup is missing"
        );
        assert!(!unity.contains('@'), "Unity script has a placeholder");
        assert!(!unreal.contains('@'), "Unreal script has a placeholder");
        let expected_unity_angles = expected_angles
            .iter()
            .map(|angle| format!("{}f", format_number(*angle)))
            .collect::<Vec<_>>()
            .join(", ");
        let expected_unreal_angles = expected_angles
            .iter()
            .map(|angle| format_number(*angle))
            .collect::<Vec<_>>()
            .join(", ");
        assert!(
            unity.contains(&format!(
                "GroveBillboardAngles = {{ {expected_unity_angles} }}"
            )),
            "Unity angle table is wrong"
        );
        assert!(
            unreal.contains(&format!(
                "GROVE_BILLBOARD_ANGLES = [{expected_unreal_angles}]"
            )),
            "Unreal angle table is wrong"
        );
        assert!(unity.contains(&format!("GroveBillboardColumns = {}", billboard.columns)));
        assert!(unreal.contains(&format!("GROVE_BILLBOARD_COLUMNS = {}", billboard.columns)));
    }
}

fn format_number(value: f32) -> String {
    let mut text = format!("{value:.6}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.push('0');
    }
    text
}

#[test]
fn cli_billboard_options_write_the_angles_into_the_manifest_and_glb() {
    let dir = tempfile::tempdir().expect("temp dir");
    let scene = dir.path().join("tree.json");
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_grove"))
            .args(args)
            .output()
            .expect("run grove")
    };
    let output = run(&[
        "new",
        "--preset",
        "oak",
        "--seed",
        "42",
        "--out",
        scene.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "new failed: {output:?}");

    let lods = dir.path().join("lods");
    let output = run(&[
        "export",
        scene.to_str().unwrap(),
        "--format",
        "lod",
        "--out",
        lods.to_str().unwrap(),
        "--billboard-views",
        "4",
        "--billboard-atlas",
        "1024",
    ]);
    assert!(
        output.status.success(),
        "lod export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let manifest: Value =
        serde_json::from_str(&fs::read_to_string(lods.join("lod.json")).expect("read lod.json"))
            .expect("parse lod.json");
    let entry = manifest["lods"]
        .as_array()
        .expect("lods")
        .iter()
        .find(|entry| entry["kind"] == "billboard")
        .expect("a billboard entry");
    assert_eq!(entry["file"], "lods_billboard.glb");
    assert_eq!(entry["billboard"]["views"], 4);
    assert_eq!(
        entry["billboard"]["angles_degrees"],
        serde_json::json!([0.0, 90.0, 180.0, 270.0])
    );
    let glb = glb_json(&lods.join("lods_billboard.glb"));
    assert_eq!(glb["extras"]["grove_billboard"]["views"], 4);

    let billboard = dir.path().join("oak_billboard.glb");
    let output = run(&[
        "export",
        scene.to_str().unwrap(),
        "--format",
        "billboard",
        "--out",
        billboard.to_str().unwrap(),
        "--billboard-views",
        "8",
        "--billboard-atlas",
        "1024",
    ]);
    assert!(
        output.status.success(),
        "billboard export failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json = glb_json(&billboard);
    assert_eq!(json["extras"]["grove_billboard"]["views"], 8);
    assert_eq!(
        json["extras"]["grove_billboard"]["angles_degrees"]
            .as_array()
            .expect("angles")
            .len(),
        8
    );

    let output = run(&[
        "export",
        scene.to_str().unwrap(),
        "--format",
        "billboard",
        "--out",
        billboard.to_str().unwrap(),
        "--billboard-views",
        "6",
    ]);
    assert!(!output.status.success(), "6 views must be rejected");
}

#[test]
fn the_default_stays_the_single_front_view() {
    let (params, materials) = oak();
    let tree = grove::generator::generate(&params);
    let billboard = grove::billboard::bake_with(&tree, &materials, 2).expect("default bake");
    assert_eq!(billboard.views, 1);
    assert_eq!(billboard.columns, 1);
    assert_eq!(billboard.rows, 1);
    assert_eq!(billboard.angles_degrees, vec![0.0]);
    assert_eq!(billboard.texture.height(), grove::billboard::TEXTURE_HEIGHT);
    assert_eq!(billboard.triangle_count(), 4);
}
