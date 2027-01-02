//! The procedural tree generator.
//!
//! Trunks are tapered tubes that bend, lean and wobble. Branches grow from each
//! trunk and split into children, level by level. Each child is shorter than its
//! parent by `length_ratio`. Leaf cards sit on the outer branches. Everything
//! comes from one seed, so the same seed gives the same tree on every run.
//!
//! The builder first records the full tree as tubes and leaf cards, then turns
//! that one structure into meshes. Every LOD comes from the same structure, so
//! the levels differ in tessellation and density, not in shape.

use crate::lod::{LOD_COUNT, LodSettings};
use crate::mesh::{Bone, Bounds, LeafShape, MeshData, Skeleton, Sway, TreeMesh, safe_normalize};
use crate::model::{CapStyle, DisplacementBake, LeafPlacement, LeafShapeKind, TreeParams, Wind};
use crate::tree::forms;
use crate::tree::leaf::{LeafBend, LeafSpec, LeafVariation, append_leaf_with, basis};
use crate::tree::overrides::{BranchOverrides, Cumulative};
use crate::tree::studio::DisplacementTarget;
use crate::tree::zones::{Forces, Knots, Prune, ZoneCurve, ZoneKind};
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Safety cap so extreme parameter values cannot hang the app.
const MAX_BRANCHES: u32 = 1600;
/// Safety cap on generated triangles.
const MAX_TRIANGLES: usize = 400_000;

/// One bark tube of the full tree. LODs re-tessellate it with fewer sides.
struct Tube {
    spine: Vec<Vec3>,
    radii: Vec<f32>,
    sides: u32,
    level: u32,
    cap_start: bool,
    cap_end: bool,
    uv_scale: f32,
    sway: Sway,
    /// The tube this one grows from. Growth scales a whole branch subtree.
    parent: Option<usize>,
}

/// One leaf card of the full tree. LODs keep a subset and may scale it.
struct LeafCard {
    center: Vec3,
    normal: Vec3,
    length: f32,
    width_ratio: f32,
    long_hint: Vec3,
    angle: f32,
    level: u32,
    sway: f32,
    phase: f32,
    /// Index of the tube the card hangs on. Growth drops a card with its branch.
    parent: usize,
    /// Stable 0..1 key for growth thinning, fixed at creation.
    keep_key: f32,
    /// The point the branch that carries the card hangs from.
    pivot: Vec3,
    /// Seeded roll and pitch, in radians.
    roll: f32,
    pitch: f32,
    /// Seeded colour multiplier.
    tint: [f32; 3],
    /// True when this leaf is a real mesh, false when it is a card.
    mesh: bool,
    /// Leaf shape set by a hand-placed leaf-cluster override. `Some` builds
    /// this leaf as a real leaf mesh of that shape even when it was a card.
    shape: Option<LeafShapeKind>,
}

/// The full tree before tessellation. Every LOD is a view of this structure.
struct TreeStructure {
    tubes: Vec<Tube>,
    /// Root tubes below the trunk base. They are separate from the branch
    /// tubes so growth, pruning, knots and the crown bounds never touch them.
    root_tubes: Vec<Tube>,
    leaves: Vec<LeafCard>,
    seed: u64,
    /// How the leaves are built, carried from the parameters.
    leaf_shape: LeafShape,
    /// The real leaf mesh, carried from the parameters.
    leaf_spec: LeafSpec,
    /// Curl, cup and twist controls of every real leaf mesh.
    leaf_bend: LeafBend,
    /// Real surface relief: leaf veins and bark displacement, per LOD.
    relief: crate::tree::relief::SurfaceRelief,
    /// The displacements baked into the mesh, in the order they were baked.
    bakes: Vec<DisplacementBake>,
    /// The forces the build applies to the whole tree.
    forces: Forces,
    /// The pruning and the knots of this tree.
    prune: Prune,
    knots: Knots,
    /// The LOD levels each branch level keeps. Index 0 is the trunk.
    level_lods: [u32; 6],
    /// The LOD levels that keep the leaf cards.
    leaf_lods: u32,
    /// Wind response of the trunk zone: (sway, flutter, phase offset radians).
    trunk_wind: (f32, f32, f32),
    /// Wind response of the leaves zone.
    leaf_wind: (f32, f32, f32),
    /// Wind response of each branch level zone. Index 0 is unused.
    branch_wind: [(f32, f32, f32); 6],
    /// Hand-placed branch and leaf-cluster overrides.
    overrides: BranchOverrides,
    /// Tubes hidden by an override. They keep their indices so picking and
    /// saved override ids stay stable, and the mesher skips them.
    hidden_tubes: Vec<bool>,
}

impl TreeStructure {
    /// The LOD levels a zone keeps. Level 0 is the leaves.
    fn zone_lods(&self, level: u32) -> u32 {
        if level == 0 {
            self.leaf_lods
        } else {
            self.level_lods[(level as usize).min(5)]
        }
    }

    /// The wind response of a bark tube: (sway, flutter, phase offset radians).
    /// Level 0 is the trunk, 1 to 5 are the branch levels.
    fn tube_wind(&self, level: u32) -> (f32, f32, f32) {
        if level == 0 {
            self.trunk_wind
        } else {
            self.branch_wind[(level as usize).min(5)]
        }
    }

    /// Remove the growth the pruning asks for, and add a knot at the end of
    /// every branch it removed. The trunk always stays.
    fn prune_and_knot(&mut self) {
        if !self.prune.on {
            return;
        }
        let min_height = self.prune.height.max(0.0);
        let min_radius = self.prune.radius.max(0.0);
        if min_height <= 0.0 && min_radius <= 0.0 {
            return;
        }
        let mut dropped = vec![false; self.tubes.len()];
        for (index, tube) in self.tubes.iter().enumerate() {
            if tube.level == 0 {
                continue;
            }
            let base = tube.spine.first().copied().unwrap_or(Vec3::ZERO);
            let parent_radius = tube
                .parent
                .and_then(|parent| self.tubes.get(parent))
                .map(|parent| parent.radii.first().copied().unwrap_or(0.0))
                .unwrap_or(0.0);
            if base.y < min_height || parent_radius < min_radius {
                dropped[index] = true;
            }
        }
        // A dropped branch takes its children with it. The tubes are built
        // parent first, so one pass is enough.
        for index in 0..self.tubes.len() {
            if let Some(parent) = self.tubes[index].parent {
                if dropped[parent] {
                    dropped[index] = true;
                }
            }
        }
        let mut stubs: Vec<Tube> = Vec::new();
        if self.knots.on {
            let size = self.knots.size.clamp(0.02, 0.6);
            for (index, tube) in self.tubes.iter().enumerate() {
                if !dropped[index] {
                    continue;
                }
                let Some(parent) = tube.parent else { continue };
                if dropped[parent] || tube.spine.len() < 2 {
                    continue;
                }
                let base = tube.spine[0];
                let along = safe_normalize(tube.spine[1] - base, Vec3::Y);
                let radius = tube.radii.first().copied().unwrap_or(0.02).max(0.005);
                stubs.push(Tube {
                    spine: vec![base, base + along * size],
                    radii: vec![radius, radius * 0.35],
                    sides: 4,
                    level: tube.level,
                    cap_start: false,
                    cap_end: true,
                    uv_scale: tube.uv_scale,
                    sway: Sway {
                        start: tube.sway.start,
                        end: tube.sway.start,
                        phase_start: tube.sway.phase_start,
                        phase_end: tube.sway.phase_start,
                    },
                    parent: Some(parent),
                });
            }
        }
        let mut map = vec![usize::MAX; self.tubes.len()];
        let mut kept: Vec<Tube> = Vec::with_capacity(self.tubes.len());
        for (index, tube) in self.tubes.drain(..).enumerate() {
            if dropped[index] {
                continue;
            }
            map[index] = kept.len();
            kept.push(tube);
        }
        for tube in kept.iter_mut() {
            tube.parent = tube.parent.and_then(|parent| match map.get(parent) {
                Some(&mapped) if mapped != usize::MAX => Some(mapped),
                _ => None,
            });
        }
        for mut stub in stubs.drain(..) {
            stub.parent = stub.parent.and_then(|parent| match map.get(parent) {
                Some(&mapped) if mapped != usize::MAX => Some(mapped),
                _ => None,
            });
            kept.push(stub);
        }
        self.tubes = kept;
        self.leaves.retain(|card| !dropped[card.parent]);
        for card in self.leaves.iter_mut() {
            if let Some(mapped) = map.get(card.parent) {
                if *mapped != usize::MAX {
                    card.parent = *mapped;
                }
            }
        }
    }

    /// Apply the hand-placed branch and leaf-cluster overrides. Tubes keep
    /// their indices, so saved override ids and viewport picking stay stable
    /// when a branch is hidden; hidden tubes are skipped by the mesher.
    fn apply_overrides(&mut self) {
        self.hidden_tubes.clear();
        self.hidden_tubes.resize(self.tubes.len(), false);
        if self.overrides.is_empty() {
            return;
        }
        let parents: Vec<Option<usize>> = self.tubes.iter().map(|tube| tube.parent).collect();
        let bases: Vec<Vec3> = self
            .tubes
            .iter()
            .map(|tube| tube.spine.first().copied().unwrap_or(Vec3::ZERO))
            .collect();
        let (transforms, hidden) = self.overrides.resolve(&parents, &bases);
        self.hidden_tubes = hidden;
        for (index, tube) in self.tubes.iter_mut().enumerate() {
            if tube.parent.is_none() || self.hidden_tubes[index] {
                continue;
            }
            let transform = transforms[index];
            if transform.is_identity() {
                continue;
            }
            for point in &mut tube.spine {
                *point = transform.point(*point);
            }
            for radius in &mut tube.radii {
                *radius *= transform.scale;
            }
        }
        // Branch transforms carry the leaves on the branch with them.
        for card in &mut self.leaves {
            let transform = transforms
                .get(card.parent)
                .copied()
                .unwrap_or(Cumulative::identity());
            if transform.is_identity() {
                continue;
            }
            card.center = transform.point(card.center);
            card.pivot = transform.point(card.pivot);
            card.length *= transform.scale;
        }
        // Leaf-cluster overrides act on the leaves of one tube about their
        // centre, so a moved cluster stays together.
        let mut sums = vec![Vec3::ZERO; self.tubes.len()];
        let mut counts = vec![0usize; self.tubes.len()];
        for card in &self.leaves {
            if let Some(slot) = sums.get_mut(card.parent) {
                *slot += card.center;
                counts[card.parent] += 1;
            }
        }
        let mut drop = vec![false; self.leaves.len()];
        for (index, card) in self.leaves.iter_mut().enumerate() {
            if self.hidden_tubes.get(card.parent).copied().unwrap_or(false) {
                drop[index] = true;
                continue;
            }
            let Some(entry) = self.overrides.leaf_cluster(card.parent as u32) else {
                continue;
            };
            if entry.hidden {
                drop[index] = true;
                continue;
            }
            let count = counts[card.parent].max(1) as f32;
            let center = sums[card.parent] / count;
            let scale = entry.scale;
            let offset = entry.offset_vec();
            if (scale - 1.0).abs() > 1e-5 || offset.length_squared() > 1e-8 {
                card.center = center + (card.center - center) * scale + offset;
                card.pivot = center + (card.pivot - center) * scale + offset;
                card.length *= scale;
            }
            if let Some(shape) = entry.leaf_shape {
                card.shape = Some(shape);
            }
        }
        if drop.iter().any(|dropped| *dropped) {
            let mut index = 0;
            self.leaves.retain(|_| {
                let keep = !drop[index];
                index += 1;
                keep
            });
        }
    }

