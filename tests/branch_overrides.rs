//! Hand-placed branch and leaf-cluster overrides: geometry rules, every
//! output, saved files and undo/redo per action.

use grove::agent;
use grove::app::{AppState, Tool, UiOptions};
use grove::export::forest::{export_forest_glb, forest_json_text_with};
use grove::forest::{ForestCamera, ForestParams, ForestScene};
use grove::generator;
use grove::gpu;
use grove::mesh::TreeMesh;
use grove::model::{LeafShapeKind, Materials, TreeParams, Wind};
use grove::reuse::{SetupPreset, load_setup_file, write_setup_file};
use grove::scene::{SceneFile, load_scene, save_scene};
use grove::species::{SpeciesFile, load_species_file, save_species_file};
use grove::theme::ThemeMode;
use grove::tree::library;
use grove::tree::overrides::{BranchOverride, BranchOverrides, BranchPick, OverrideTarget};
use grove::tree::props::GroundProps;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The library English oak with the held forces off, so the hand edits can be
/// measured exactly (forces bend the moved wood after the override pass).
fn oak() -> (TreeParams, Materials) {
    let entry = library::find("oak").expect("oak is in the library");
    let species = entry.species();
    let mut params = species.individual_params(0);
    params.forces = Default::default();
    // These tests measure override offsets against the plain tube settings;
    // the relief geometry has its own tests in tests/geometry_relief.rs.
    params.bark_relief_height = 0.0;
    params.leaf_vein_relief = 0.0;
    (params, species.materials)
}

fn overrides(entries: Vec<BranchOverride>) -> BranchOverrides {
    BranchOverrides { entries }
}

fn branch_hide(id: u32) -> BranchOverride {
    BranchOverride {
        target: OverrideTarget::Branch,
        branch: id,
        hidden: true,
        ..BranchOverride::default()
    }
}

fn branch_move(id: u32, offset: [f32; 3], scale: f32) -> BranchOverride {
    BranchOverride {
        target: OverrideTarget::Branch,
        branch: id,
        offset,
        scale,
        ..BranchOverride::default()
    }
}

fn leaf_edit(
    id: u32,
    hidden: bool,
    offset: [f32; 3],
    scale: f32,
    shape: Option<LeafShapeKind>,
) -> BranchOverride {
    BranchOverride {
        target: OverrideTarget::LeafCluster,
        branch: id,
        hidden,
        offset,
        scale,
        leaf_shape: shape,
    }
}

fn triangle_ids(mesh: &TreeMesh, tubes: &[u32]) -> BTreeMap<u32, usize> {
    let mut counts = BTreeMap::new();
    for triangle in mesh.bark.indices.chunks_exact(3) {
        let id = tubes.get(triangle[0] as usize).copied().unwrap_or(u32::MAX);
        if id != u32::MAX {
            *counts.entry(id).or_insert(0) += 1;
        }
    }
    counts
}

fn leaf_triangle_ids(mesh: &TreeMesh) -> BTreeMap<u32, usize> {
    let mut counts = BTreeMap::new();
    for triangle in mesh.leaves.indices.chunks_exact(3) {
        let id = mesh
            .leaf_tube
            .get(triangle[0] as usize)
            .copied()
            .unwrap_or(u32::MAX);
        if id != u32::MAX {
            *counts.entry(id).or_insert(0) += 1;
        }
    }
    counts
}

fn tube_positions(mesh: &TreeMesh, tubes: &[u32], id: u32) -> Vec<glam::Vec3> {
    mesh.bark
        .positions
        .iter()
        .enumerate()
        .filter(|(index, _)| tubes.get(*index).copied() == Some(id))
        .map(|(_, position)| glam::Vec3::from_array(*position))
        .collect()
}

fn leaf_positions(mesh: &TreeMesh, id: u32) -> Vec<glam::Vec3> {
    mesh.leaves
        .positions
        .iter()
        .enumerate()
        .filter(|(index, _)| mesh.leaf_tube.get(*index).copied() == Some(id))
        .map(|(_, position)| glam::Vec3::from_array(*position))
        .collect()
}

fn centroid(points: &[glam::Vec3]) -> glam::Vec3 {
    let sum: glam::Vec3 = points.iter().copied().sum();
    sum / points.len().max(1) as f32
}

/// The centre of the first ring of tube vertices: the smallest k from 3 up
/// where the first k vertices sit at one radius around their centroid.
fn base_ring_centre(points: &[glam::Vec3]) -> glam::Vec3 {
    for k in 3..=12.min(points.len()) {
        let centre = centroid(&points[..k]);
        let radius = points[0].distance(centre);
        if radius > 1e-5
            && points[..k]
                .iter()
                .all(|p| (p.distance(centre) - radius).abs() < 1e-3)
        {
            return centre;
        }
    }
    panic!("could not find the base ring of the branch");
}

fn diameter(points: &[glam::Vec3]) -> f32 {
    let mut furthest = 0.0f32;
    for (index, a) in points.iter().enumerate() {
        for b in &points[index + 1..] {
            furthest = furthest.max(a.distance(*b));
        }
    }
    furthest
}

fn bounds_max_x(mesh: &TreeMesh) -> f32 {
    mesh.bark
        .positions
        .iter()
        .chain(mesh.roots.positions.iter())
        .chain(mesh.leaves.positions.iter())
        .map(|p| p[0])
        .fold(f32::NEG_INFINITY, f32::max)
}

/// Pick a low-numbered branch (an old limb with a whole subtree of children)
/// whose removal takes out the most triangles, and return the hidden mesh.
fn choose_hidden_branch(params: &TreeParams, base: &TreeMesh) -> (u32, TreeMesh) {
    let ids: Vec<u32> = triangle_ids(base, &base.bark_tube)
        .into_keys()
        .take(16)
        .collect();
    assert!(!ids.is_empty(), "the tree has no pickable branches");
    let mut best: Option<(usize, u32, TreeMesh)> = None;
    for id in ids {
        let mut hidden_params = params.clone();
        hidden_params.overrides = overrides(vec![branch_hide(id)]);
        let hidden = generator::generate_level(&hidden_params, 0, 1.0);
        let removed = base
            .bark
            .triangle_count()
            .saturating_sub(hidden.bark.triangle_count());
        if best.as_ref().is_none_or(|(most, _, _)| removed > *most) {
            best = Some((removed, id, hidden));
        }
    }
    let (removed, id, hidden) = best.expect("a hidden branch candidate");
    assert!(
        removed > 400,
        "no limb with a real subtree was found (best removed {removed} of {})",
        base.bark.triangle_count()
    );
    (id, hidden)
}

