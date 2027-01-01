//! Real leaf vein and bark relief geometry: the strips stand above the blade
//! within the relief bound, bark tubes move along the normal from the bark
//! depth pattern within the relief height, LOD 2 drops the veins, and scenes,
//! species, presets and glTF/GLB/OBJ exports carry the displaced geometry.

use glam::Vec3;
use grove::agent;
use grove::generator;
use grove::model::{BarkType, LeafForm, LeafShapeKind, Materials, TreeParams, Wind};
use grove::tree::leaf::{LeafBend, LeafSpec, append_leaf_with, basis};
use grove::tree::mesh::{MeshData, Sway};
use grove::tree::presets::PresetFile;
use grove::tree::props::GroundProps;
use grove::tree::relief::{
    BarkRelief, SurfaceRelief, bark_displacement, bark_displacement_bound, relief_smoke_report,
};
use grove::tree::scene::SceneFile;
use grove::tree::species::SpeciesFile;
use serde_json::Value;

fn small_params() -> TreeParams {
    let mut p = TreeParams::default();
    p.seed = 11;
    p.branch_count = 4;
    p.levels = 2;
    p.trunk_height = 5.0;
    p.radial_segments = 6;
    p.segments_per_branch = 2;
    p.leaf_count_per_meter = 24.0;
    p.leaf_density = 0.5;
    p
}

fn tube_probe(relief: &BarkRelief) -> MeshData {
    let spine = [
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.0, 2.0, 0.0),
    ];
    let radii = [0.30f32, 0.25, 0.20];
    let sway = Sway {
        start: 0.0,
        end: 0.0,
        phase_start: 0.0,
        phase_end: 0.0,
    };
    let mut mesh = MeshData::default();
    mesh.push_tube_relief(&spine, &radii, 6, true, true, 1.0, sway, relief);
    mesh
}

#[test]
fn leaf_veins_are_real_geometry_bounded_and_turned_off_at_lod2() {
    // A single oak leaf, flat, with no curl, cup or twist so the analytic
    // blade surface is known.
    let spec = LeafSpec {
        kind: LeafShapeKind::Oak,
        form: LeafForm::Folded,
        length: 0.16,
        width: 0.136,
        fold_degrees: 0.0,
        thickness: 0.0,
        stem: 0.0,
        custom: None,
    };
    let relief = 0.003f32;
    let phase = -0.7f32 / 2.1;
    let (long, short, normal) = basis(Vec3::Z, Vec3::Y, 0.0, 0.0, 0.0);
    let bend_off = LeafBend {
        curl: 0.0,
        cup: 0.0,
        twist: 0.0,
        vein_relief: 0.0,
    };
    let bend_on = LeafBend {
        vein_relief: relief,
        ..bend_off
    };
    let mut smooth = MeshData::default();
    let mut veins = MeshData::default();
    append_leaf_with(
        &mut smooth,
        &spec,
        Vec3::ZERO,
        long,
        short,
        normal,
        [1.0; 3],
        0.2,
        phase,
        Vec3::ZERO,
        bend_off,
    );
    append_leaf_with(
        &mut veins,
        &spec,
        Vec3::ZERO,
        long,
        short,
        normal,
        [1.0; 3],
        0.2,
        phase,
        Vec3::ZERO,
        bend_on,
    );
    let base_verts = smooth.positions.len();
    let vein_verts = veins.positions.len() - base_verts;
    assert_eq!(
        vein_verts, 33,
        "midrib 9 + four secondary strips of 6 vertices"
    );
    assert_eq!(
        (veins.indices.len() - smooth.indices.len()) / 3,
        24,
        "eight midrib triangles + four strips of four triangles"
    );
    assert!(bend_on.vein_triangles(&spec) == 24);
    assert_eq!(bend_off.vein_triangles(&spec), 0);
    for index in 0..base_verts {
        assert_eq!(
            smooth.positions[index], veins.positions[index],
            "blade moved"
        );
    }
    // Expected blade lift for this bend, in world space: normal is +Z, long
    // is +Y, short is -X, twist is zero.
    let length = spec.length;
    let droop = 0.06 + 0.05 * (phase * 1.3 + 0.4).sin();
    let fold = 0.08 + 0.16 * (phase * 1.3 + 0.7).sin();
    let expected_blade = |x: f32, y: f32| -> f32 {
        let yn = (y / length + 0.5).clamp(0.0, 1.0);
        let xn = (x / length).clamp(-1.0, 1.0);
        -length * droop * yn * yn + length * fold * xn.abs()
    };
    let eps = length * 0.0015 + 0.0001;
    let mut min_disp = f32::INFINITY;
    let mut max_disp = 0.0f32;
    for index in base_verts..veins.positions.len() {
        let p = veins.positions[index];
        // world x = -local x, world y = local y, world z = lift.
        let local_x = -p[0];
        let local_y = p[1];
        let disp = p[2] - expected_blade(local_x, local_y);
        min_disp = min_disp.min(disp);
        max_disp = max_disp.max(disp);
    }
    assert!(
        min_disp >= -2e-5,
        "vein geometry sinks below the blade: {min_disp}"
    );
    assert!(
        max_disp <= relief + eps + 5e-5,
        "vein geometry exceeds the relief bound: {max_disp} > {}",
        relief + eps
    );
    assert!(
        max_disp > relief * 0.8,
        "vein ridge is not raised enough to read: {max_disp}"
    );

    // On a generated tree the vein geometry adds 24 triangles and 33
    // vertices per leaf at LOD 0 and LOD 1, and nothing at LOD 2.
    let mut on = small_params();
    on.leaf_vein_relief = 0.003;
    let mut off = on.clone();
    off.leaf_vein_relief = 0.0;
    let lod0_on = generator::generate_level(&on, 0, 1.0);
    let lod0_off = generator::generate_level(&off, 0, 1.0);
    let tri_diff = lod0_on.leaves.triangle_count() - lod0_off.leaves.triangle_count();
    let vert_diff = lod0_on.leaves.positions.len() - lod0_off.leaves.positions.len();
    assert!(tri_diff > 0, "the generated tree has no vein geometry");
    assert_eq!(tri_diff % 24, 0, "vein triangles per leaf must be 24");
    let leaves = tri_diff / 24;
    assert_eq!(vert_diff, leaves * 33, "vein vertices per leaf must be 33");
    let lod1_on = generator::generate_level(&on, 1, 1.0);
    let lod1_off = generator::generate_level(&off, 1, 1.0);
    assert!(
        lod1_on.leaves.triangle_count() > lod1_off.leaves.triangle_count(),
        "vein geometry must stay on at LOD 1"
    );
    let lod2_on = generator::generate_level(&on, 2, 1.0);
    let lod2_off = generator::generate_level(&off, 2, 1.0);
    assert_eq!(
        lod2_on.leaves.positions, lod2_off.leaves.positions,
        "vein geometry must be off at LOD 2"
    );
    assert_eq!(lod2_on.leaves.indices, lod2_off.leaves.indices);
    assert_eq!(SurfaceRelief::from_params(&on).for_level(2).leaf_vein, 0.0);
    assert!(SurfaceRelief::from_params(&on).for_level(1).leaf_vein > 0.0);
}