    /// Shape the built tree with the habit controls. A clipped form trims the
    /// trunk, branches and leaves into its volume (or cuts a pollard head),
    /// then gravity droop and the wind sweep move the result. Tube indices
    /// stay the same, so overrides, knots and picking keep their targets.
    fn apply_habit(&mut self, habit: &crate::tree::habit::Habit) {
        use crate::tree::habit::{ClipForm, ClipVolume};
        if !habit.is_active() {
            return;
        }
        if habit.clip == ClipForm::Pollard {
            let cut = habit.clip_height.clamp(0.6, 12.0);
            for tube in &mut self.tubes {
                if tube.parent.is_some() || tube.level != 0 {
                    continue;
                }
                // Cut the trunk at the height and swell the top into a knuckle
                // that carries the regrowth.
                let head = (cut * 0.45).max(0.2);
                for (point, radius) in tube.spine.iter_mut().zip(tube.radii.iter_mut()) {
                    point.y = point.y.min(cut);
                    let weight = ((point.y - (cut - head)) / head).clamp(0.0, 1.0);
                    if weight > 0.0 {
                        *radius *= 1.0 + 0.38 * weight * weight;
                    }
                }
            }
        } else if let Some(volume) =
            ClipVolume::new(habit.clip, habit.clip_height, habit.clip_radius)
        {
            let bottom = volume.bottom();
            let mut dropped = vec![false; self.tubes.len()];
            let mut heir = vec![usize::MAX; self.tubes.len()];
            for index in 0..self.tubes.len() {
                let parent = self.tubes[index].parent;
                if parent.is_some_and(|parent| dropped[parent]) {
                    dropped[index] = true;
                    heir[index] = parent.map(|p| heir[p]).unwrap_or(usize::MAX);
                    continue;
                }
                if parent.is_none() && self.tubes[index].level == 0 {
                    // The trunk and stems stay below the clipped crown; the
                    // part inside or above the volume is projected into it.
                    let tube = &mut self.tubes[index];
                    for (point, radius) in tube.spine.iter_mut().zip(tube.radii.iter_mut()) {
                        let above = point.y >= bottom;
                        if above || habit.clip == ClipForm::Hedge {
                            let before = *radius;
                            *point = volume.project_inset(*point, before);
                            *radius = before.min(volume.clearance(*point)).max(0.002);
                        }
                    }
                    heir[index] = index;
                    continue;
                }
                let tube = &mut self.tubes[index];
                let base = tube.spine.first().copied().unwrap_or(Vec3::ZERO);
                let base_inside = volume.contains(base, 0.06);
                for (point, radius) in tube.spine.iter_mut().zip(tube.radii.iter_mut()) {
                    let before = *radius;
                    *point = volume.project_inset(*point, before);
                    // Clipped branch wood thins to twigs under the leaf shell,
                    // so no thick limb cuts across the clipped face.
                    *radius = (before.min(volume.clearance(*point)) * 0.3).max(0.002);
                }
                let first = tube.spine[0];
                let span = tube
                    .spine
                    .iter()
                    .map(|point| point.distance(first))
                    .fold(0.0f32, f32::max);
                if !base_inside || span < 0.02 {
                    // The branch starts outside the clip: the cut removes its
                    // wood, while its leaves still fill the clipped surface.
                    dropped[index] = true;
                    heir[index] = parent.map(|p| heir[p]).unwrap_or(usize::MAX);
                } else {
                    heir[index] = index;
                }
            }
            // Leaves fill the clipped volume right up to its surface: a card
            // outside is pulled just inside, and a card that does not fit is
            // shortened, so the clipped silhouette is crisp and dense.
            self.leaves.retain_mut(|card| {
                let parent = if dropped.get(card.parent).copied().unwrap_or(false) {
                    heir.get(card.parent).copied().unwrap_or(usize::MAX)
                } else {
                    card.parent
                };
                if parent == usize::MAX || dropped.get(parent).copied().unwrap_or(false) {
                    return false;
                }
                card.parent = parent;
                if habit.clip != ClipForm::Hedge && card.center.y < bottom - 0.02 {
                    return false;
                }
                let mut center = card.center;
                let mut length = card.length;
                // A full card reaches about 0.82 lengths from its center,
                // including its stem. When the card is too close to the
                // surface, move its center inward first so the leaf keeps its
                // size and fills the shell; only shrink it where the volume
                // is too thin for the full card.
                let margin = length * 0.82;
                if volume.clearance(center) + 1e-3 < margin {
                    center = volume.project_inset(center, margin);
                    let inside = volume.clearance(center);
                    if inside + 1e-3 < margin {
                        length = length.min(inside / 0.82);
                    }
                }
                if length < 0.04 {
                    return false;
                }
                if habit.clip == ClipForm::Hedge {
                    // Keep the ground row of the hedge above the ground plane.
                    center.y = center.y.max(length * 0.82);
                }
                card.center = center;
                card.length = length;
                true
            });
            // Drop the tubes that fell outside the clip and keep the parent
            // links and leaf parents on the new tube indices.
            let mut map = vec![usize::MAX; self.tubes.len()];
            let mut kept = Vec::with_capacity(self.tubes.len());
            let mut hidden = Vec::with_capacity(self.tubes.len());
            for (index, mut tube) in std::mem::take(&mut self.tubes).into_iter().enumerate() {
                if dropped[index] {
                    continue;
                }
                let new_index = kept.len();
                map[index] = new_index;
                tube.parent = tube.parent.and_then(|parent| {
                    map.get(parent)
                        .copied()
                        .filter(|mapped| *mapped != usize::MAX)
                });
                hidden.push(self.hidden_tubes.get(index).copied().unwrap_or(false));
                kept.push(tube);
            }
            self.tubes = kept;
            self.hidden_tubes = hidden;
            for card in &mut self.leaves {
                if let Some(mapped) = map
                    .get(card.parent)
                    .copied()
                    .filter(|mapped| *mapped != usize::MAX)
                {
                    card.parent = mapped;
                }
            }
        }
        if habit.gravity_droop > 1e-4 || habit.wind_sweep > 1e-4 {
            let height = self
                .tubes
                .iter()
                .flat_map(|tube| tube.spine.iter())
                .map(|point| point.y)
                .fold(0.0f32, f32::max);
            let reach = self
                .tubes
                .iter()
                .flat_map(|tube| tube.spine.iter())
                .map(|point| point.x.hypot(point.z))
                .fold(0.0f32, f32::max);
            for tube in &mut self.tubes {
                for point in &mut tube.spine {
                    *point = habit.displace(*point, height, reach);
                }
            }
            for card in &mut self.leaves {
                let mut center = habit.displace(card.center, height, reach);
                center.y = center.y.max(card.length * 0.82);
                card.center = center;
                card.pivot = habit.displace(card.pivot, height, reach);
            }
        }
    }

    fn mesh(&self, lod: &LodSettings, lod_index: u32) -> TreeMesh {
        self.mesh_with_stats(lod, lod_index).0
    }

    /// The mesh and the triangle counts that built it. The counts are exact,
    /// because they are taken while the mesh is built. `lod_index` is the LOD
    /// level, so a zone with a low LOD count drops out of the coarser levels.
    fn mesh_with_stats(&self, lod: &LodSettings, lod_index: u32) -> (TreeMesh, MeshStats) {
        let relief = self.relief.for_level(lod_index as usize);
        let bark_relief = crate::tree::relief::BarkRelief::from_surface(&relief);
        let mut leaf_bend = self.leaf_bend;
        leaf_bend.vein_relief = relief.leaf_vein;
        let mut bark = MeshData::default();
        let mut leaves = MeshData::default();
        let mut roots = MeshData::default();
        let mut bark_tube: Vec<u32> = Vec::new();
        let mut leaf_tube: Vec<u32> = Vec::new();
        let mut stats = MeshStats::default();

        // The silhouette of the full tree, used to keep a few cards at the
        // crown edge and top on every LOD. That keeps the height and the crown
        // width close to LOD0 even when the outer twigs are gone.
        let reference = self.reference_bounds();
        let reference_height = (reference.max.y - reference.min.y).max(0.01);
        let center = Vec2::new(
            (reference.min.x + reference.max.x) * 0.5,
            (reference.min.z + reference.max.z) * 0.5,
        );
        let radius_of = |point: Vec3| (Vec2::new(point.x, point.z) - center).length();
        let leaf_radius = self
            .leaves
            .iter()
            .map(|card| radius_of(card.center))
            .fold(0.0f32, f32::max);
        let tube_radius = self
            .tubes
            .iter()
            .flat_map(|tube| tube.spine.iter().map(|point| radius_of(*point)))
            .fold(0.0f32, f32::max);
        let max_radius = leaf_radius.max(tube_radius).max(0.01);

        // Decide which tubes stay first, so a kept twig also keeps its parent
        // and no branch floats loose in the air.
        let mut keep_tube = vec![false; self.tubes.len()];
        for (index, tube) in self.tubes.iter().enumerate() {
            // A zone keeps its geometry in the first `lods` levels only.
            if tube.level >= 1 && lod_index >= self.zone_lods(tube.level) {
                continue;
            }
            // Dropped levels leave a few limbs that set the height or the
            // crown edge. Without them a high LOD would lose part of the
            // silhouette even though it kept the trunk.
            let silhouette = tube.spine.iter().any(|point| {
                point.y >= reference.max.y - reference_height * 0.03
                    || radius_of(*point) >= max_radius * 0.96
            });
            if tube.level > lod.max_level && !silhouette {
                continue;
            }
            if tube.level >= 1
                && lod.branch_keep < 0.999
                && !silhouette
                && !keep_branch(self.seed, tube, index, lod.branch_keep)
            {
                continue;
            }
            keep_tube[index] = true;
        }
        for index in (0..self.tubes.len()).rev() {
            if keep_tube[index] {
                if let Some(parent) = self.tubes[index].parent {
                    if parent < keep_tube.len() {
                        keep_tube[parent] = true;
                    }
                }
            }
        }

        // One bone per kept bark tube, and the joint index of every vertex.
        let mut skeleton = Skeleton::default();
        let mut tube_bones = vec![usize::MAX; self.tubes.len()];
        for (index, tube) in self.tubes.iter().enumerate() {
            if !keep_tube[index] || self.hidden_tubes.get(index).copied().unwrap_or(false) {
                continue;
            }
            let sides = tube.sides.min(lod.sides).max(3);
            let segments = tube.spine.len().saturating_sub(1);
            let planned_branch = segments * sides as usize * 2;
            let caps = tube.cap_start as usize + tube.cap_end as usize;
            let planned_caps = caps * sides as usize;
            stats.bones += 1;
            // The zone that owns this tube sets how strongly it answers the
            // wind and how far its phase is shifted.
            let (sway_response, flutter_response, phase_offset) = self.tube_wind(tube.level);
            let sway = Sway {
                start: tube.sway.start * sway_response,
                end: tube.sway.end * sway_response,
                phase_start: tube.sway.phase_start + phase_offset,
                phase_end: tube.sway.phase_end + phase_offset,
            };
            let first = bark.positions.len();
            let before_tris = bark.triangle_count();
            bark.push_tube_relief(
                &tube.spine,
                &tube.radii,
                sides,
                tube.cap_start,
                tube.cap_end,
                tube.uv_scale,
                sway,
                &bark_relief,
            );
            // Relief subdivision adds rings and sides, so count the triangles
            // that really landed in the mesh and split them in the planned
            // branch/cap ratio.
            let actual_tris = bark.triangle_count().saturating_sub(before_tris);
            let planned = planned_branch + planned_caps;
            let branch_part = if planned > 0 {
                actual_tris * planned_branch / planned
            } else {
                actual_tris
            };
            stats.branch_tris += branch_part;
            stats.cap_tris += actual_tris - branch_part;
            if bark.positions.len() > first {
                bark_tube.resize(
                    bark.positions.len(),
                    if tube.parent.is_some() {
                        index as u32
                    } else {
                        u32::MAX
                    },
                );
                bark.sway_response[first..].fill(sway_response);
                bark.flutter_response[first..].fill(flutter_response);
                let parent = tube
                    .parent
                    .and_then(|parent| tube_bones.get(parent).copied())
                    .filter(|bone| *bone != usize::MAX);
                let bone = skeleton.bones.len();
                skeleton.bones.push(Bone {
                    head: tube.spine[0].to_array(),
                    tail: tube.spine[tube.spine.len() - 1].to_array(),
                    parent,
                    sway_start: sway.start,
                    sway_end: sway.end,
                    phase_start: sway.phase_start.rem_euclid(std::f32::consts::TAU),
                    phase_end: sway.phase_end.rem_euclid(std::f32::consts::TAU),
                    trunk_response: self.trunk_wind.0,
                });
                skeleton
                    .bark_joints
                    .resize(bark.positions.len(), bone as u32);
                tube_bones[index] = bone;
            }
        }

        // Roots carry bark material and wind channels. They keep their own
        // mesh so the bark, leaf and root draw calls and export nodes stay
        // separate.
        for tube in &self.root_tubes {
            let sides = tube.sides.min(lod.sides.max(3)).max(3);
            let segments = tube.spine.len().saturating_sub(1);
            let caps = tube.cap_start as usize + tube.cap_end as usize;
            let first = roots.positions.len();
            roots.push_tube(
                &tube.spine,
                &tube.radii,
                sides,
                tube.cap_start,
                tube.cap_end,
                tube.uv_scale,
                tube.sway,
            );
            if roots.positions.len() > first {
                stats.root_tris += segments * sides as usize * 2 + caps * sides as usize;
            }
        }

        let leaf_wind = self.leaf_wind;
        for (index, card) in self.leaves.iter().enumerate() {
            if lod_index >= self.zone_lods(0) {
                continue;
            }
            // Every leaf card reads its own cell of the 2x2 leaf atlas.
            let cell = index as u32 % crate::tree::leaf_atlas::ATLAS_CELLS;
            // A card on a branch that this LOD dropped may still stay as sparse
            // foliage, so the crown keeps its outline without its twigs. A leaf
            // at the crown edge or top always stays, so the silhouette keeps its
            // width and height on every LOD.
            let silhouette = radius_of(card.center) >= max_radius * 0.96
                || card.center.y >= reference.max.y - reference_height * 0.03;
            let keep = if silhouette {
                1.0
            } else if card.level <= lod.max_level {
                lod.leaf_keep
            } else {
                lod.leaf_keep * lod.orphan_leaf_keep
            };
            if !keep_card(self.seed, card, index, keep) {
                continue;
            }
            // Soft self-shadowing: leaves deep inside the crown and away from
            // the sun get less direct light than the sunlit crown edge.
            let canopy = canopy_shade(card.center, &reference, (card.keep_key - 0.5) * 0.16);
            let start = leaves.positions.len();
            // The leaves zone sets the sway, the flutter and the phase shift
            // of every card.
            let leaf_sway = card.sway * leaf_wind.0;
            let leaf_phase = card.phase + leaf_wind.2;
            if card.mesh || card.shape.is_some() || self.leaf_spec.has_custom_shape() {
                let spec = match card.shape {
                    Some(kind) => self.leaf_spec.clone().with_shape(kind),
                    None => self.leaf_spec.clone(),
                }
                .with_size(card.length * lod.card_scale, card.width_ratio);
                let (long, short, normal) = basis(
                    card.normal,
                    card.long_hint,
                    card.angle,
                    card.roll,
                    card.pitch,
                );
                append_leaf_with(
                    &mut leaves,
                    &spec,
                    card.center,
                    long,
                    short,
                    normal,
                    card.tint,
                    leaf_sway,
                    leaf_phase,
                    card.pivot,
                    leaf_bend,
                );
                bake_cell_uv(&mut leaves.uvs[start..], cell);
                stats.leaf_tris += spec.triangles() + leaf_bend.vein_triangles(&spec);
            } else {
                leaves.push_card(
                    card.center,
                    card.normal,
                    card.length * lod.card_scale,
                    card.width_ratio,
                    card.long_hint,
                    card.angle,
                    leaf_sway,
                    leaf_phase,
                    card.pivot,
                    &self.leaf_shape,
                    card.roll,
                    card.pitch,
                );
                for color in &mut leaves.colors[start..] {
                    *color = card.tint;
                }
                bake_cell_uv(&mut leaves.uvs[start..], cell);
                stats.leaf_tris += self.leaf_shape.triangles();
            }
            if leaves.positions.len() > start {
                leaf_tube.resize(
                    leaves.positions.len(),
                    if self
                        .tubes
                        .get(card.parent)
                        .is_some_and(|tube| tube.parent.is_some())
                    {
                        card.parent as u32
                    } else {
                        u32::MAX
                    },
                );
                leaves.shade.resize(leaves.positions.len(), 1.0);
                leaves.shade[start..].fill(canopy);
                leaves.sway_response[start..].fill(leaf_wind.0);
                leaves.flutter_response[start..].fill(leaf_wind.1);
            }
            if !skeleton.bones.is_empty() && leaves.positions.len() > start {
                let mut parent = Some(card.parent);
                let mut bone = 0u32;
                while let Some(tube_index) = parent {
                    if let Some(&mapped) = tube_bones.get(tube_index) {
                        if mapped != usize::MAX {
                            bone = mapped as u32;
                            break;
                        }
                    }
                    parent = self.tubes.get(tube_index).and_then(|tube| tube.parent);
                }
                skeleton.leaves_joints.resize(leaves.positions.len(), bone);
            }
        }

        let mut bounds = Bounds::from_meshes(&[&bark, &leaves]);
        bark.fill_trunk_weights(&bounds);
        leaves.fill_trunk_weights(&bounds);
        // The trunk zone also owns the whole-tree lean: a zero trunk response
        // holds the lean back on every part of the tree.
        let trunk_response = self.trunk_wind.0;
        if (trunk_response - 1.0).abs() > 1e-6 {
            for weight in bark.trunk.iter_mut().chain(&mut leaves.trunk) {
                *weight = (*weight * trunk_response).clamp(0.0, 1.0);
            }
        }
        // Roots sit below the ground, so they stay still at the trunk and
        // keep their own small sway weight at the tips.
        if roots.positions.len() > roots.trunk.len() {
            roots.trunk.resize(roots.positions.len(), 0.0);
        }
        roots.trunk.fill(0.0);

        // The baked displacements are a second pass over the built mesh: they
        // move the vertices in place, so the tree keeps the shape it had when
        // the bake was made. The weights come from the mesh as it was built.
        if !self.bakes.is_empty() {
            for bake in &self.bakes {
                match bake.target {
                    DisplacementTarget::Trunk | DisplacementTarget::Branches => {
                        displace(&mut bark, bake, bake.target == DisplacementTarget::Trunk);
                    }
                    DisplacementTarget::Leaves => displace(&mut leaves, bake, false),
                }
            }
        }
        if self.forces.any_on() {
            let height = (bounds.max.y - bounds.min.y).max(0.1);
            apply_forces(&mut bark, &self.forces, height);
            apply_forces(&mut leaves, &self.forces, height);
        }
        if !self.bakes.is_empty() || self.forces.any_on() {
            let height = (bounds.max.y - bounds.min.y).max(0.1);
            transform_skeleton(&mut skeleton, &bounds, &self.bakes, &self.forces, height);
            bounds = Bounds::from_meshes(&[&bark, &leaves]);
        }
        // Canopy shade for the bark: the trunk and the limbs under the crown
        // sit in its shadow, so the viewport can soften the light there.
        if leaves.shade.len() != leaves.positions.len() {
            leaves.shade.resize(leaves.positions.len(), 1.0);
        }
        bark.shade.clear();
        bark.shade.reserve(bark.positions.len());
        for position in &bark.positions {
            bark.shade
                .push(bark_shade(Vec3::from_array(*position), &bounds));
        }
        roots.shade.clear();
        roots.shade.resize(roots.positions.len(), 0.45);
        // Roots take part in the bounds only when they are on, so the camera
        // and the previews keep the root system in view. With roots off the
        // bounds are exactly the bark and leaf bounds of the classic tree.
        let mesh_bounds = if roots.is_empty() {
            bounds
        } else {
            Bounds::from_meshes(&[&bark, &roots, &leaves])
        };
        (
            TreeMesh {
                bark,
                roots,
                leaves,
                bounds: mesh_bounds,
                skeleton,
                bark_tube,
                leaf_tube,
            },
            stats,
        )
    }