/// The rightmost branch left after hiding, so moving it by an offset in X
/// grows the tree's right bound by that offset.
fn choose_rightmost_branch(mesh: &TreeMesh) -> u32 {
    triangle_ids(mesh, &mesh.bark_tube)
        .keys()
        .map(|id| {
            let positions = tube_positions(mesh, &mesh.bark_tube, *id);
            (
                *id,
                positions
                    .iter()
                    .map(|p| p.x)
                    .fold(f32::NEG_INFINITY, f32::max),
            )
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
        .expect("another branch remains")
}

/// A hidden branch and every branch that grows from it leave the mesh, and
/// the trunk stays put. A branch 0 override is ignored.
#[test]
fn a_hidden_branch_takes_its_subtree_and_leaves_out_of_the_mesh() {
    let (base_params, _) = oak();
    let base = generator::generate_level(&base_params, 0, 1.0);
    assert!(
        base.bark_tube.contains(&u32::MAX),
        "the trunk must not be pickable"
    );
    assert!(
        base.leaf_tube.iter().any(|id| *id == u32::MAX),
        "main-stem leaves must not be pickable"
    );
    let counts = triangle_ids(&base, &base.bark_tube);
    let (hide, hidden) = choose_hidden_branch(&base_params, &base);
    let hidden_counts = triangle_ids(&hidden, &hidden.bark_tube);

    // The hidden branch and its subtree are gone; other branches stay.
    assert!(
        !hidden_counts.contains_key(&hide),
        "branch {hide} still in the mesh"
    );
    assert!(
        hidden_counts.len() < counts.len() - 1,
        "the hidden branch should take a subtree with it"
    );
    let hidden_ids: BTreeSet<u32> = counts.keys().copied().collect();
    let kept_ids: BTreeSet<u32> = hidden_counts.keys().copied().collect();
    let removed: BTreeSet<u32> = hidden_ids.difference(&kept_ids).copied().collect();
    assert!(removed.contains(&hide));
    assert!(removed.len() >= 2, "no sub-branches were hidden");
    for (id, tris) in &hidden_counts {
        assert_eq!(
            counts.get(id),
            Some(tris),
            "branch {id} changed its triangle count when {hide} was hidden"
        );
    }
    let base_bark_tris = base.bark.triangle_count();
    let hidden_bark_tris = hidden.bark.triangle_count();
    assert_eq!(
        base_bark_tris - hidden_bark_tris,
        removed.iter().map(|id| counts[id]).sum::<usize>(),
        "the removed triangles are exactly the hidden subtree"
    );
    assert!(
        hidden.leaves.triangle_count() < base.leaves.triangle_count(),
        "the leaves on the hidden branch must go too"
    );
    for id in &removed {
        assert!(
            !hidden.leaf_tube.contains(id),
            "a leaf cluster still points at hidden branch {id}"
        );
    }
    // The trunk and every unpickable tube keep their exact positions.
    let unpickable = |mesh: &TreeMesh| -> Vec<[f32; 3]> {
        mesh.bark
            .positions
            .iter()
            .enumerate()
            .filter(|(index, _)| mesh.bark_tube.get(*index).copied() == Some(u32::MAX))
            .map(|(_, position)| *position)
            .collect()
    };
    assert!(!unpickable(&base).is_empty());
    assert_eq!(
        unpickable(&base),
        unpickable(&hidden),
        "hiding a branch moved the trunk"
    );

    // A branch override on tube 0 (the trunk) is ignored.
    let mut trunk_params = base_params.clone();
    trunk_params.overrides = overrides(vec![branch_hide(0)]);
    let trunk_edit = generator::generate_level(&trunk_params, 0, 1.0);
    assert_eq!(trunk_edit.bark.positions, base.bark.positions);
    assert_eq!(trunk_edit.bark.indices, base.bark.indices);
    assert_eq!(trunk_edit.leaves.positions, base.leaves.positions);
}

/// A moved branch carries its sub-branches and its leaves by the exact
/// offset; scaling about the branch base grows the subtree's diameter by the
/// scale factor and leaves the other branches alone.
#[test]
fn a_moved_or_scaled_branch_carries_its_subtree_and_leaves() {
    let (base_params, _) = oak();
    let base = generator::generate_level(&base_params, 0, 1.0);
    let (hide, hide_only) = choose_hidden_branch(&base_params, &base);
    let moving = choose_rightmost_branch(&hide_only);
    let offset = [0.9, 0.35, -0.4];

    let mut moved_params = base_params.clone();
    moved_params.overrides = overrides(vec![branch_hide(hide), branch_move(moving, offset, 1.0)]);
    let moved = generator::generate_level(&moved_params, 0, 1.0);

    let before_counts = triangle_ids(&hide_only, &hide_only.bark_tube);
    let after_counts = triangle_ids(&moved, &moved.bark_tube);
    assert_eq!(before_counts, after_counts, "moving keeps every branch");
    assert!(!after_counts.contains_key(&hide));

    let offset_vec = glam::Vec3::from_array(offset);
    let mut moved_tubes = 0usize;
    let mut stayed_tubes = 0usize;
    for id in after_counts.keys() {
        let before = tube_positions(&hide_only, &hide_only.bark_tube, *id);
        let after = tube_positions(&moved, &moved.bark_tube, *id);
        assert_eq!(before.len(), after.len(), "branch {id} changed length");
        let all_moved = before
            .iter()
            .zip(&after)
            .all(|(a, b)| (*b - *a - offset_vec).length() < 1e-4);
        let all_stayed = before
            .iter()
            .zip(&after)
            .all(|(a, b)| (*b - *a).length() < 1e-5);
        if *id == moving {
            assert!(
                all_moved,
                "the chosen branch {moving} did not move by the offset"
            );
        }
        if all_moved {
            moved_tubes += 1;
        } else if all_stayed {
            stayed_tubes += 1;
        } else {
            panic!("branch {id} moved by something other than the offset");
        }
    }
    assert!(moved_tubes >= 1, "nothing moved");
    assert!(stayed_tubes >= 1, "every branch moved");

    // Leaves on the moved branch travel with it; no leaf is lost or moved
    // when it should stay.
    let moved_leaf_tris: BTreeMap<u32, usize> = leaf_triangle_ids(&moved);
    let before_leaf_tris = leaf_triangle_ids(&hide_only);
    assert_eq!(
        moved_leaf_tris, before_leaf_tris,
        "moving leaves changed the leaf clusters"
    );
    for id in moved_leaf_tris.keys() {
        let before = leaf_positions(&hide_only, *id);
        let after = leaf_positions(&moved, *id);
        assert_eq!(before.len(), after.len());
        let all_moved = before
            .iter()
            .zip(&after)
            .all(|(a, b)| (*b - *a - offset_vec).length() < 1e-4);
        let all_stayed = before
            .iter()
            .zip(&after)
            .all(|(a, b)| (*b - *a).length() < 1e-5);
        assert!(
            all_moved || all_stayed,
            "a leaf cluster on branch {id} moved by something other than the offset"
        );
        if *id == moving {
            assert!(
                all_moved,
                "leaves on the moved branch did not travel with it"
            );
        }
    }
    assert!(
        (bounds_max_x(&moved) - bounds_max_x(&hide_only) - offset[0]).abs() < 1e-3,
        "the rightmost branch did not set the new right bound"
    );

    // Scaling about the branch base multiplies the subtree diameter by the
    // scale factor.
    let mut scaled_params = base_params.clone();
    scaled_params.overrides =
        overrides(vec![branch_hide(hide), branch_move(moving, [0.0; 3], 1.5)]);
    let scaled = generator::generate_level(&scaled_params, 0, 1.0);
    let before = tube_positions(&hide_only, &hide_only.bark_tube, moving);
    let after = tube_positions(&scaled, &scaled.bark_tube, moving);
    assert_eq!(before.len(), after.len());
    let ratio = diameter(&after) / diameter(&before);
    assert!(
        (ratio - 1.5).abs() < 1e-3,
        "scaled branch diameter ratio {ratio} is not 1.5"
    );
    // The branch base (the centre of the base ring) is the fixed point of the
    // scale; the ring radius itself grows with the branch.
    let base_point = base_ring_centre(&before);
    let base_after = base_ring_centre(&after);
    assert!(
        base_after.distance(base_point) < 0.05,
        "the branch base moved while scaling: {}",
        base_after.distance(base_point)
    );
    let other = *after_counts.keys().find(|id| **id != moving).unwrap();
    assert_eq!(
        tube_positions(&hide_only, &hide_only.bark_tube, other).len(),
        tube_positions(&scaled, &scaled.bark_tube, other).len()
    );
}

/// A leaf-cluster override hides, moves and scales only that cluster, and a
/// leaf mesh swap changes the real leaf meshes on that cluster only.
#[test]
fn leaf_cluster_overrides_reach_only_their_own_leaves() {
    let (base_params, _) = oak();
    let base = generator::generate_level(&base_params, 0, 1.0);
    let cluster_counts = leaf_triangle_ids(&base);
    let (cluster, count) = cluster_counts
        .iter()
        .max_by_key(|(_, tris)| **tris)
        .map(|(id, tris)| (*id, *tris))
        .expect("oak has pickable leaf clusters");
    assert!(count > 20, "the chosen leaf cluster is too small");
    let other_id = *cluster_counts.keys().find(|id| **id != cluster).unwrap();

    // Hide one cluster: bark untouched, only that cluster's leaves go.
    let mut hidden_params = base_params.clone();
    hidden_params.overrides = overrides(vec![leaf_edit(cluster, true, [0.0; 3], 1.0, None)]);
    let hidden = generator::generate_level(&hidden_params, 0, 1.0);
    assert_eq!(
        hidden.bark.positions, base.bark.positions,
        "hiding leaves moved bark"
    );
    assert_eq!(hidden.bark.indices, base.bark.indices);
    let hidden_counts = leaf_triangle_ids(&hidden);
    assert!(
        !hidden_counts.contains_key(&cluster),
        "the hidden cluster still has leaves"
    );
    assert_eq!(
        base.leaves.triangle_count() - hidden.leaves.triangle_count(),
        count,
        "exactly one cluster's leaves should be hidden"
    );
    for (id, tris) in &hidden_counts {
        assert_eq!(cluster_counts.get(id), Some(tris), "cluster {id} changed");
    }
    assert_eq!(hidden.leaf_tube.len(), hidden.leaves.positions.len());

    // Moving one cluster shifts every leaf in it by the offset.
    let offset = [0.4, 0.2, 0.1];
    let mut moved_params = base_params.clone();
    moved_params.overrides = overrides(vec![leaf_edit(cluster, false, offset, 1.0, None)]);
    let moved = generator::generate_level(&moved_params, 0, 1.0);
    assert_eq!(moved.bark.positions, base.bark.positions);
    let before = leaf_positions(&base, cluster);
    let after = leaf_positions(&moved, cluster);
    assert_eq!(before.len(), after.len());
    let offset_vec = glam::Vec3::from_array(offset);
    for (a, b) in before.iter().zip(&after) {
        assert!(
            (*b - *a - offset_vec).length() < 1e-4,
            "a leaf in the moved cluster did not shift by the offset"
        );
    }
    assert_eq!(
        leaf_positions(&base, other_id),
        leaf_positions(&moved, other_id)
    );
    assert_eq!(
        leaf_triangle_ids(&moved).get(&cluster),
        cluster_counts.get(&cluster),
        "moving the cluster changed its triangle count"
    );

    // Scaling one cluster about its centre grows its spread and shifts the
    // centre by the offset as well.
    let mut scaled_params = base_params.clone();
    scaled_params.overrides = overrides(vec![leaf_edit(cluster, false, offset, 1.2, None)]);
    let scaled = generator::generate_level(&scaled_params, 0, 1.0);
    assert_eq!(
        scaled.bark.positions, base.bark.positions,
        "scaling leaves moved bark"
    );
    let scaled_positions = leaf_positions(&scaled, cluster);
    let shift = centroid(&scaled_positions) - centroid(&before);
    assert!(
        (shift - offset_vec).length() < 0.05,
        "the moved leaf cluster centroid shifted by {shift:?}"
    );
    let ratio = diameter(&scaled_positions) / diameter(&before);
    assert!(
        (ratio - 1.2).abs() < 2e-2,
        "the scaled leaf cluster diameter ratio {ratio} is not 1.2"
    );
    assert_eq!(
        leaf_positions(&base, other_id),
        leaf_positions(&scaled, other_id)
    );

    // Swap the leaf mesh of one cluster to a needle and to a fan.
    let swap_params = |shape: LeafShapeKind| {
        let mut params = base_params.clone();
        params.overrides = overrides(vec![leaf_edit(cluster, false, [0.0; 3], 1.0, Some(shape))]);
        params
    };
    let needle = generator::generate_level(&swap_params(LeafShapeKind::Needle), 0, 1.0);
    assert_eq!(
        needle.bark.positions, base.bark.positions,
        "leaf swap moved bark"
    );
    let needle_counts = leaf_triangle_ids(&needle);
    let needle_tris = *needle_counts
        .get(&cluster)
        .expect("swapped cluster has leaves");
    assert!(
        needle_tris < count,
        "needle leaves ({needle_tris}) should be lighter than oak leaves ({count})"
    );
    for (id, tris) in needle_counts.iter().filter(|(id, _)| **id != cluster) {
        assert_eq!(
            cluster_counts.get(id),
            Some(tris),
            "cluster {id} changed on a leaf swap"
        );
    }
    assert_eq!(
        leaf_positions(&needle, other_id),
        leaf_positions(&base, other_id)
    );
    assert_ne!(
        leaf_positions(&needle, cluster),
        before,
        "the swapped leaf mesh has the same vertices as the oak leaf"
    );
    let fan = generator::generate_level(&swap_params(LeafShapeKind::Fan), 0, 1.0);
    let fan_tris = *leaf_triangle_ids(&fan).get(&cluster).expect("fan cluster");
    assert_ne!(
        fan_tris, needle_tris,
        "needle and fan leaves have the same triangle count"
    );
    assert_eq!(fan.bark.positions, base.bark.positions);
    assert_eq!(
        leaf_positions(&fan, other_id),
        leaf_positions(&base, other_id)
    );

    // Clearing the shape returns the species leaf: the override goes away.
    let mut reset = base_params.clone();
    reset.overrides = overrides(vec![BranchOverride {
        target: OverrideTarget::LeafCluster,
        branch: cluster,
        ..BranchOverride::default()
    }]);
    let reset_mesh = generator::generate_level(&reset, 0, 1.0);
    assert_eq!(reset_mesh.bark.positions, base.bark.positions);
    assert_eq!(reset_mesh.leaves.positions, base.leaves.positions);
}

fn build_scene(params: &TreeParams, materials: &Materials) -> SceneFile {
    let mut scene = SceneFile::new(params.clone(), materials.clone(), Wind::default(), 3, 1.0);
    let mut props = GroundProps::default();
    props.on = false;
    scene.ground_props = props;
    scene
}

fn glb_json_and_bin(bytes: &[u8]) -> (Value, Vec<u8>) {
    assert!(bytes.len() > 20, "glb is too short");
    assert_eq!(&bytes[..4], b"glTF");
    let mut offset = 12;
    let mut json = None;
    let mut bin = Vec::new();
    while offset + 8 <= bytes.len() {
        let length = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        let kind = u32::from_le_bytes(bytes[offset + 4..offset + 8].try_into().unwrap());
        let body = &bytes[offset + 8..offset + 8 + length];
        if kind == 0x4E4F534A {
            json = Some(serde_json::from_slice::<Value>(body).expect("glb json"));
        } else if kind == 0x004E4942 {
            bin = body.to_vec();
        }
        offset += 8 + length;
    }
    (json.expect("glb has a json chunk"), bin)
}

/// Bounds and triangle count of the POSITION data in a GLB.
fn glb_bounds_and_triangles(doc: &Value, bin: &[u8]) -> ([f32; 3], [f32; 3], usize) {
    let accessors = doc["accessors"].as_array().expect("accessors");
    let views = doc["bufferViews"].as_array().expect("bufferViews");
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    let mut triangles = 0usize;
    for mesh in doc["meshes"].as_array().expect("meshes") {
        for primitive in mesh["primitives"].as_array().expect("primitives") {
            if let Some(index) = primitive.get("indices").and_then(|value| value.as_u64()) {
                triangles += accessors[index as usize]["count"].as_u64().unwrap() as usize / 3;
            }
            let position_index = primitive["attributes"]["POSITION"]
                .as_u64()
                .expect("POSITION accessor") as usize;
            let accessor = &accessors[position_index];
            let view = &views[accessor["bufferView"].as_u64().expect("bufferView") as usize];
            let start = view["byteOffset"].as_u64().unwrap_or(0) as usize
                + accessor["byteOffset"].as_u64().unwrap_or(0) as usize;
            let count = accessor["count"].as_u64().expect("count") as usize;
            let stride = view["byteStride"].as_u64().map_or(12, |s| s as usize);
            assert_eq!(
                accessor["componentType"].as_u64(),
                Some(5126),
                "positions should be float"
            );
            for index in 0..count {
                let base = start + index * stride;
                let point = [
                    f32::from_le_bytes(bin[base..base + 4].try_into().unwrap()),
                    f32::from_le_bytes(bin[base + 4..base + 8].try_into().unwrap()),
                    f32::from_le_bytes(bin[base + 8..base + 12].try_into().unwrap()),
                ];
                for axis in 0..3 {
                    min[axis] = min[axis].min(point[axis]);
                    max[axis] = max[axis].max(point[axis]);
                }
            }
        }
    }
    (min, max, triangles)
}

fn obj_bounds_and_triangles(text: &str) -> ([f32; 3], [f32; 3], usize) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    let mut triangles = 0usize;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("v ") {
            let numbers: Vec<f32> = rest
                .split_whitespace()
                .take(3)
                .map(|value| value.parse::<f32>().expect("OBJ number"))
                .collect();
            assert_eq!(numbers.len(), 3);
            for axis in 0..3 {
                min[axis] = min[axis].min(numbers[axis]);
                max[axis] = max[axis].max(numbers[axis]);
            }
        } else if line.starts_with("f ") {
            triangles += 1;
        }
    }
    (min, max, triangles)
}