#[test]
fn bark_relief_displaces_along_normals_bounded_with_subdivision() {
    let smooth = tube_probe(&BarkRelief::default());
    assert_eq!(
        smooth.positions.len(),
        20,
        "three rings of six plus two cap centres"
    );
    let height = 0.03f32;
    let bound = bark_displacement_bound(&BarkRelief {
        height,
        ..BarkRelief::default()
    });
    assert!((bound - height * 0.65).abs() < 1e-6);
    for kind in 0..3 {
        let relief = BarkRelief {
            height,
            subdiv: 2,
            kind: kind as f32,
            depth: 0.6,
        };
        let displaced = tube_probe(&relief);
        // Five rings of twelve around vertices plus two cap centres.
        assert_eq!(
            displaced.positions.len(),
            62,
            "subdivision must add vertices"
        );
        let mut max_disp = 0.0f32;
        let mut min_disp = f32::INFINITY;
        let mut moved = 0usize;
        for (index, p) in displaced.positions.iter().enumerate() {
            let radial = (p[0] * p[0] + p[2] * p[2]).sqrt();
            if radial < 1e-4 {
                // Cap centre stays on the axis.
                let s = smooth.positions[smooth.positions.len().saturating_sub(2 + (index % 2))];
                let _ = s;
                continue;
            }
            let expected = 0.30 - 0.05 * p[1];
            let disp = radial - expected;
            max_disp = max_disp.max(disp);
            min_disp = min_disp.min(disp);
            moved += 1;
            assert!(
                disp.abs() <= bound + 1e-5,
                "bark displacement {disp} exceeds the bound {bound}"
            );
        }
        assert!(moved > 0);
        assert!(max_disp > 1e-3, "bark kind {kind} shows no relief");
        assert!(min_disp < 0.0, "bark kind {kind} never cuts inward");
        // The displacement helper agrees with the mesh builder.
        let direct = bark_displacement(0.25, 1.0, 0.275, &relief);
        assert!(direct.abs() <= bound + 1e-6);
    }
    // More subdivision adds vertices.
    let low = tube_probe(&BarkRelief {
        height,
        subdiv: 1,
        kind: 1.0,
        depth: 0.6,
    });
    let high = tube_probe(&BarkRelief {
        height,
        subdiv: 4,
        kind: 1.0,
        depth: 0.6,
    });
    assert!(high.positions.len() > low.positions.len());
    assert_eq!(low.positions.len(), smooth.positions.len());
    // Height zero keeps the exact smooth tube.
    let zero = tube_probe(&BarkRelief {
        height: 0.0,
        subdiv: 3,
        kind: 0.0,
        depth: 0.6,
    });
    assert_eq!(zero.positions, smooth.positions);
    assert_eq!(zero.indices, smooth.indices);
    assert_eq!(zero.uvs, smooth.uvs);

    // The generated tree bark carries the displacement and subdivision.
    let mut on = small_params();
    on.bark_relief_height = 0.03;
    on.bark_relief_subdiv = 2;
    let mut off = on.clone();
    off.bark_relief_height = 0.0;
    let mesh_on = generator::generate_level(&on, 0, 1.0);
    let mesh_off = generator::generate_level(&off, 0, 1.0);
    assert!(mesh_on.bark.positions.len() > mesh_off.bark.positions.len());
    assert_ne!(mesh_on.bark.positions, mesh_off.bark.positions);
    // LOD rules: leaf veins off at LOD 2, bark subdivision drops to 1.
    let surface = SurfaceRelief::from_params(&on);
    assert_eq!(surface.for_level(0).bark_subdiv, 2);
    assert_eq!(surface.for_level(1).bark_subdiv, 1);
    assert_eq!(surface.for_level(2).bark_subdiv, 1);
    // Clamping keeps hand-edited numbers safe.
    let mut wild = TreeParams::default();
    wild.leaf_vein_relief = 99.0;
    wild.bark_relief_height = -5.0;
    wild.bark_relief_subdiv = 99;
    let clamped = wild.clamped();
    assert_eq!(clamped.leaf_vein_relief, 0.01);
    assert_eq!(clamped.bark_relief_height, 0.0);
    assert_eq!(clamped.bark_relief_subdiv, 4);
}

