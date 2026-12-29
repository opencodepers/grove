//! Hand-placed branch and leaf-cluster overrides.
//!
//! A generated tree or plant numbers its bark tubes parent first. A branch
//! override names one tube that has a parent (so the trunk or main stems stay
//! put); it hides the tube with its sub-branches, moves and scales that whole
//! subtree about its base, or swaps the leaf mesh of the cluster growing on
//! that tube. Overrides live in `TreeParams` and travel in every species,
//! scene, preset and forest file.
//!
//! Geometry rules, applied when the structure is built from the parameters:
//! - a branch override hides, moves and scales the tube and every tube that
//!   grows from it, and the leaves on them;
//! - a leaf-cluster override changes only the leaves whose parent tube it
//!   names; its move and scale act about the centre of that cluster;
//! - a leaf mesh swap turns the cluster's cards into real leaf meshes of the
//!   chosen shape, or keeps real leaf meshes and changes their shape.

use crate::model::LeafShapeKind;
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Which part of the plant an override names: a whole branch subtree, or the
/// leaf cluster that grows on a branch tube.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverrideTarget {
    /// A branch tube with all of its sub-branches.
    #[default]
    Branch,
    /// The leaves attached to one branch tube.
    LeafCluster,
}

impl OverrideTarget {
    pub const ALL: [OverrideTarget; 2] = [OverrideTarget::Branch, OverrideTarget::LeafCluster];

    pub fn label(self) -> &'static str {
        match self {
            OverrideTarget::Branch => "Branch",
            OverrideTarget::LeafCluster => "Leaf cluster",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            OverrideTarget::Branch => "branch",
            OverrideTarget::LeafCluster => "leaf_cluster",
        }
    }
}

/// What the branch editor picked in the viewport: a branch subtree or the
/// leaf cluster that grows on a branch tube. `branch` is the tube index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BranchPick {
    pub target: OverrideTarget,
    pub branch: u32,
}

impl BranchPick {
    pub fn new(target: OverrideTarget, branch: u32) -> Self {
        Self { target, branch }
    }

    /// A short line for the Branch editor panel.
    pub fn label(&self) -> String {
        match self.target {
            OverrideTarget::Branch => format!("Branch {}", self.branch),
            OverrideTarget::LeafCluster => format!("Leaf cluster on branch {}", self.branch),
        }
    }
}

/// One hand-placed override on a generated branch or leaf cluster.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BranchOverride {
    /// Branch subtree or leaf cluster.
    pub target: OverrideTarget,
    /// Index of the tube in the generated structure. Tubes are numbered
    /// parent first; the trunk and main stems have no parent and are never
    /// overridden.
    pub branch: u32,
    /// Hide the branch subtree or the leaf cluster.
    pub hidden: bool,
    /// Move in tree-local metres. A branch moves with its sub-branches; a
    /// leaf cluster moves as one group.
    pub offset: [f32; 3],
    /// Scale about the branch base or the cluster centre. 1 keeps the size.
    pub scale: f32,
    /// Leaf shape for a leaf cluster. `None` keeps the species leaf; `Some`
    /// swaps the cluster to that real leaf mesh.
    pub leaf_shape: Option<LeafShapeKind>,
}

impl Default for BranchOverride {
    fn default() -> Self {
        Self {
            target: OverrideTarget::Branch,
            branch: 0,
            hidden: false,
            offset: [0.0; 3],
            scale: 1.0,
            leaf_shape: None,
        }
    }
}

impl BranchOverride {
    pub fn new(target: OverrideTarget, branch: u32) -> Self {
        Self {
            target,
            branch,
            ..Self::default()
        }
    }

    /// Clamp the numbers from a loaded file into their real ranges.
    pub fn sanitized(mut self) -> Self {
        for value in &mut self.offset {
            *value = if value.is_finite() {
                value.clamp(-6.0, 6.0)
            } else {
                0.0
            };
        }
        self.scale = if self.scale.is_finite() {
            self.scale.clamp(0.25, 3.0)
        } else {
            1.0
        };
        if self.target == OverrideTarget::Branch {
            // Only leaf clusters can swap a leaf mesh.
            self.leaf_shape = None;
        }
        self
    }

    /// True when this override changes the generated plant.
    pub fn is_active(&self) -> bool {
        self.hidden
            || self.offset.iter().any(|value| value.abs() > 1e-4)
            || (self.scale - 1.0).abs() > 1e-4
            || (self.target == OverrideTarget::LeafCluster && self.leaf_shape.is_some())
    }

    pub fn offset_vec(&self) -> Vec3 {
        Vec3::from_array(self.offset)
    }