    /// Make the full mature structure younger. Branches appear from the bottom
    /// up, and the whole tree gets shorter, thinner and narrower. At growth 1
    /// nothing changes, so the mature tree is exactly the one built above.
    fn apply_growth(&mut self, growth: f32) {
        let growth = growth.clamp(0.0, 1.0);
        if growth >= 0.999 {
            return;
        }

        let height_scale = 0.28 + 0.72 * growth;
        let width_scale = 0.38 + 0.62 * growth;
        let radius_scale = 0.20 + 0.80 * growth.powf(1.3);
        // Leaves stay large on a young tree, which is how a sapling looks: a
        // small plant with relatively big leaves, not a shrunken adult.
        let leaf_scale = 0.72 + 0.28 * growth;
        let leaf_keep = 0.80 + 0.20 * growth;
        // A young tree has short side twigs, not the long low limbs of an adult.
        let branch_scale = 0.15 + 0.85 * growth;
        let adult_height = self.reference_bounds().size().y.max(0.001);

        // Rank whole limbs by where they leave the trunk. The lowest share is
        // kept, so limbs arrive from the bottom up, and each kept limb brings
        // its full foliage. The set only grows with growth: no limb that exists
        // is dropped again.
        let mut ancestor = vec![0usize; self.tubes.len()];
        for (index, tube) in self.tubes.iter().enumerate() {
            ancestor[index] = if tube.level <= 1 {
                index
            } else {
                ancestor[tube.parent.unwrap_or(index)]
            };
        }
        let mut limbs: Vec<usize> = self
            .tubes
            .iter()
            .enumerate()
            .filter(|(_, tube)| tube.level == 1)
            .map(|(index, _)| index)
            .collect();
        limbs.sort_by(|a, b| {
            let ya = self.tubes[*a].spine.first().map(|p| p.y).unwrap_or(0.0);
            let yb = self.tubes[*b].spine.first().map(|p| p.y).unwrap_or(0.0);
            ya.partial_cmp(&yb)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.cmp(b))
        });
        let keep_limbs = if limbs.is_empty() {
            0
        } else {
            ((limbs.len() as f32) * (0.15 + 0.85 * growth))
                .round()
                .clamp(1.0, limbs.len() as f32) as usize
        };
        let mut limb_kept = vec![false; self.tubes.len()];
        for (rank, index) in limbs.iter().enumerate() {
            limb_kept[*index] = rank < keep_limbs;
        }
        let mut keep = vec![false; self.tubes.len()];
        for (index, tube) in self.tubes.iter().enumerate() {
            keep[index] = tube.level == 0 || limb_kept[ancestor[index]];
        }

        // Shorten every kept branch subtree around its attachment. A child
        // follows its parent's transform, so the skeleton stays connected and
        // drooping twigs move up with the limb they belong to.
        if branch_scale < 0.999 {
            let mut scale = vec![1.0f32; self.tubes.len()];
            let mut offset = vec![Vec3::ZERO; self.tubes.len()];
            for (index, tube) in self.tubes.iter().enumerate() {
                if tube.level == 0 {
                    continue;
                }
                let Some(parent) = tube.parent else {
                    continue;
                };
                let Some(&start) = tube.spine.first() else {
                    continue;
                };
                let parent_scale = scale[parent];
                let transformed_start = start * parent_scale + offset[parent];
                scale[index] = parent_scale * branch_scale;
                offset[index] =
                    offset[parent] * branch_scale + transformed_start * (1.0 - branch_scale);
            }
            for (index, tube) in self.tubes.iter_mut().enumerate() {
                if tube.level == 0 {
                    continue;
                }
                for point in &mut tube.spine {
                    *point = *point * scale[index] + offset[index];
                }
            }
            for card in &mut self.leaves {
                let parent = card.parent;
                if self.tubes[parent].level == 0 {
                    continue;
                }
                card.center = card.center * scale[parent] + offset[parent];
            }
        }

        // The trunk keeps its leader tuft at every growth, so the top of the
        // stem never shows as a bare pole. Branch leaves thin a little only.
        let trunk: Vec<bool> = self.tubes.iter().map(|tube| tube.level == 0).collect();
        self.leaves
            .retain(|card| keep[card.parent] && (trunk[card.parent] || card.keep_key < leaf_keep));
        let mut index = 0;
        self.tubes.retain(|_| {
            let kept = keep[index];
            index += 1;
            kept
        });

        // The leader tuft sits on the upper trunk, and the mature tree hides the
        // bare tip with high branches. A young tree has no such branches, so
        // stretch the tuft to the tip. At growth 1 this changes nothing.
        let tuft_start = 0.35;
        let tuft_end = 0.82;
        let cover = 1.0 - growth;
        if cover > 0.001 {
            for card in &mut self.leaves {
                if !trunk[card.parent] {
                    continue;
                }
                let t = (card.center.y / adult_height).clamp(0.0, 1.0);
                let stretched =
                    tuft_start + (t - tuft_start) / (tuft_end - tuft_start) * (1.0 - tuft_start);
                card.center.y = (t + (stretched - t) * cover) * adult_height;
            }
        }

        // A sapling keeps its branches near the top of its short stem. Curve the
        // height so low limbs climb the young stem; the curve is the identity at
        // growth 1, so the full tree never changes.
        let crown_curve = 1.0 - 0.55 * (1.0 - growth);
        let lift = |y: f32| {
            let t = (y / adult_height).max(0.0);
            t.powf(crown_curve) * adult_height * height_scale
        };
        for tube in &mut self.tubes {
            for point in &mut tube.spine {
                point.x *= width_scale;
                point.y = lift(point.y);
                point.z *= width_scale;
            }
            for radius in &mut tube.radii {
                *radius *= radius_scale;
            }
        }
        for card in &mut self.leaves {
            card.center.x *= width_scale;
            card.center.y = lift(card.center.y);
            card.center.z *= width_scale;
            card.length *= leaf_scale;
        }
    }

    /// Bounds of the full structure: every tube point and every card corner.
    fn reference_bounds(&self) -> Bounds {
        let mut bounds = Bounds::default();
        for tube in &self.tubes {
            for point in &tube.spine {
                bounds.add(*point);
            }
        }
        for card in &self.leaves {
            let half = card.length * 0.5;
            bounds.add(card.center - Vec3::splat(half));
            bounds.add(card.center + Vec3::splat(half));
        }
        bounds
    }
}