/// The hidden and moved branch reach the software render, the billboard bake,
/// glTF/GLB, OBJ and the forest with its `forest.json`.
#[test]
fn overrides_reach_the_software_render_billboard_gltf_obj_and_forest() {
    let (base_params, materials) = oak();
    let base = generator::generate_level(&base_params, 0, 1.0);
    let (hide, hide_mesh) = choose_hidden_branch(&base_params, &base);
    let moving = choose_rightmost_branch(&hide_mesh);
    let mut hide_params = base_params.clone();
    hide_params.overrides = overrides(vec![branch_hide(hide)]);
    let offset = [0.9, 0.35, -0.4];
    let mut edited_params = base_params.clone();
    edited_params.overrides = overrides(vec![branch_hide(hide), branch_move(moving, offset, 1.0)]);
    let edited = generator::generate_level(&edited_params, 0, 1.0);
    assert!(edited.triangle_count() < base.triangle_count());
    assert_eq!(
        edited.triangle_count(),
        hide_mesh.triangle_count(),
        "moving a branch should not change the triangle count"
    );
    assert!(
        (bounds_max_x(&edited) - bounds_max_x(&hide_mesh) - offset[0]).abs() < 1e-3,
        "the edited mesh should grow by the move offset on X"
    );
    let mesh_drop = base.triangle_count() - edited.triangle_count();

    // 1. Software render: base, hidden-only and moved trees draw differently.
    let base_image =
        grove::preview::render_tree_materials(&base, &materials, 320, 240, base.bounds);
    let hide_image =
        grove::preview::render_tree_materials(&hide_mesh, &materials, 320, 240, hide_mesh.bounds);
    let edited_image =
        grove::preview::render_tree_materials(&edited, &materials, 320, 240, edited.bounds);
    let differ = |a: &image::RgbImage, b: &image::RgbImage| {
        a.as_raw()
            .chunks_exact(3)
            .zip(b.as_raw().chunks_exact(3))
            .filter(|(left, right)| left != right)
            .count()
    };
    assert!(
        differ(&base_image, &hide_image) > 60,
        "hiding a branch is invisible in the render"
    );
    assert!(
        differ(&base_image, &edited_image) > 60,
        "the moved branch is invisible in the render"
    );
    assert!(
        differ(&hide_image, &edited_image) > 60,
        "the move is invisible next to the hide"
    );

    // 2. Billboard bake: the atlas is baked from the edited mesh, so both
    // the hidden limb and the moved limb change it.
    let base_billboard = grove::billboard::bake(&base, &materials).expect("base billboard");
    let hide_billboard = grove::billboard::bake(&hide_mesh, &materials).expect("hide billboard");
    let edited_billboard = grove::billboard::bake(&edited, &materials).expect("edited billboard");
    let signature = |billboard: &grove::billboard::Billboard| {
        let alpha = billboard
            .texture
            .as_raw()
            .chunks_exact(4)
            .filter(|pixel| pixel[3] > 8)
            .count();
        (billboard.texture_size(), alpha)
    };
    assert_ne!(
        signature(&base_billboard),
        signature(&edited_billboard),
        "the billboard atlas ignored the overrides"
    );
    assert_ne!(
        signature(&hide_billboard),
        signature(&edited_billboard),
        "the billboard atlas ignored the moved branch"
    );
    let base_alpha = signature(&base_billboard).1 as f32
        / (base_billboard.texture_size().0 * base_billboard.texture_size().1) as f32;
    let hide_alpha = signature(&hide_billboard).1 as f32
        / (hide_billboard.texture_size().0 * hide_billboard.texture_size().1) as f32;
    assert!(
        hide_alpha < base_alpha,
        "the hidden branch still fills the billboard atlas: {base_alpha} -> {hide_alpha}"
    );

    // 3. glTF / GLB through the scene writer.
    let dir = tempfile::tempdir().expect("temp dir");
    let export_glb = |name: &str, params: &TreeParams| -> (Vec<u8>, Value, Vec<u8>) {
        let path = dir.path().join(format!("{name}.glb"));
        agent::export_scene(&build_scene(params, &materials), "glb", &path).expect("glb export");
        let bytes = std::fs::read(&path).expect("read glb");
        let (doc, bin) = glb_json_and_bin(&bytes);
        (bytes, doc, bin)
    };
    let (base_bytes, base_doc, base_bin) = export_glb("base", &base_params);
    let (hide_bytes, hide_doc, hide_bin) = export_glb("hide", &hide_params);
    let (edited_bytes, edited_doc, edited_bin) = export_glb("edited", &edited_params);
    assert_ne!(
        base_bytes, edited_bytes,
        "the GLB ignored the hidden branch"
    );
    assert_ne!(hide_bytes, edited_bytes, "the GLB ignored the moved branch");
    let (_, _, base_tris) = glb_bounds_and_triangles(&base_doc, &base_bin);
    let (_, hide_max, hide_tris) = glb_bounds_and_triangles(&hide_doc, &hide_bin);
    let (_, edited_max, edited_tris) = glb_bounds_and_triangles(&edited_doc, &edited_bin);
    assert_eq!(
        base_tris - edited_tris,
        mesh_drop,
        "the GLB triangle count does not match the hidden branch drop"
    );
    assert_eq!(
        hide_tris, edited_tris,
        "the GLB triangle count changed on a move"
    );
    assert!(
        (edited_max[0] - hide_max[0] - offset[0]).abs() < 0.02,
        "the moved branch is not in the GLB bounds: {} -> {}",
        hide_max[0],
        edited_max[0]
    );

    // 4. OBJ through the same scene writer.
    let export_obj = |name: &str, params: &TreeParams| -> String {
        let path = dir.path().join(format!("{name}.obj"));
        agent::export_scene(&build_scene(params, &materials), "obj", &path).expect("obj export");
        std::fs::read_to_string(&path).expect("read obj")
    };
    let base_obj = export_obj("base", &base_params);
    let hide_obj = export_obj("hide", &hide_params);
    let edited_obj = export_obj("edited", &edited_params);
    assert_ne!(base_obj, edited_obj, "the OBJ ignored the hidden branch");
    assert_ne!(hide_obj, edited_obj, "the OBJ ignored the moved branch");
    let (_, _, base_obj_tris) = obj_bounds_and_triangles(&base_obj);
    let (_, hide_obj_max, hide_obj_tris) = obj_bounds_and_triangles(&hide_obj);
    let (_, edited_obj_max, edited_obj_tris) = obj_bounds_and_triangles(&edited_obj);
    assert_eq!(
        base_obj_tris - edited_obj_tris,
        mesh_drop,
        "the OBJ face count does not match the hidden branch drop"
    );
    assert_eq!(
        hide_obj_tris, edited_obj_tris,
        "the OBJ face count changed on a move"
    );
    assert!(
        (edited_obj_max[0] - hide_obj_max[0] - offset[0]).abs() < 0.02,
        "the moved branch is not in the OBJ bounds: {} -> {}",
        hide_obj_max[0],
        edited_obj_max[0]
    );

    // 5. Forest: the built tree mesh and forest.json carry the overrides.
    let forest = ForestParams {
        count: 3,
        width: 12.0,
        depth: 12.0,
        spacing: 0.0,
        cluster_strength: 0.0,
        seed: 11,
        ..ForestParams::default()
    };
    let camera =
        |params: &TreeParams| ForestCamera::new(glam::Vec3::new(0.0, 9.0, 35.0), 50.0, params, 4);
    let base_camera = camera(&base_params);
    let hide_camera = camera(&hide_params);
    let edited_camera = camera(&edited_params);
    let base_forest = ForestScene::build(&base_params, &forest, 1.0, &base_camera, None);
    let hide_forest = ForestScene::build(&hide_params, &forest, 1.0, &hide_camera, None);
    let edited_forest = ForestScene::build(&edited_params, &forest, 1.0, &edited_camera, None);
    assert_eq!(edited_forest.trees.len(), 3);
    for index in 0..edited_forest.trees.len() {
        let base_tree = &base_forest.trees[index];
        let hide_tree = &hide_forest.trees[index];
        let edited_tree = &edited_forest.trees[index];
        assert!(
            edited_tree.mesh.triangle_count() < base_tree.mesh.triangle_count(),
            "forest tree {index} still shows the hidden limb"
        );
        assert!(
            hide_tree.mesh.triangle_count() < base_tree.mesh.triangle_count(),
            "forest tree {index} still shows the hidden limb without the move"
        );
        let before = tube_positions(&hide_tree.mesh, &hide_tree.mesh.bark_tube, moving);
        let after = tube_positions(&edited_tree.mesh, &edited_tree.mesh.bark_tube, moving);
        assert!(
            !before.is_empty(),
            "forest tree {index} lost the moved branch"
        );
        assert_eq!(before.len(), after.len());
        let offset_vec = glam::Vec3::from_array(offset);
        for (a, b) in before.iter().zip(&after) {
            assert!(
                (*b - *a - offset_vec).length() < 0.02,
                "forest tree {index} did not move the branch by the offset"
            );
        }
        assert!(
            !triangle_ids(&edited_tree.mesh, &edited_tree.mesh.bark_tube).contains_key(&hide),
            "forest tree {index} still shows the hidden limb"
        );
        assert_eq!(edited_tree.overrides, edited_params.overrides);
    }
    let json = forest_json_text_with(&forest, &edited_forest.trees).expect("forest json");
    let value: Value = serde_json::from_str(&json).expect("forest json value");
    let trees = value["trees"].as_array().expect("trees");
    assert_eq!(trees.len(), 3);
    for tree in trees {
        let entries = tree["overrides"]
            .as_array()
            .expect("tree overrides in forest.json");
        assert_eq!(entries.len(), 2, "{json}");
        assert_eq!(entries[0]["target"], "branch");
        assert_eq!(entries[0]["hidden"], true);
        assert_eq!(entries[1]["offset"][0].as_f64().unwrap() as f32, offset[0]);
        assert_eq!(entries[1]["offset"][1].as_f64().unwrap() as f32, offset[1]);
    }
    let base_json = forest_json_text_with(&forest, &base_forest.trees).expect("base forest json");
    assert!(
        !base_json.contains("\"overrides\""),
        "a plant without overrides should not write empty overrides"
    );
    // The forest GLB also changes and matches the hidden and moved trees.
    let base_forest_glb = dir.path().join("base_forest.glb");
    let edited_forest_glb = dir.path().join("edited_forest.glb");
    export_forest_glb(&base_forest_glb, &base_forest.trees, &materials).expect("base forest glb");
    export_forest_glb(&edited_forest_glb, &edited_forest.trees, &materials)
        .expect("edited forest glb");
    assert_ne!(
        std::fs::read(&base_forest_glb).expect("base forest glb"),
        std::fs::read(&edited_forest_glb).expect("edited forest glb"),
        "the forest GLB ignored the overrides"
    );
}