    pub fn summary(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.hidden {
            parts.push("hidden".to_owned());
        }
        if self.offset.iter().any(|value| value.abs() > 1e-4) {
            parts.push(format!(
                "move {:.2}, {:.2}, {:.2} m",
                self.offset[0], self.offset[1], self.offset[2]
            ));
        }
        if (self.scale - 1.0).abs() > 1e-4 {
            parts.push(format!("scale {:.2}×", self.scale));
        }
        if let Some(shape) = self.leaf_shape {
            parts.push(format!("leaf {}", shape.label().to_lowercase()));
        }
        if parts.is_empty() {
            "unchanged".to_owned()
        } else {
            parts.join(" · ")
        }
    }
}

/// The overrides of one plant, in the order they were added.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BranchOverrides {
    pub entries: Vec<BranchOverride>,
}

impl BranchOverrides {
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Look up one override by target and tube.
    pub fn get(&self, target: OverrideTarget, branch: u32) -> Option<&BranchOverride> {
        self.entries
            .iter()
            .find(|entry| entry.target == target && entry.branch == branch)
    }

    /// Look up a branch override.
    pub fn branch(&self, branch: u32) -> Option<&BranchOverride> {
        self.get(OverrideTarget::Branch, branch)
    }

    /// Look up a leaf-cluster override.
    pub fn leaf_cluster(&self, branch: u32) -> Option<&BranchOverride> {
        self.get(OverrideTarget::LeafCluster, branch)
    }

    /// Put one override in place. An inactive override removes the entry, so
    /// a reset leaves no empty records in saved files.
    pub fn set(&mut self, entry: BranchOverride) {
        let entry = entry.sanitized();
        let existing = self
            .entries
            .iter()
            .position(|old| old.target == entry.target && old.branch == entry.branch);
        if entry.is_active() {
            match existing {
                Some(index) => self.entries[index] = entry,
                None => self.entries.push(entry),
            }
        } else if let Some(index) = existing {
            self.entries.remove(index);
        }
    }

    /// Remove one override.
    pub fn remove(&mut self, target: OverrideTarget, branch: u32) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|entry| !(entry.target == target && entry.branch == branch));
        self.entries.len() != before
    }

    /// Drop everything that no longer changes the plant.
    pub fn prune_inactive(&mut self) {
        self.entries.retain(BranchOverride::is_active);
    }
}

/// A cumulative transform of a branch subtree: `p' = p * scale + offset`.
/// Every branch override is a scale about the branch base followed by a move,
/// so composed overrides stay in this two-number form.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cumulative {
    pub scale: f32,
    pub offset: Vec3,
}

impl Default for Cumulative {
    fn default() -> Self {
        Self::identity()
    }
}

impl Cumulative {
    pub fn identity() -> Self {
        Self {
            scale: 1.0,
            offset: Vec3::ZERO,
        }
    }

    pub fn is_identity(&self) -> bool {
        (self.scale - 1.0).abs() <= 1e-5 && self.offset.length_squared() <= 1e-8
    }

    /// Put an override on a branch whose base in the generated structure is
    /// `base`, after `self` has moved the parent branch. The override scales
    /// about that base and then adds its move; the parent transform is
    /// applied on top, so moving a parent carries its children's edits.
    pub fn then_branch(self, base: Vec3, scale: f32, offset: Vec3) -> Self {
        let local_offset = base * (1.0 - scale) + offset;
        Self {
            scale: self.scale * scale,
            offset: self.offset + local_offset * self.scale,
        }
    }

    pub fn point(&self, point: Vec3) -> Vec3 {
        point * self.scale + self.offset
    }
}

impl BranchOverrides {
    /// The cumulative transform of each tube, and which tubes are hidden.
    /// `parents[index]` is the parent tube of `index`, or `None` for a trunk
    /// or main stem; `bases[index]` is the first spine point of the tube.
    /// Tubes without a parent are never hidden or moved.
    pub fn resolve(
        &self,
        parents: &[Option<usize>],
        bases: &[Vec3],
    ) -> (Vec<Cumulative>, Vec<bool>) {
        let count = parents.len();
        let mut transforms = vec![Cumulative::identity(); count];
        let mut hidden = vec![false; count];
        for index in 0..count {
            let Some(parent) = parents[index] else {
                continue;
            };
            let parent_transform = transforms[parent];
            let parent_hidden = hidden[parent];
            let mut transform = parent_transform;
            let mut is_hidden = parent_hidden;
            if let Some(entry) = self.branch(index as u32) {
                is_hidden |= entry.hidden;
                let base = bases.get(index).copied().unwrap_or(Vec3::ZERO);
                transform = parent_transform.then_branch(base, entry.scale, entry.offset_vec());
            }
            hidden[index] = is_hidden;
            transforms[index] = transform;
        }
        (transforms, hidden)
    }
}