/// The light direction the viewport uses, kept here so the baked canopy
/// shade follows the same sun as the shader.
const LOOK_LIGHT: Vec3 = Vec3::new(0.45, 0.82, 0.36);

/// How much sun and sky reaches a point in the crown, from 0.32 (deep shade
/// inside the canopy) to 1.0 (the sunlit crown edge). `jitter` breaks up the
/// leaf clumps so the shade does not read as one smooth blob.
pub(crate) fn canopy_shade(point: Vec3, bounds: &Bounds, jitter: f32) -> f32 {
    if !bounds.is_valid() {
        return 1.0;
    }
    let light = safe_normalize(LOOK_LIGHT, Vec3::Y);
    let height = (bounds.max.y - bounds.min.y).max(0.01);
    let cx = (bounds.min.x + bounds.max.x) * 0.5;
    let cz = (bounds.min.z + bounds.max.z) * 0.5;
    let radius = ((bounds.max.x - bounds.min.x).max(bounds.max.z - bounds.min.z) * 0.5).max(0.05);
    let crown_low = bounds.min.y + height * 0.22;
    let crown_mid = bounds.min.y + height * 0.62;
    let radial =
        (((point.x - cx).powi(2) + (point.z - cz).powi(2)).sqrt() / radius).clamp(0.0, 1.0);
    let vertical = ((point.y - crown_low) / (height * 0.74).max(0.01)).clamp(0.0, 1.0);
    // The side of the crown that faces the sun is brighter than the far side.
    let rel = Vec3::new(point.x - cx, (point.y - crown_mid) * 0.7, point.z - cz);
    let sun = safe_normalize(rel, Vec3::Y).dot(light) * 0.5 + 0.5;
    let edge = (radial * 0.62 + vertical * 0.48).clamp(0.0, 1.0);
    let openness = (0.42 * edge + 0.58 * sun).clamp(0.0, 1.0);
    (0.30 + 0.70 * openness + jitter).clamp(0.26, 1.0)
}

/// The shade of a bark vertex: the limbs under the crown are darker, the foot
/// of the trunk catches a little more light.
fn bark_shade(point: Vec3, bounds: &Bounds) -> f32 {
    let leaf = canopy_shade(point, bounds, 0.0);
    let height = (bounds.max.y - bounds.min.y).max(0.01);
    let foot = ((point.y - bounds.min.y) / (height * 0.18).max(0.01)).clamp(0.0, 1.0);
    (0.58 + 0.42 * leaf) * (0.86 + 0.14 * (1.0 - foot))
}

/// One point under the three forces. `bend` is a distance in metres, `twist`
/// an angle in radians and `drop` a distance downwards.
fn force_point(mut point: Vec3, axis: Vec3, bend: f32, twist: f32, drop: f32) -> Vec3 {
    if bend.abs() > 1e-5 {
        point += axis * bend;
    }
    if twist.abs() > 1e-5 {
        point = rotate_axis(point, Vec3::Y, twist);
    }
    if drop.abs() > 1e-5 {
        point.y -= drop;
    }
    point
}

/// Apply the bend, the twist and gravity to a built mesh. The vertices move,
/// so the triangle count does not change.
fn apply_forces(mesh: &mut MeshData, forces: &Forces, height: f32) {
    let axis = forces.bend.axis();
    for index in 0..mesh.positions.len() {
        let t = mesh
            .trunk
            .get(index)
            .copied()
            .unwrap_or(0.0)
            .clamp(0.0, 1.0);
        let bend = forces.bend.at(t);
        let twist = forces.twist.at(t).to_radians();
        let drop = forces.gravity.at(t) * t * t * height * 0.35;
        let position = Vec3::from_array(mesh.positions[index]);
        mesh.positions[index] = force_point(position, axis, bend, twist, drop).to_array();
        if let Some(slot) = mesh.pivots.get_mut(index) {
            let point = Vec3::from_array(*slot);
            *slot = force_point(point, axis, bend, twist, drop).to_array();
        }
    }
}

/// Move the wind bones with the same displacement bakes and forces that move
/// the mesh, so the bind pose stays on the vertices.
fn transform_skeleton(
    skeleton: &mut Skeleton,
    bounds: &Bounds,
    bakes: &[DisplacementBake],
    forces: &Forces,
    height: f32,
) {
    let min = bounds.min.y;
    let span = (bounds.max.y - min).max(1e-4);
    let trunk_at = |point: Vec3| ((point.y - min) / span).clamp(0.0, 1.0);
    for bone in &mut skeleton.bones {
        let mut head = Vec3::from_array(bone.head);
        let mut tail = Vec3::from_array(bone.tail);
        for bake in bakes {
            if bake.strength.abs() < 1e-6 {
                continue;
            }
            let direction = Vec3::from_array(bake.direction);
            if !direction.is_finite() || direction.length_squared() < 1e-8 {
                continue;
            }
            let direction = direction.normalize();
            let by_height = bake.target == DisplacementTarget::Trunk;
            if !by_height && bake.target != DisplacementTarget::Branches {
                continue;
            }
            let (head_weight, tail_weight) = if by_height {
                (trunk_at(head), trunk_at(tail))
            } else {
                (bone.sway_start, bone.sway_end)
            };
            if head_weight > 0.0 {
                head += direction * (bake.strength * head_weight);
            }
            if tail_weight > 0.0 {
                tail += direction * (bake.strength * tail_weight);
            }
        }
        if forces.any_on() {
            let axis = forces.bend.axis();
            for point in [&mut head, &mut tail] {
                let t = trunk_at(*point).clamp(0.0, 1.0);
                let bend = forces.bend.at(t);
                let twist = forces.twist.at(t).to_radians();
                let drop = forces.gravity.at(t) * t * t * height * 0.35;
                *point = force_point(*point, axis, bend, twist, drop);
            }
        }
        bone.head = head.to_array();
        bone.tail = tail.to_array();
    }
}

/// Move every vertex one bake reaches, in place. `by_height` makes the trunk
/// bake lean: the base stays and the top moves. The wind pivots move with the
/// vertices, so the baked tree still bends about the same points.
fn displace(mesh: &mut MeshData, bake: &DisplacementBake, by_height: bool) {
    if bake.strength.abs() < 1e-6 {
        return;
    }
    let direction = Vec3::from_array(bake.direction);
    if !direction.is_finite() || direction.length_squared() < 1e-8 {
        return;
    }
    let direction = direction.normalize();
    for index in 0..mesh.positions.len() {
        let weight = if by_height {
            mesh.trunk.get(index).copied().unwrap_or(0.0)
        } else {
            mesh.sway.get(index).copied().unwrap_or(1.0)
        };
        if weight <= 0.0 {
            continue;
        }
        let offset = direction * (bake.strength * weight);
        mesh.positions[index] = (Vec3::from_array(mesh.positions[index]) + offset).to_array();
        if let Some(pivot) = mesh.pivots.get_mut(index) {
            *pivot = (Vec3::from_array(*pivot) + offset).to_array();
        }
    }
}

/// Triangle counts of one built mesh, by kind. The polygon box in the viewport
/// shows these numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeshStats {
    /// Bark tube sides.
    pub branch_tris: usize,
    /// Bark tube end caps.
    pub cap_tris: usize,
    /// Frond geometry. Grove has none, so this is 0.
    pub frond_tris: usize,
    /// Leaf card triangles.
    pub leaf_tris: usize,
    /// Root tube triangles, below the ground.
    pub root_tris: usize,
    /// One bone per bark tube: the wind pivots.
    pub bones: usize,
}

impl MeshStats {
    pub fn total(&self) -> usize {
        self.branch_tris + self.cap_tris + self.frond_tris + self.leaf_tris + self.root_tris
    }
}

/// The exact triangle counts of one LOD of a tree at `growth`.
pub fn mesh_stats(params: &TreeParams, growth: f32, level: usize) -> MeshStats {
    let params = params.clamped();
    if !params.form.is_tree() {
        return forms::mesh_stats(&params, growth, level);
    }
    let structure = build_structure(&params, growth);
    structure
        .mesh_with_stats(&LodSettings::for_level(level, &params), level as u32)
        .1
}

/// Branch and leaf counts plus the size of a tree at one growth value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrowthStats {
    pub branches: usize,
    pub leaves: usize,
    pub height: f32,
    pub crown: f32,
}

/// Grow a still tree from the parameters. This is LOD0, fully grown.
/// Apply the Bakes group (per-vertex ambient occlusion) to a list of LODs.
/// Levels whose per-LOD material reuses LOD 0's bake copy LOD 0's AO values
/// (spread over the level's vertex count); every other level bakes its own.
/// Returns the number of vertices that carry an AO value.
pub fn apply_bakes(lods: &mut [TreeMesh], materials: &crate::model::Materials) -> usize {
    if !materials.bakes.ao {
        for tree in lods.iter_mut() {
            crate::tree::bake::apply_to_tree(tree, &materials.bakes);
        }
        return 0;
    }
    let mut total = 0;
    let mut lod0: Option<[(Vec<f32>, Vec<f32>, Vec<f32>); 1]> = None;
    for level in 0..lods.len() {
        let resolved = materials.material_for_lod(level);
        if level > 0 && resolved.bake_source == crate::tree::lod_materials::LodBakeSource::Lod0 {
            if let Some([source]) = &lod0 {
                let tree = &mut lods[level];
                copy_ao(&mut tree.bark.ao, &source.0);
                copy_ao(&mut tree.roots.ao, &source.1);
                copy_ao(&mut tree.leaves.ao, &source.2);
                total += tree.bark.positions.len()
                    + tree.roots.positions.len()
                    + tree.leaves.positions.len();
            } else {
                total += crate::tree::bake::apply_to_tree(&mut lods[level], &materials.bakes);
            }
            continue;
        }
        let count = crate::tree::bake::apply_to_tree(&mut lods[level], &materials.bakes);
        total += count;
        if level == 0 {
            lod0 = Some([(
                lods[0].bark.ao.clone(),
                lods[0].roots.ao.clone(),
                lods[0].leaves.ao.clone(),
            )]);
        }
    }
    total
}

fn copy_ao(target: &mut Vec<f32>, source: &[f32]) {
    let len = target.len();
    if source.is_empty() || len == 0 {
        return;
    }
    let mut out = Vec::with_capacity(len);
    for index in 0..len {
        let src = index * source.len() / len;
        out.push(source[src.min(source.len() - 1)]);
    }
    *target = out;
}

/// Apply the Bakes group to one tree mesh, returning the AO vertex count.
pub fn bake_tree(tree: &mut TreeMesh, materials: &crate::model::Materials) -> usize {
    crate::tree::bake::apply_to_tree(tree, &materials.bakes)
}

/// Position along a polyline nearest to a point, plus that nearest point.
fn nearest_on_spine(spine: &[Vec3], point: Vec3) -> (f32, Vec3) {
    if spine.is_empty() {
        return (0.0, point);
    }
    if spine.len() == 1 {
        return (0.0, spine[0]);
    }
    let mut best = (0.0f32, spine[0], f32::INFINITY);
    let mut total = 0.0f32;
    let mut lengths = Vec::with_capacity(spine.len() - 1);
    for pair in spine.windows(2) {
        let length = pair[0].distance(pair[1]);
        lengths.push(length);
        total += length;
    }
    let total = total.max(1e-6);
    let mut walked = 0.0f32;
    for (index, pair) in spine.windows(2).enumerate() {
        let segment = pair[1] - pair[0];
        let len_sq = segment.length_squared().max(1e-10);
        let local = ((point - pair[0]).dot(segment) / len_sq).clamp(0.0, 1.0);
        let nearest = pair[0] + segment * local;
        let distance = nearest.distance_squared(point);
        if distance < best.2 {
            let t = (walked + lengths[index] * local) / total;
            best = (t, nearest, distance);
        }
        walked += lengths[index];
    }
    (best.0.clamp(0.0, 1.0), best.1)
}

/// Build the morphology-neutral plant graph for a branching tree. The graph
/// comes from the structure (tubes and leaf cards), never from the render mesh.
pub fn plant_graph_for(params: &TreeParams, growth: f32) -> crate::tree::plant_graph::PlantGraph {
    let params = params.clamped();
    let structure = build_structure(&params, growth);
    graph_from_structure(&params, &structure, growth)
}

