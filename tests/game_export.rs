//! Game export tests: write a preset tree to `.glb`, parse it back with the
//! glTF crate, and check the nodes, meshes, materials, attributes, triangle
//! counts and the billboard atlas file.

use grove::game_export::{GameExportOptions, export_game};
use grove::model::Materials;
use grove::presets::find_builtin;
use std::collections::BTreeMap;
use std::path::Path;

fn oak() -> (grove::model::TreeParams, Materials) {
    let preset = find_builtin("oak").expect("the oak preset");
    let mut materials = Materials {
        bark_color: preset.bark_color,
        leaf_color: preset.leaf_color,
        ..Default::default()
    };
    if Path::new("assets/textures/leaf.png").exists() {
        materials.leaf_texture = "assets/textures/leaf.png".to_owned();
    }
    // The drop test compares raw LOD triangle counts; relief geometry has its
    // own LOD tests in tests/geometry_relief.rs.
    let mut params = preset.params;
    params.leaf_vein_relief = 0.0;
    params.bark_relief_height = 0.0;
    (params, materials)
}

fn mesh_triangles(
    document: &gltf::Document,
    buffers: &[gltf::buffer::Data],
) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for mesh in document.meshes() {
        let mut triangles = 0;
        for primitive in mesh.primitives() {
            let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
            let indices: Vec<u32> = reader.read_indices().expect("indices").into_u32().collect();
            triangles += indices.len() / 3;
        }
        counts.insert(mesh.name().unwrap_or("").to_owned(), triangles);
    }
    counts
}