/// Build, edit and check the hand-placed overrides with no files and no
/// window. The desktop tests and the browser smoke export both call this, so
/// the browser proof runs the same code as the desktop proof. Returns a JSON
/// summary with the checks and counts.
pub fn smoke_report() -> String {
    use crate::export::growth_bake::{GrowthAge, GrowthBake};
    use crate::export::wind_bake::WindBake;
    use crate::model::Wind;
    use crate::tree::mesh::TreeMesh;
    use std::collections::BTreeMap;

    let mut failed: Vec<String> = Vec::new();
    let mut hidden_branch: u32 = 0;
    let mut hidden_drop: usize = 0;
    let mut moved_branch: u32 = 0;
    let mut move_delta: f32 = 0.0;
    let mut moved_exact = false;
    let mut hidden_absent = false;
    let mut leaf_swap_delta: i64 = 0;
    let mut json_roundtrip = false;
    let mut render_pixels: usize = 0;
    let mut glb_bytes: usize = 0;
    let mut glb_differs = false;

    let tube_counts = |mesh: &TreeMesh| -> BTreeMap<u32, usize> {
        let mut counts = BTreeMap::new();
        for triangle in mesh.bark.indices.chunks_exact(3) {
            let id = mesh
                .bark_tube
                .get(triangle[0] as usize)
                .copied()
                .unwrap_or(u32::MAX);
            if id != u32::MAX {
                *counts.entry(id).or_insert(0usize) += 1;
            }
        }
        counts
    };
    let tube_points = |mesh: &TreeMesh, id: u32| -> Vec<Vec3> {
        mesh.bark
            .positions
            .iter()
            .enumerate()
            .filter(|(index, _)| mesh.bark_tube.get(*index).copied() == Some(id))
            .map(|(_, position)| Vec3::from_array(*position))
            .collect()
    };

    if let Some(entry) = crate::tree::library::find("oak") {
        let species = entry.species();
        let mut params = species.individual_params(0);
        params.forces = Default::default();
        let base = crate::generator::generate_level(&params, 0, 1.0);
        let base_counts = tube_counts(&base);
        let mut best_hide: Option<(usize, u32, TreeMesh)> = None;
        for id in base_counts.keys().copied().take(16) {
            let mut hidden_params = params.clone();
            hidden_params.overrides = BranchOverrides {
                entries: vec![BranchOverride {
                    target: OverrideTarget::Branch,
                    branch: id,
                    hidden: true,
                    ..BranchOverride::default()
                }],
            };
            let mesh = crate::generator::generate_level(&hidden_params, 0, 1.0);
            let drop = base
                .bark
                .triangle_count()
                .saturating_sub(mesh.bark.triangle_count());
            if best_hide.as_ref().is_none_or(|(most, _, _)| drop > *most) {
                best_hide = Some((drop, id, mesh));
            }
        }
        if let Some((drop, id, hide_only)) = best_hide {
            hidden_drop = drop;
            hidden_branch = id;
            let hide_counts = tube_counts(&hide_only);
            let mut moved = 0u32;
            let mut rightmost = f32::NEG_INFINITY;
            for branch in hide_counts.keys().copied() {
                let max_x = tube_points(&hide_only, branch)
                    .iter()
                    .map(|point| point.x)
                    .fold(f32::NEG_INFINITY, f32::max);
                if max_x > rightmost {
                    rightmost = max_x;
                    moved = branch;
                }
            }
            moved_branch = moved;
            let offset = [0.9f32, 0.35, -0.4];
            let mut edited_params = params.clone();
            edited_params.overrides = BranchOverrides {
                entries: vec![
                    BranchOverride {
                        target: OverrideTarget::Branch,
                        branch: hidden_branch,
                        hidden: true,
                        ..BranchOverride::default()
                    },
                    BranchOverride {
                        target: OverrideTarget::Branch,
                        branch: moved,
                        offset,
                        scale: 1.0,
                        ..BranchOverride::default()
                    },
                ],
            };
            let edited = crate::generator::generate_level(&edited_params, 0, 1.0);
            let edited_counts = tube_counts(&edited);
            hidden_absent = !edited_counts.contains_key(&hidden_branch)
                && edited_counts.len() < base_counts.len();
            let before = tube_points(&hide_only, moved);
            let after = tube_points(&edited, moved);
            let offset_vec = Vec3::from_array(offset);
            moved_exact = !before.is_empty()
                && before.len() == after.len()
                && before
                    .iter()
                    .zip(&after)
                    .all(|(a, b)| (*b - *a - offset_vec).length() < 1e-4);
            move_delta = edited.bounds.max.x - hide_only.bounds.max.x;

            // A leaf cluster swap changes only leaves: pick the largest.
            let mut leaf_counts: BTreeMap<u32, usize> = BTreeMap::new();
            for triangle in base.leaves.indices.chunks_exact(3) {
                let id = base
                    .leaf_tube
                    .get(triangle[0] as usize)
                    .copied()
                    .unwrap_or(u32::MAX);
                if id != u32::MAX {
                    *leaf_counts.entry(id).or_insert(0usize) += 1;
                }
            }
            if let Some((cluster, _)) = leaf_counts.iter().max_by_key(|(_, count)| **count) {
                let mut leaf_params = params.clone();
                leaf_params.overrides = BranchOverrides {
                    entries: vec![BranchOverride {
                        target: OverrideTarget::LeafCluster,
                        branch: *cluster,
                        scale: 1.0,
                        leaf_shape: Some(LeafShapeKind::Needle),
                        ..BranchOverride::default()
                    }],
                };
                let swapped = crate::generator::generate_level(&leaf_params, 0, 1.0);
                leaf_swap_delta =
                    swapped.leaves.triangle_count() as i64 - base.leaves.triangle_count() as i64;
            }

            let json = serde_json::to_string(&edited_params).unwrap_or_default();
            json_roundtrip = serde_json::from_str::<crate::model::TreeParams>(&json)
                .is_ok_and(|loaded| loaded.overrides == edited_params.overrides);

            let base_image = crate::preview::render_tree_materials(
                &base,
                &species.materials,
                64,
                48,
                base.bounds,
            );
            let edited_image = crate::preview::render_tree_materials(
                &edited,
                &species.materials,
                64,
                48,
                edited.bounds,
            );
            render_pixels = base_image
                .as_raw()
                .chunks_exact(3)
                .zip(edited_image.as_raw().chunks_exact(3))
                .filter(|(a, b)| a != b)
                .count();

            let wind = Wind::default();
            let build_glb = |mesh: &TreeMesh| -> Result<Vec<u8>, String> {
                crate::export::gltf::build_gltf_scene_with_animations_and_age(
                    mesh,
                    None,
                    &species.materials,
                    None,
                    "LOD0",
                    &wind,
                    &WindBake::default(),
                    0,
                    &GrowthBake::default(),
                    &GrowthAge::default(),
                )
                .and_then(|(document, bin)| crate::export::gltf::to_glb(&document, &bin))
            };
            match (build_glb(&base), build_glb(&edited)) {
                (Ok(base_glb), Ok(edited_glb)) => {
                    glb_bytes = edited_glb.len();
                    glb_differs = base_glb != edited_glb && edited_glb.starts_with(b"glTF");
                }
                _ => failed.push("GLB export failed".to_owned()),
            }
            if hidden_drop < 400 {
                failed.push(format!("hidden limb too small: {hidden_drop} triangles"));
            }
            if !hidden_absent {
                failed.push("the hidden limb is still in the mesh".to_owned());
            }
            if !moved_exact {
                failed.push("the moved branch did not move by the offset".to_owned());
            }
            if leaf_swap_delta == 0 {
                failed.push("the leaf swap did not change the leaf mesh".to_owned());
            }
            if !json_roundtrip {
                failed.push("overrides did not survive JSON".to_owned());
            }
            if render_pixels == 0 {
                failed.push("the software render ignored the overrides".to_owned());
            }
            if !glb_differs {
                failed.push("the GLB export ignored the overrides".to_owned());
            }
        } else {
            failed.push("no hidden limb candidate".to_owned());
        }
    } else {
        failed.push("oak is not in the library".to_owned());
    }

    let ok = failed.is_empty()
        && hidden_drop > 0
        && hidden_absent
        && moved_exact
        && leaf_swap_delta != 0
        && json_roundtrip
        && render_pixels > 0
        && glb_differs;
    serde_json::json!({
        "ok": ok,
        "hidden_branch": hidden_branch,
        "hidden_drop": hidden_drop,
        "moved_branch": moved_branch,
        "move_delta": move_delta,
        "moved_exact": moved_exact,
        "hidden_absent": hidden_absent,
        "leaf_swap_delta": leaf_swap_delta,
        "json_roundtrip": json_roundtrip,
        "render_pixels": render_pixels,
        "glb_bytes": glb_bytes,
        "glb_differs": glb_differs,
        "failed": failed,
    })
    .to_string()
}
