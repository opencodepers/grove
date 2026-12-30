//! The wind and growth bakes as the browser export writes them: one GLB with
//! both clips on one skin, the `extras.grove` wind and growth blocks, and the
//! reason lines when a bake cannot run on a row. The browser smoke script
//! `tests/browser_wind_bake_smoke.mjs` repeats this through the real wasm
//! download path.

use grove::export::growth_bake::{GrowthAge, GrowthBake};
use grove::export::job::{ExportInput, ExportKind, bake_drop_lines};
use grove::export::wind_bake::WindBake;
use grove::mesh::TreeMesh;
use grove::model::{Materials, TreeParams, Wind};
use grove::tree::forest::ForestParams;
use serde_json::Value;

fn sample_tree() -> (TreeMesh, TreeParams, Materials) {
    let mut materials = Materials::default();
    materials.bark_texture.clear();
    materials.leaf_texture.clear();
    let params = TreeParams::default();
    let tree = grove::tree::generator::generate_level_with_materials(&params, 0, 1.0, &materials);
    (tree, params, materials)
}

/// Read the JSON chunk of a GLB back out of its bytes.
fn glb_json(bytes: &[u8]) -> Value {
    assert!(bytes.len() > 20, "GLB is too short");
    assert_eq!(&bytes[0..4], b"glTF", "GLB magic");
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 2);
    let length = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    assert_eq!(length, bytes.len(), "GLB length matches its header");
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    assert_eq!(&bytes[16..20], b"JSON", "first chunk is JSON");
    serde_json::from_slice(&bytes[20..20 + json_len]).expect("GLB JSON parses")
}

fn clip<'a>(doc: &'a Value, name: &str) -> &'a Value {
    doc["animations"]
        .as_array()
        .and_then(|clips| {
            clips
                .iter()
                .find(|clip| clip["name"].as_str() == Some(name))
        })
        .unwrap_or_else(|| panic!("the GLB has no {name} clip: {}", doc["animations"]))
}

#[test]
fn one_glb_carries_wind_and_growth_clips_with_channel_counts_and_extras() {
    let (tree, params, materials) = sample_tree();
    let wind = Wind::default();
    let wind_bake = WindBake {
        enabled: true,
        seconds: 2.0,
        fps: 30,
    };
    let growth_bake = GrowthBake {
        enabled: true,
        seconds: 2.0,
        years_per_second: None,
    };
    let growth_age = GrowthAge {
        lifespan: 400.0,
        growth_rate: 1.0,
        end_age: None,
        years_per_second: None,
    };
    let (document, bin) = grove::export::gltf::build_gltf_scene_with_animations_and_age(
        &tree,
        None,
        &materials,
        None,
        "LOD0",
        &wind,
        &wind_bake,
        params.seed,
        &growth_bake,
        &growth_age,
    )
    .expect("the baked glTF builds");
    let bones = tree.skeleton.bones.len();
    assert!(bones > 0, "the tree has a wind skeleton");

    // Round-trip through the real GLB container, as the browser downloads it.
    let bytes = grove::export::gltf::to_glb(&document, &bin).expect("GLB bytes");
    let doc = glb_json(&bytes);
    let names: Vec<&str> = doc["animations"]
        .as_array()
        .expect("animations array")
        .iter()
        .filter_map(|clip| clip["name"].as_str())
        .collect();
    assert_eq!(names, vec!["wind", "growth"], "both clips on one skin");
    let wind_clip = clip(&doc, "wind");
    let growth_clip = clip(&doc, "growth");
    assert_eq!(
        wind_clip["channels"].as_array().unwrap().len(),
        bones,
        "one rotation channel per bone"
    );
    assert!(
        wind_clip["channels"]
            .as_array()
            .unwrap()
            .iter()
            .all(|channel| channel["target"]["path"] == "rotation"),
        "wind writes rotation channels only"
    );
    assert_eq!(
        growth_clip["channels"].as_array().unwrap().len(),
        bones,
        "one scale channel per bone"
    );
    assert!(
        growth_clip["channels"]
            .as_array()
            .unwrap()
            .iter()
            .all(|channel| channel["target"]["path"] == "scale"),
        "growth writes scale channels only"
    );
    assert_eq!(doc["skins"].as_array().unwrap().len(), 1, "one shared skin");

    // The extras.grove blocks: root level and on each clip.
    let wind_extra = &doc["extras"]["grove"]["wind"];
    assert_eq!(wind_extra["seconds"], 2.0);
    assert_eq!(wind_extra["fps"], 30);
    assert_eq!(wind_extra["keys"], wind_bake.key_count() as u64);
    assert_eq!(wind_extra["bones"], bones as u64);
    assert_eq!(wind_extra["loop"], true);
    assert_eq!(wind_clip["extras"]["grove"]["wind"]["seconds"], 2.0);
    assert_eq!(
        wind_clip["extras"]["grove"]["wind"]["keys"],
        wind_bake.key_count() as u64
    );
    let growth_extra = &doc["extras"]["grove"]["growth"];
    assert_eq!(growth_extra["seconds"], 2.0);
    assert_eq!(growth_extra["lifespan"], 400.0);
    assert!(growth_extra["end_year"].as_f64().unwrap() > 0.0);
    assert_eq!(
        growth_clip["extras"]["grove"]["growth"]["end_year"],
        growth_extra["end_year"]
    );
}