#[test]
fn game_glb_parses_with_lods_and_atlas() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("oak_game.glb");
    let (params, materials) = oak();
    let options = GameExportOptions::new(&path);
    let report = export_game(&options, &params, &materials, 1.0).expect("export the game glb");

    assert_eq!(report.glb_path, path);
    assert!(path.exists(), "the .glb must exist");
    let atlas_path = report.atlas_path.clone().expect("an atlas path");
    assert_eq!(atlas_path, dir.path().join("oak_game_atlas.png"));
    assert!(
        atlas_path.exists(),
        "the atlas PNG must exist beside the .glb"
    );

    let atlas = image::open(&atlas_path)
        .expect("load the atlas PNG")
        .to_rgba8();
    assert_eq!(atlas.height() % 2, 0, "the atlas has two rows");
    assert_eq!(atlas.width() % 2, 0, "the atlas has two columns");
    assert!(atlas.width() >= 64 && atlas.height() >= 64);
    assert!(
        atlas.pixels().any(|pixel| pixel.0[3] > 0),
        "the atlas must have opaque tree pixels"
    );

    let (document, buffers, images) =
        gltf::import(&path).expect("parse the exported .glb with the glTF crate");
    assert!(
        images.iter().any(|image| !image.pixels.is_empty()),
        "the glTF images must load"
    );

    let node_names: Vec<String> = document
        .nodes()
        .filter_map(|node| node.name().map(str::to_owned))
        .collect();
    for expected in [
        "LOD0",
        "LOD0_bark",
        "LOD0_leaves",
        "LOD1",
        "LOD1_bark",
        "LOD1_leaves",
        "LOD2",
        "LOD2_bark",
        "LOD2_leaves",
        "Billboard",
    ] {
        assert!(
            node_names.iter().any(|name| name == expected),
            "missing node {expected}: {node_names:?}"
        );
    }
    let roots: Vec<&str> = document
        .default_scene()
        .expect("a default scene")
        .nodes()
        .filter_map(|node| node.name())
        .collect();
    assert_eq!(roots, vec!["LOD0", "LOD1", "LOD2", "Billboard"]);

    let mesh_names: Vec<&str> = document.meshes().filter_map(|mesh| mesh.name()).collect();
    assert_eq!(
        document.meshes().count(),
        7,
        "six LOD part meshes and the billboard"
    );
    assert_eq!(report.mesh_count, 7);
    assert_eq!(
        mesh_names
            .iter()
            .filter(|name| name.starts_with("LOD0_"))
            .count(),
        2
    );
    assert!(mesh_names.contains(&"Billboard"));

    let material_names: Vec<&str> = document
        .materials()
        .filter_map(|material| material.name())
        .collect();
    assert!(material_names.contains(&"bark"));
    assert!(material_names.contains(&"leaves"));
    assert!(material_names.contains(&"billboard"));
    let leaves = document
        .materials()
        .find(|material| material.name() == Some("leaves"))
        .expect("the leaves material");
    assert_eq!(
        leaves.alpha_mode(),
        gltf::material::AlphaMode::Mask,
        "leaves must use alpha mask"
    );
    assert!(leaves.alpha_cutoff().unwrap_or(0.0) > 0.0);
    assert!(leaves.double_sided());
    let bark = document
        .materials()
        .find(|material| material.name() == Some("bark"))
        .expect("the bark material");
    assert_eq!(bark.alpha_mode(), gltf::material::AlphaMode::Opaque);
    assert!(!bark.double_sided());
    let billboard = document
        .materials()
        .find(|material| material.name() == Some("billboard"))
        .expect("the billboard material");
    assert_eq!(billboard.alpha_mode(), gltf::material::AlphaMode::Mask);
    assert!(
        billboard
            .pbr_metallic_roughness()
            .base_color_texture()
            .is_some(),
        "the billboard uses the atlas texture"
    );

    for mesh in document.meshes() {
        assert_eq!(
            mesh.primitives().len(),
            1,
            "{} must have one mesh per material",
            mesh.name().unwrap_or("")
        );
        for primitive in mesh.primitives() {
            assert!(primitive.material().index().is_some());
            let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
            let positions: Vec<[f32; 3]> = reader.read_positions().expect("POSITION").collect();
            let normals: Vec<[f32; 3]> = reader.read_normals().expect("NORMAL").collect();
            let uvs: Vec<[f32; 2]> = reader
                .read_tex_coords(0)
                .expect("TEXCOORD_0")
                .into_f32()
                .collect();
            let colors: Vec<[f32; 4]> = reader
                .read_colors(0)
                .expect("COLOR_0")
                .into_rgba_f32()
                .collect();
            assert!(!positions.is_empty());
            assert_eq!(positions.len(), normals.len());
            assert_eq!(positions.len(), uvs.len());
            assert_eq!(positions.len(), colors.len());
            assert!(positions.iter().flatten().all(|value| value.is_finite()));
            assert!(uvs.iter().flatten().all(|value| value.is_finite()));
            for normal in &normals {
                let length =
                    (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
                assert!(
                    (length - 1.0).abs() < 1e-3,
                    "normal is not unit length: {length}"
                );
            }
            for color in &colors {
                assert!(color.iter().all(|value| (0.0..=1.0).contains(value)));
                assert!((color[3] - 1.0).abs() < 1e-5);
            }
            let indices: Vec<u32> = reader.read_indices().expect("indices").into_u32().collect();
            assert_eq!(indices.len() % 3, 0);
            assert!(indices.iter().all(|&index| index < positions.len() as u32));
        }
    }

    let uri_image = document
        .images()
        .find_map(|image| match image.source() {
            gltf::image::Source::Uri { uri, .. } => Some(uri.to_owned()),
            gltf::image::Source::View { .. } => None,
        })
        .expect("the billboard atlas is an external image");
    assert_eq!(uri_image, "oak_game_atlas.png");

    let triangles = mesh_triangles(&document, &buffers);
    let lod0 = triangles["LOD0_bark"] + triangles["LOD0_leaves"];
    let lod1 = triangles["LOD1_bark"] + triangles["LOD1_leaves"];
    let lod2 = triangles["LOD2_bark"] + triangles["LOD2_leaves"];
    assert_eq!(report.lods.len(), 3);
    assert_eq!(report.lods[0].name, "LOD0");
    assert_eq!(report.lods[0].triangles, lod0);
    assert_eq!(report.lods[1].triangles, lod1);
    assert_eq!(report.lods[2].triangles, lod2);
    assert!(
        lod0 > lod1,
        "LOD1 must have fewer triangles: {lod0} then {lod1}"
    );
    assert!(
        lod1 > lod2,
        "LOD2 must have fewer triangles: {lod1} then {lod2}"
    );
    assert!(report.lods[0].bark_triangles > report.lods[1].bark_triangles);
    assert!(report.lods[1].bark_triangles > report.lods[2].bark_triangles);
    assert!(report.lods[0].leaf_triangles > report.lods[1].leaf_triangles);
    assert!(report.lods[1].leaf_triangles > report.lods[2].leaf_triangles);
    assert_eq!(triangles["Billboard"], 2);
    assert_eq!(report.billboard_triangles, Some(2));
    assert_eq!(report.material_count, 3);

    let summary = report.summary();
    assert!(summary.contains("oak_game.glb"));
    assert!(summary.contains("LOD0"));
    assert!(summary.contains("LOD1"));
    assert!(summary.contains("LOD2"));
    assert!(summary.contains("Billboard"));
}