/// A reloaded plant with the same overrides as the edited oak hides the same
/// limb, swaps the same leaf cluster to a sawtooth leaf, and drops the same
/// triangles relative to the same plant with its overrides cleared.
fn assert_mesh_carries_edits(
    mesh: &TreeMesh,
    params: &TreeParams,
    hide: u32,
    base_counts: &BTreeMap<u32, usize>,
    cluster: u32,
    edited: &TreeMesh,
) {
    let reloaded_counts = triangle_ids(mesh, &mesh.bark_tube);
    assert!(
        !reloaded_counts.contains_key(&hide),
        "the hidden branch came back after reload"
    );
    assert!(
        reloaded_counts.len() < base_counts.len(),
        "the hidden limb did not take its subtree"
    );
    let mut clean = params.clone();
    clean.overrides = BranchOverrides::default();
    let clean_mesh = generator::generate_level(&clean, 0, 1.0);
    assert!(
        clean_mesh.bark.triangle_count() > mesh.bark.triangle_count(),
        "the hidden limb is still in the reloaded mesh"
    );
    assert!(
        mesh.triangle_count() < clean_mesh.triangle_count(),
        "the reloaded edits did not remove any triangles"
    );
    assert_eq!(
        leaf_triangle_ids(mesh).get(&cluster),
        leaf_triangle_ids(edited).get(&cluster),
        "the swapped leaf mesh did not survive the reload"
    );
    assert!(
        leaf_positions(mesh, cluster) != leaf_positions(&clean_mesh, cluster),
        "the clean reloaded plant should hold the species leaf again"
    );
    assert_ne!(
        mesh.bark.positions, clean_mesh.bark.positions,
        "the reloaded overrides do not change the bark"
    );
}