fn input(
    tree: TreeMesh,
    params: TreeParams,
    materials: Materials,
    forest: Option<ForestParams>,
) -> ExportInput {
    ExportInput {
        folder: Default::default(),
        name: "tree".to_owned(),
        lods: vec![tree.clone()],
        tree,
        billboard: None,
        materials,
        wind: Wind::default(),
        wind_bake: WindBake {
            enabled: true,
            seconds: 2.0,
            fps: 30,
        },
        growth_bake: GrowthBake {
            enabled: true,
            seconds: 2.0,
            years_per_second: None,
        },
        growth_age: GrowthAge::default(),
        cast_shadow: false,
        billboard_planes: params.billboard_planes,
        billboard_views: 1,
        billboard_atlas_size: 1024,
        growth: 1.0,
        forest,
        forest_lod: 0,
        forest_shared: false,
        forest_variation: Default::default(),
        params,
        ground_props: Default::default(),
    }
}

#[test]
fn a_bake_that_cannot_run_on_a_row_is_dropped_with_its_reason() {
    let (tree, params, materials) = sample_tree();
    let single = input(tree.clone(), params.clone(), materials.clone(), None);
    assert!(
        bake_drop_lines(ExportKind::Gltf, &single).is_empty(),
        "the single tree glTF row carries both bakes"
    );

    let forest = input(
        tree.clone(),
        params.clone(),
        materials.clone(),
        Some(ForestParams::default()),
    );
    let drops = bake_drop_lines(ExportKind::Gltf, &forest);
    assert_eq!(
        drops.len(),
        1,
        "forest glTF drops the wind bake only: {drops:?}"
    );
    assert!(drops[0].contains("drop wind bake"), "{drops:?}");
    assert!(
        drops[0].contains("single tree glTF"),
        "the reason names where the wind bake runs: {drops:?}"
    );
    assert!(
        !drops.iter().any(|line| line.contains("drop growth bake")),
        "forest glTF keeps the growth bake: {drops:?}"
    );

    for kind in [ExportKind::Obj, ExportKind::Lods, ExportKind::Billboard] {
        let drops = bake_drop_lines(kind, &single);
        assert_eq!(
            drops.len(),
            2,
            "{} drops both bakes: {drops:?}",
            kind.label()
        );
        assert!(drops[0].contains("drop wind bake"), "{drops:?}");
        assert!(drops[1].contains("drop growth bake"), "{drops:?}");
        assert!(
            drops[0].contains(kind.label()),
            "the wind reason names the row: {drops:?}"
        );
        assert!(
            drops[1].contains("only the glTF row"),
            "the growth reason names the glTF row: {drops:?}"
        );
    }
    let drops = bake_drop_lines(ExportKind::WindSamples, &single);
    assert_eq!(drops.len(), 2, "wind samples drops both bakes: {drops:?}");
}