fn graph_from_structure(
    params: &TreeParams,
    structure: &TreeStructure,
    growth: f32,
) -> crate::tree::plant_graph::PlantGraph {
    use crate::tree::organs::{OrganKind, OrganParams};
    use crate::tree::plant_graph::{
        AxisKind, AxisSeed, GraphEngine, GrowthState, OrganSeed, PlantGraph, TraitValue,
    };
    let mut tube_map: Vec<Option<usize>> = vec![None; structure.tubes.len()];
    let mut axes = Vec::new();
    for (index, tube) in structure.tubes.iter().enumerate() {
        if structure.hidden_tubes.get(index).copied().unwrap_or(false) || tube.spine.is_empty() {
            continue;
        }
        let parent = tube
            .parent
            .and_then(|parent| tube_map.get(parent).copied().flatten());
        tube_map[index] = Some(axes.len());
        axes.push(AxisSeed {
            kind: if tube.level == 0 {
                AxisKind::Trunk
            } else {
                AxisKind::Branch
            },
            level: tube.level,
            parent,
            spine: tube.spine.clone(),
            radii: tube.radii.clone(),
        });
    }
    // Root axes hang from the ground, not from the trunk.
    for root in &structure.root_tubes {
        if root.spine.is_empty() {
            continue;
        }
        axes.push(AxisSeed {
            kind: AxisKind::Root,
            level: 0,
            parent: None,
            spine: root.spine.clone(),
            radii: root.radii.clone(),
        });
    }
    let mut organ_seeds = Vec::new();
    for card in &structure.leaves {
        let Some(axis) = tube_map.get(card.parent).copied().flatten() else {
            continue;
        };
        let (t, _) = nearest_on_spine(&axes[axis].spine, card.center);
        let shape = card.shape.unwrap_or(params.leaf_shape_kind);
        let kind = if shape == crate::model::LeafShapeKind::Frond {
            OrganKind::Frond
        } else if shape == crate::model::LeafShapeKind::Needle {
            OrganKind::Needle
        } else {
            OrganKind::SimpleLeaf
        };
        let module = match kind {
            OrganKind::Frond => "frond.pinnate",
            OrganKind::Needle => "needle.fascicle",
            _ => "leaf.simple",
        };
        let direction = card.long_hint.try_normalize().unwrap_or(card.normal);
        organ_seeds.push(OrganSeed {
            kind,
            module: module.to_owned(),
            axis,
            t,
            position: card.center,
            direction,
            size: card.length,
            width: card.length * card.width_ratio,
            material_slot: "leaf".to_owned(),
            color: Some(card.tint),
        });
    }
    let growth_state = if (growth - 1.0).abs() < 1e-6 {
        crate::tree::plant_graph::growth_state_for(params, growth)
    } else {
        crate::tree::plant_graph::growth_state_for(params, growth)
    };
    let graph = PlantGraph::from_seeds(
        GraphEngine::BranchingTree,
        params.form,
        params,
        growth_state,
        &axes,
        &organ_seeds,
    );
    let _ = (
        GrowthState::default(),
        TraitValue::Flag(false),
        OrganParams::for_kind(OrganKind::SimpleLeaf),
    );
    graph
}

pub fn generate(params: &TreeParams) -> TreeMesh {
    generate_grown(params, 1.0)
}

/// Grow a still tree at `growth` from 0 (sapling) to 1 (the full tree).
pub fn generate_grown(params: &TreeParams, growth: f32) -> TreeMesh {
    let params = params.clamped();
    if !params.form.is_tree() {
        let mut mesh = forms::generate_level(&params, 0, growth);
        crate::tree::snow::apply_snow_load(&mut mesh, params.snow_weight);
        return mesh;
    }
    let structure = build_structure(&params, growth);
    let mut mesh = structure.mesh(&LodSettings::full(&params), 0);
    if !params.organs.is_empty() {
        let graph = graph_from_structure(&params, &structure, growth);
        graph.append_organ_meshes_grown(&mut mesh.leaves, 0, growth);
    }
    crate::tree::sculpt::apply(&mut mesh, &params.sculpt);
    crate::tree::snow::apply_snow_load(&mut mesh, params.snow_weight);
    mesh
}

/// Grow the full tree and return up to four levels of detail, LOD0 first.
pub fn generate_lods(params: &TreeParams, count: u32) -> Vec<TreeMesh> {
    generate_lods_grown(params, count, 1.0)
}

/// Grow one level of the tree. Level 0 is the full tree. A forest builds each
/// instance at the one level its distance asks for, so it never pays for the
/// levels it does not show.
pub fn generate_level(params: &TreeParams, level: usize, growth: f32) -> TreeMesh {
    let params = params.clamped();
    if !params.form.is_tree() {
        let mut mesh = forms::generate_level(&params, level, growth);
        crate::tree::snow::apply_snow_load(&mut mesh, params.snow_weight);
        return mesh;
    }
    let structure = build_structure(&params, growth);
    let level = level.min(LOD_COUNT as usize - 1);
    let mut mesh = structure.mesh(&LodSettings::for_level(level, &params), level as u32);
    if !params.organs.is_empty() {
        let graph = graph_from_structure(&params, &structure, growth);
        graph.append_organ_meshes_grown(&mut mesh.leaves, level, growth);
    }
    crate::tree::sculpt::apply(&mut mesh, &params.sculpt);
    crate::tree::snow::apply_snow_load(&mut mesh, params.snow_weight);
    mesh
}

/// The same levels of detail, built from a tree at `growth`.
/// Generate a LOD list with per-LOD material overrides applied: each level
/// uses its leaf card count and carries its own AO/normal bake source.
pub fn generate_lods_with_materials(
    params: &TreeParams,
    count: u32,
    growth: f32,
    materials: &crate::model::Materials,
) -> Vec<TreeMesh> {
    let count = count.clamp(1, crate::tree::lod::LOD_COUNT.min(8));
    let mut lods = Vec::with_capacity(count as usize);
    for level in 0..count as usize {
        lods.push(generate_level_with_materials(
            params, level, growth, materials,
        ));
    }
    apply_bakes(&mut lods, materials);
    lods
}

/// Generate one LOD level with that level's per-LOD material card count: a
/// leaf form takes `leaf_cards` directly, and a tree scales its leaf keep
/// rate by the ratio between the level's cards and the base card count.
pub fn generate_level_with_materials(
    params: &TreeParams,
    level: usize,
    growth: f32,
    materials: &crate::model::Materials,
) -> TreeMesh {
    let params = params.clamped();
    let cards = materials.material_for_lod(level).leaf_cards;
    let relief = crate::tree::relief::SurfaceRelief::from_params_and_materials(&params, materials);
    if !params.form.is_tree() {
        let mut level_params = params.clone();
        if let Some(cards) = cards {
            level_params.leaf_cards = cards.clamp(1, 4);
        }
        let mut mesh = forms::generate_level_with_relief(&level_params, level, growth, relief);
        crate::tree::snow::apply_snow_load(&mut mesh, params.snow_weight);
        return mesh;
    }
    let structure = build_structure_relief(&params, growth, relief);
    let level = level.min(LOD_COUNT as usize - 1);
    let mut lod = LodSettings::for_level(level, &params);
    if let Some(cards) = cards {
        let base = params.leaf_cards.clamp(1, 4) as f32;
        let ratio = cards.clamp(1, 4) as f32 / base;
        lod.leaf_keep = (lod.leaf_keep * ratio).clamp(0.02, 1.0);
        lod.card_scale *= (1.0 / ratio).clamp(0.6, 1.4).powf(0.3);
    }
    let mut mesh = structure.mesh(&lod, level as u32);
    if !params.organs.is_empty() {
        let graph = graph_from_structure(&params, &structure, growth);
        graph.append_organ_meshes_grown(&mut mesh.leaves, level, growth);
    }
    crate::tree::sculpt::apply(&mut mesh, &params.sculpt);
    crate::tree::snow::apply_snow_load(&mut mesh, params.snow_weight);
    mesh
}

pub fn generate_lods_grown(params: &TreeParams, count: u32, growth: f32) -> Vec<TreeMesh> {
    let params = params.clamped();
    if !params.form.is_tree() {
        return forms::generate_lods(&params, count, growth)
            .into_iter()
            .map(|mut mesh| {
                crate::tree::snow::apply_snow_load(&mut mesh, params.snow_weight);
                mesh
            })
            .collect();
    }
    let structure = build_structure(&params, growth);
    let count = count.clamp(1, LOD_COUNT);
    let organ_graph = if params.organs.is_empty() {
        None
    } else {
        Some(graph_from_structure(&params, &structure, growth))
    };
    (0..count)
        .map(|level| {
            let mut mesh = structure.mesh(&LodSettings::for_level(level as usize, &params), level);
            if let Some(graph) = &organ_graph {
                graph.append_organ_meshes_grown(&mut mesh.leaves, level as usize, growth);
            }
            crate::tree::sculpt::apply(&mut mesh, &params.sculpt);
            crate::tree::snow::apply_snow_load(&mut mesh, params.snow_weight);
            mesh
        })
        .collect()
}

/// The three LODs of a game export: LOD0, LOD1 and LOD2.
///
/// `drop` runs from 0.0 (no reduction) to 1.0 (the largest reduction).
pub fn generate_game_lods(params: &TreeParams, growth: f32, drop: f32) -> Vec<TreeMesh> {
    let params = params.clamped();
    if !params.form.is_tree() {
        return forms::generate_game_lods(&params, growth, drop)
            .into_iter()
            .map(|mut mesh| {
                crate::tree::snow::apply_snow_load(&mut mesh, params.snow_weight);
                mesh
            })
            .collect();
    }
    let structure = build_structure(&params, growth);
    let organ_graph = if params.organs.is_empty() {
        None
    } else {
        Some(graph_from_structure(&params, &structure, growth))
    };
    (0..3)
        .map(|level| {
            let mut mesh = structure.mesh(
                &LodSettings::for_game_level(level, &params, drop),
                level as u32,
            );
            if let Some(graph) = &organ_graph {
                graph.append_organ_meshes_grown(&mut mesh.leaves, level as usize, growth);
            }
            crate::tree::sculpt::apply(&mut mesh, &params.sculpt);
            crate::tree::snow::apply_snow_load(&mut mesh, params.snow_weight);
            mesh
        })
        .collect()
}

/// Grow a tree and pose it in the wind at `time` seconds.
///
/// The result is a pure function of the parameters and the time: there is no
/// clock and no random state inside the animation.
pub fn generate_at(params: &TreeParams, wind: &Wind, time: f32) -> TreeMesh {
    generate_at_grown(params, wind, time, 1.0)
}

/// A wind pose of a tree at `growth`. The pose is applied to the grown shape.
pub fn generate_at_grown(params: &TreeParams, wind: &Wind, time: f32, growth: f32) -> TreeMesh {
    let mut tree = generate_grown(params, growth);
    let place = crate::wind::WindPlace::from_seed(params.seed);
    crate::wind::apply_place(&mut tree, wind, time, place);
    tree
}

/// Count the branches and leaves at `growth` without keeping the mesh.
pub fn growth_stats(params: &TreeParams, growth: f32) -> GrowthStats {
    let params = params.clamped();
    if !params.form.is_tree() {
        return forms::growth_stats(&params, growth);
    }
    let structure = build_structure(&params, growth);
    let branches = structure
        .tubes
        .iter()
        .filter(|tube| tube.level >= 1)
        .count();
    let leaves = structure.leaves.len();
    let bounds = structure.reference_bounds();
    let size = bounds.size();
    GrowthStats {
        branches,
        leaves,
        height: size.y,
        crown: size.x.max(size.z),
    }
}

/// One tile in the read-only node graph.
#[derive(Clone, Debug, PartialEq)]
pub struct GraphNode {
    pub kind: GraphKind,
    pub title: String,
    pub detail: String,
    /// Column and row of the tile in the graph.
    pub column: usize,
    pub row: usize,
}

/// What a graph tile stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphKind {
    Trunk,
    Branch,
    Fronds,
    LeafMesh,
}

/// The real structure of one tree, as tiles and links.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeGraph {
    pub nodes: Vec<GraphNode>,
    /// `(from, to)` pairs of node indices.
    pub links: Vec<(usize, usize)>,
}

impl NodeGraph {
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
}

