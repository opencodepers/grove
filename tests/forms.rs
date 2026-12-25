//! Plant forms other than trees: grass tuft, fern, bush and palm. Each form
//! has its own geometry, LOD, wind, billboard and export checks.

use grove::billboard::{BillboardSettings, bake, bake_with_settings};
use grove::export::wind_bake::WindBake;
use grove::export::{export_gltf, export_gltf_with, export_obj};
use grove::generator::{
    generate, generate_at, generate_grown, generate_level, generate_lods, growth_stats, mesh_stats,
    node_graph,
};
use grove::mesh::{Bounds, MeshData, TreeMesh};
use grove::model::{Materials, TreeParams, Wind};
use grove::presets::find_builtin;
use std::path::Path;

const FORMS: [&str; 4] = ["grass", "fern", "bush", "palm"];
const SEED: u64 = 12_345;

fn form_params(id: &str) -> TreeParams {
    let preset = find_builtin(id).unwrap_or_else(|| panic!("missing preset {id}"));
    let mut params = preset.params.clone();
    params.seed = SEED;
    params.clamped()
}

fn materials(id: &str) -> Materials {
    let preset = find_builtin(id).expect("a built-in preset");
    Materials {
        bark_color: preset.bark_color,
        leaf_color: preset.leaf_color,
        ..Default::default()
    }
}

fn assert_mesh_valid(data: &MeshData, label: &str) {
    assert!(!data.positions.is_empty(), "{label} has no points");
    assert!(!data.indices.is_empty(), "{label} has no faces");
    assert_eq!(
        data.positions.len(),
        data.normals.len(),
        "{label}: every point needs a normal"
    );
    assert_eq!(
        data.positions.len(),
        data.uvs.len(),
        "{label}: every point needs a UV"
    );
    assert_eq!(
        data.positions.len(),
        data.sway.len(),
        "{label}: every point needs a sway value"
    );
    assert_eq!(
        data.positions.len(),
        data.phase.len(),
        "{label}: every point needs a phase"
    );
    assert_eq!(
        data.positions.len(),
        data.pivots.len(),
        "{label}: every point needs a pivot"
    );
    assert_eq!(
        data.indices.len() % 3,
        0,
        "{label}: indices must form triangles"
    );
    for (index, point) in data.positions.iter().enumerate() {
        assert!(
            point.iter().all(|value| value.is_finite()),
            "{label}: point {index} is not finite: {point:?}"
        );
    }
    for (index, normal) in data.normals.iter().enumerate() {
        assert!(
            normal.iter().all(|value| value.is_finite()),
            "{label}: normal {index} is not finite: {normal:?}"
        );
    }
    for (index, uv) in data.uvs.iter().enumerate() {
        assert!(
            uv.iter().all(|value| value.is_finite()),
            "{label}: UV {index} is not finite: {uv:?}"
        );
    }
    for (index, triangle) in data.indices.chunks_exact(3).enumerate() {
        for vertex in triangle {
            assert!(
                (*vertex as usize) < data.positions.len(),
                "{label}: triangle {index} uses vertex {vertex} outside the mesh"
            );
        }
    }
}

fn assert_tree_valid(tree: &TreeMesh, label: &str, both_meshes: bool) {
    if both_meshes {
        assert_mesh_valid(&tree.bark, &format!("{label} bark"));
        assert_mesh_valid(&tree.leaves, &format!("{label} leaves"));
    } else {
        assert!(
            !tree.bark.positions.is_empty() || !tree.leaves.positions.is_empty(),
            "{label} has no points"
        );
        assert!(
            !tree.bark.indices.is_empty() || !tree.leaves.indices.is_empty(),
            "{label} has no faces"
        );
        for (name, data) in [("bark", &tree.bark), ("leaves", &tree.leaves)] {
            for (index, point) in data.positions.iter().enumerate() {
                assert!(
                    point.iter().all(|value| value.is_finite()),
                    "{label} {name}: point {index} is not finite: {point:?}"
                );
            }
            for (index, normal) in data.normals.iter().enumerate() {
                assert!(
                    normal.iter().all(|value| value.is_finite()),
                    "{label} {name}: normal {index} is not finite: {normal:?}"
                );
            }
            for (index, uv) in data.uvs.iter().enumerate() {
                assert!(
                    uv.iter().all(|value| value.is_finite()),
                    "{label} {name}: UV {index} is not finite: {uv:?}"
                );
            }
        }
    }
    assert!(tree.bounds.is_valid(), "{label} has bad bounds");
    let size = tree.bounds.size();
    assert!(
        size.x.is_finite() && size.y.is_finite() && size.z.is_finite(),
        "{label} has non-finite size: {size:?}"
    );
    for bone in &tree.skeleton.bones {
        assert!(
            bone.head.iter().all(|value| value.is_finite())
                && bone.tail.iter().all(|value| value.is_finite()),
            "{label} has a non-finite bone"
        );
    }
}