/// Overrides round-trip in scene, species and preset files and build the same
/// mesh after reload. Inactive entries are dropped and bad values clamp.
#[test]
fn overrides_survive_scene_species_and_preset_files() {
    let (base_params, materials) = oak();
    let base = generator::generate_level(&base_params, 0, 1.0);
    let counts = triangle_ids(&base, &base.bark_tube);
    let (hide, _) = choose_hidden_branch(&base_params, &base);
    let clusters = leaf_triangle_ids(&base);
    let (cluster, _) = clusters
        .iter()
        .max_by_key(|(_, tris)| **tris)
        .map(|(id, tris)| (*id, *tris))
        .expect("pickable leaf cluster");
    let moved = *counts
        .keys()
        .find(|id| **id != hide)
        .expect("second branch");
    let mut edited_params = base_params.clone();
    edited_params.overrides = overrides(vec![
        branch_hide(hide),
        BranchOverride {
            target: OverrideTarget::Branch,
            branch: moved,
            offset: [0.35, -0.2, 0.1],
            scale: 1.15,
            ..BranchOverride::default()
        },
        leaf_edit(
            cluster,
            false,
            [0.1, 0.2, 0.0],
            1.1,
            Some(LeafShapeKind::Sawtooth),
        ),
    ]);
    let edited = generator::generate_level(&edited_params, 0, 1.0);

    // Scene file.
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("scene.json");
    let scene = build_scene(&edited_params, &materials);
    assert!(
        scene
            .to_json()
            .expect("scene json")
            .contains("\"overrides\"")
    );
    save_scene(&path, &scene).expect("save scene");
    let loaded = load_scene(&path).expect("load scene");
    assert_eq!(
        loaded.params.overrides, edited_params.overrides,
        "scene overrides changed"
    );
    let loaded_mesh = generator::generate_level(&loaded.individual_params(), 0, 1.0);
    assert_eq!(
        loaded_mesh.bark.positions, edited.bark.positions,
        "scene reload changed bark"
    );
    assert_eq!(
        loaded_mesh.leaves.positions, edited.leaves.positions,
        "scene reload changed leaves"
    );

    // Species file.
    let species_file = SpeciesFile::from_plant("Edited Oak", &edited_params, &materials);
    let species_path = dir.path().join("edited_oak.species.json");
    save_species_file(&species_path, &species_file).expect("save species");
    assert!(
        std::fs::read_to_string(&species_path)
            .expect("species text")
            .contains("\"overrides\""),
        "the species file drops overrides"
    );
    let loaded_species = load_species_file(&species_path).expect("load species");
    assert_eq!(
        loaded_species.generator.overrides, edited_params.overrides,
        "species overrides changed"
    );
    let species_params = loaded_species.params();
    let species_mesh = generator::generate_level(&species_params, 0, 1.0);
    assert_mesh_carries_edits(
        &species_mesh,
        &species_params,
        hide,
        &counts,
        cluster,
        &edited,
    );
    // Saving and loading the species again builds the very same tree.
    let species_path_2 = dir.path().join("edited_oak_again.species.json");
    save_species_file(&species_path_2, &loaded_species).expect("save species again");
    let loaded_again = load_species_file(&species_path_2).expect("load species again");
    let again_mesh = generator::generate_level(&loaded_again.params(), 0, 1.0);
    assert_eq!(
        again_mesh.bark.positions, species_mesh.bark.positions,
        "a second species round trip changed the bark"
    );
    assert_eq!(
        again_mesh.leaves.positions, species_mesh.leaves.positions,
        "a second species round trip changed the leaves"
    );

    // Preset file (plant preset embedding the species).
    let preset = SetupPreset::from_species("Edited Oak", loaded_species);
    let preset_path = dir.path().join("edited_oak.preset.json");
    write_setup_file(&preset_path, &preset).expect("save preset");
    assert!(
        std::fs::read_to_string(&preset_path)
            .expect("preset text")
            .contains("\"overrides\"")
    );
    let loaded_preset = load_setup_file(&preset_path).expect("load preset");
    assert_eq!(loaded_preset.name, "Edited Oak");
    let preset_scene = loaded_preset.to_scene().expect("preset scene");
    assert_eq!(
        preset_scene.params.overrides, edited_params.overrides,
        "preset overrides changed"
    );
    // A plant preset carries the saved plant itself in `params`; applying the
    // fresh variation through `individual_params` would draw a second
    // individual, so compare the embedded plant directly.
    let preset_params = preset_scene.params.clone();
    let preset_mesh = generator::generate_level(&preset_params, 0, 1.0);
    assert_mesh_carries_edits(
        &preset_mesh,
        &preset_params,
        hide,
        &counts,
        cluster,
        &edited,
    );

    // Sanitising, pruning and default JSON.
    let mut dirty = BranchOverride {
        target: OverrideTarget::Branch,
        branch: 4,
        hidden: false,
        offset: [99.0, f32::NAN, -99.0],
        scale: 9.0,
        leaf_shape: Some(LeafShapeKind::Maple),
    };
    dirty = dirty.sanitized();
    assert_eq!(dirty.offset, [6.0, 0.0, -6.0]);
    assert_eq!(dirty.scale, 3.0);
    assert_eq!(
        dirty.leaf_shape, None,
        "branch overrides cannot swap a leaf mesh"
    );
    let mut low = branch_move(4, [0.0; 3], 0.01);
    low = low.sanitized();
    assert_eq!(low.scale, 0.25);
    let mut set = BranchOverrides::default();
    set.set(dirty.clone());
    assert_eq!(set.len(), 1);
    set.set(branch_move(4, [0.0; 3], 1.0));
    assert!(
        set.is_empty(),
        "an inactive override should remove the entry"
    );
    set.set(branch_hide(2));
    assert_eq!(set.len(), 1);
    assert!(set.remove(OverrideTarget::Branch, 2));
    assert!(set.is_empty());
    let plain: Value = serde_json::from_str(
        &serde_json::to_string(&TreeParams::default()).expect("plain params json"),
    )
    .expect("plain json value");
    assert!(
        plain.get("overrides").is_none(),
        "empty overrides should be skipped in JSON"
    );
}