/// The structure of the tree at `growth`: the trunk, one tile for each branch
/// level that exists, the fronds and the leaf mesh, with the links between
/// them. Read-only; the node editor comes in the next phase.
pub fn node_graph(params: &TreeParams, growth: f32) -> NodeGraph {
    let params = params.clamped();
    if !params.form.is_tree() {
        return forms::node_graph(&params, growth);
    }
    let structure = build_structure(&params, growth);
    let mut nodes = Vec::new();
    let mut links = Vec::new();

    let trunk_tubes = structure
        .tubes
        .iter()
        .filter(|tube| tube.level == 0)
        .count();
    nodes.push(GraphNode {
        kind: GraphKind::Trunk,
        title: "Trunk".to_owned(),
        detail: format!("{trunk_tubes} tubes"),
        column: 0,
        row: 0,
    });

    let mut previous = 0usize;
    let mut row = 0usize;
    for level in 1..=crate::model::MAX_BRANCH_LEVELS {
        let count = structure
            .tubes
            .iter()
            .filter(|tube| tube.level == level)
            .count();
        if count == 0 {
            continue;
        }
        let index = nodes.len();
        nodes.push(GraphNode {
            kind: GraphKind::Branch,
            title: format!("Branch {level}"),
            detail: format!("{count} tubes"),
            column: 1,
            row,
        });
        links.push((previous, index));
        previous = index;
        row += 1;
    }

    if !structure.leaves.is_empty() {
        let fronds = nodes.len();
        nodes.push(GraphNode {
            kind: GraphKind::Fronds,
            title: "Fronds".to_owned(),
            detail: format!("{} cards", structure.leaves.len()),
            column: 2,
            row: 0,
        });
        links.push((previous, fronds));

        let mesh = nodes.len();
        nodes.push(GraphNode {
            kind: GraphKind::LeafMesh,
            title: "Leaf mesh".to_owned(),
            detail: format!("{} tris", structure.leaves.len() * 2),
            column: 3,
            row: 0,
        });
        links.push((fronds, mesh));
    }

    NodeGraph { nodes, links }
}

/// Build the mature structure and make it younger. One RNG pass serves every
/// growth value, so the mature tree never depends on the growth code.
fn build_structure(params: &TreeParams, growth: f32) -> TreeStructure {
    let relief = crate::tree::relief::SurfaceRelief::from_params(params);
    build_structure_relief(params, growth, relief)
}

fn build_structure_relief(
    params: &TreeParams,
    growth: f32,
    relief: crate::tree::relief::SurfaceRelief,
) -> TreeStructure {
    // Environment-aware growth: on a steep slope the whole plant grows
    // shorter, stops past the slope limit, and a snow surface shortens the
    // season. The environment is off by default, so nothing changes then.
    let env = crate::tree::environment::GrowthEnv::new(params);
    let scale = env.growth_scale();
    let mut scaled_params = None;
    if env.active && scale < 0.999 {
        let mut scaled = params.clone();
        scaled.trunk_height = (scaled.trunk_height * scale).max(0.3);
        scaled.length_ratio = (scaled.length_ratio * (0.35 + 0.65 * scale)).clamp(0.08, 0.95);
        scaled.leaf_density = (scaled.leaf_density * (0.4 + 0.6 * scale)).clamp(0.0, 1.0);
        scaled.place = params.place;
        scaled_params = Some(scaled);
    }
    let env_effective = scaled_params.as_ref().unwrap_or(params);
    // A clipped habit grows its base plant at the clip's size first, then
    // trims the built structure into the shape.
    let shaped_owned = env_effective.habit.shaped_params(env_effective);
    let effective = shaped_owned.as_ref().unwrap_or(env_effective);
    let mut structure = Builder::new(effective).build();
    structure.relief = relief;
    structure.apply_growth(growth);
    structure.prune_and_knot();
    structure.apply_overrides();
    structure.apply_habit(&env_effective.habit);
    let growth_scale = 0.35 + 0.65 * growth.clamp(0.0, 1.0);
    structure.root_tubes = crate::tree::roots::build(effective)
        .into_iter()
        .map(|root| {
            let mut spine = root.spine;
            let mut radii = root.radii;
            if growth_scale < 0.999 {
                for point in &mut spine {
                    point.x *= growth_scale;
                    point.z *= growth_scale;
                    point.y *= growth_scale;
                }
                for radius in &mut radii {
                    *radius *= growth_scale;
                }
            }
            Tube {
                spine,
                radii,
                sides: root.sides,
                level: 0,
                cap_start: false,
                cap_end: true,
                uv_scale: root.uv_scale,
                sway: Sway {
                    start: root.sway_start,
                    end: root.sway_end,
                    phase_start: root.phase,
                    phase_end: root.phase,
                },
                parent: None,
            }
        })
        .collect();
    structure
}

/// Stable 0..1 key for a leaf position. The same seed and position always give
/// the same key, so growth thinning never changes its mind.
fn leaf_key(position: Vec3, seed: u64) -> f32 {
    let mut hash = seed ^ 0x51ED_270B_9C4E_6A11;
    for value in position.to_array() {
        hash ^= (value * 1000.0).round() as i64 as u64;
        hash = hash.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        hash ^= hash >> 29;
    }
    (hash >> 40) as f32 / (1u64 << 24) as f32
}

/// Deterministic keep/drop test for a branch tube.
fn keep_branch(seed: u64, tube: &Tube, index: usize, keep: f32) -> bool {
    if keep >= 0.999 {
        return true;
    }
    if keep <= 0.0 {
        return false;
    }
    let mut hash = seed ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    if let Some(base) = tube.spine.first() {
        for value in base.to_array() {
            hash ^= (value * 1000.0).round() as i64 as u64;
            hash = hash.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            hash ^= hash >> 29;
        }
    }
    let unit = (hash >> 40) as f32 / (1u64 << 24) as f32;
    unit < keep
}