fn assert_deterministic_and_seed_variant(params: &TreeParams, id: &str) {
    let first = generate(params);
    let second = generate(params);
    assert_eq!(
        first.bark.positions, second.bark.positions,
        "{id}: bark repeats"
    );
    assert_eq!(
        first.bark.indices, second.bark.indices,
        "{id}: bark faces repeat"
    );
    assert_eq!(
        first.leaves.positions, second.leaves.positions,
        "{id}: leaves repeat"
    );
    assert_eq!(
        first.leaves.indices, second.leaves.indices,
        "{id}: leaf faces repeat"
    );
    assert_eq!(first.bounds, second.bounds, "{id}: bounds repeat");
    assert_eq!(first.skeleton.bones.len(), second.skeleton.bones.len());

    let mut other = params.clone();
    other.seed = other.seed.wrapping_add(1);
    let varied = generate(&other);
    assert_ne!(
        first.bark.positions, varied.bark.positions,
        "{id}: the seed must move the bark geometry"
    );
    assert_ne!(
        first.leaves.positions, varied.leaves.positions,
        "{id}: the seed must move the leaves"
    );
}

#[test]
fn grass_tuft_generates_curved_blades_cheaply() {
    let params = form_params("grass");
    let tree = generate(&params);
    assert_tree_valid(&tree, "grass", true);
    let triangles = tree.triangle_count();
    let bones = tree.skeleton.bones.len();
    let size = tree.bounds.size();
    println!(
        "grass: {triangles} tris, {bones} bones, bounds {:.2} x {:.2} x {:.2}",
        size.x, size.y, size.z
    );
    assert!(
        (300..=3000).contains(&triangles),
        "grass triangle count out of range: {triangles}"
    );
    assert!(bones >= 3 && bones <= 6, "grass base bones: {bones}");
    assert!(
        tree.leaves.triangle_count() > tree.bark.triangle_count() * 5,
        "most of the grass must be blades"
    );
    assert!(
        size.y >= 0.25 && size.y <= 1.5,
        "grass tuft height out of range: {size:?}"
    );
    assert!(
        size.x.max(size.z) >= size.y * 0.6,
        "grass tuft must fan out: {size:?}"
    );
    // Many thin curved blades: more blade points than a flat fan of cards.
    assert!(
        tree.leaves.positions.len() > 150,
        "grass needs many curved blade segments, got {} points",
        tree.leaves.positions.len()
    );
    assert_deterministic_and_seed_variant(&params, "grass");

    // A hundred different tufts stay light enough to draw while orbiting.
    let mut total = 0usize;
    for index in 0..100u64 {
        let mut seeded = params.clone();
        seeded.seed = 500 + index;
        let tuft = generate(&seeded);
        assert_tree_valid(&tuft, "grass scatter", true);
        total += tuft.triangle_count();
    }
    assert!(
        total < 120_000,
        "a hundred grass tufts are too heavy: {total} triangles"
    );
}