fn project(
    camera: &grove::camera::OrbitCamera,
    world: glam::Vec3,
    viewport: [f32; 2],
) -> Option<[f32; 2]> {
    let clip = camera.view_projection(viewport[0] / viewport[1])
        * glam::Vec4::new(world.x, world.y, world.z, 1.0);
    if clip.w <= 1e-4 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    Some([
        (ndc.x + 1.0) * 0.5 * viewport[0],
        (1.0 - ndc.y) * 0.5 * viewport[1],
    ])
}

/// In the real app, clicking picks a branch or leaf cluster, every edit is
/// one undo step with redo, and loading another species clears the pick.
#[test]
fn branch_editor_picks_edits_and_undoes_one_step_per_action() {
    let render_state = match gpu::headless_render_state() {
        Ok(state) => state,
        Err(error) if gpu::is_no_adapter(&error) => return,
        Err(error) => panic!("headless GPU: {error}"),
    };
    let mut state = AppState::new(
        render_state,
        UiOptions {
            preset: Some("oak".to_owned()),
            lod_count: 2,
            theme: ThemeMode::Dark,
            leaf_texture: None,
            file_path: "branch-test.json".to_owned(),
            wind_strength: 0.0,
        },
    )
    .expect("app state");
    let viewport = [1200.0, 800.0];
    let base_tris = state.tree().triangle_count();
    let base_bark = state.tree().bark.positions.clone();
    let base_leaves = state.tree().leaves.positions.len();
    assert!(base_tris > 100);

    // Pick a branch through the viewport projection: test the centroid of
    // each branch, starting from the top of the tree, and use a pixel where
    // the ray really lands on bark.
    let find_branch_pick = |state: &AppState| -> Option<(BranchPick, [f32; 2])> {
        let mesh = state.tree();
        let mut sums: BTreeMap<u32, (glam::Vec3, usize)> = BTreeMap::new();
        for (index, id) in mesh.bark_tube.iter().enumerate() {
            if *id == u32::MAX {
                continue;
            }
            if let Some(position) = mesh.bark.positions.get(index) {
                let entry = sums.entry(*id).or_insert((glam::Vec3::ZERO, 0));
                entry.0 += glam::Vec3::from_array(*position);
                entry.1 += 1;
            }
        }
        let mut candidates: Vec<(u32, glam::Vec3)> = sums
            .into_iter()
            .map(|(id, (sum, count))| (id, sum / count as f32))
            .collect();
        candidates.sort_by(|a, b| b.1.y.total_cmp(&a.1.y));
        for (_, point) in candidates {
            if let Some(pixel) = project(state.camera(), point, viewport)
                && let Some(pick) = state.branch_hit_at_screen(pixel, viewport)
                && pick.target == OverrideTarget::Branch
            {
                return Some((pick, pixel));
            }
        }
        None
    };
    let (_, pixel) = find_branch_pick(&state).expect("a branch is visible");
    let pick = state
        .pick_branch_at_screen(pixel, viewport)
        .expect("clicking the branch picks it");
    assert_eq!(pick.target, OverrideTarget::Branch);
    assert!(state.branch_pick_screen(viewport).is_some());
    let picked = pick.branch;
    let picked_center = centroid(&tube_positions(
        state.tree(),
        &state.tree().bark_tube,
        picked,
    ));
    let picked_vertices = tube_positions(state.tree(), &state.tree().bark_tube, picked).len();

    state.set_tool(Tool::Branch);
    assert_eq!(state.tool(), Tool::Branch);

    // 1. Hide: one undo step, with redo.
    assert!(state.hide_selected_branch(true));
    let hidden_tris = state.tree().triangle_count();
    assert!(
        hidden_tris < base_tris,
        "hiding the branch did not remove triangles"
    );
    assert_eq!(state.params().overrides.len(), 1);
    assert!(
        state.branch_pick_screen(viewport).is_none(),
        "the hidden branch still marks the viewport"
    );
    state.undo();
    assert_eq!(state.tree().triangle_count(), base_tris, "undo hide failed");
    assert!(state.params().overrides.is_empty());
    state.redo();
    assert_eq!(
        state.tree().triangle_count(),
        hidden_tris,
        "redo hide failed"
    );
    assert!(
        state
            .params()
            .overrides
            .branch(picked)
            .is_some_and(|entry| entry.hidden)
    );
    state.undo();
    assert_eq!(state.tree().triangle_count(), base_tris);
    assert!(state.branch_pick_screen(viewport).is_some());

    // 2. Move: one undo step. The preset's forces bend the moved wood a
    // little after the override, so allow a small difference in the offset.
    let offset = glam::Vec3::new(0.6, 0.3, -0.2);
    assert!(state.move_selected_branch([0.6, 0.3, -0.2]));
    let moved_center = centroid(&tube_positions(
        state.tree(),
        &state.tree().bark_tube,
        picked,
    ));
    assert!(
        (moved_center - picked_center - offset).length() < 0.06,
        "the picked branch did not move by the slider offset: {:?}",
        moved_center - picked_center
    );
    assert_eq!(state.params().overrides.len(), 1);
    state.undo();
    let undone_center = centroid(&tube_positions(
        state.tree(),
        &state.tree().bark_tube,
        picked,
    ));
    assert!(
        (undone_center - picked_center).length() < 1e-3,
        "undo move failed"
    );
    state.redo();
    let redone_center = centroid(&tube_positions(
        state.tree(),
        &state.tree().bark_tube,
        picked,
    ));
    assert!(
        (redone_center - moved_center).length() < 1e-4,
        "redo move failed"
    );

    // 3. Scale: one undo step.
    let before_scale = tube_positions(state.tree(), &state.tree().bark_tube, picked);
    let before_scale_center = centroid(&before_scale);
    let before_scale_diameter = diameter(&before_scale);
    let moved_tris = state.tree().triangle_count();
    assert!(state.scale_selected_branch(1.4));
    let scaled = tube_positions(state.tree(), &state.tree().bark_tube, picked);
    assert_eq!(scaled.len(), picked_vertices);
    assert_eq!(
        state.tree().triangle_count(),
        moved_tris,
        "scaling should keep the triangle count"
    );
    let scaled_ratio = diameter(&scaled) / before_scale_diameter;
    assert!(
        scaled_ratio > 1.25,
        "the branch did not grow when scaled: ratio {scaled_ratio}"
    );
    state.undo();
    let undone = tube_positions(state.tree(), &state.tree().bark_tube, picked);
    assert!(
        (diameter(&undone) - before_scale_diameter).abs() < 1e-3,
        "undo scale failed"
    );
    assert!(
        (centroid(&undone) - before_scale_center).length() < 1e-3,
        "undo scale changed the branch position"
    );
    state.redo();
    assert!(
        state
            .params()
            .overrides
            .branch(picked)
            .is_some_and(|entry| (entry.scale - 1.4).abs() < 1e-4)
    );
    assert_eq!(
        state
            .params()
            .overrides
            .branch(picked)
            .map(|entry| entry.offset),
        Some([0.6, 0.3, -0.2]),
        "move and scale should live in one branch override"
    );

    // Pick a leaf cluster by testing projected leaf cluster centres until
    // the ray lands on leaves.
    let pick_leaf = |state: &mut AppState| -> Option<BranchPick> {
        let mesh = state.tree();
        let mut clusters: BTreeMap<u32, (glam::Vec3, usize)> = BTreeMap::new();
        for (index, id) in mesh.leaf_tube.iter().enumerate() {
            if *id == u32::MAX {
                continue;
            }
            if let Some(position) = mesh.leaves.positions.get(index) {
                let entry = clusters.entry(*id).or_insert((glam::Vec3::ZERO, 0));
                entry.0 += glam::Vec3::from_array(*position);
                entry.1 += 1;
            }
        }
        let mut candidates: Vec<(u32, glam::Vec3)> = clusters
            .into_iter()
            .map(|(id, (sum, count))| (id, sum / count as f32))
            .collect();
        candidates.sort_by(|a, b| b.1.y.total_cmp(&a.1.y));
        for (_, point) in candidates {
            if let Some(pixel) = project(state.camera(), point, viewport)
                && state
                    .branch_hit_at_screen(pixel, viewport)
                    .is_some_and(|hit| hit.target == OverrideTarget::LeafCluster)
                && let Some(pick) = state.pick_branch_at_screen(pixel, viewport)
            {
                return Some(pick);
            }
        }
        None
    };
    let leaf_pick = pick_leaf(&mut state).expect("a leaf cluster is visible");
    assert_eq!(leaf_pick.target, OverrideTarget::LeafCluster);
    let leaves_before = state.tree().leaves.triangle_count();
    let leaf_bark = state.tree().bark.positions.clone();
    let leaf_bark_indices = state.tree().bark.indices.clone();
    let leaf_count = state.params().overrides.len();

    // 4. Leaf mesh swap: one undo step. The preset's twist force reads the
    // whole-tree height, so a leaf change can nudge the bark a little; the
    // bark topology stays exactly the same.
    assert!(state.swap_selected_leaf_shape(Some(LeafShapeKind::Needle)));
    let leaves_swapped = state.tree().leaves.triangle_count();
    assert!(
        leaves_swapped < leaves_before,
        "needle swap did not change the leaf mesh"
    );
    assert_eq!(
        state.tree().bark.indices,
        leaf_bark_indices,
        "a leaf swap changed the bark topology"
    );
    assert_eq!(state.tree().bark.positions.len(), leaf_bark.len());
    let mut bark_shift = 0.0f32;
    for (a, b) in state.tree().bark.positions.iter().zip(&leaf_bark) {
        bark_shift = bark_shift.max((a[0] - b[0]).abs());
        bark_shift = bark_shift.max((a[1] - b[1]).abs());
        bark_shift = bark_shift.max((a[2] - b[2]).abs());
    }
    assert!(
        bark_shift < 0.08,
        "a leaf swap moved the bark by {bark_shift} m"
    );
    assert_eq!(state.params().overrides.len(), leaf_count + 1);
    state.undo();
    assert_eq!(
        state.tree().leaves.triangle_count(),
        leaves_before,
        "undo leaf swap failed"
    );
    state.redo();
    assert_eq!(
        state.tree().leaves.triangle_count(),
        leaves_swapped,
        "redo leaf swap failed"
    );

    // 5. Hiding the leaf cluster: one undo step.
    assert!(state.hide_selected_branch(true));
    assert!(state.tree().leaves.triangle_count() < leaves_swapped);
    state.undo();
    assert_eq!(state.tree().leaves.triangle_count(), leaves_swapped);

    // 6. Moving the leaf cluster: one undo step.
    assert!(state.move_selected_branch([0.3, 0.0, 0.0]));
    assert_eq!(
        state
            .params()
            .overrides
            .leaf_cluster(leaf_pick.branch)
            .map(|entry| entry.offset),
        Some([0.3, 0.0, 0.0])
    );
    state.undo();
    assert_eq!(
        state
            .params()
            .overrides
            .leaf_cluster(leaf_pick.branch)
            .map(|entry| entry.offset),
        Some([0.0; 3])
    );
    state.redo();
    assert_eq!(
        state
            .params()
            .overrides
            .leaf_cluster(leaf_pick.branch)
            .map(|entry| entry.offset),
        Some([0.3, 0.0, 0.0])
    );

    // Undo every applied action (move, scale, leaf swap, leaf move) back to
    // the untouched tree, then redo all of them.
    let mut undone = 0;
    while state.can_undo() && !state.params().overrides.is_empty() {
        state.undo();
        undone += 1;
        assert!(undone < 20, "undo did not reach the untouched tree");
    }
    assert_eq!(undone, 4, "expected one undo step per action");
    assert!(
        state.params().overrides.is_empty(),
        "overrides remain after undo"
    );
    assert_eq!(
        state.tree().triangle_count(),
        base_tris,
        "undo did not restore the tree"
    );
    assert_eq!(
        state.tree().bark.positions,
        base_bark,
        "undo did not restore the bark"
    );
    assert_eq!(state.tree().leaves.positions.len(), base_leaves);
    for _ in 0..undone {
        state.redo();
    }
    assert_eq!(
        state.params().overrides.len(),
        leaf_count + 1,
        "redo did not restore every override"
    );
    assert_eq!(state.tree().bark.positions.len(), leaf_bark.len());
    assert_eq!(
        state.tree().leaves.triangle_count(),
        leaves_swapped,
        "redo did not restore the leaf edit state"
    );

    // 7. Reset override and clear all are each one undo step.
    assert!(state.reset_selected_override());
    assert_eq!(
        state.params().overrides.len(),
        leaf_count,
        "reset should drop only the picked entry"
    );
    assert_eq!(
        state.tree().leaves.triangle_count(),
        leaves_before,
        "resetting the leaf cluster should restore the species leaf"
    );
    state.undo();
    assert_eq!(state.params().overrides.len(), leaf_count + 1);
    assert_eq!(state.tree().leaves.triangle_count(), leaves_swapped);
    assert!(state.clear_branch_overrides());
    assert!(state.params().overrides.is_empty());
    assert_eq!(state.tree().triangle_count(), base_tris);
    state.undo();
    assert_eq!(state.params().overrides.len(), leaf_count + 1);
    assert_eq!(state.tree().leaves.triangle_count(), leaves_swapped);
    assert!(
        state.branch_pick_screen(viewport).is_some(),
        "undo should not drop the pick"
    );

    // Loading another species clears the pick and the tool's edit target.
    assert!(state.apply_library_species("birch"));
    assert!(
        state.branch_pick_screen(viewport).is_none(),
        "the pick survived a species change"
    );
    assert!(
        !state.hide_selected_branch(true),
        "a cleared pick should not edit anything"
    );
    assert!(state.params().overrides.is_empty());
    state.set_tool(Tool::Select);
    assert_eq!(state.tool(), Tool::Select);
}
