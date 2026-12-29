//! Incremental updates for every former full-rebuild case: layout, variation,
//! growth multiplier, LOD, billboard, sculpt, material and season. Each change
//! reuses stored generator output or, when the change is wholesale, does one
//! full pass and reports it. The incremental path is never slower than a full
//! rebuild by more than 20% on a 500-tree forest.
//!
//! Timings take the median of five runs of each path, so a busy CI machine
//! does not turn scheduler noise into a false failure.

use grove::model::{Materials, TreeParams};
use grove::species::SeedMode;
use grove::tree::forest::{
    ForestCamera, ForestParams, ForestScene, ForestSpecies, ForestTree, ForestVariation,
    TileRebuild,
};
use grove::tree::sculpt::{SculptDab, SculptFalloff, SculptMode};
use grove::tree::species::{SpeciesFile, Variation};
use std::time::Instant;

const REPS: usize = 5;

#[derive(Clone)]
struct Case {
    params: TreeParams,
    materials: Materials,
    forest: ForestParams,
    variation: ForestVariation,
    growth: f32,
}

fn light_params() -> TreeParams {
    TreeParams {
        branch_count: 2,
        children_per_split: 2,
        levels: 1,
        leaf_density: 0.1,
        radial_segments: 3,
        segments_per_branch: 2,
        ..TreeParams::default()
    }
}

fn species_entry(name: &str) -> ForestSpecies {
    let mut params = light_params();
    params.seed = if name.ends_with("B") { 11 } else { 7 };
    let definition = SpeciesFile::from_plant(name, &params, &Materials::default());
    let mut entry = ForestSpecies::from_definition(definition, 1.0);
    entry.billboards = false;
    entry.lod = 3;
    entry
}

fn large_forest() -> ForestParams {
    ForestParams {
        count: 500,
        width: 110.0,
        depth: 90.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 7,
        species: vec![species_entry("Test oak A")],
        ..ForestParams::default()
    }
}

fn two_species_forest() -> ForestParams {
    let mut forest = large_forest();
    forest.species.push(species_entry("Test birch B"));
    forest
}

fn camera(params: &TreeParams) -> ForestCamera {
    ForestCamera::new(glam::Vec3::new(0.0, 14.0, 78.0), 55.0, params, 4)
}

fn neutral_variation() -> ForestVariation {
    ForestVariation {
        variation: Variation::default(),
        seed_mode: SeedMode::Fixed,
        individual_offset: 0,
    }
}

fn base_case(forest: ForestParams) -> Case {
    Case {
        params: light_params(),
        materials: Materials::default(),
        forest,
        variation: neutral_variation(),
        growth: 1.0,
    }
}

fn build_case(case: &Case) -> ForestScene {
    let cam = camera(&case.params);
    ForestScene::build_with_variation_and_materials(
        &case.params,
        &case.materials,
        &case.forest,
        &case.variation,
        case.growth,
        &cam,
        &[],
    )
}

/// A full build that replaces an old scene, including the release of the old
/// trees, so both paths pay the same memory cost.
fn timed_build_replacing(old: &Case, new: &Case) -> (ForestScene, f64) {
    let old_scene = build_case(old);
    let started = Instant::now();
    let scene = build_case(new);
    drop(old_scene);
    (scene, started.elapsed().as_secs_f64() * 1000.0)
}

fn timed_refresh(scene: &mut ForestScene, case: &Case) -> (TileRebuild, f64) {
    let cam = camera(&case.params);
    let started = Instant::now();
    let report = scene.refresh(
        &case.params,
        &case.materials,
        &case.forest,
        Some(&case.variation),
        case.growth,
        &cam,
    );
    (report, started.elapsed().as_secs_f64() * 1000.0)
}