#[test]
fn fern_generates_arching_fronds_with_leaflets() {
    let params = form_params("fern");
    let tree = generate(&params);
    assert_tree_valid(&tree, "fern", true);
    let triangles = tree.triangle_count();
    let bones = tree.skeleton.bones.len();
    let size = tree.bounds.size();
    println!(
        "fern: {triangles} tris, {bones} bones, bounds {:.2} x {:.2} x {:.2}",
        size.x, size.y, size.z
    );
    assert!(
        (500..=6000).contains(&triangles),
        "fern triangle count out of range: {triangles}"
    );
    // One rachis tube per frond, all rising from the root point.
    assert!(
        (6..=20).contains(&bones),
        "fern should have a rosette of fronds, got {bones} bones"
    );
    assert!(
        tree.leaves.triangle_count() >= 600
            && tree.leaves.triangle_count() > tree.bark.triangle_count() / 2,
        "fern needs many leaflets: {} leaf tris, {} bark tris",
        tree.leaves.triangle_count(),
        tree.bark.triangle_count()
    );
    assert!(
        size.y >= 0.3 && size.y <= 2.5,
        "fern height out of range: {size:?}"
    );
    assert!(
        size.x.max(size.z) >= size.y * 0.8,
        "fern fronds must arch outward: {size:?}"
    );
    // Every frond starts near the one root point.
    let roots = tree
        .skeleton
        .bones
        .iter()
        .filter(|bone| bone.parent.is_none())
        .count();
    assert_eq!(roots, bones, "fern fronds rise from the root");
    for bone in &tree.skeleton.bones {
        let head = bone.head;
        let radius = (head[0] * head[0] + head[2] * head[2]).sqrt();
        assert!(
            radius < 0.1,
            "frond root is far from the root point: {radius}"
        );
        assert!(
            head[1] < 0.1,
            "frond root starts above the ground: {head:?}"
        );
    }
    assert_deterministic_and_seed_variant(&params, "fern");
}

#[test]
fn bush_generates_a_multi_stem_shrub() {
    let params = form_params("bush");
    let tree = generate(&params);
    assert_tree_valid(&tree, "bush", true);
    let triangles = tree.triangle_count();
    let bones = tree.skeleton.bones.len();
    let size = tree.bounds.size();
    println!(
        "bush: {triangles} tris, {bones} bones, bounds {:.2} x {:.2} x {:.2}",
        size.x, size.y, size.z
    );
    assert!(
        (500..=9000).contains(&triangles),
        "bush triangle count out of range: {triangles}"
    );
    let roots = tree
        .skeleton
        .bones
        .iter()
        .filter(|bone| bone.parent.is_none())
        .count();
    assert!(
        roots >= 4,
        "a bush needs several stems and no single trunk, got {roots} roots"
    );
    assert_eq!(roots, bones, "bush stems are separate, not one trunk");
    assert!(size.y < 2.5, "bush must stay low: height {:.2}", size.y);
    assert!(size.x.max(size.z) > 1.0, "bush must spread wide: {size:?}");
    assert!(
        tree.leaves.triangle_count() > tree.bark.triangle_count() * 2
            && tree.leaves.triangle_count() > 1000,
        "a bush needs clustered foliage: {} leaf tris, {} bark tris",
        tree.leaves.triangle_count(),
        tree.bark.triangle_count()
    );
    assert_deterministic_and_seed_variant(&params, "bush");
}

#[test]
fn palm_generates_a_ringed_trunk_and_drooping_crown() {
    let params = form_params("palm");
    let tree = generate(&params);
    assert_tree_valid(&tree, "palm", true);
    let triangles = tree.triangle_count();
    let bones = tree.skeleton.bones.len();
    let size = tree.bounds.size();
    println!(
        "palm: {triangles} tris, {bones} bones, bounds {:.2} x {:.2} x {:.2}",
        size.x, size.y, size.z
    );
    assert!(
        (1000..=12_000).contains(&triangles),
        "palm triangle count out of range: {triangles}"
    );
    let roots = tree
        .skeleton
        .bones
        .iter()
        .filter(|bone| bone.parent.is_none())
        .count();
    assert_eq!(roots, 1, "a palm has one trunk");
    assert!(
        bones >= 12,
        "a palm needs a trunk, ring collars and frond ribs, got {bones} bones"
    );
    assert!(
        size.y >= 5.0 && size.y <= 10.0,
        "palm height out of range: {size:?}"
    );
    assert!(
        size.x.max(size.z) > 2.0,
        "palm crown must be broad: {size:?}"
    );
    assert!(
        tree.leaves.triangle_count() > 0,
        "palm has no frond leaflets"
    );
    let lowest_leaf = tree
        .leaves
        .positions
        .iter()
        .map(|point| point[1])
        .fold(f32::INFINITY, f32::min);
    assert!(
        lowest_leaf > size.y * 0.55,
        "palm leaves must form a crown at the top, lowest leaf at {lowest_leaf:.2} of {:.2}",
        size.y
    );
    assert_deterministic_and_seed_variant(&params, "palm");
}