fn build_scene(params: &TreeParams, materials: &Materials) -> SceneFile {
    let mut scene = SceneFile::new(params.clone(), materials.clone(), Wind::default(), 3, 1.0);
    let mut props = GroundProps::default();
    props.on = false;
    scene.ground_props = props;
    scene
}

fn glb_triangle_count(bytes: &[u8]) -> usize {
    assert_eq!(&bytes[..4], b"glTF");
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let json: Value = serde_json::from_slice(&bytes[20..20 + json_len]).expect("glb json");
    let accessors = json["accessors"].as_array().expect("accessors");
    let mut triangles = 0usize;
    for mesh in json["meshes"].as_array().expect("meshes") {
        for primitive in mesh["primitives"].as_array().expect("primitives") {
            if let Some(index) = primitive["indices"].as_u64() {
                let count = accessors[index as usize]["count"].as_u64().unwrap_or(0);
                triangles += count as usize / 3;
            }
        }
    }
    triangles
}

fn obj_counts(text: &str) -> (usize, usize) {
    let vertices = text.lines().filter(|line| line.starts_with("v ")).count();
    let faces = text.lines().filter(|line| line.starts_with("f ")).count();
    (vertices, faces)
}

#[test]
fn relief_round_trips_in_scenes_species_presets_and_exports() {
    let mut tuned = small_params();
    tuned.leaf_vein_relief = 0.004;
    tuned.bark_relief_height = 0.03;
    tuned.bark_relief_subdiv = 3;
    let mut materials = Materials::default();
    materials.bark_type = BarkType::Fissured;
    materials.bark_depth = 0.7;

    // Scene round trip.
    let scene = build_scene(&tuned, &materials);
    let scene_text = scene.to_json().expect("scene json");
    let scene_back = SceneFile::from_json(&scene_text).expect("scene load");
    assert_eq!(scene_back.params.leaf_vein_relief, tuned.leaf_vein_relief);
    assert_eq!(
        scene_back.params.bark_relief_height,
        tuned.bark_relief_height
    );
    assert_eq!(
        scene_back.params.bark_relief_subdiv,
        tuned.bark_relief_subdiv
    );
    // Species round trip.
    let mut species = SpeciesFile::default();
    species.generator = tuned.clone();
    species.materials = materials.clone();
    let species_text = species.to_json().expect("species json");
    let species_back = SpeciesFile::from_json(&species_text).expect("species load");
    assert_eq!(species_back.generator.leaf_vein_relief, 0.004);
    assert_eq!(species_back.generator.bark_relief_height, 0.03);
    assert_eq!(species_back.generator.bark_relief_subdiv, 3);
    // Preset round trip.
    let preset = PresetFile::from_tree("Relief preset", tuned.clone(), &materials);
    let preset_text = preset.to_json().expect("preset json");
    let preset_back = PresetFile::from_json(&preset_text).expect("preset load");
    assert_eq!(preset_back.params.leaf_vein_relief, 0.004);
    assert_eq!(preset_back.params.bark_relief_height, 0.03);
    assert_eq!(preset_back.params.bark_relief_subdiv, 3);

    // Exports: glTF/GLB and OBJ carry the displaced mesh. Compare the tree
    // with relief against the same tree with both relief controls off.
    let dir = tempfile::tempdir().expect("temp dir");
    let mut plain_params = tuned.clone();
    plain_params.leaf_vein_relief = 0.0;
    plain_params.bark_relief_height = 0.0;
    let export = |name: &str, params: &TreeParams| -> (Vec<u8>, String) {
        let scene = build_scene(params, &materials);
        let glb_path = dir.path().join(format!("{name}.glb"));
        agent::export_scene(&scene, "glb", &glb_path).expect("glb export");
        let obj_path = dir.path().join(format!("{name}.obj"));
        agent::export_scene(&scene, "obj", &obj_path).expect("obj export");
        (
            std::fs::read(&glb_path).expect("read glb"),
            std::fs::read_to_string(&obj_path).expect("read obj"),
        )
    };
    let (glb_on, obj_on) = export("relief_on", &tuned);
    let (glb_off, obj_off) = export("relief_off", &plain_params);
    assert_ne!(glb_on, glb_off, "the GLB ignored the relief geometry");
    assert_ne!(obj_on, obj_off, "the OBJ ignored the relief geometry");
    let mesh_on = generator::generate_level(&tuned, 0, 1.0);
    let mesh_off = generator::generate_level(&plain_params, 0, 1.0);
    let tri_diff = mesh_on.triangle_count() - mesh_off.triangle_count();
    let glb_diff = glb_triangle_count(&glb_on) - glb_triangle_count(&glb_off);
    assert!(glb_diff > 0, "GLB triangle count did not grow");
    assert_eq!(glb_diff, tri_diff, "GLB triangle count must match the mesh");
    let (v_on, f_on) = obj_counts(&obj_on);
    let (v_off, f_off) = obj_counts(&obj_off);
    let vert_diff = mesh_on.bark.positions.len() + mesh_on.leaves.positions.len()
        - mesh_off.bark.positions.len()
        - mesh_off.leaves.positions.len();
    assert_eq!(
        v_on - v_off,
        vert_diff,
        "OBJ vertex count must match the mesh"
    );
    assert_eq!(f_on - f_off, tri_diff, "OBJ face count must match the mesh");
    // Bark displacement alone reaches the export.
    let mut bark_only = tuned.clone();
    bark_only.leaf_vein_relief = 0.0;
    let (glb_bark, _) = export("bark_only", &bark_only);
    assert_ne!(glb_bark, glb_off, "the GLB ignored the bark relief");
}