/// Deterministic keep/drop test for a leaf card. LOD0 keeps every card.
fn keep_card(seed: u64, card: &LeafCard, index: usize, keep: f32) -> bool {
    if keep >= 0.999 {
        return true;
    }
    if keep <= 0.0 {
        return false;
    }
    let mut hash = seed ^ (index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for value in card.center.to_array() {
        hash ^= (value * 1000.0).round() as i64 as u64;
        hash = hash.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        hash ^= hash >> 29;
    }
    let unit = (hash >> 40) as f32 / (1u64 << 24) as f32;
    unit < keep
}

/// SplitMix64. Small, fast and repeatable across platforms.
#[derive(Clone, Debug)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_add(0x9E37_79B9_7F4A_7C15))
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0.0..1.0`.
    fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        if !low.is_finite() || !high.is_finite() || high <= low {
            return low;
        }
        low + (high - low) * self.unit()
    }
}

struct Builder<'a> {
    params: &'a TreeParams,
    rng: Rng,
    tubes: Vec<Tube>,
    leaves: Vec<LeafCard>,
    branches_left: u32,
    triangles: usize,
    /// Wood triangles only (branches, caps, fronds, roots). Branch generation
    /// checks this budget, so a denser leaf mesh (a custom leaf outline) never
    /// removes branches; leaves have their own share of the total budget.
    wood_triangles: usize,
    /// Terrain, light and obstacle reactions for this plant.
    env: crate::tree::environment::GrowthEnv,
    /// Seeded crown shape, leaf clumping and branch spread for this tree.
    crown: CrownVariance,
}

/// Seeded crown variance: crown shape (taller or wider), branch spread and
/// leaf clumping all change with the seed and the crown variance control, so
/// two plants of the same species and parameters still differ.
#[derive(Clone, Copy, Debug)]
struct CrownVariance {
    /// Multiplier on the branch split angle.
    branch_spread: f32,
    /// Vertical crown shape: above 1 lifts and lengthens, below 1 opens out.
    crown_height: f32,
    /// Sideways reach of each branch tip.
    crown_width: f32,
    /// Clumping strength, 0 to 1, from the crown variance control.
    clump: f32,
    /// Seeded phase of the leaf clump wave along every twig.
    clump_phase: f32,
    /// Seeded number of leaf clumps along a twig.
    clump_freq: f32,
}

impl CrownVariance {
    fn from_params(p: &TreeParams) -> Self {
        let amount = if p.crown_variance.is_finite() {
            p.crown_variance.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let unit = |salt: u64| -> f32 {
            let mut x = p
                .seed
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add(salt.wrapping_mul(0xBF58_476D_1CE4_E5B9));
            x ^= x >> 30;
            x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            x ^= x >> 27;
            x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
            x ^= x >> 31;
            (x >> 40) as f32 / (1u64 << 24) as f32
        };
        Self {
            branch_spread: 1.0 + (unit(1) * 2.0 - 1.0) * 0.24 * amount,
            crown_height: 1.0 + (unit(2) * 2.0 - 1.0) * 0.18 * amount,
            crown_width: 1.0 + (unit(3) * 2.0 - 1.0) * 0.22 * amount,
            clump: amount,
            clump_phase: unit(4) * TAU,
            clump_freq: 4.0 + unit(5) * 5.0,
        }
    }

    /// Leaf density along one twig at `along` (0..1): clumps of dense leaves
    /// with sparser stretches between them, seeded per tree and per twig.
    fn clump_gain(&self, along: f32, parent: usize) -> f32 {
        if self.clump <= 0.001 {
            return 1.0;
        }
        let wave = 0.5
            + 0.5 * (along * self.clump_freq * TAU + self.clump_phase + parent as f32 * 1.7).sin();
        1.0 - self.clump * 0.36 * (1.0 - wave.powf(1.6))
    }
}

impl<'a> Builder<'a> {
    fn new(params: &'a TreeParams) -> Self {
        Self {
            params,
            rng: Rng::new(params.seed),
            tubes: Vec::new(),
            leaves: Vec::new(),
            branches_left: MAX_BRANCHES,
            triangles: 0,
            wood_triangles: 0,
            env: crate::tree::environment::GrowthEnv::new(params),
            crown: CrownVariance::from_params(params),
        }
    }

    fn budget_left(&self) -> bool {
        self.triangles < MAX_TRIANGLES
    }

    /// Branch, frond and root growth checks only the wood budget, so changing
    /// the leaf mesh never changes the branches a plant grows.
    fn wood_budget_left(&self) -> bool {
        self.wood_triangles < MAX_TRIANGLES
    }

    fn build(mut self) -> TreeStructure {
        self.tree();
        TreeStructure {
            tubes: self.tubes,
            root_tubes: Vec::new(),
            leaves: self.leaves,
            seed: self.params.seed,
            leaf_shape: self.params.leaf_shape(),
            leaf_spec: self.params.leaf_spec(),
            leaf_bend: LeafBend::from_params(self.params),
            relief: crate::tree::relief::SurfaceRelief::from_params(self.params),
            overrides: self.params.overrides.clone(),
            hidden_tubes: Vec::new(),
            bakes: self.params.displacement_bakes.clone(),
            forces: self.params.forces.clone(),
            prune: self.params.prune.clone(),
            knots: self.params.knots.clone(),
            level_lods: [
                4,
                self.params.zone_lods(ZoneKind::Branches, 1),
                self.params.zone_lods(ZoneKind::Branches, 2),
                self.params.zone_lods(ZoneKind::Branches, 3),
                self.params.zone_lods(ZoneKind::Branches, 4),
                self.params.zone_lods(ZoneKind::Branches, 5),
            ],
            leaf_lods: self.params.zone_lods(ZoneKind::Leaves, 0),
            trunk_wind: self.params.zone_wind(ZoneKind::Trunk, 0),
            leaf_wind: self.params.zone_wind(ZoneKind::Leaves, 0),
            branch_wind: [
                (1.0, 1.0, 0.0),
                self.params.zone_wind(ZoneKind::Branches, 1),
                self.params.zone_wind(ZoneKind::Branches, 2),
                self.params.zone_wind(ZoneKind::Branches, 3),
                self.params.zone_wind(ZoneKind::Branches, 4),
                self.params.zone_wind(ZoneKind::Branches, 5),
            ],
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_tube(
        &mut self,
        spine: &[Vec3],
        radii: &[f32],
        sides: u32,
        level: u32,
        cap_start: bool,
        cap_end: bool,
        uv_scale: f32,
        sway: Sway,
        parent: Option<usize>,
    ) {
        if spine.len() < 2 {
            return;
        }
        // The cap style closes every tube, or none of them.
        let caps = self.params.cap != CapStyle::None;
        let cap_start = cap_start && caps;
        let cap_end = cap_end && caps;
        let sides = sides.max(3) as usize;
        let tube_triangles =
            (spine.len() - 1) * sides * 2 + (cap_start as usize + cap_end as usize) * sides;
        self.triangles += tube_triangles;
        self.wood_triangles += tube_triangles;
        // No part of a tree may go below the ground plane: branches that droop
        // far enough are flattened at y = 0.
        let spine: Vec<Vec3> = spine
            .iter()
            .map(|point| Vec3::new(point.x, point.y.max(0.0), point.z))
            .collect();
        self.tubes.push(Tube {
            spine,
            radii: radii.to_vec(),
            sides: sides as u32,
            level,
            cap_start,
            cap_end,
            uv_scale,
            sway,
            parent,
        });
    }

    fn tree(&mut self) {
        let stems = self.params.stems.max(1);
        for index in 0..stems {
            let angle = if stems == 1 {
                0.0
            } else {
                index as f32 / stems as f32 * TAU + self.rng.range(0.0, 0.6)
            };
            let outward = Vec3::new(angle.cos(), 0.0, angle.sin());
            let offset = if stems > 1 {
                outward * self.params.base_radius * self.rng.range(1.5, 2.6)
            } else {
                Vec3::ZERO
            };
            let height = self.params.trunk_height
                * if stems > 1 {
                    self.rng.range(0.78, 1.05)
                } else {
                    1.0
                };
            let extra_lean = if stems > 1 { 0.18 } else { 0.0 };
            self.trunk(offset, outward, height, extra_lean);
        }
    }

    fn trunk(&mut self, offset: Vec3, outward: Vec3, height: f32, extra_lean: f32) {
        let p = self.params;
        // The trunk zone has its own segment count, from coarse to dense.
        let segments = p
            .zone(ZoneKind::Trunk, 0)
            .map_or((height * 2.0).clamp(8.0, 28.0) as u32, |zone| {
                zone.properties.segments.clamp(2, 30)
            });
        let lean = p.lean_degrees.to_radians();
        let axis = safe_normalize(
            Vec3::new(lean.sin(), lean.cos(), 0.0) + outward * extra_lean,
            Vec3::Y,
        );
        let phase = self.rng.range(0.0, TAU);
        let wobble = height * 0.035 * p.gnarl;
        let stem_scale = if p.stems > 1 { 0.72 } else { 1.0 };

        let mut spine = Vec::with_capacity(segments as usize + 1);
        let mut radii = Vec::with_capacity(segments as usize + 1);
        for i in 0..=segments {
            let t = i as f32 / segments as f32;
            // The bend curve shapes how much of the bend is used at each
            // height. Without a curve the classic square bend is used.
            let bend_shape = p
                .bend_curve
                .as_ref()
                .map_or(t, |curve| crate::model::curve_at(curve, t));
            let bend = p.curve * height * 0.28 * t * bend_shape;
            let gnarl = Vec3::new(
                (t * 7.0 + phase).sin() * wobble * t,
                0.0,
                (t * 5.0 + phase * 1.7).cos() * wobble * t,
            );
            spine.push(offset + axis * (height * t) + Vec3::X * bend + gnarl);

            let taper = p
                .taper_curve
                .as_ref()
                .map_or(1.0 - (1.0 - p.taper) * t, |curve| {
                    crate::model::curve_at(curve, t)
                });
            // A small flare at the ground helps the tree sit in the soil.
            let flare = if t < 0.12 {
                1.0 + (0.12 - t) / 0.12 * 0.65 * p.root_flare
            } else {
                1.0
            };
            let radius_mult = p.zone_multiplier(ZoneKind::Trunk, 0, ZoneCurve::Radius, t);
            let taper_mult = p.zone_multiplier(ZoneKind::Trunk, 0, ZoneCurve::Taper, t);
            radii.push(
                (p.base_radius * stem_scale * taper * taper_mult * flare * radius_mult).max(0.003),
            );
        }

        // Obstacles bend the trunk segments away from their centre, with the
        // same push-away rule as the roots. The base point stays on the ground.
        for index in 1..spine.len() {
            let radius = radii[index];
            let mut point = spine[index];
            if self.env.push_out(&mut point, radius) {
                spine[index].x = point.x;
                spine[index].z = point.z;
            }
        }
        // The trunk blocks the sun for branches on its shaded side.
        self.env.add_spine_occluders(&spine, &radii, 2.2);

        let sides = p.radial_segments;
        let sway = Sway {
            start: 0.0,
            end: 0.14,
            phase_start: phase,
            phase_end: phase,
        };
        self.push_tube(&spine, &radii, sides, 0, true, true, 0.7, sway, None);
        let trunk_tube = self.tubes.len().saturating_sub(1);

        // A rounded cap is a short dome over the top of the trunk.
        if p.cap == CapStyle::Rounded {
            let top = *spine.last().unwrap_or(&Vec3::ZERO);
            let radius = *radii.last().unwrap_or(&0.05);
            let rise = axis * (radius * 1.6);
            let dome = [top, top + rise * 0.55, top + rise];
            let dome_radii = [radius, radius * 0.72, radius * 0.18];
            self.push_tube(&dome, &dome_radii, sides, 0, false, false, 0.7, sway, None);
        }

        // How many branches leave the trunk: the shared count, unless level 1
        // has its own.
        let branch_count = if p
            .level_overrides
            .first()
            .is_some_and(|entry| entry.is_some())
        {
            p.level_count(1).max(1)
        } else {
            p.branch_count
        };
        if branch_count == 0 {
            return;
        }

        let golden_angle = 2.399_963_1_f32;
        let branch_start = p.branch_start.clamp(0.05, 0.95);
        for i in 0..branch_count {
            if self.branches_left == 0 || !self.wood_budget_left() {
                break;
            }
            let spread_i = if branch_count > 1 {
                i as f32 / (branch_count - 1) as f32
            } else {
                0.5
            };
            // The spacing of the level-1 zone packs the branches along the
            // trunk; the spacing curve lets them crowd at one end.
            let spacing = p
                .zone(ZoneKind::Branches, 1)
                .map_or(1.0, |zone| zone.properties.spacing)
                * p.zone_multiplier(ZoneKind::Branches, 1, ZoneCurve::Spacing, spread_i);
            let along = (branch_start
                + (0.97 - branch_start) * spread_i * spacing.clamp(0.1, 2.0)
                + self.rng.range(-0.02, 0.02))
            .clamp(0.03, 0.98);
            let azimuth = i as f32 * golden_angle + self.rng.range(-0.35, 0.35);
            let outward = Vec3::new(azimuth.cos(), 0.0, azimuth.sin());
            let (center, radius) = sample_polyline(&spine, &radii, along);

            let start = center + outward * radius * 0.65;
            let split = p.level_angle(1).to_radians()
                * p.zone_multiplier(ZoneKind::Branches, 1, ZoneCurve::Angle, along);
            let mut dir = Vec3::Y * split.cos() + outward * split.sin();
            // `spread` widens and roughens the crown.
            let fan = self.rng.range(-0.55, 0.55) * p.spread;
            dir = rotate_axis(dir, Vec3::Y, fan);
            dir += Vec3::new(outward.x, -0.12, outward.z) * p.spread * 0.55;
            let dir = safe_normalize(dir, outward);

            // Light-aware growth: a branch on the shaded side of the trunk
            // sees less sky. Low branches in deep shade die back; the others
            // stretch longer the more shade they get.
            let shade = self.env.shade_at(start);
            if crate::tree::environment::branch_dies_back(shade, along, self.env.light_strength) {
                continue;
            }
            let light_stretch =
                crate::tree::environment::shaded_length_multiplier(shade, self.env.light_strength);
            // Branches get shorter toward the top of the crown.
            let crown = (1.0 - p.level_taper(1) * along).clamp(0.15, 1.0);
            let length = height
                * 0.55
                * p.level_length(1)
                * (0.68 + 0.32 * (1.0 - along))
                * crown
                * self.rng.range(0.9, 1.1)
                * p.zone_multiplier(ZoneKind::Branches, 1, ZoneCurve::Length, along)
                * light_stretch;
            let branch_radius = (radius * 0.55).max(0.006);
            // A branch starts where the trunk is at that height, so the joint
            // does not open when the wind bends both parts.
            self.grow(
                start,
                dir,
                length,
                branch_radius,
                1,
                0.14 * along,
                phase,
                None,
            );
        }

        // A small tuft at the leader rounds off the crown and hides the cut top.
        if p.leaf_density > 0.0 {
            let leader_length = height * 0.15;
            self.add_leaves(
                &spine,
                &radii,
                leader_length,
                0.35,
                0.82,
                1.0,
                0,
                0.0,
                0.14,
                phase,
                phase,
                trunk_tube,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn grow(
        &mut self,
        start: Vec3,
        direction: Vec3,
        length: f32,
        radius: f32,
        level: u32,
        base_sway: f32,
        base_phase: f32,
        parent_tube: Option<usize>,
    ) {
        let p = self.params;
        if level > p.levels
            || self.branches_left == 0
            || !self.wood_budget_left()
            || !length.is_finite()
            || length < 0.02
            || !radius.is_finite()
            || radius < 0.001
        {
            return;
        }
        self.branches_left -= 1;

        // The zone of this level owns its resolution, so the whole tree can be
        // rebuilt coarse or dense.
        let zone = p.zone(ZoneKind::Branches, level);
        let segments = zone
            .map_or(p.segments_per_branch, |zone| zone.properties.segments)
            .clamp(2, 8);
        let sides = zone.map_or(
            if level <= 1 {
                p.radial_segments.clamp(3, 12)
            } else {
                (p.radial_segments / 2).max(3)
            },
            |zone| zone.properties.sides.clamp(3, 12),
        );

        let mut spine = Vec::with_capacity(segments as usize + 1);
        let mut radii = Vec::with_capacity(segments as usize + 1);
        let mut position = start;
        let mut dir = safe_normalize(direction, Vec3::Y);
        spine.push(position);
        radii.push(radius);

        // Branches bend a little as they extend, with a slight droop. `gnarl`
        // adds sharper kinks at each segment. A level bend curve says how much
        // of that droop is used at each step, so a branch can bend at its base
        // or near its tip.
        let droop = self.rng.range(0.0, 0.15 + p.branch_droop * 1.1);
        let bend = p.level_bend_curve(level);
        let twistiness = 0.4 * (1.0 + p.gnarl * 2.2);
        // Each obstacle strike shortens the coming steps, so the branch bends
        // around the cylinder instead of walking through it.
        let mut step_scale = 1.0f32;
        for step in 1..=segments {
            let t = step as f32 / segments as f32;
            let side = safe_normalize(dir.cross(Vec3::Y), Vec3::X);
            let twist = self.rng.range(-twistiness, twistiness) * (1.0 - 0.5 * t);
            dir = rotate_axis(dir, side, twist);
            if p.gnarl > 0.0 {
                let kink_axis = safe_normalize(
                    dir.cross(Vec3::new(
                        self.rng.range(-1.0, 1.0),
                        self.rng.range(-1.0, 1.0),
                        self.rng.range(-1.0, 1.0),
                    )),
                    Vec3::X,
                );
                dir = rotate_axis(dir, kink_axis, self.rng.range(-0.4, 0.4) * p.gnarl);
            }
            let shape = bend.map_or(1.0, |curve| crate::model::curve_at(curve, t));
            dir = safe_normalize(
                dir - Vec3::Y * droop * 0.35 * shape,
                safe_normalize(dir, Vec3::Y),
            );
            position += dir * (length / segments as f32 * step_scale);
            if self.env.push_out(&mut position, radius * (1.0 - 0.5 * t)) {
                step_scale *= 0.85;
            }
            spine.push(position);
            // A branch narrows from its base to its tip. A level curve shapes
            // that profile; without one the classic narrowing is used.
            let narrow = p
                .level_curves
                .get(level.saturating_sub(1) as usize)
                .and_then(|curve| curve.as_ref())
                .map_or(1.0 - 0.82 * t, |curve| crate::model::curve_at(curve, t));
            let radius_mult = p.zone_multiplier(ZoneKind::Branches, level, ZoneCurve::Radius, t);
            let taper_mult = p.zone_multiplier(ZoneKind::Branches, level, ZoneCurve::Taper, t);
            radii.push((radius * narrow * taper_mult * radius_mult).max(0.002));
        }

        // Bigger branches block the sun for the twigs that grow behind them.
        self.env.add_spine_occluders(&spine, &radii, 1.6);

        // Each branch gets its own phase from its position, so neighbouring
        // limbs move out of step instead of as one rigid block.
        let own_phase = phase_of(start, p.seed);
        let tip_sway = (base_sway + 0.16 + 0.10 * level as f32).min(0.95);
        self.push_tube(
            &spine,
            &radii,
            sides,
            level,
            level == 1,
            true,
            1.1,
            Sway {
                start: base_sway,
                end: tip_sway,
                phase_start: base_phase,
                phase_end: own_phase,
            },
            parent_tube,
        );
        let branch_tube = self.tubes.len().saturating_sub(1);

        let terminal = level >= p.levels || p.level_count(level + 1) == 0;
        if terminal {
            self.add_leaves(
                &spine,
                &radii,
                length,
                1.0,
                0.25,
                1.0,
                level,
                base_sway,
                tip_sway,
                base_phase,
                own_phase,
                branch_tube,
            );
            return;
        }
        // The two levels just inside the tips also carry leaves, which fills
        // the crown without changing the branch structure: first the level
        // that ends in twigs, then a lighter spray one level further in.
        if level + 1 == p.levels {
            self.add_leaves(
                &spine,
                &radii,
                length,
                0.50,
                0.25,
                1.0,
                level,
                base_sway,
                tip_sway,
                base_phase,
                own_phase,
                branch_tube,
            );
        } else if level + 2 == p.levels {
            self.add_leaves(
                &spine,
                &radii,
                length,
                0.26,
                0.30,
                0.95,
                level,
                base_sway,
                tip_sway,
                base_phase,
                own_phase,
                branch_tube,
            );
        }

        // Children leave from the outer part of the parent. The numbers of the
        // child level shape them, so level 1 can be long and level 3 upright.
        let child_level = level + 1;
        // The child zone's count, spacing, angle and length curves decide how
        // many children leave this parent and how they sit along it.
        let child_zone = p.zone(ZoneKind::Branches, child_level);
        let count_mult = p.zone_multiplier(ZoneKind::Branches, child_level, ZoneCurve::Count, 0.5);
        let spacing = child_zone.map_or(1.0, |zone| zone.properties.spacing);
        let children = ((p.level_count(child_level) as f32 * count_mult).round() as u32).min(4);
        for child in 0..children {
            let fraction = if children == 1 {
                0.7
            } else {
                0.5 + 0.45 * spacing.clamp(0.1, 2.0) * (child as f32 / (children - 1) as f32)
            };
            let fraction = (fraction + self.rng.range(-0.05, 0.05)).clamp(0.3, 0.98);
            let index =
                ((fraction * (spine.len() - 1) as f32).round() as usize).clamp(1, spine.len() - 1);
            let attach = spine[index];
            let radius_here = radii[index];
            let tangent = safe_normalize(spine[index] - spine[index - 1], Vec3::Y);

            let side = safe_normalize(tangent.cross(Vec3::Y), Vec3::X);
            let other = safe_normalize(tangent.cross(side), Vec3::Z);
            let azimuth = TAU * (child as f32 / children as f32) + self.rng.range(0.0, TAU);
            let axis = side * azimuth.cos() + other * azimuth.sin();
            let angle = p.level_angle(child_level).to_radians()
                * self.rng.range(0.75, 1.15)
                * self.crown.branch_spread
                * p.zone_multiplier(ZoneKind::Branches, child_level, ZoneCurve::Angle, fraction);
            let mut dir = rotate_axis(tangent, axis, angle);

            let outward = safe_normalize(
                Vec3::new(attach.x, 0.0, attach.z) - Vec3::new(start.x, 0.0, start.z),
                Vec3::X,
            );
            // Seeded crown shape: wider or narrower reach sideways and an
            // upright or open lift, so one tree grows tall and narrow and the
            // next spreads wide from the same species parameters.
            dir += outward * p.spread * 0.35 * self.crown.crown_width;
            dir += Vec3::Y * (self.crown.crown_height - 1.0) * 0.55;
            dir += Vec3::new(
                self.rng.range(-1.0, 1.0),
                self.rng.range(-0.25, 0.35),
                self.rng.range(-1.0, 1.0),
            ) * p.spread
                * 0.18;
            let dir = safe_normalize(dir, tangent);

            // A child in shade stretches longer too, at half the strength of
            // the first-level light stretch.
            let child_shade = self.env.shade_at(attach);
            let child_stretch = 1.0
                + 0.5
                    * (crate::tree::environment::shaded_length_multiplier(
                        child_shade,
                        self.env.light_strength,
                    ) - 1.0);
            let shape_length = 1.0 + (self.crown.crown_height - 1.0) * 0.30
                - (self.crown.crown_width - 1.0) * 0.20;
            let child_length = length
                * p.level_length(child_level)
                * self.rng.range(0.85, 1.12)
                * p.zone_multiplier(ZoneKind::Branches, child_level, ZoneCurve::Length, fraction)
                * child_stretch
                * shape_length.clamp(0.72, 1.28);
            let child_radius = (radius_here * 0.62).max(0.004);
            // The child inherits the parent's sway at the joint, then adds its
            // own part further out.
            let joint_sway = base_sway + (tip_sway - base_sway) * fraction;
            let joint_phase = base_phase + (own_phase - base_phase) * fraction;
            self.grow(
                attach,
                dir,
                child_length,
                child_radius,
                level + 1,
                joint_sway,
                joint_phase,
                Some(branch_tube),
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_leaves(
        &mut self,
        spine: &[Vec3],
        radii: &[f32],
        length: f32,
        scale: f32,
        from: f32,
        to: f32,
        level: u32,
        sway_start: f32,
        sway_end: f32,
        phase_start: f32,
        phase_end: f32,
        parent: usize,
    ) {
        let p = self.params;
        if !p.leaf_mesh || p.leaf_density <= 0.0 || p.leaf_size <= 0.0 || scale <= 0.0 {
            return;
        }
        // A card bends about the base of the branch it hangs on.
        let pivot = self
            .tubes
            .get(parent)
            .and_then(|tube| tube.spine.first().copied())
            .or_else(|| spine.first().copied())
            .unwrap_or(Vec3::ZERO);
        // Plant fill: more, smaller leaves per twig so shrubs close their bare
        // gaps; seeded crown variance clumps them along each twig.
        let fill = if p.leaf_fill.is_finite() {
            p.leaf_fill.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let count = (p.leaf_density * scale * length * p.leaf_count_per_meter * (1.0 + 0.55 * fill))
            .round()
            .clamp(0.0, 112.0) as u32;
        let mesh_triangles = p.leaf_spec().triangles();
        let card_triangles = p.leaf_shape().triangles();
        // The generation budget and the leaf placement stay the same as the
        // species' own leaf mesh when a custom outline is on. A denser custom
        // leaf may not stop the loop earlier: that would shift the random
        // stream and change the branches that grow after it.
        let has_custom = p.leaf_spec().has_custom_shape();
        let base_mesh_triangles = if has_custom {
            let mut base = p.leaf_spec();
            base.custom = None;
            base.triangles()
        } else {
            mesh_triangles
        };
        for _ in 0..count {
            if !self.budget_left() {
                return;
            }
            // Seeded gaps inside a cluster: a leaf is left out so branches and
            // twigs show through the foliage. Fill closes most of the gap, and
            // zero keeps every leaf.
            let gap = p.leaf_gap.clamp(0.0, 0.6) * (1.0 - 0.85 * fill);
            if gap > 0.0 && self.rng.unit() < gap {
                continue;
            }
            let along = self.rng.range(from, to);
            // Seeded leaf clumping along the twig: dense clumps with sparser
            // stretches between them, so one crown is not evenly dusted.
            if self.crown.clump > 0.001 {
                let gain = self.crown.clump_gain(along, parent);
                let key =
                    phase_of(Vec3::new(along, parent as f32, 1.0), p.seed ^ 0x51ED_5EED) / TAU;
                if key > gain {
                    continue;
                }
            }
            let (center, radius) = sample_polyline(spine, radii, along);
            let tangent = sample_tangent(spine, along);
            let outward = safe_normalize(
                Vec3::new(center.x, 0.0, center.z),
                Vec3::new(self.rng.range(-1.0, 1.0), 0.0, self.rng.range(-1.0, 1.0)),
            );
            let jitter = Vec3::new(
                self.rng.range(-1.0, 1.0),
                self.rng.range(-0.35, 0.85),
                self.rng.range(-1.0, 1.0),
            );
            // Spread pushes the leaves out from the branch and opens them up.
            let spread = p.leaf_spread.clamp(0.0, 1.0);
            let mut position = center
                + outward
                    * (radius * 1.1
                        + p.leaf_offset
                        + spread * p.leaf_size * 1.5 * self.crown.crown_width)
                + jitter * p.leaf_size * (0.55 + spread * 0.85);
            // Keep the lowest cards above the ground plane.
            position.y = position.y.max(0.03);
            // Mix upward and outward faces, then tilt them at random so the
            // crown does not read as a set of flat plates.
            let normal = safe_normalize(
                outward * self.rng.range(0.15, 0.75 + spread * 0.9)
                    + Vec3::Y * self.rng.range(0.2, 0.9 - spread * 0.4)
                    + jitter * self.rng.range(0.2, 0.6),
                Vec3::Y,
            );
            let angle = self.rng.range(-0.5, 0.5);
            let variation = LeafVariation::from_seed(
                self.rng.next_u64(),
                p.leaf_roll_degrees,
                p.leaf_pitch_degrees,
                p.leaf_scale_variation,
                p.leaf_tint_amount,
            );
            let size = p.leaf_size * variation.scale * (1.0 - 0.30 * fill);
            let mesh = match p.leaf_placement {
                LeafPlacement::Card => false,
                LeafPlacement::Mesh => true,
                LeafPlacement::Mixed => self.leaves.len() % 2 == 0,
            };
            // Leaves are the loosest part: more travel than the twig, and a
            // phase a little away from the branch so they flutter on their own.
            let leaf_sway = (sway_start + (sway_end - sway_start) * along + 0.16).min(1.0);
            let leaf_phase = phase_start
                + (phase_end - phase_start) * along
                + (phase_of(position, p.seed ^ 0x51ED_270B_9C4E_6A11) - std::f32::consts::PI) * 0.5;
            self.triangles += if has_custom {
                base_mesh_triangles
            } else if mesh {
                mesh_triangles
            } else {
                card_triangles
            };
            self.leaves.push(LeafCard {
                center: position,
                normal,
                length: size,
                width_ratio: p.leaf_aspect,
                long_hint: tangent,
                angle,
                level,
                sway: leaf_sway,
                phase: leaf_phase,
                parent,
                keep_key: leaf_key(position, p.seed),
                pivot,
                roll: variation.roll,
                pitch: variation.pitch,
                tint: variation.tint,
                mesh,
                shape: None,
            });
        }
    }
}

/// Move leaf UVs into the 2x2 atlas cell `cell`. The local UV stays 0..1
/// inside the cell, so the card keeps its full leaf image.
fn bake_cell_uv(uvs: &mut [[f32; 2]], cell: u32) {
    let columns = crate::tree::leaf_atlas::ATLAS_COLUMNS.max(1) as f32;
    let rows = crate::tree::leaf_atlas::ATLAS_ROWS.max(1) as f32;
    let column = (cell % crate::tree::leaf_atlas::ATLAS_COLUMNS.max(1)) as f32;
    let row = ((cell / crate::tree::leaf_atlas::ATLAS_COLUMNS.max(1))
        % crate::tree::leaf_atlas::ATLAS_ROWS.max(1)) as f32;
    for uv in uvs {
        uv[0] = (uv[0] + column) / columns;
        uv[1] = (uv[1] + row) / rows;
    }
}

/// Position and radius at `t` (0..1) along a polyline.
fn sample_polyline(spine: &[Vec3], radii: &[f32], t: f32) -> (Vec3, f32) {
    if spine.is_empty() {
        return (Vec3::ZERO, 0.0);
    }
    if spine.len() == 1 {
        return (spine[0], radii.first().copied().unwrap_or(0.0));
    }
    let t = t.clamp(0.0, 1.0) * (spine.len() - 1) as f32;
    let i0 = (t.floor() as usize).min(spine.len() - 1);
    let i1 = (i0 + 1).min(spine.len() - 1);
    let f = t - i0 as f32;
    let position = spine[i0].lerp(spine[i1], f);
    let r0 = radii.get(i0).copied().unwrap_or(0.0);
    let r1 = radii.get(i1).copied().unwrap_or(r0);
    (position, r0 + (r1 - r0) * f)
}

/// Unit direction of a polyline at `t` (0..1).
fn sample_tangent(spine: &[Vec3], t: f32) -> Vec3 {
    if spine.len() < 2 {
        return Vec3::Y;
    }
    let t = t.clamp(0.0, 1.0) * (spine.len() - 1) as f32;
    let i0 = (t.floor() as usize).min(spine.len() - 2);
    safe_normalize(spine[i0 + 1] - spine[i0], Vec3::Y)
}

/// Stable phase in radians for a position. The same seed and position always
/// give the same phase, so the motion is repeatable.
fn phase_of(position: Vec3, seed: u64) -> f32 {
    let mut hash = seed ^ 0x9E37_79B9_7F4A_7C15;
    for value in [position.x, position.y, position.z] {
        let fixed = (value * 1000.0).round() as i64 as u64;
        hash ^= fixed;
        hash = hash.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        hash ^= hash >> 29;
    }
    (hash >> 40) as f32 / (1u64 << 24) as f32 * TAU
}

/// Rodrigues rotation of `v` around `axis` by `angle` radians.
fn rotate_axis(v: Vec3, axis: Vec3, angle: f32) -> Vec3 {
    if !angle.is_finite() {
        return v;
    }
    let a = safe_normalize(axis, Vec3::X);
    let (sin, cos) = angle.sin_cos();
    v * cos + a.cross(v) * sin + a * (a.dot(v) * (1.0 - cos))
}