#[test]
fn forms_have_working_lods_wind_billboards_and_stats() {
    for id in FORMS {
        let params = form_params(id);
        let tree = generate(&params);
        assert_tree_valid(&tree, id, true);

        // LOD0 is the normal plant and every coarser level is lighter but
        // keeps both bark and leaves.
        let lods = generate_lods(&params, 4);
        assert_eq!(lods.len(), 4, "{id}: four LODs");
        assert_eq!(
            lods[0].bark.positions, tree.bark.positions,
            "{id}: LOD0 must be the full plant"
        );
        assert_eq!(lods[0].leaves.positions, tree.leaves.positions);
        for (level, lod) in lods.iter().enumerate() {
            assert_tree_valid(lod, &format!("{id} LOD{level}"), true);
            assert_eq!(
                generate_level(&params, level, 1.0).leaves.positions,
                lod.leaves.positions,
                "{id}: generate_level({level}) differs from the LOD set"
            );
        }
        for pair in lods.windows(2) {
            assert!(
                pair[1].triangle_count() <= pair[0].triangle_count(),
                "{id}: LOD triangles grew from {} to {}",
                pair[0].triangle_count(),
                pair[1].triangle_count()
            );
        }
        assert!(
            lods[3].triangle_count() < lods[0].triangle_count(),
            "{id}: LOD3 must be lighter than LOD0"
        );

        // Growth: 1.0 is exactly the full plant, a young plant is smaller.
        let full = generate_grown(&params, 1.0);
        assert_eq!(full.bark.positions, tree.bark.positions, "{id}: growth 1");
        assert_eq!(full.leaves.positions, tree.leaves.positions);
        let young = generate_grown(&params, 0.3);
        assert_tree_valid(&young, &format!("{id} young"), true);
        assert!(
            young.bounds.size().y < tree.bounds.size().y * 0.8,
            "{id}: a young plant must be shorter"
        );
        let stats = growth_stats(&params, 1.0);
        assert!(stats.height > 0.0 && stats.crown > 0.0);
        assert!(stats.leaves > 0);

        // Triangle stats match the mesh.
        let counts = mesh_stats(&params, 1.0, 0);
        assert_eq!(counts.total(), tree.triangle_count(), "{id}: mesh stats");
        let graph = node_graph(&params, 1.0);
        assert!(graph.nodes.len() >= 2, "{id}: node graph");
        assert_eq!(graph.links.len(), graph.nodes.len() - 1);

        // Wind moves the leaves and stays finite.
        let wind = Wind {
            strength: 1.0,
            ..Default::default()
        };
        let posed = generate_at(&params, &wind, 0.65);
        assert_tree_valid(&posed, &format!("{id} wind"), true);
        assert_ne!(
            posed.leaves.positions, tree.leaves.positions,
            "{id}: wind must move the leaves"
        );
        let again = generate_at(&params, &wind, 0.65);
        assert_eq!(
            posed.leaves.positions, again.leaves.positions,
            "{id}: wind repeat"
        );

        // Billboards: the default single view and a four-view atlas both bake.
        let mats = materials(id);
        let single = bake(&tree, &mats).unwrap_or_else(|e| panic!("{id}: billboard: {e}"));
        assert_eq!(single.triangle_count(), 4, "{id}: billboard quads");
        let opaque = single.texture.pixels().filter(|pixel| pixel[3] > 0).count();
        assert!(opaque > 0, "{id}: billboard bake is empty");
        let size = single.bounds().size();
        let base = tree.bounds.size();
        for (value, reference) in [(size.y, base.y), (size.x, base.x), (size.z, base.z)] {
            assert!(
                (value - reference).abs() / reference.max(0.001) <= 0.15,
                "{id}: billboard bounds differ: {size:?} vs {base:?}"
            );
        }
        let atlas = bake_with_settings(
            &tree,
            &mats,
            2,
            BillboardSettings {
                views: 4,
                atlas_size: 512,
            },
        )
        .unwrap_or_else(|e| panic!("{id}: four-view billboard: {e}"));
        assert_eq!(atlas.columns, 2, "{id}: four views are a 2x2 atlas");
        assert_eq!(atlas.rows, 2);
        assert!(
            atlas.texture.pixels().any(|pixel| pixel[3] > 0),
            "{id}: four-view atlas is empty"
        );
    }
}