#[test]
fn lod_checkboxes_choose_which_meshes_are_written() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("oak_selected.glb");
    let (params, materials) = oak();
    let mut options = GameExportOptions::new(&path);
    options.lod1 = false;
    options.billboard = false;
    let report = export_game(&options, &params, &materials, 1.0).expect("export selected LODs");
    assert_eq!(report.mesh_count, 4, "LOD0 and LOD2, two materials each");
    assert_eq!(report.material_count, 2);
    assert!(report.atlas_path.is_none());
    assert!(!dir.path().join("oak_selected_atlas.png").exists());
    assert_eq!(report.lods.len(), 2);
    assert_eq!(report.lods[0].name, "LOD0");
    assert_eq!(report.lods[1].name, "LOD2");

    let (document, buffers, _images) = gltf::import(&path).expect("parse selected .glb");
    let roots: Vec<&str> = document
        .default_scene()
        .expect("a default scene")
        .nodes()
        .filter_map(|node| node.name())
        .collect();
    assert_eq!(roots, vec!["LOD0", "LOD2"]);
    let triangles = mesh_triangles(&document, &buffers);
    assert_eq!(document.meshes().count(), 4);
    assert!(triangles.contains_key("LOD0_bark"));
    assert!(!triangles.contains_key("LOD1_bark"));
    assert!(triangles.contains_key("LOD2_leaves"));
    assert!(!triangles.contains_key("Billboard"));
}

#[test]
fn drop_control_lowers_branch_and_leaf_counts() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (params, materials) = oak();
    let mut low_options = GameExportOptions::new(dir.path().join("low.glb"));
    low_options.billboard = false;
    low_options.drop = 0.2;
    let low = export_game(&low_options, &params, &materials, 1.0).expect("low drop export");
    let mut high_options = GameExportOptions::new(dir.path().join("high.glb"));
    high_options.billboard = false;
    high_options.drop = 0.85;
    let high = export_game(&high_options, &params, &materials, 1.0).expect("high drop export");
    let mut zero_options = GameExportOptions::new(dir.path().join("zero.glb"));
    zero_options.billboard = false;
    zero_options.drop = 0.0;
    let zero = export_game(&zero_options, &params, &materials, 1.0).expect("zero drop export");

    assert!(
        high.lods[1].bark_triangles < low.lods[1].bark_triangles,
        "more drop must remove branches: {} vs {}",
        high.lods[1].bark_triangles,
        low.lods[1].bark_triangles
    );
    assert!(
        high.lods[1].leaf_triangles < low.lods[1].leaf_triangles,
        "more drop must remove leaves: {} vs {}",
        high.lods[1].leaf_triangles,
        low.lods[1].leaf_triangles
    );
    assert!(
        high.lods[2].bark_triangles < high.lods[1].bark_triangles
            || high.lods[2].leaf_triangles <= high.lods[1].leaf_triangles
    );
    assert!(high.lods[2].triangles <= high.lods[1].triangles);
    assert_eq!(
        zero.lods[1].triangles, zero.lods[0].triangles,
        "zero drop keeps LOD1 at full detail"
    );
    assert_eq!(
        zero.lods[2].triangles, zero.lods[0].triangles,
        "zero drop keeps LOD2 at full detail"
    );
}

#[test]
fn game_export_rejects_empty_selection() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (params, materials) = oak();
    let mut options = GameExportOptions::new(dir.path().join("empty.glb"));
    options.lod0 = false;
    options.lod1 = false;
    options.lod2 = false;
    options.billboard = false;
    let error = export_game(&options, &params, &materials, 1.0).expect_err("no output");
    assert!(error.contains("at least one LOD"));
}