#[test]
fn relief_smoke_report_has_the_desktop_numbers_for_the_browser() {
    let report: Value = serde_json::from_str(&relief_smoke_report()).expect("relief report json");
    assert!((report["default_leaf_vein_relief"].as_f64().unwrap() - 0.002).abs() < 1e-6);
    assert!((report["default_bark_relief_height"].as_f64().unwrap() - 0.02).abs() < 1e-6);
    assert_eq!(report["default_bark_relief_subdiv"], 2);
    assert_eq!(report["leaf_vein_triangles"], 24);
    assert_eq!(report["leaf_vein_verts"], 33);
    assert_eq!(report["leaf_base_vertices_same"], true);
    assert_eq!(report["leaf_lod1_match"], true);
    assert_eq!(report["leaf_lod2_veins_off"], true);
    assert_eq!(report["bark_displacement_present"], true);
    assert_eq!(report["bark_bounded"], true);
    assert_eq!(report["scene_round_trip"], true);
    assert_eq!(report["species_round_trip"], true);
    assert_eq!(report["preset_round_trip"], true);
    assert_eq!(report["bark_kind"], 1.0);
    assert!((report["fissured_relief_height"].as_f64().unwrap() - 0.035).abs() < 1e-6);
    assert_eq!(report["fissured_relief_subdiv"], 3);
    assert!(
        report["bark_relief_verts"].as_u64().unwrap()
            > report["bark_smooth_verts"].as_u64().unwrap()
    );
    assert!(
        report["leaf_lod2_triangles"].as_u64().unwrap()
            < report["leaf_lod0_triangles"].as_u64().unwrap()
    );
}