fn loaded_bounds(document: &gltf::Document, buffers: &[gltf::buffer::Data]) -> (Bounds, usize) {
    let mut bounds = Bounds::default();
    let mut points = 0usize;
    for node in document.nodes() {
        let Some(mesh) = node.mesh() else {
            continue;
        };
        let matrix = node.transform().matrix();
        for primitive in mesh.primitives() {
            let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
            let positions: Vec<[f32; 3]> = reader
                .read_positions()
                .expect("POSITION attribute")
                .collect();
            assert!(!positions.is_empty(), "a glTF primitive has no positions");
            let indices: Vec<u32> = reader
                .read_indices()
                .expect("index accessor")
                .into_u32()
                .collect();
            assert!(!indices.is_empty(), "a glTF primitive has no faces");
            assert_eq!(indices.len() % 3, 0);
            assert!(reader.read_normals().is_some(), "NORMAL attribute");
            assert!(reader.read_tex_coords(0).is_some(), "TEXCOORD_0 attribute");
            for p in positions {
                assert!(p.iter().all(|value| value.is_finite()));
                let world = [
                    matrix[0][0] * p[0] + matrix[1][0] * p[1] + matrix[2][0] * p[2] + matrix[3][0],
                    matrix[0][1] * p[0] + matrix[1][1] * p[1] + matrix[2][1] * p[2] + matrix[3][1],
                    matrix[0][2] * p[0] + matrix[1][2] * p[1] + matrix[2][2] * p[2] + matrix[3][2],
                ];
                bounds.add(glam::Vec3::from_array(world));
                points += 1;
            }
        }
    }
    (bounds, points)
}