fn mesh_bytes(tree: &ForestTree) -> Vec<u8> {
    fn floats(out: &mut Vec<u8>, values: &[f32]) {
        for value in values {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    fn data(out: &mut Vec<u8>, data: &grove::mesh::MeshData) {
        floats(
            out,
            &data.positions.iter().flatten().copied().collect::<Vec<_>>(),
        );
        floats(
            out,
            &data.normals.iter().flatten().copied().collect::<Vec<_>>(),
        );
        floats(out, &data.uvs.iter().flatten().copied().collect::<Vec<_>>());
        for index in &data.indices {
            out.extend_from_slice(&index.to_le_bytes());
        }
    }
    let mut out = Vec::new();
    data(&mut out, &tree.mesh.bark);
    data(&mut out, &tree.mesh.leaves);
    out
}

fn assert_same_forest(actual: &ForestScene, expected: &ForestScene) {
    assert_eq!(actual.len(), expected.len());
    for (a, b) in actual.trees.iter().zip(expected.trees.iter()) {
        assert_eq!(a.instance, b.instance);
        assert_eq!(a.level, b.level);
        assert_eq!(a.stage, b.stage);
        assert_eq!(a.materials, b.materials);
        assert_eq!(a.season, b.season);
        assert_eq!(
            mesh_bytes(a),
            mesh_bytes(b),
            "tree {} mesh differs",
            a.instance.index
        );
    }
}

/// Pair an incremental refresh against a fresh full build of the same change,
/// median of five runs each. Fails when the incremental path is slower than
/// the full one by more than 20%. Returns the last report and refreshed scene.
fn measure(label: &str, old: &Case, new: &Case) -> (TileRebuild, ForestScene) {
    let mut inc_times = Vec::with_capacity(REPS);
    let mut full_times = Vec::with_capacity(REPS);
    let mut last_report = TileRebuild::default();
    let mut last_scene = None;
    for rep in 0..REPS {
        let mut scene = build_case(old);
        // Alternate which path runs first so neither gets a warm-cache edge.
        let (fresh, full_ms, report, inc_ms) = if rep % 2 == 0 {
            let (fresh, full_ms) = timed_build_replacing(old, new);
            let (report, inc_ms) = timed_refresh(&mut scene, new);
            (fresh, full_ms, report, inc_ms)
        } else {
            let (report, inc_ms) = timed_refresh(&mut scene, new);
            let (fresh, full_ms) = timed_build_replacing(old, new);
            (fresh, full_ms, report, inc_ms)
        };
        assert_same_forest(&scene, &fresh);
        full_times.push(full_ms);
        inc_times.push(inc_ms);
        last_report = report;
        last_scene = Some(scene);
    }
    full_times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    inc_times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let best_full = full_times[full_times.len() / 2];
    let best_inc = inc_times[inc_times.len() / 2];
    println!(
        "{label}: incremental {best_inc:.3} ms, full {best_full:.3} ms, report {last_report:?}"
    );
    assert!(
        best_inc <= best_full * 1.2,
        "{label}: incremental {best_inc:.3} ms is slower than full {best_full:.3} ms by more than 20%"
    );
    (last_report, last_scene.expect("scene"))
}

#[test]
fn layout_variation_growth_and_sculpt_do_a_full_pass_when_cheaper() {
    let base = base_case(large_forest());

    // Layout: every tree moves. The wholesale change runs one full pass.
    let mut moved = base.clone();
    moved.forest.cluster_strength = 0.55;
    moved.forest.cluster_size = 16.0;
    let (report, _) = measure("layout", &base, &moved);
    assert!(report.full_pass, "a moved layout runs one full pass");
    assert_eq!(report.trees_rebuilt, 500);

    // Variation: the whole stand changes shape.
    let mut varied = moved.clone();
    varied.variation = ForestVariation {
        variation: Variation {
            amount: 1.0,
            trunk_height: 0.25,
            crown_spread: 0.3,
            branch_count: 0.3,
            ..Variation::default()
        },
        seed_mode: SeedMode::Random,
        individual_offset: 0,
    };
    let (report, _) = measure("variation", &moved, &varied);
    assert!(report.full_pass, "a variation change runs one full pass");
    assert_eq!(report.trees_rebuilt, 500);

    // Growth multiplier: every tree is built again at the new growth.
    let mut grown = varied.clone();
    grown.growth = 0.6;
    let (report, _) = measure("growth multiplier", &varied, &grown);
    assert!(
        report.full_pass,
        "a growth multiplier change runs one full pass"
    );
    assert_eq!(report.trees_rebuilt, 500);

    // Sculpt on the species changes every tree; the pass is wholesale.
    let mut sculpted = grown.clone();
    sculpted.forest.species[0]
        .definition
        .as_mut()
        .expect("embedded species")
        .generator
        .sculpt
        .push(SculptDab {
            center: [0.0, 3.0, 0.0],
            normal: [1.0, 0.0, 0.0],
            radius: 0.8,
            strength: 0.4,
            mode: SculptMode::PushPull,
            falloff: SculptFalloff::Smooth,
        });
    let (report, _) = measure("sculpt", &grown, &sculpted);
    assert!(report.full_pass, "a whole-stand sculpt runs one full pass");
    assert_eq!(report.trees_rebuilt, 500);
}

#[test]
fn lod_billboard_material_and_season_updates_reuse_or_full_pass() {
    let base = base_case(two_species_forest());

    // Material edit: the look changes, every generated mesh is reused.
    let mut recolor = base.clone();
    let bark_color = [0.32, 0.18, 0.1];
    recolor.forest.species[0]
        .definition
        .as_mut()
        .expect("embedded species")
        .materials
        .bark_color = bark_color;
    let before_scene = build_case(&base);
    let before: Vec<Vec<u8>> = before_scene.trees.iter().map(mesh_bytes).collect();
    let (report, refreshed) = measure("material", &base, &recolor);
    assert_eq!(report.trees_rebuilt, 0, "a material edit rebuilds no mesh");
    assert!(!report.full_pass);
    assert!(
        refreshed
            .trees
            .iter()
            .filter(|tree| tree.instance.species == 0)
            .all(|tree| tree.materials.bark_color == bark_color)
    );
    assert!(
        refreshed
            .trees
            .iter()
            .filter(|tree| tree.instance.species != 0)
            .all(|tree| tree.materials.bark_color != bark_color)
    );
    for (index, bytes) in before.iter().enumerate() {
        assert_eq!(&mesh_bytes(&refreshed.trees[index]), bytes);
    }

    // Season edit: the seasonal growth inputs change for the whole stand, so
    // it runs one full pass and gives the same result as a full build.
    let mut seasonal = recolor.clone();
    seasonal.forest.season = grove::tree::season::Season::Winter;
    seasonal.forest.season_amount = 1.0;
    let (report, refreshed) = measure("season", &recolor, &seasonal);
    assert!(report.full_pass, "a season change runs one full pass");
    assert!(
        refreshed
            .trees
            .iter()
            .all(|tree| tree.season == grove::tree::season::Season::Winter)
    );

    // LOD cap change on one species: its changed trees rebuild at the new
    // level, near trees at the same level and the other species reuse their
    // stored generator output.
    let mut low_lod = base.clone();
    low_lod.forest.species[1].lod = 0;
    let (report, refreshed) = measure("lod", &base, &low_lod);
    assert!(!report.full_pass, "a LOD cap reuses unchanged trees");
    assert!(report.trees_rebuilt > 0 && report.trees_rebuilt < 500);
    assert!(refreshed.len() == 500);

    // Billboard toggle on one species: far trees drop to the billboard path,
    // near trees and the other species keep their stored meshes.
    let mut cards = base.clone();
    cards.forest.species[1].billboards = true;
    let (report, refreshed) = measure("billboard", &base, &cards);
    assert!(
        !report.full_pass,
        "a billboard switch reuses unchanged trees"
    );
    assert!(report.trees_rebuilt < 500);
    assert!(refreshed.len() == 500);
}