#[test]
fn forms_export_valid_glb_and_obj() {
    for id in FORMS {
        let params = form_params(id);
        let tree = generate(&params);
        let mats = materials(id);
        let dir = tempfile::tempdir().expect("temp dir");

        // GLB: parse it back, check both parts, the faces and the bounds.
        let glb = dir.path().join(format!("{id}.glb"));
        export_gltf(&glb, &tree, &mats).unwrap_or_else(|e| panic!("{id}: glb export: {e}"));
        let (document, buffers, _images) =
            gltf::import(&glb).unwrap_or_else(|e| panic!("{id}: glb does not load: {e}"));
        let names: Vec<String> = document
            .nodes()
            .filter_map(|node| node.name().map(str::to_owned))
            .collect();
        assert!(
            names.iter().any(|name| name == "bark"),
            "{id}: glb bark node is missing: {names:?}"
        );
        assert!(
            names.iter().any(|name| name == "leaves"),
            "{id}: glb leaves node is missing: {names:?}"
        );
        let mut faces = 0usize;
        for mesh in document.meshes() {
            for primitive in mesh.primitives() {
                let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));
                faces += reader.read_indices().expect("indices").into_u32().count() / 3;
            }
        }
        assert_eq!(faces, tree.triangle_count(), "{id}: glb face count");
        let (loaded, points) = loaded_bounds(&document, &buffers);
        assert!(points > 0, "{id}: glb has no points");
        for axis in 0..3 {
            assert!(
                (loaded.min[axis] - tree.bounds.min[axis]).abs() <= 1e-3,
                "{id}: glb min {axis} is {} but should be {}",
                loaded.min[axis],
                tree.bounds.min[axis]
            );
            assert!(
                (loaded.max[axis] - tree.bounds.max[axis]).abs() <= 1e-3,
                "{id}: glb max {axis} is {} but should be {}",
                loaded.max[axis],
                tree.bounds.max[axis]
            );
        }

        // OBJ: load it with the OBJ parser, check both materials, faces and
        // bounds.
        let obj = dir.path().join(format!("{id}.obj"));
        export_obj(&obj, &tree, &mats).unwrap_or_else(|e| panic!("{id}: obj export: {e}"));
        assert!(
            dir.path().join(format!("{id}.mtl")).exists(),
            "{id}: obj material library is missing"
        );
        let options = tobj::LoadOptions {
            triangulate: true,
            ..Default::default()
        };
        let (models, loaded_mats) = tobj::load_obj(&obj, &options)
            .unwrap_or_else(|e| panic!("{id}: obj does not load: {e}"));
        let loaded_mats = loaded_mats.expect("obj materials load");
        let mat_names: Vec<&str> = loaded_mats.iter().map(|m| m.name.as_str()).collect();
        assert!(mat_names.contains(&"Bark"), "{id}: obj Bark material");
        assert!(mat_names.contains(&"Leaves"), "{id}: obj Leaves material");
        assert_eq!(models.len(), 2, "{id}: obj bark and leaves objects");
        let mut obj_faces = 0usize;
        let mut obj_bounds = Bounds::default();
        for model in &models {
            assert!(!model.mesh.positions.is_empty(), "{id}: empty obj object");
            assert!(
                !model.mesh.indices.is_empty(),
                "{id}: obj object has no faces"
            );
            assert!(
                !model.mesh.normals.is_empty(),
                "{id}: obj object has no normals"
            );
            assert!(
                !model.mesh.texcoords.is_empty(),
                "{id}: obj object has no UVs"
            );
            obj_faces += model.mesh.indices.len() / 3;
            for point in model.mesh.positions.chunks_exact(3) {
                assert!(point.iter().all(|value| value.is_finite()));
                obj_bounds.add(glam::Vec3::new(point[0], point[1], point[2]));
            }
        }
        assert_eq!(obj_faces, tree.triangle_count(), "{id}: obj face count");
        for axis in 0..3 {
            assert!(
                (obj_bounds.min[axis] - tree.bounds.min[axis]).abs() <= 1e-3,
                "{id}: obj min {axis} differs"
            );
            assert!(
                (obj_bounds.max[axis] - tree.bounds.max[axis]).abs() <= 1e-3,
                "{id}: obj max {axis} differs"
            );
        }
        assert!(Path::new(&glb).exists() && Path::new(&obj).exists());
    }
}

#[test]
fn forms_export_baked_wind_clips() {
    for id in FORMS {
        let params = form_params(id);
        let tree = generate(&params);
        let mats = materials(id);
        let dir = tempfile::tempdir().expect("temp dir");
        let static_path = dir.path().join(format!("{id}_static.glb"));
        export_gltf(&static_path, &tree, &mats).expect("static glb");
        let bake = WindBake {
            enabled: true,
            seconds: 1.5,
            fps: 20,
        };
        let baked_path = dir.path().join(format!("{id}_wind.glb"));
        export_gltf_with(&baked_path, &tree, &mats, &Wind::default(), &bake)
            .unwrap_or_else(|e| panic!("{id}: baked glb export: {e}"));
        let (document, _buffers, _images) =
            gltf::import(&baked_path).unwrap_or_else(|e| panic!("{id}: baked glb load: {e}"));
        assert_eq!(
            document.skins().count(),
            1,
            "{id}: baked glb needs one skin"
        );
        assert_eq!(
            document.animations().count(),
            1,
            "{id}: baked glb needs one wind clip"
        );
        let joints = document.skins().next().expect("skin").joints().count();
        assert_eq!(
            joints,
            tree.skeleton.bones.len(),
            "{id}: every form bone must be a joint"
        );
        let channels = document
            .animations()
            .next()
            .expect("animation")
            .channels()
            .count();
        assert!(channels > 0, "{id}: wind clip has no channels");
        let static_size = std::fs::metadata(&static_path).expect("static meta").len();
        let baked_size = std::fs::metadata(&baked_path).expect("baked meta").len();
        assert!(
            baked_size > static_size,
            "{id}: baked glb should hold the clip ({baked_size} vs {static_size})"
        );
    }
}
